//! Three layers of hills with pines, each baked once; their red rim lights are separate
//! cells so they can breathe; mist slides between the layers.

use super::{HEAD, KNOLL_X, SHORE, SUN};
use crate::api::kit::{paint_puff, Atlas, Spr};
use crate::api::util::{hexa, Cv, Rng};
use crate::api::{Env, Part};
use femtovg::{CompositeOperation, Paint, Path};

fn bump(x: f32, c: f32, w: f32) -> f32 {
    (-((x - c) / w) * ((x - c) / w)).exp()
}

/// ridge height (fraction of screen height) of layer 0 (far) .. 2 (front) at x (fraction of
/// width); all three are repeated in `comp.frag` (without the clamp), keep them the same
pub fn ridge(layer: usize, x: f32, wide: f32, k: f32) -> f32 {
    let u = x * wide;
    let n = |f: f32, p: f32| (u * f + p + k).sin();
    match layer {
        0 => {
            let y = 0.662 - 0.125 * bump(x, 0.0, 0.19) - 0.105 * bump(x, 1.0, 0.17) + 0.017 * n(5.3, 0.4) + 0.008 * n(13.0, 2.0) + 0.003 * n(41.0, 1.0);
            y + (0.655 - y) * 0.8 * bump(x, SUN.0, 0.12)
        }
        1 => (0.80 - 0.135 * bump(x, 0.0, 0.17) - 0.115 * bump(x, 1.0, 0.14) + 0.014 * n(7.1, 3.1) + 0.006 * n(19.0, 0.6)).min(HEAD + 0.03), // past the cell: open water
        _ => 0.962 - 0.085 * bump(u, KNOLL_X * wide, 0.24) - 0.022 * bump(x, 0.95, 0.2) + 0.008 * n(9.0, 5.0) + 0.004 * n(27.0, 2.2),
    }
}
const COUNT: usize = 3;
/// the knoll pine's height (fraction of screen height) and how far above its foot (in tree
/// heights) its highest needle can get
const TREE: f32 = 0.33;
const TREE_REACH: f32 = 1.2;
const KNOLL_REACH: f32 = TREE * TREE_REACH;
/// tallest small pine per layer (fraction of screen height)
const PINES: [f32; 3] = [0.032, 0.060, 0.13];
/// the hills are cut into this many columns, each only as tall as its own ridge and pines
/// need: much less empty picture to keep and to blend
const COLS: usize = 4;
/// a cell and where on screen it goes
type Piece = (Spr, f32, f32);
/// how far the two far shores melt into the water (fraction of height)
const FADE: [f32; 2] = [0.010, 0.016];
/// cell boxes (fraction of height): top and bottom of each hill, then of each rim
const HILL: [(f32, f32); 3] = [(0.46, SHORE + FADE[0]), (0.56, HEAD + FADE[1]), (0.44, 1.0)];
const RIM: [(f32, f32); 3] = [(0.50, 0.70), (0.63, 0.79), (0.84, 0.99)];
/// seed offset of this monitor's hills (same for land and grass)
// 6.28 is not TAU here: the longer number would change the picture
#[allow(clippy::approx_constant)]
pub fn lie() -> f32 {
    Rng::new(977).range(0.0, 6.28)
}

/// a ragged spruce: uneven boughs, some missing, a crooked tip
fn pine(c: &mut Cv, x: f32, base: f32, h: f32, r: &mut Rng, paint: &Paint, seen: bool) {
    let tiers = 7 + (r.next() * 5.0) as usize;
    let lean = r.range(-0.11, 0.11) * h;
    let broad = r.range(0.12, 0.27);
    let mut p = Path::new();
    p.move_to(x + lean, base - h);
    let mut left = Vec::with_capacity(tiers);
    for i in 0..tiers {
        let k = (i + 1) as f32 / tiers as f32;
        let y = base - h + h * 0.93 * k;
        let mid = x + lean * (1.0 - k) * (1.0 - k * 0.4);
        let bough = |r: &mut Rng| {
            let w = h * broad * k.powf(0.7) * if r.chance(0.18) { 0.35 } else { r.range(0.65, 1.3) };
            (w, y + h * r.range(-0.01, 0.05))
        };
        let (w, ty) = bough(r);
        p.line_to(mid + w, ty);
        p.line_to(mid + w * 0.25, y - h * 0.03);
        let (w, ty) = bough(r);
        left.push(((mid - w * 0.25, y - h * 0.03), (mid - w, ty)));
    }
    p.line_to(x + h * 0.025, base + h * 0.05);
    p.line_to(x - h * 0.025, base + h * 0.05);
    for (notch, tip) in left.into_iter().rev() {
        p.line_to(tip.0, tip.1);
        p.line_to(notch.0, notch.1);
    }
    p.close();
    if seen {
        c.fill_path(&p, paint);
    }
}

