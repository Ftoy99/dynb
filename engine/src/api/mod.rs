//! Engine API for backgrounds. A background (`backgrounds/<id>/src/mod.rs`)
//! builds a `World` from a list of `Part`s; the engine steps and draws it.
//! Cheat-sheet: `backgrounds/README.md`.

pub mod gl;
pub mod kit;
pub mod util;

pub use crate::Config;
use util::{Cv, Rng};

/// Length of a scene day and year in seconds: every season has one day and night.
pub const DAY: f32 = 240.0;
pub const YEAR: f32 = 960.0;
/// `Env::t` starts over after this many seconds of scene time (whole days and years). Below
/// 2^14 s an f32 still resolves 1 ms; later, frames would step unevenly, then race and freeze.
const WRAP: f64 = 14400.0;

/// Shared per-frame state. Positions are usually fractions of width/height;
/// `s` = height / 1440 is the pixel scale (design at 1440p, multiply sizes by `s`).
pub struct Env {
    /// canvas size in pixels
    pub w: f32,
    pub h: f32,
    pub s: f32,
    /// scene time in seconds (already multiplied by speed); back to 0 once every 4 h
    pub t: f32,
    /// wind strength from the engine's wind model (about 0.16..0.45)
    pub wind: f32,
    /// a gust started this tick
    pub gust: bool,
    /// scene time of day in hours, 0..24: starts at 9, a day lasts `DAY` seconds
    /// (`--hour H` holds it still)
    pub hour: f32,
    /// scene time of year, 0..1 from the start of spring: a year lasts `YEAR` seconds
    pub year: f32,
    /// free anchor points a part can publish for later parts (morning_city: roof tops
    /// of near buildings, set by `city` on resize: (x frac centre, y frac top))
    pub roofs: Vec<(f32, f32)>,
}

pub trait Part {
    /// screen size changed (also called once before the first step)
    fn resize(&mut self, _env: &Env) {}
    fn step(&mut self, env: &mut Env, dt: f32);
    fn draw(&mut self, c: &mut Cv, env: &Env);
    /// Shader backgrounds: cover the whole screen with raw GL and return true. Only the
    /// first part is asked; it replaces the frame clear, everything else draws on top.
    /// Called with the screen framebuffer, full viewport, no scissor and blending off;
    /// leave the screen framebuffer bound.
    fn backdrop(&mut self, _g: &gl::Context, _env: &Env) -> bool {
        false
    }
}

