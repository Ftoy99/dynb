//! Space: just stars. The whole sky (gradient, Milky Way band with dust lanes,
//! ~4000 stars with real-looking brightness and colour spread) is painted once
//! into a Cache. Per frame: one image blit, ~40 twinkle sprites, and now and
//! then one meteor line.

use crate::api::util::{bake_radial, blit_baked, fill_circle, hexa, line, Cache, Cv, Rng};
use crate::api::{Config, Env, Part, Parts, World};
use femtovg::{Color, ImageId, Paint, Path};

/// star colour by rough spectral class: blue-white .. orange
fn star_col(r: &mut Rng, a: f32) -> Color {
    let u = r.next();
    let hex = if u < 0.10 {
        "#9bb0ff"
    } else if u < 0.35 {
        "#cad7ff"
    } else if u < 0.70 {
        "#f8f7ff"
    } else if u < 0.88 {
        "#fff4e8"
    } else if u < 0.97 {
        "#ffd2a1"
    } else {
        "#ffb56c"
    };
    hexa(hex, a)
}

/// Milky Way centre line: y fraction at x fraction (a gentle diagonal arc)
fn band_y(u: f32) -> f32 {
    0.95 - 0.85 * u + 0.12 * (u * 3.0).sin()
}

fn soft(c: &mut Cv, x: f32, y: f32, r: f32, col: Color) {
    let mut e = col;
    e.a = 0.0;
    let mut p = Path::new();
    p.circle(x, y, r);
    c.fill_path(&p, &Paint::radial_gradient(x, y, 0.0, r, col, e));
}

struct Sky {
    cache: Cache,
}
impl Part for Sky {
    fn resize(&mut self, _env: &Env) {
        self.cache.invalidate();
    }
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (env.w, env.h, env.s);
        self.cache.draw(c, |c| {
            // deep sky, a touch of airglow toward the bottom
            let mut p = Path::new();
            p.rect(0.0, 0.0, w, h);
            c.fill_path(&p, &Paint::linear_gradient(0.0, 0.0, 0.0, h, hexa("#03040b", 1.0), hexa("#0b0f24", 1.0)));
            let mut r = Rng::new(1977);
            let diag = (w * w + h * h).sqrt();
            // Milky Way: many faint wide puffs along the band, brighter core region
            for _ in 0..2200 {
                let u = r.next();
                let off = (r.next() + r.next() + r.next() - 1.5) * 0.11;
                let (x, y) = (u * w, (band_y(u) + off) * h);
                let core = (-((u - 0.62) * 3.2).powi(2)).exp();
                let rad = r.range(0.012, 0.05) * diag * (0.6 + 0.6 * core);
                let tint = if r.next() < 0.3 { "#d9c8ff" } else if r.next() < 0.5 { "#ffe6d0" } else { "#c8d4ff" };
                soft(c, x, y, rad, hexa(tint, (0.006 + 0.014 * core) * (1.0 - off.abs() * 4.0).max(0.15)));
            }
            // dense unresolved star haze in the band
            for _ in 0..26000 {
                let u = r.next();
                let off = (r.next() + r.next() + r.next() - 1.5) * 0.08;
                let (x, y) = (u * w, (band_y(u) + off) * h);
                fill_circle(c, x, y, 0.45 * s.max(0.6), hexa("#e8e6ff", 0.05 + 0.2 * r.next() * r.next()));
            }
            // dark dust lanes down the middle of the band
            for _ in 0..900 {
                let u = r.next();
                let off = (r.next() - 0.5) * 0.03 + 0.012 * (u * 17.0).sin() + 0.006 * (u * 43.0).sin();
                let (x, y) = (u * w, (band_y(u) + off) * h);
                soft(c, x, y, r.range(0.004, 0.014) * diag, hexa("#03040b", 0.16));
            }
            // field stars: many faint, few bright (rough power law)
            for _ in 0..7000 {
                let (x, y) = (r.next() * w, r.next() * h);
                let m = r.next().powf(7.0); // 0 = faint .. 1 = bright
                let rad = (0.45 + 1.4 * m) * s.max(0.6);
                let a = 0.18 + 0.82 * m.powf(0.5);
                let col = star_col(&mut r, a);
                if m > 0.35 {
                    soft(c, x, y, rad * 4.0, Color { a: a * 0.18, ..col });
                }
                fill_circle(c, x, y, rad, col);
            }
        });
    }
}

/// The brightest few stars scintillate: baked glow sprite, alpha and size wobble.
struct Twinkle {
    img: Option<ImageId>,
    stars: Vec<(f32, f32, f32, f32, f32)>, // x, y fracs, size, rate, phase
}
impl Part for Twinkle {
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let img = *self.img.get_or_insert_with(|| {
            bake_radial(c, 64, &[(0.0, hexa("#ffffff", 1.0)), (0.12, hexa("#f2f4ff", 0.8)), (0.4, hexa("#cfd8ff", 0.12)), (1.0, hexa("#cfd8ff", 0.0))])
        });
        for st in &self.stars {
            let k = 0.5 + 0.5 * (env.t * st.3 + st.4).sin() * (env.t * st.3 * 0.37 + st.4 * 2.0).cos();
            let r = st.2 * env.s * (0.85 + 0.3 * k);
            blit_baked(c, img, st.0 * env.w, st.1 * env.h, r, r, 0.45 + 0.55 * k);
        }
    }
}

/// One meteor every 30-90 s.
struct Meteor {
    rng: Rng,
    wait: f32,
    t: f32,
    dur: f32,
    from: (f32, f32),
    dir: (f32, f32),
}
impl Part for Meteor {
    fn step(&mut self, _env: &mut Env, dt: f32) {
        if self.t > 0.0 {
            self.t += dt;
            if self.t > self.dur {
                self.t = 0.0;
            }
        } else {
            self.wait -= dt;
            if self.wait <= 0.0 {
                let r = &mut self.rng;
                self.wait = r.range(30.0, 90.0);
                self.dur = r.range(0.5, 1.1);
                self.from = (r.range(0.1, 0.9), r.range(0.05, 0.5));
                let ang = r.range(2.2, 2.9);
                self.dir = (ang.cos(), ang.sin());
                self.t = 0.001;
            }
        }
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        if self.t <= 0.0 {
            return;
        }
        let k = self.t / self.dur;
        let len = 0.3 * env.h;
        let (x, y) = (self.from.0 * env.w + self.dir.0 * len * k, self.from.1 * env.h + self.dir.1 * len * k);
        let a = (1.0 - k) * (k / 0.1).min(1.0);
        let tail = 0.25 * len;
        line(c, x, y, x - self.dir.0 * tail, y - self.dir.1 * tail, 1.4 * env.s, hexa("#f4f7ff", 0.85 * a));
    }
}

pub fn world(cfg: &Config, w: f32, h: f32) -> World {
    let mut r = Rng::new(42);
    let stars = (0..40)
        .map(|_| (r.next(), r.next(), r.range(5.0, 12.0), r.range(1.5, 4.0), r.range(0.0, 6.3)))
        .collect();
    let parts: Parts = vec![
        ("sky", Box::new(Sky { cache: Cache::default() })),
        ("twinkle", Box::new(Twinkle { img: None, stars })),
        ("meteor", Box::new(Meteor { rng: Rng::new(9), wait: 15.0, t: 0.0, dur: 0.8, from: (0.5, 0.2), dir: (-0.7, 0.7) })),
    ];
    World::new(cfg, w, h, parts)
}