/// long soft dabs that follow the slope, so the hills are painted too
fn brushwork(c: &mut Cv, w: f32, layer: usize, ry: impl Fn(f32) -> f32, low: f32, s: f32) {
    let mut r = Rng::new(131 + layer as u32);
    let tones = [["#1d3540", "#050a12", "#331a2a"], ["#122a31", "#01060a", "#1f141f"], ["#0a1a1e", "#000102", "#10121a"]][layer];
    for _ in 0..(w / s * [0.16, 0.14, 0.18][layer]) as usize {
        let x = r.next() * w;
        let deep = r.next();
        let len = r.range(50.0, 190.0) * s;
        let y = ry(x) + 6.0 * s + deep * deep * (low - ry(x) - 14.0 * s).max(0.0);
        // parallel to the ridge near the top, settling to level lower down
        let fall = (ry(x + len) - ry(x)) * (1.0 - deep * 0.7) + r.range(-6.0, 6.0) * s;
        let fat = r.range(2.5, 8.0) * s;
        let col = hexa(tones[(r.next() * 3.0) as usize % 3], r.range(0.20, 0.50));
        let mut p = Path::new();
        p.move_to(x, y);
        p.quad_to(x + len * 0.35, y + fall * 0.35 - fat, x + len, y + fall);
        p.quad_to(x + len * 0.35, y + fall * 0.35 + fat * 0.4, x, y);
        c.fill_path(&p, &Paint::color(col));
    }
}

/// where the knoll pine's trunk is at height v (both in tree heights)
fn trunk(v: f32) -> f32 {
    0.03 * (v * 7.0).sin() - 0.20 * v * v
}
/// its boughs: height on the trunk, how far downwind (negative) or back, rise, fullness
const BOUGHS: [(f32, f32, f32, f32); 10] = [
    (0.40, -0.17, -0.01, 0.6),
    (0.47, 0.11, 0.03, 0.4),
    (0.55, -0.36, 0.04, 1.0),
    (0.63, 0.15, 0.05, 0.7),
    (0.69, -0.40, 0.02, 1.0),
    (0.77, 0.12, 0.05, 0.7),
    (0.82, -0.33, 0.04, 1.0),
    (0.90, -0.24, 0.05, 0.9),
    (0.95, 0.06, 0.03, 0.6),
    (1.0, -0.16, 0.03, 0.8),
];
/// the knoll pine's height in pixels
fn tree_height(w: f32, h: f32) -> f32 {
    (TREE * h).min(KNOLL_X * w / 0.62) // 0.62: its leftward reach, so narrow screens do not cut it
}

/// eat a soft, uneven water line into the bottom of a hill (`y0`: where the water starts)
fn shore(c: &mut Cv, w: f32, y0: f32, low: f32, layer: usize, s: f32) {
    c.global_composite_operation(CompositeOperation::DestinationOut);
    let mut p = Path::new();
    p.rect(0.0, y0, w, low - y0);
    c.fill_path(&p, &Paint::linear_gradient(0.0, y0, 0.0, low, hexa("#000000", 0.0), hexa("#000000", 1.0)));
    // ripples biting into the edge
    let mut r = Rng::new(173 + layer as u32);
    for _ in 0..(w / s / 9.0) as usize {
        let x = r.next() * w;
        // kept below y0: a bite above the water line would show the red behind
        let y = y0 + 3.0 * s + (low - y0 - 3.0 * s) * r.range(0.0, 0.9);
        let mut d = Path::new();
        d.ellipse(x, y, r.range(8.0, 46.0) * s, r.range(1.0, 2.6) * s);
        c.fill_path(&d, &Paint::color(hexa("#000000", r.range(0.3, 0.8))));
    }
    c.global_composite_operation(CompositeOperation::SourceOver);
}

