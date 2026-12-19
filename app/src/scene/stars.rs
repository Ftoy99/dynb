//! Port of common/Stars.qml: static star field (cached) plus stepped twinkles.

use super::{
    util::{ease, fill_circle, fill_rect, hexa, lerp, Cache, Cv, Rng},
    Env, Part,
};

struct Twinkle {
    x: f32,
    y: f32,
    r: f32,
    pink: bool,
    pause: f32,
    up: f32,
    down: f32,
}

pub struct Stars {
    seed: u32,
    count: usize,
    twinkles: usize,
    opacity: f32,
    cache: Cache,
    tw: Vec<Twinkle>,
    t: f32,
}

impl Stars {
    pub fn new(seed: u32, count: usize, twinkles: usize, opacity: f32) -> Self {
        Stars { seed, count, twinkles, opacity, cache: Cache::default(), tw: vec![], t: 0.0 }
    }
}

impl Part for Stars {
    fn resize(&mut self, env: &Env) {
        self.cache.invalidate();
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
                pause: (500 + i * 337 % 4000) as f32 / 1000.0,
                up: (900 + i * 53 % 900) as f32 / 1000.0,
                down: (1400 + i * 71 % 1600) as f32 / 1000.0,
            });
        }
    }
    fn step(&mut self, env: &mut Env, _dt: f32) {
        self.t = env.t;
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s, op) = (env.w, env.h, env.s, self.opacity);
        let (seed, count) = (self.seed, self.count);
        self.cache.draw(c, |c| {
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
            fill_circle(c, tw.x, tw.y, tw.r, hexa(if tw.pink { "#ffc8ec" } else { "#ffffff" }, a * op));
        }
    }
}