/// Named part list, in draw order (first = back).
pub type Parts = Vec<(&'static str, Box<dyn Part>)>;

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
    /// returns true when a gust starts
    fn step(&mut self, dt: f32) -> bool {
        let mut ev = false;
        // both sines below repeat after TAU / 0.07 s
        self.t = (self.t + dt) % (std::f32::consts::TAU / 0.07);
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
    /// monitor number, varies every `Rng` of the scene
    screen: u32,
    /// `env.t`, exact
    clock: f64,
    /// `env.hour` stands still (`--hour`)
    hold: bool,
    wind: Wind,
    clear: femtovg::Color,
    parts: Parts,
    /// per-part draw time in seconds since the last `take_prof` (live usage)
    prof: Vec<f64>,
}

impl World {
    /// Parts named in `--off a,b` are dropped. Clear colour `#2643a8`, wind seed 65.
    /// Further monitors start later in the animation, so time-driven motion differs too;
    /// time of day and year are the same on all of them.
    pub fn new(cfg: &Config, w: f32, h: f32, mut parts: Parts) -> Self {
        let on = |n: &str| !cfg.off.iter().any(|o| o == n);
        parts.retain(|(n, _)| on(n));
        let env = Env { w, h, s: h / 1440.0, t: 0.0, wind: 0.25, gust: false, hour: cfg.hour.unwrap_or(9.0), year: 0.0, roofs: vec![] };
        let n = parts.len();
        let screen = util::SCREEN.get();
        let mut wd = World { env, screen, clock: screen as f64 * 1000.0 % WRAP, hold: cfg.hour.is_some(), wind: Wind::new(65), clear: femtovg::Color::hex("#2643a8"), parts, prof: vec![0.0; n] };
        wd.resize(w, h);
        wd
    }
    /// colour the frame is cleared to before the first part draws
    pub fn clear_color(mut self, c: femtovg::Color) -> Self {
        self.clear = c;
        self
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
        util::set_screen(self.screen);
        self.env.w = w;
        self.env.h = h;
        self.env.s = h / 1440.0;
        for (_, p) in self.parts.iter_mut() {
            p.resize(&self.env);
        }
    }
    pub fn step(&mut self, dt: f32) {
        self.step_with(dt, |_| {});
    }
    /// `step`, calling `after(part index)` once each part is stepped (profiling)
    pub fn step_with(&mut self, dt: f32, mut after: impl FnMut(usize)) {
        util::set_screen(self.screen);
        let dt = dt.min(0.1);
        self.clock = (self.clock + dt as f64) % WRAP;
        self.env.t = self.clock as f32;
        if !self.hold {
            self.env.hour = (self.env.hour + dt * 24.0 / DAY) % 24.0;
        }
        self.env.year = (self.env.year + dt / YEAR) % 1.0;
        self.env.gust = self.wind.step(dt);
        self.env.wind = self.wind.value;
        for (i, (_, p)) in self.parts.iter_mut().enumerate() {
            p.step(&mut self.env, dt);
            after(i);
        }
    }
    pub fn draw(&mut self, c: &mut Cv, g: &gl::Context) {
        self.draw_with(c, g, &mut |_, _| {});
    }
    fn draw_backdrop(&mut self, g: &gl::Context) -> bool {
        use gl::HasContext;
        let Some((_, p)) = self.parts.first_mut() else { return false };
        unsafe {
            g.bind_framebuffer(glow::FRAMEBUFFER, None);
            g.viewport(0, 0, self.env.w as i32, self.env.h as i32);
            g.disable(glow::SCISSOR_TEST);
            g.disable(glow::BLEND);
            let drew = p.backdrop(g, &self.env);
            if drew {
                // clear_rect would have done this; femtovg's path fills need it
                g.stencil_mask(0xff);
                g.clear_stencil(0);
                g.clear(glow::STENCIL_BUFFER_BIT);
            }
            drew
        }
    }
    /// `draw`, calling `after(canvas, part index)` once each part is drawn (profiling)
    pub fn draw_with(&mut self, c: &mut Cv, g: &gl::Context, after: &mut dyn FnMut(&mut Cv, usize)) {
        util::set_screen(self.screen);
        let (w, h) = (c.width(), c.height());
        let t0 = std::time::Instant::now();
        if !self.draw_backdrop(g) {
            c.clear_rect(0, 0, w, h, self.clear);
        }
        if let Some(p) = self.prof.first_mut() {
            *p += t0.elapsed().as_secs_f64();
        }
        for (i, (_, p)) in self.parts.iter_mut().enumerate() {
            let t0 = std::time::Instant::now();
            c.save();
            p.draw(c, &self.env);
            c.restore();
            self.prof[i] += t0.elapsed().as_secs_f64();
            after(c, i);
        }
        util::drop_targets(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_keeps_its_speed_for_days() {
        let cfg = Config { preset: String::new(), fps: 60.0, speed: 1.0, hour: None, off: vec![], same: false, window: false, shot: None, bench: None };
        let mut w = World::new(&cfg, 16.0, 9.0, vec![]);
        // even steps at 120 fps right before the clock starts over
        w.clock = WRAP - 2.0;
        w.step(1.0 / 120.0);
        for _ in 0..100 {
            let t = w.env.t;
            w.step(1.0 / 120.0);
            assert!((w.env.t - t - 1.0 / 120.0).abs() < 0.001, "{}", w.env.t - t);
        }
        w.clock = WRAP - 1.0;
        let run = |w: &mut World| (0..60).for_each(|_| w.step(1.0 / 60.0));
        run(&mut w);
        let t = w.env.t;
        run(&mut w);
        assert!(t < 0.01 || t > WRAP as f32 - 0.01, "{t}");
        assert!((w.env.t - 1.0).abs() < 0.02, "{}", w.env.t);
    }

    #[test]
    fn every_monitor_gets_its_own_numbers() {
        let first = |n| {
            util::set_screen(n);
            util::Rng::new(5).next()
        };
        let a = [first(0), first(1), first(2)];
        assert_eq!(a[0], first(0));
        assert!(a[0] != a[1] && a[1] != a[2] && a[0] != a[2], "{a:?}");
    }
}