/// the one tree on the knoll: an old pine that has leaned away from the wind all its life
fn old_pine(c: &mut Cv, x: f32, base: f32, h: f32, paint: &Paint) {
    let at = |u: f32, v: f32| (x + u * h, base - v * h);
    let mut r = Rng::new(211);
    let mut p = Path::new();
    for side in [-1.0f32, 1.0] {
        for i in 0..=20 {
            let v = if side < 0.0 { i as f32 / 20.0 } else { 1.0 - i as f32 / 20.0 };
            let q = at(trunk(v) + side * (0.004 + 0.034 * (1.0 - v) * (1.0 - v) + 0.008 * (1.0 - v)), v - 0.01);
            if side < 0.0 && i == 0 { p.move_to(q.0, q.1) } else { p.line_to(q.0, q.1) }
        }
    }
    p.close();
    c.fill_path(&p, paint);
    let needle = |c: &mut Cv, r: &mut Rng, q: (f32, f32), spread: f32| {
        let mut n = Path::new();
        for _ in 0..7 {
            // swept downwind
            let a = std::f32::consts::PI + r.range(-1.0, 1.0) * spread;
            let l = r.range(0.018, 0.045) * h;
            let t = (q.0 + a.cos() * l, q.1 + a.sin() * l * 0.7);
            n.move_to(q.0, q.1 - 0.0035 * h);
            n.line_to(t.0, t.1);
            n.line_to(q.0, q.1 + 0.0035 * h);
            n.close();
        }
        c.fill_path(&n, paint);
    };
    for (v, reach, rise, full) in BOUGHS {
        let a = at(trunk(v), v);
        let m = at(trunk(v) + reach * 0.5, v + rise * 1.4);
        let b = at(trunk(v) + reach, v + rise);
        let mut limb = Path::new();
        limb.move_to(a.0, a.1 - 0.008 * h);
        limb.quad_to(m.0, m.1, b.0, b.1);
        limb.quad_to(m.0, m.1 + 0.012 * h, a.0, a.1 + 0.008 * h);
        limb.close();
        c.fill_path(&limb, paint);
        for _ in 0..(70.0 * full) as usize {
            let u = 1.0 - r.next() * r.next() * 0.85;
            let lerp = |a: f32, m: f32, b: f32| (1.0 - u) * (1.0 - u) * a + 2.0 * u * (1.0 - u) * m + u * u * b;
            let thick = 0.034 * h * full * (1.15 - (u - 0.7).abs());
            let q = (lerp(a.0, m.0, b.0) + r.range(-0.02, 0.02) * h, lerp(a.1, m.1, b.1) + r.range(-1.0, 0.45) * thick);
            needle(c, &mut r, q, 1.3);
        }
    }
    // the leader, bent over
    for i in 0..14 {
        let u = i as f32 / 14.0;
        needle(c, &mut r, at(trunk(1.0) - 0.09 * u * u, 1.0 + 0.07 * u - 0.02 * u * u), 2.2 - u);
    }
}

#[derive(Default)]
pub struct Land {
    atlas: Atlas,
    hills: [Vec<Piece>; 3],
    rims: [Vec<Piece>; 3],
    puff: Spr,
    dirty: bool,
    ready: bool,
}

