//! The painter: lays strokes over an underpainting. Each stroke takes the colour under its
//! middle, follows the form (edges first, else a given flow) and stops where the colour changes.

use crate::api::util::Rng;

/// floats per vertex: x y u v, rgba, drift x y, life, phase
pub const F: usize = 12;

fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x27d4_eb2d) ^ (y as u32).wrapping_mul(0x1656_67b1);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}
pub fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (fx, fy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (i, j) = (ix as i32, iy as i32);
    let a = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * fx;
    let b = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * fx;
    a + (b - a) * fy
}

/// Four brush marks, rows of 512 x 128: r = paint tone (bristles, a raised lit lip and a
/// shaded one), g = the bristles alone, a = cover.
pub fn marks() -> Vec<u8> {
    const W: usize = 512;
    const H: usize = 128;
    let step = |a: f32, b: f32, x: f32| {
        let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    let mut out = vec![0u8; W * H * 4 * 4];
    for row in 0..4 {
        let off = row as f32 * 37.0;
        for y in 0..H {
            let v = (y as f32 + 0.5) / H as f32 * 2.0 - 1.0;
            for x in 0..W {
                let u = (x as f32 + 0.5) / W as f32;
                let wob = noise(u * 3.0 + off, v * 2.0) * 0.12;
                let hair = 0.65 * noise(u * 3.0 + off, (v + wob) * 9.0) + 0.35 * noise(u * 9.0, (v + wob) * 22.0 + off);
                let half = step(0.0, 0.10, u).sqrt() * (1.0 - 0.45 * u * u) * (0.84 + 0.24 * noise(u * 6.0 + off, v.signum() * 3.0));
                let edge = 1.0 - step(half - 0.12, half + 0.02, v.abs());
                let dry = -0.05 + 0.62 * step(0.35, 1.0, u);
                let a = edge * step(dry - 0.08, dry + 0.10, hair) * (1.0 - step(0.92, 1.0, u + 0.10 * (hair - 0.5)));
                let k = v / half.max(0.05);
                let tone = 0.5 + (hair - 0.5) * 0.75 + step(0.35, 0.75, -k) * 0.24 - step(0.45, 0.95, k) * 0.34;
                let flat = (0.5 + (hair - 0.5) * 0.9).clamp(0.0, 1.0);
                let i = ((row * H + y) * W + x) * 4;
                let t = (tone.clamp(0.0, 1.0) * 255.0) as u8;
                out[i..i + 4].copy_from_slice(&[t, (flat * 255.0) as u8, t, (a.clamp(0.0, 1.0) * 255.0) as u8]);
            }
        }
    }
    out
}

/// an underpainting; `unit` = pixels per unit of length
pub struct Img {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
    pub unit: f32,
}
impl Img {
    pub fn png(bytes: &[u8], unit: f32) -> Img {
        let mut r = png::Decoder::new(std::io::Cursor::new(bytes));
        r.set_transformations(png::Transformations::EXPAND); // a palette to RGBA
        let mut r = r.read_info().expect("picture");
        let mut px = vec![0; r.output_buffer_size().expect("size")];
        let i = r.next_frame(&mut px).expect("picture");
        assert!(i.color_type == png::ColorType::Rgba && i.bit_depth == png::BitDepth::Eight, "picture format");
        Img { w: i.width as i32, h: i.height as i32, px, unit }
    }
    pub fn at(&self, x: f32, y: f32) -> [f32; 4] {
        let (i, j) = (((x * self.unit) as i32).clamp(0, self.w - 1), ((y * self.unit) as i32).clamp(0, self.h - 1));
        let k = ((j * self.w + i) * 4) as usize;
        std::array::from_fn(|c| self.px[k + c] as f32 / 255.0)
    }
    /// brightness change across the point
    fn slope(&self, x: f32, y: f32) -> (f32, f32) {
        let e = 3.0 / self.unit;
        let l = |x, y| {
            let c = self.at(x, y);
            (c[0] * 0.5 + c[1] * 0.6 + c[2] * 0.2) * c[3] + c[3] * 0.5
        };
        (l(x + e, y) - l(x - e, y), l(x, y + e) - l(x, y - e))
    }
}

pub struct Layer {
    pub gap: f32,
    pub len: f32,
    pub width: f32,
    /// light and dark from stroke to stroke
    pub tone: f32,
    /// a stroke ends where the colour differs by this much
    pub stop: f32,
    /// only where the picture has detail
    pub fine: bool,
    /// a dark contour along the edges of shapes
    pub ink: bool,
    /// only where this says so
    pub part: fn(f32, f32) -> bool,
    pub alpha: f32,
    /// drift in units per second, 0 = still
    pub drift: f32,
    /// share of thin dark lines
    pub lines: f32,
    /// from, to in y
    pub y: (f32, f32),
    /// seconds a drifting stroke lives; whole divisors of 14400
    pub lives: &'static [f32],
}

pub fn lay(img: &Img, l: &Layer, seed: u32, edges: bool, flow: &dyn Fn(f32, f32) -> f32) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let wide = img.w as f32 / img.unit;
    let (nx, ny) = (((wide + 0.06) / l.gap) as usize, ((l.y.1 - l.y.0) / l.gap) as usize);
    let mut cells: Vec<usize> = (0..nx * ny).collect();
    for i in (1..cells.len()).rev() {
        cells.swap(i, (r.next() * (i + 1) as f32) as usize % (i + 1));
    }
    let mut out = Vec::new();
    for c in cells {
        let at = (-0.03 + ((c % nx) as f32 + r.next()) * l.gap, l.y.0 + ((c / nx) as f32 + r.next()) * l.gap);
        let base = img.at(at.0, at.1);
        if base[3] < 0.5 || !(l.part)(at.0, at.1) {
            continue;
        }
        let s = img.slope(at.0, at.1);
        if (l.fine && s.0.hypot(s.1) < 0.10) || (l.ink && s.0.hypot(s.1) < 0.30) {
            continue;
        }
        let line = r.chance(l.lines);
        let ds = l.len * r.range(0.4, 1.45) / 9.0;
        let turn = r.range(-0.10, 0.10);
        // a direction has no sign: keep going the way the stroke came
        let dir = |p: (f32, f32), was: (f32, f32)| {
            let g = if edges { img.slope(p.0, p.1) } else { (0.0, 0.0) };
            let m = g.0.hypot(g.1);
            let d = if m > 0.09 {
                (-g.1 / m, g.0 / m)
            } else {
                let a = flow(p.0, p.1) + turn;
                (a.cos(), a.sin())
            };
            if d.0 * was.0 + d.1 * was.1 < 0.0 { (-d.0, -d.1) } else { d }
        };
        let a0 = flow(at.0, at.1);
        let d0 = dir(at, (a0.cos(), a0.sin()));
        let walk = |sign: f32| {
            let (mut p, mut d, mut v) = (at, (d0.0 * sign, d0.1 * sign), vec![]);
            for _ in 0..if sign < 0.0 { 4 } else { 5 } {
                let q = (p.0 + d.0 * ds, p.1 + d.1 * ds);
                let c = img.at(q.0, q.1);
                let g = if l.ink { img.slope(q.0, q.1) } else { (1.0, 0.0) };
                if (0..4).map(|i| (c[i] - base[i]).abs()).fold(0.0, f32::max) > l.stop || g.0.hypot(g.1) < 0.14 {
                    break;
                }
                v.push(q);
                p = q;
                d = dir(p, d);
            }
            v
        };
        let mut pts = walk(-1.0);
        pts.reverse();
        pts.push(at);
        pts.extend(walk(1.0));
        if l.ink && pts.len() < 5 {
            continue;
        }
        if pts.len() < 3 {
            // a dab
            let k = ds * 0.7;
            pts = vec![(at.0 - d0.0 * k, at.1 - d0.1 * k), at, (at.0 + d0.0 * k, at.1 + d0.1 * k)];
        }
        if r.chance(0.5) {
            pts.reverse();
        }
        let short = (pts.len() as f32 / 6.0).clamp(0.55, 1.0);
        // figures and spears are marked by a lower cover in their picture: fine brush
        let most = if base[3] < 0.93 { 0.0085 } else { 9.0 };
        let width = (l.width * r.range(0.5, 1.45) * short * if line { 0.30 } else { 1.0 }).min(most);
        // broken colour: light next to dark, warm next to cool
        let (k, warm) = (1.0 + r.range(-l.tone, l.tone), r.range(-0.35, 0.35) * l.tone);
        let mut col = [base[0] * k * (1.0 + warm), base[1] * k, base[2] * k * (1.0 - warm), l.alpha];
        if line {
            col = [base[0] * 0.42 + 0.03, base[1] * 0.36, base[2] * 0.50 + 0.05, 0.8];
        }
        if l.ink {
            col = [0.24 + base[0] * 0.10, 0.12 + base[1] * 0.08, 0.12 + base[2] * 0.08, l.alpha];
        }
        let life = *r.pick(l.lives);
        let go = l.drift * r.range(0.6, 1.3);
        let mv = [d0.0 * go, d0.1 * go, if l.drift > 0.0 { life } else { 0.0 }, r.next()];
        let row = (r.next() * 4.0).floor().min(3.0) * 0.25;
        let n = pts.len();
        // the raised, lit lip stays on the upper side
        let up = if pts[n - 1].0 >= pts[0].0 { 1.0 } else { -1.0 };
        let side = |i: usize| {
            let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(n - 1)]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let m = dx.hypot(dy).max(1e-6);
            let (ox, oy) = (dy / m * width * 0.5 * up, -dx / m * width * 0.5 * up);
            let u = i as f32 / (n - 1) as f32;
            [[pts[i].0 + ox, pts[i].1 + oy, u, row + 0.004], [pts[i].0 - ox, pts[i].1 - oy, u, row + 0.246]]
        };
        // one long triangle strip: the doubled ends join the strokes without a trace
        let (first, last) = (side(0)[0], side(n - 1)[1]);
        for p in [first].into_iter().chain((0..n).flat_map(side)).chain([last]) {
            out.extend(p);
            out.extend(col);
            out.extend(mv);
        }
    }
    out
}
