//! Port of common/Stars.qml: static star field (cached) plus stepped twinkles.
//! The cache also holds the galaxy band (`cosmos`); the big planet and its moons are
//! baked sprites blitted after the twinkles; a rare shooting star is drawn live.

use super::{
    city::{Atlas, BoxCache, Spr},
    util::{ease, fill_rect, hexa, lerp, Cv, Rng},
    cosmos::{self, Bodies, Meteor},
    Env, Part,
};
use femtovg::{Color, Paint, Path};

/// twinkle alpha levels: stars of one colour and level share one fill
const NA: usize = 8;

struct Twinkle {
    x: f32,
    y: f32,
    r: f32,
    pink: bool,
    /// baked level row (NA cells) and the screen position of its top-left
    cell: Spr,
    cx: f32,
    cy: f32,
    pause: f32,
    up: f32,
    down: f32,
}

pub struct Stars {
    seed: u32,
    count: usize,
    twinkles: usize,
    opacity: f32,
    /// stars + galaxy band: all of it lies above 0.65 h
    cache: BoxCache,
    tw: Vec<Twinkle>,
    t: f32,
    meteor: Meteor,
    bodies: Bodies,
    /// twinkle sprites: per star, NA alpha levels at its exact subpixel offset
    at: Atlas,
    baked: bool,
}

impl Stars {
    pub fn new(seed: u32, count: usize, twinkles: usize, opacity: f32) -> Self {
        Stars { seed, count, twinkles, opacity, cache: BoxCache::default(), tw: vec![], t: 0.0, meteor: Meteor::new(), bodies: Bodies::default(), at: Atlas::default(), baked: false }
    }
}

fn octagon(p: &mut Path, x0: f32, y0: f32, r: f32) {
    // octagon: same as a circle at 1..3 px, no bezier flattening
    for i in 0..8 {
        let (sn, cs) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        let (x, y) = (x0 + cs * r, y0 + sn * r);
        if i == 0 {
            p.move_to(x, y)
        } else {
            p.line_to(x, y)
        }
    }
    p.close();
}

impl Stars {
    fn bake(&mut self, c: &mut Cv) {
        self.at.begin(1024);
        for tw in self.tw.iter_mut() {
            // integer screen origin, star at its fractional offset inside the cell
            let (cx, cy) = ((tw.x - tw.r).floor() - 1.0, (tw.y - tw.r).floor() - 1.0);
            let d = (tw.x + tw.r).ceil() + 1.0 - cx;
            let e = (tw.y + tw.r).ceil() + 1.0 - cy;
            tw.cell = self.at.alloc_levels(d, e, NA);
            tw.cx = cx;
            tw.cy = cy;
        }
        self.at.create(c);
        for tw in &self.tw {
            let col = if tw.pink { "#ffc8ec" } else { "#ffffff" };
            for k in 0..NA {
                let (x, y) = (tw.x - tw.cx, tw.y - tw.cy);
                self.at.paint(c, tw.cell.level(k), false, |c| {
                    let mut p = Path::new();
                    octagon(&mut p, x, y, tw.r);
                    c.fill_path(&p, &Paint::color(hexa(col, (k + 1) as f32 / NA as f32)));
                });
            }
        }
        self.baked = true;
    }
}

impl Part for Stars {
    fn resize(&mut self, env: &Env) {
        self.cache.invalidate();
        self.baked = false;
        self.tw.clear();
        for i in 0..self.twinkles {
            let mut r = Rng::new(self.seed.wrapping_mul(97).wrapping_add(i as u32));
            let x = r.next() * env.w;
            let y = r.next().powf(1.5) * env.h * 0.5;
            let width = (2.0 + r.next() * 3.0) * env.s;
            self.tw.push(Twinkle {
                x,
                y,
                r: width / 2.0,
                pink: i % 5 == 0,
                cell: Spr::default(),
                cx: 0.0,
                cy: 0.0,
                pause: (500 + i * 337 % 4000) as f32 / 1000.0,
                up: (900 + i * 53 % 900) as f32 / 1000.0,
                down: (1400 + i * 71 % 1600) as f32 / 1000.0,
            });
        }
    }
    fn step(&mut self, env: &mut Env, _dt: f32) {
        self.t = env.t;
        self.meteor.step(env.t);
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s, op) = (env.w, env.h, env.s, self.opacity);
        let (seed, count) = (self.seed, self.count);
        self.cache.draw(c, (0.0, 0.0, w, 0.65 * h), |c| {
            cosmos::back(c, w, h, s);
            let mut r = Rng::new(seed);
            for _ in 0..count {
                let y = r.next().powf(1.6) * h * 0.62;
                let x = r.next() * w;
                let a = (0.25 + r.next() * 0.6) * (1.0 - y / (h * 0.65));
                let col = if r.next() < 0.15 { "#ffd6f0" } else { "#ffffff" };
                let d = (0.8 + r.next() * 1.8) * s;
                fill_rect(c, x, y, d, d, hexa(col, a * op));
            }
        });
        if !self.baked {
            self.bake(c);
        }
        let mut quads = Vec::with_capacity(self.tw.len());
        for tw in &self.tw {
            let cyc = tw.pause + tw.up + tw.down;
            let first = self.t < cyc;
            let lt = if first { self.t } else { (self.t - cyc) % cyc };
            let start = if first { 0.2 } else { 0.15 };
            let a = if lt < tw.pause {
                start
            } else if lt < tw.pause + tw.up {
                lerp(start, 1.0, ease((lt - tw.pause) / tw.up))
            } else {
                lerp(1.0, 0.15, ease((lt - tw.pause - tw.up) / tw.down))
            };
            let k = ((a * NA as f32).round() as usize).clamp(1, NA) - 1;
            quads.push(self.at.at(tw.cell.level(k), tw.cx, tw.cy));
        }
        // all twinkles in one textured-quad draw (cells hold colour * level alpha)
        self.at.draw(c, quads, true, Color::rgbaf(1.0, 1.0, 1.0, op));
        // big planet + moons over the twinkles (its disc is opaque), meteor in front
        self.bodies.draw(c, self.t, w, h);
        self.meteor.draw(c, self.t, w, h, s);
    }
}