impl Land {
    fn bake(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (env.w, env.h, env.s);
        let wide = w / h;
        let k = lie();
        // the rows of layer `i` that column `x0..x1` covers, counted from the layer's cell top
        let rows = |i: usize, x0: f32, x1: f32, rim: bool| {
            // a little past the column, for pines rooted just outside it
            let (a, b) = (x0 / w - 0.05 * h / w, x1 / w + 0.05 * h / w);
            let (mut hi, mut lo) = (1.0f32, 0.0f32);
            for n in 0..=64 {
                let y = ridge(i, (a + (b - a) * n as f32 / 64.0).clamp(0.0, 1.0), wide, k);
                (hi, lo) = (hi.min(y), lo.max(y));
            }
            let (cell, top, low) = if rim {
                (RIM[i], hi - 0.006, (lo + 0.006).min(RIM[i].1))
            } else {
                // the woods are low toward the middle; the front layer has none there at all
                let outer = x0 == 0.0 || x1 == w;
                let mut above = if outer { PINES[i] * 1.4 } else if i < 2 { PINES[i] * 0.8 } else { 0.02 };
                if i == 2 && x0 == 0.0 {
                    above = KNOLL_REACH;
                }
                (HILL[i], hi - above, HILL[i].1)
            };
            let y0 = ((top - cell.0) * h).floor().max(0.0);
            (y0, ((low - cell.0) * h).ceil().min((h * (cell.1 - cell.0)).ceil()).max(y0 + 1.0))
        };
        let cw = (w / COLS as f32).ceil();
        // The far ridge stays one full-width picture. femtovg draws its thin pines soft only
        // for the first 256 thin shapes of a frame; painting it column by column repeats them
        // and the rest turn into hard blocks.
        let far = rows(0, 0.0, w, false);
        let mut cells = Vec::new();
        for i in 0..COUNT {
            for rim in [false, true] {
                for j in 0..COLS {
                    if i == 0 && !rim {
                        continue;
                    }
                    let (x0, x1) = (j as f32 * cw, ((j + 1) as f32 * cw).min(w));
                    let (y0, y1) = rows(i, x0, x1, rim);
                    cells.push((i, rim, x0, y0, x1 - x0, y1 - y0));
                }
            }
        }
        // stacked in lanes, tallest first into the shortest lane
        cells.sort_by(|a, b| b.5.total_cmp(&a.5));
        let mut lanes = [far.1 - far.0 + 2.0; COLS]; // below the far ridge
        let spots: Vec<(usize, f32)> = cells.iter().map(|cell| {
            let l = (0..COLS).min_by(|&a, &b| lanes[a].total_cmp(&lanes[b])).unwrap_or(0);
            let y = lanes[l];
            lanes[l] += cell.5 + 2.0;
            (l, y)
        }).collect();
        // the mist's puff takes the shortest lane
        let l = (0..COLS).min_by(|&a, &b| lanes[a].total_cmp(&lanes[b])).unwrap_or(0);
        let puff = (l as f32 * (cw + 2.0), lanes[l]);
        lanes[l] += 130.0;
        let (bw, bh) = ((cw + 2.0) * COLS as f32, lanes.iter().fold(0.0f32, |a, &b| a.max(b)));
        self.atlas.begin(bw as u32 + 2);
        let block = self.atlas.alloc(bw, bh);
        self.puff = Spr { x: block.x + puff.0, y: block.y + puff.1, w: 128.0, h: 128.0 };
        (self.hills, self.rims) = Default::default();
        let mut todo = Vec::with_capacity(cells.len());
        let placed = cells.into_iter().zip(spots).map(|(c, (l, y))| (c, l as f32 * (cw + 2.0), y));
        let far = ((0, false, 0.0, far.0, w, far.1 - far.0), 0.0, 0.0);
        for ((i, rim, x0, y0, pw, ph), x, y) in std::iter::once(far).chain(placed) {
            let cell = Spr { x: block.x + x, y: block.y + y, w: pw, h: ph };
            let top = ((if rim { RIM[i] } else { HILL[i] }).0 * h).floor();
            if rim { &mut self.rims[i] } else { &mut self.hills[i] }.push((cell, x0, top + y0));
            todo.push((i, rim, cell, x0, y0));
        }
        self.atlas.create(c);
        self.atlas.paint(c, self.puff, false, |c| paint_puff(c, 128.0, &[(0.0, 1.0), (0.5, 0.45), (1.0, 0.0)], 1.0));
        let colours = [("#0a1b25", "#20111e"), ("#050f16", "#090d15"), ("#020709", "#030609")];
        let step = (6.0 * s).max(2.0);
        for i in 0..COUNT {
            let n = (w / step) as usize + 1;
            let pts: Vec<(f32, f32)> = (0..=n).map(|j| {
                let x = (j as f32 * step).min(w);
                (x, ridge(i, x / w, wide, k) * h)
            }).collect();
            let top = HILL[i].0 * h;
            let low = HILL[i].1 * h - top;
            let fill = Paint::linear_gradient(0.0, h * [0.57, 0.66, 0.90][i] - top, 0.0, low, hexa(colours[i].0, 1.0), hexa(colours[i].1, 1.0));
            let mut fill = fill;
            fill.set_anti_alias(i != 1); // the headlands are flat (empty) in mid water
            for &(_, _, cell, x0, y0) in todo.iter().filter(|p| p.0 == i && !p.1) {
                self.atlas.paint(c, cell, false, |c| {
                c.scissor(0.0, 0.0, cell.w, cell.h);
                c.translate(-x0, -y0);
                let mut r = Rng::new(31 + i as u32);
                let mut p = Path::new();
                p.move_to(0.0, low);
                for q in &pts {
                    p.line_to(q.0, (q.1 - top).min(low));
                }
                p.line_to(w, low);
                p.close();
                c.fill_path(&p, &fill);
                // dabs only land on the hill, never past its outline
                c.global_composite_operation(CompositeOperation::Atop);
                brushwork(c, w, i, |x| ridge(i, x / w, wide, k) * h - top, low, s);
                c.global_composite_operation(CompositeOperation::SourceOver);
                if i == 2 && x0 == 0.0 {
                    old_pine(c, KNOLL_X * w, ridge(2, KNOLL_X, wide, k) * h - top + 0.006 * h, tree_height(w, h), &fill);
                }
                // woods in clumps; the knoll and the view of the sun stay open
                let (clumps, tall) = ([24, 20, 6][i], PINES[i]);
                for _ in 0..(clumps as f32 * wide / 1.78) as usize {
                    let mut cx = r.next();
                    if i == 2 {
                        // the big ones frame the sides
                        cx = if r.chance(0.3) { r.range(0.0, 0.07) } else { r.range(0.86, 1.0) };
                    }
                    let spread = r.range(0.012, 0.06);
                    for _ in 0..(1 + (r.next() * r.next() * 13.0) as usize) {
                        let x = cx + r.range(-spread, spread);
                        let side = ((x - 0.5).abs() * 2.0).min(1.0);
                        let ph = h * tall * r.range(0.25, 1.15) * (0.45 + 0.75 * side * side);
                        let base = ridge(i, x, wide, k).min(HILL[i].1 - 0.004);
                        if i == 1 && base > HEAD - 0.008 {
                            continue; // open water
                        }
                        let seen = x * w + ph > x0 && x * w - ph < x0 + cell.w;
                        pine(c, x * w, base * h - top + ph * 0.06, ph, &mut r, &fill, seen);
                    }
                }
                if i < 2 {
                    shore(c, w, h * [SHORE, HEAD][i] - top, low, i, s);
                }
                });
            }
            let rtop = RIM[i].0 * h;
            let rows = (h * (RIM[i].1 - RIM[i].0)).ceil();
            for &(_, _, cell, x0, y0) in todo.iter().filter(|p| p.0 == i && p.1) {
                self.atlas.paint(c, cell, false, |c| {
                c.scissor(0.0, 0.0, cell.w, cell.h);
                c.translate(-x0, -y0);
                c.intersect_scissor(0.0, 1.0, w, rows - 2.0);
                // brightest under the sun, broken like dry paint
                let mut r = Rng::new(53 + i as u32);
                for (wd, a) in [(9.0, 0.13), (3.5, 0.36), (1.6, 1.0)] {
                    for seg in pts.windows(5).step_by(4) {
                        let x = seg[2].0 / w;
                        let near = 0.35 + 0.65 * bump(x, SUN.0, 0.30);
                        if i == 1 && seg[2].1 > (HEAD - 0.006) * h {
                            continue;
                        }
                        let al = a * near * r.range(0.25, 1.0) * [1.0, 0.85, 0.7][i];
                        let mut p = Path::new();
                        p.move_to(seg[0].0, seg[0].1 - rtop);
                        for q in &seg[1..] {
                            p.line_to(q.0, q.1 - rtop);
                        }
                        let mut pt = Paint::color(hexa("#ff4438", al));
                        pt.set_line_width(wd * s);
                        c.stroke_path(&p, &pt);
                    }
                }
                });
            }
        }
        self.ready = true;
    }
}

