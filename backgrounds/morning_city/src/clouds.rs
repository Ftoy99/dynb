//! Sunrise cloud banks (redesign of common/CloudLayer.qml). Each layer holds a
//! few wide, soft, horizontally stretched banks. Every bank is painted once
//! (half resolution) into its own image from many overlapping soft elliptical
//! puffs: pale lavender/white tops, warm pink sunrise-lit undersides, a few long
//! thin wisps. Per frame each bank is one or two image blits drifting left with
//! a seamless W-periodic wrap.

use super::{
    util::{paint_into, Cv, Rng},
    Env, Part,
};
use femtovg::{Color, ImageFilter, ImageFlags, ImageId, Paint, Path, PixelFormat};

/// bake resolution relative to screen pixels (bilinear upscale adds softness)
const BAKE: f32 = 0.5;

struct Bank {
    /// left edge in the W-wide tile at t = 0 (screen px)
    x: f32,
    /// top edge (screen px)
    y: f32,
    w: f32,
    h: f32,
    img: Option<ImageId>,
}

pub struct Clouds {
    seed: u32,
    period: f32,
    y_min: f32,
    y_max: f32,
    clusters: usize,
    alpha_mul: f32,
    dab_scale: f32,
    banks: Vec<Bank>,
    size: (f32, f32),
    stale: bool,
    t: f32,
}

impl Clouds {
    #[allow(clippy::too_many_arguments)]
    pub fn new(seed: u32, period: f32, y_min: f32, y_max: f32, clusters: usize, alpha_mul: f32, dab_scale: f32) -> Self {
        Clouds {
            seed,
            period,
            y_min,
            y_max,
            clusters,
            alpha_mul,
            dab_scale,
            banks: Vec::new(),
            size: (0.0, 0.0),
            stale: true,
            t: 0.0,
        }
    }

    fn rebuild(&mut self, c: &mut Cv, ww: f32, hh: f32) {
        for b in self.banks.drain(..) {
            if let Some(id) = b.img {
                c.delete_image(id);
            }
        }
        let s = hh / 1440.0 * self.dab_scale;
        let mut r = Rng::new(self.seed);
        let n = self.clusters.clamp(1, 4);
        // warmth: 0 high in the sky, 1 near the horizon
        let ymid = 0.5 * (self.y_min + self.y_max);
        let warm = ((ymid - 0.3) / 0.3).clamp(0.0, 1.0);
        let off = r.next();
        for i in 0..n {
            let bw = (ww * (0.42 + r.next() * 0.22)).min(ww * 0.8) * (0.85 + 0.15 * self.dab_scale);
            let bh = (230.0 + r.next() * 110.0) * s;
            let cx = ((i as f32 + off + (r.next() - 0.5) * 0.35) / n as f32) * ww;
            let cy = (self.y_min + (0.25 + r.next() * 0.6) * (self.y_max - self.y_min)) * hh;
            let mut b = Bank { x: cx - bw * 0.5, y: cy - bh * 0.62, w: bw, h: bh, img: None };
            b.img = bake(c, &mut r, bw, bh, warm);
            self.banks.push(b);
        }
        self.size = (ww, hh);
        self.stale = false;
    }
}

/// soft elliptical puff centred at (x, y), radii rx, ry (image px)
fn blob(c: &mut Cv, (w, h): (f32, f32), x: f32, y: f32, rx: f32, ry: f32, col: Color) {
    // keep every puff inside the image so nothing is clipped to a hard edge
    let rx = rx.min(x - 1.0).min(w - 1.0 - x);
    let ry = ry.min(y - 1.0).min(h - 1.0 - y);
    if rx <= 0.5 || ry <= 0.5 || col.a <= 0.001 {
        return;
    }
    let at = |k: f32| {
        let mut q = col;
        q.a *= k;
        q
    };
    let mut p = Path::new();
    p.ellipse(x, y, rx, ry);
    let paint = Paint::elliptical_gradient_stops(
        x,
        y,
        0.0,
        0.0,
        rx,
        ry,
        [(0.0, at(1.0)), (0.35, at(0.8)), (0.65, at(0.35)), (0.85, at(0.1)), (1.0, at(0.0))],
    );
    c.fill_path(&p, &paint);
}

fn mix(a: &str, b: &str, t: f32, alpha: f32) -> Color {
    let (ca, cb) = (Color::hex(a), Color::hex(b));
    let t = t.clamp(0.0, 1.0);
    Color::rgbaf(ca.r + (cb.r - ca.r) * t, ca.g + (cb.g - ca.g) * t, ca.b + (cb.b - ca.b) * t, alpha.clamp(0.0, 1.0))
}

