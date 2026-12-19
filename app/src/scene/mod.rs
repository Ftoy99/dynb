//! Preset "morning_city", ported from package/contents/ui (QML + sim.js).
//! Each visual part lives in its own module and implements `Part`.
//! Draw order = order in `World::new` (same as Scene.qml).

pub mod util;
mod sky;
mod stars;
mod mesh;
mod plane;
mod clouds;
mod flocks;
mod rocket;
mod reactor;
mod city;
mod drones;
mod skyway;
mod promenade;
pub mod people;
pub mod tree;
pub mod pigeons;
mod wind_fx;
mod petals;

use crate::Config;
use util::{Cv, Rng};

/// Shared per-frame state. Positions in the QML are fractions of width/height;
/// `s` = height / 1440 is the QML `s` (pixel scale).
pub struct Env {
    pub w: f32,
    pub h: f32,
    pub s: f32,
    /// scene time in seconds (already multiplied by speed)
    pub t: f32,
    /// wind strength (QML `prom.wind`, about 0.16..0.45)
    pub wind: f32,
    /// a gust started this tick (QML `prom.gust()` signal)
    pub gust: bool,
    /// roof tops of near buildings, set by `city` on resize: (x frac centre, y frac top)
    pub roofs: Vec<(f32, f32)>,
}

pub trait Part {
    /// screen size changed (also called once before the first step)
    fn resize(&mut self, _env: &Env) {}
    fn step(&mut self, env: &mut Env, dt: f32);
    fn draw(&mut self, c: &mut Cv, env: &Env);
}

struct Wind {
    rng: Rng,
    t: f32,
    gust: f32,
    target: f32,
    gust_t: f32,
    next: f32,
    value: f32,
}
impl Wind {
    fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let next = 6.0 + rng.next() * 8.0;
        Wind { rng, t: 0.0, gust: 0.0, target: 0.0, gust_t: 0.0, next, value: 0.25 }
    }
    /// sim.js stepWind; returns true when a gust starts
    fn step(&mut self, dt: f32) -> bool {
        let mut ev = false;
        self.t += dt;
        self.next -= dt;
        if self.next <= 0.0 {
            self.target = 0.06 + self.rng.next() * 0.08;
            self.gust_t = 2.0 + self.rng.next() * 3.0;
            self.next = 10.0 + self.rng.next() * 20.0;
            ev = true;
        }
        if self.gust_t > 0.0 {
            self.gust_t -= dt;
            self.gust += (self.target - self.gust) * (dt * 2.5).min(1.0);
        } else {
            self.gust += -self.gust * (dt * 0.8).min(1.0);
        }
        self.value = 0.22 + 0.06 * (self.t * 0.21).sin() + 0.03 * (self.t * 0.77 + 1.0).sin() + self.gust;
        ev
    }
}

pub struct World {
    env: Env,
    wind: Wind,
    parts: Vec<(&'static str, Box<dyn Part>)>,
    /// per-part accumulated draw time in seconds (profiling, `--shot` with DYNB_PROF=1)
    pub prof: Vec<f64>,
}

impl World {
    pub fn new(cfg: &Config, w: f32, h: f32) -> Self {
        let on = |n: &str| !cfg.off.iter().any(|o| o == n);
        let mut parts: Vec<(&'static str, Box<dyn Part>)> = vec![
            ("sky", Box::new(sky::Sky::new())),
            ("stars", Box::new(stars::Stars::new(21, 260, 36, 0.55))),
            ("mesh", Box::new(mesh::Mesh::new(34))),
            ("plane", Box::new(plane::Plane::new())),
            ("clouds", Box::new(clouds::Clouds::new(7, 520.0, 0.3, 0.46, 3, 0.45, 1.0))),
            ("flocks", Box::new(flocks::Flock::new(51, 22, 0.18, 0.45, None, None, true))),
            ("flocks", Box::new(flocks::Flock::new(52, 12, 0.3, 0.58, Some(0.055), Some(7.0), false))),
            ("clouds", Box::new(clouds::Clouds::new(11, 300.0, 0.46, 0.6, 3, 0.45, 0.8))),
            ("flocks", Box::new(flocks::Flock::new(53, 8, 0.5, 0.66, Some(0.07), Some(11.0), false))),
            ("rocket", Box::new(rocket::Rocket::new())),
            ("reactor", Box::new(reactor::Reactor::new())),
            ("city", Box::new(city::City::new(11))),
            ("drones", Box::new(drones::Drones::new())),
            ("skyway", Box::new(skyway::Skyway::new())),
            ("prom", Box::new(promenade::Promenade::new(61))),
            ("wind", Box::new(wind_fx::WindFx::new())),
            ("petals", Box::new(petals::Petals::new())),
        ];
        parts.retain(|(n, _)| on(n));
        let env = Env { w, h, s: h / 1440.0, t: 0.0, wind: 0.25, gust: false, roofs: vec![] };
        let n = parts.len();
        let mut wd = World { env, wind: Wind::new(65), parts, prof: vec![0.0; n] };
        wd.resize(w, h);
        wd
    }
    pub fn part_names(&self) -> Vec<&'static str> {
        self.parts.iter().map(|(n, _)| *n).collect()
    }
    /// per-part draw seconds since the last call (same-name parts merged), then reset
    pub fn take_prof(&mut self) -> Vec<(&'static str, f64)> {
        let mut v: Vec<(&'static str, f64)> = vec![];
        for ((name, _), t) in self.parts.iter().zip(self.prof.iter_mut()) {
            match v.iter_mut().find(|(n, _)| n == name) {
                Some(e) => e.1 += *t,
                None => v.push((name, *t)),
            }
            *t = 0.0;
        }
        v
    }
    pub fn resize(&mut self, w: f32, h: f32) {
        self.env.w = w;
        self.env.h = h;
        self.env.s = h / 1440.0;
        for (_, p) in self.parts.iter_mut() {
            p.resize(&self.env);
        }
    }
    pub fn step(&mut self, dt: f32) {
        let dt = dt.min(0.1);
        self.env.t += dt;
        self.env.gust = self.wind.step(dt);
        self.env.wind = self.wind.value;
        for (_, p) in self.parts.iter_mut() {
            p.step(&mut self.env, dt);
        }
    }
    pub fn draw(&mut self, c: &mut Cv) {
        let (w, h) = (c.width(), c.height());
        c.clear_rect(0, 0, w, h, femtovg::Color::hex("#2643a8"));
        for (i, (_, p)) in self.parts.iter_mut().enumerate() {
            let t0 = std::time::Instant::now();
            c.save();
            p.draw(c, &self.env);
            c.restore();
            self.prof[i] += t0.elapsed().as_secs_f64();
        }
    }
}