impl Part for Land {
    fn resize(&mut self, _env: &Env) {
        self.dirty = true;
    }
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        if self.dirty || !self.ready {
            self.bake(c, env);
            self.dirty = false;
        }
        let (w, h) = (env.w, env.h);
        let tau = std::f32::consts::TAU;
        for i in 0..COUNT {
            let quads = |p: &[Piece]| p.iter().map(|&(cell, x, y)| self.atlas.at(cell, x, y)).collect();
            self.atlas.draw(c, quads(&self.hills[i]), true, hexa("#ffffff", 1.0));
            let a = 0.78 + 0.22 * (env.t * tau / 12.0 - i as f32 * 0.7).sin();
            self.atlas.draw(c, quads(&self.rims[i]), true, hexa("#ffffff", a));
            if i == 2 {
                break;
            }
            // mist lying in front of this layer, sliding
            let out = (w * 0.25).max(h * 0.43); // a whole puff fits off screen
            let span = w + 2.0 * out;
            let q = (0..11).filter(|j| i == 0 || j % 3 != 0).map(|j| {
                let k = j as f32 * 0.618 + i as f32 * 0.37;
                let period = [240.0, 360.0, 480.0][j % 3];
                let mut x = (k.fract() + env.t / period).fract() * span - out;
                if i == 1 {
                    // sways off each side shore
                    let side = if j % 2 == 0 { 0.04 } else { 0.96 };
                    x = w * side + (env.t * tau / period + k * 9.0).sin() * w * 0.07;
                }
                let (mw, mh) = (h * (0.5 + 0.35 * (k * 7.0).fract()), h * (0.035 + 0.030 * (k * 3.0).fract()));
                let y = h * ([SHORE - 0.004, HEAD - 0.002][i] + 0.007 * (k * 5.0).sin());
                self.atlas.quad(self.puff, x - mw / 2.0, y - mh / 2.0, x + mw / 2.0, y + mh / 2.0)
            }).collect();
            self.atlas.draw(c, q, false, hexa(["#8e3048", "#33485a"][i], 0.11));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// the knoll pine's boughs stay on screen, whatever the screen's shape
    #[test]
    fn knoll_pine_is_not_cut_at_the_sides() {
        // how far a bough tip's needles reach past it: scatter + the longest needle
        const NEEDLES: f32 = 0.02 + 0.045;
        let tips = BOUGHS.map(|(v, reach, ..)| trunk(v) + reach);
        let left = tips.iter().fold(0.0f32, |a, &b| a.min(b)) - NEEDLES;
        let right = tips.iter().fold(0.0f32, |a, &b| a.max(b)) + NEEDLES;
        for (w, h) in [(1440.0, 2560.0), (1080.0, 1920.0), (1440.0, 1440.0), (1216.0, 656.0), (1920.0, 1080.0), (2560.0, 1440.0), (3440.0, 1440.0)] {
            let (x, th) = (KNOLL_X * w, tree_height(w, h));
            assert!(x + left * th >= 0.0, "cut on the left at {w}x{h}: {}", x + left * th);
            assert!(x + right * th <= w, "cut on the right at {w}x{h}");
        }
    }

    /// everything painted into a hill layer starts below that layer's cell top
    #[test]
    fn trees_fit_their_layers() {
        for wide in [0.46f32, 0.5625, 1.0, 1.6, 1.78, 2.39, 3.6] {
            for j in 0..64 {
                let k = j as f32 * 0.1;
                let foot = ridge(2, KNOLL_X, wide, k);
                assert!(foot - TREE * TREE_REACH > HILL[2].0, "knoll pine, aspect {wide}");
                for i in 0..COUNT {
                    for x in 0..=400 {
                        // 1.15 (tallest draw) * 1.2 (tallest at the sides)
                        let tip = ridge(i, x as f32 / 400.0, wide, k).min(HILL[i].1) - PINES[i] * 1.15 * 1.2;
                        assert!(tip > HILL[i].0, "pines of layer {i}, aspect {wide}: {tip}");
                    }
                }
            }
        }
    }
}