/// Paint one bank into a fresh image of (bw x bh) screen px at BAKE resolution.
fn bake(c: &mut Cv, r: &mut Rng, bw: f32, bh: f32, warm: f32) -> Option<ImageId> {
    let (iw, ih) = ((bw * BAKE).ceil().max(4.0), (bh * BAKE).ceil().max(4.0));
    let id = c
        .create_image_empty(iw as usize, ih as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
        .ok()?;
    c.save();
    c.reset_transform();
    paint_into(c, id, |c| {
        c.clear_rect(0, 0, iw as u32, ih as u32, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
        let (w, h) = (iw, ih);
        let mx = w * 0.5;
        let base = h * 0.64; // flat-ish underside
        let half = w * 0.40; // core half-width (wisps reach further)
        // silhouette envelope: higher in the middle, with a couple of lumps
        let (l1, l2) = (r.range(-0.6, 0.6), r.range(-0.7, 0.7));
        let env = |u: f32| {
            let m = (1.0 - u * u).max(0.0).powf(0.8);
            m * (0.6 + 0.4 * (-(u - l1).powi(2) * 9.0).exp() + 0.3 * (-(u - l2).powi(2) * 16.0).exp())
        };
        let gauss = |r: &mut Rng| (r.next() + r.next() + r.next() - 1.5) / 1.5;

        // body: lavender-rose, builds the soft mass
        for _ in 0..70 {
            let u = gauss(r);
            let e = env(u);
            let ry = h * (0.07 + 0.14 * e) * r.range(0.8, 1.2);
            let rx = ry * r.range(2.6, 4.2);
            let y = base - ry * 0.2 - r.next() * h * 0.28 * e;
            let col = mix("#c4b2f0", "#dcb0e8", warm * 0.6 + r.next() * 0.3, 0.16);
            blob(c, (w, h), mx + u * half, y, rx, ry, col);
        }
        // warm sunrise-lit underside: flat, pink, hugging the base
        for _ in 0..34 {
            let u = gauss(r) * 1.05;
            let e = env(u.clamp(-1.0, 1.0));
            let ry = h * (0.05 + 0.07 * e) * r.range(0.8, 1.2);
            let rx = ry * r.range(4.5, 7.5);
            let y = base + r.range(-0.7, 0.2) * ry;
            let col = mix("#f6aade", "#ef9ad2", warm + r.next() * 0.3, 0.15 + 0.05 * warm);
            blob(c, (w, h), mx + u * half, y, rx, ry, col);
        }
        // pale lavender/white tops
        for _ in 0..46 {
            let u = gauss(r) * 0.9;
            let e = env(u);
            let ry = h * (0.05 + 0.10 * e) * r.range(0.8, 1.2);
            let rx = ry * r.range(1.8, 3.0);
            let y = base - h * 0.14 - r.next() * h * 0.24 * e;
            let col = mix("#f4eeff", "#fff1fa", warm + r.next() * 0.3, 0.13);
            blob(c, (w, h), mx + u * half, y, rx, ry, col);
        }
        // a few long thin wisps trailing out of the bank near the base
        let nw = 2 + (r.next() * 3.0) as usize;
        for _ in 0..nw {
            let cxw = mx + r.range(-0.2, 0.2) * w;
            let len = (w * r.range(0.3, 0.46)).min(w * 0.49 - (cxw - mx).abs());
            let y = base + r.range(-0.18, 0.12) * h;
            let ry = h * r.range(0.018, 0.035);
            let col = mix("#f6c2ec", "#f0aee0", warm + r.next() * 0.3, 0.42);
            // two overlapping streaks for a slightly irregular taper
            blob(c, (w, h), cxw, y, len, ry, col);
            blob(c, (w, h), cxw + len * r.range(-0.25, 0.25), y - ry * 0.6, len * 0.6, ry * 1.3, col);
        }
    });
    c.restore();
    // a light blur washes out the gradient dither pattern that the many
    // overlapping low-alpha puffs accumulate, and softens everything a bit more
    let flags = ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED;
    match c.create_image_empty(iw as usize, ih as usize, PixelFormat::Rgba8, flags) {
        Ok(out) => {
            c.filter_image(out, ImageFilter::gaussian_blur(2.5), id);
            c.delete_image(id);
            Some(out)
        }
        Err(_) => Some(id),
    }
}

impl Part for Clouds {
    fn resize(&mut self, _env: &Env) {
        self.stale = true;
    }
    fn step(&mut self, env: &mut Env, _dt: f32) {
        self.t = env.t;
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (ww, hh) = (env.w, env.h);
        if self.stale || self.size != (ww, hh) || self.banks.is_empty() {
            self.rebuild(c, ww, hh);
        }
        let shift = (self.t / self.period.max(1.0)).rem_euclid(1.0) * ww;
        let alpha = (self.alpha_mul * 1.75).min(1.0);
        for b in &self.banks {
            let Some(id) = b.img else { continue };
            let x = (b.x - shift).rem_euclid(ww);
            for xx in [x, x - ww] {
                if xx + b.w <= 0.0 || xx >= ww {
                    continue;
                }
                let mut p = Path::new();
                p.rect(xx, b.y, b.w, b.h);
                c.fill_path(&p, &Paint::image(id, xx, b.y, b.w, b.h, 0.0, alpha));
            }
        }
    }
}
