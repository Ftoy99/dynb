//! Moving things fixed on isles 5, 6, 14: windmill blades, steam, spores.

use super::{gfx::*, layout::*, Env, Layer};
use crate::api::util::Rng;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// (isle, dx, dy, foot) from the isle centre: windmill hub; foot = y of the thing's base for depth
const HUB: (usize, f32, f32, f32) = (14, -29.2, -169.5, -31.4);
/// hot pool on isle 6, offset from the isle centre
const POOL: (f32, f32) = (-63.0, 22.0);
const PUFFS: usize = 7;
/// every period divides 4 h, so the loop is seamless when `t` wraps
const PERIODS: [f32; PUFFS] = [8.0, 10.0, 12.0, 9.0, 8.0, 12.0, 10.0];
const SPORES: usize = 34;

pub struct Country {
    blades: Vec<&'static Spr>,
    steam: Vec<&'static Spr>,
    wind: f32,
    ang_b: f32,
    /// x, y in isle 5's ellipse (-1..1), phase 0..1, hue 0..1
    spores: [(f32, f32, f32, f32); SPORES],
}
impl Default for Country {
    fn default() -> Self {
        let mut r = Rng::new(55);
        Country {
            blades: frames("blades_"),
            steam: frames("steam_"),
            wind: 0.3,
            ang_b: 0.0,
            spores: std::array::from_fn(|_| (r.next() * 1.6 - 0.8, r.next() * 1.4 - 0.7, r.next(), r.next())),
        }
    }
}

/// Frame of a turn that repeats every `period` radians, and the small turn left over (the picture is rotated by it, so no jumps).
fn pick(frames: &[&'static Spr], ang: f32, period: f32) -> (&'static Spr, f32) {
    let n = frames.len() as f32;
    let pos = ang.rem_euclid(period) / period * n;
    let k = pos.round();
    (frames[k as usize % frames.len()], (pos - k) * period / n)
}

fn origin(i: usize, env: &Env) -> (f32, f32) {
    (ISLES[i].x, ISLES[i].y + bob(i, env.t))
}

impl Layer for Country {
    fn step(&mut self, env: &Env, dt: f32) {
        // the wind model gusts; the blades follow it slowly
        self.wind += (env.wind - self.wind) * (dt * 0.3).min(1.0);
        self.ang_b = (self.ang_b + (0.12 + 0.9 * self.wind) * dt) % TAU;
    }
    fn push(&self, env: &Env, out: &mut Out) {
        let t = env.t;
        let (x, y) = origin(HUB.0, env);
        let (s, rot) = pick(&self.blades, self.ang_b, FRAC_PI_2);
        out.sprite(s, At { rot, ..at(x + HUB.1, y + HUB.2, z::STAND + y + HUB.3 + 2.0) });
        // steam rises from the hot pool, leans with the wind, grows and fades
        let (x, y) = origin(6, env);
        for k in 0..PUFFS {
            let ph = (t / PERIODS[k] + k as f32 / PUFFS as f32).fract();
            let s = self.steam[k % self.steam.len()];
            let a = 0.55 * (ph * PI).sin().powi(2);
            let k1 = k as f32;
            let px = x + POOL.0 + (k1 * 2.3).sin() * 26.0 + env.wind * 60.0 * ph + (t * turn(0.5) + k1).sin() * 3.0;
            let py = y + POOL.1 - 8.0 - 80.0 * ph;
            let sc = 0.6 + 0.9 * ph;
            out.sprite(s, At { sx: sc, sy: sc, col: [1.0, 1.0, 1.0, a], ..at(px, py, z::OVER - 1.0) });
        }
        // spores drift up over the mushroom grove, mostly seen at night
        let (x, y) = origin(5, env);
        let night = night(env.hour);
        let r = ISLES[5].r;
        for (k, &(u, v, off, hue)) in self.spores.iter().enumerate() {
            let ph = (t / 24.0 + off).fract();
            let a = (ph * PI).sin() * (0.1 + 0.9 * night);
            let px = x + u * r + (t * turn(0.7) + k as f32).sin() * 7.0;
            let py = y + v * r * SQUASH - 15.0 - 70.0 * ph;
            let c = [0.4 + 0.5 * hue, 1.0 - 0.4 * hue, 0.9, a];
            out.glow(px, py, 8.0 + 4.0 * off, [c[0] * a, c[1] * a, c[2] * a, a]);
        }
    }
}
