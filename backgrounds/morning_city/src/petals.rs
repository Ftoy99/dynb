//! Port of common/Petals.qml: cherry petals (QtQuick.Particles) as an explicit particle Vec.
//! Emitter from the tree area only (top-edge emitter removed, user 12-19), Wander + Gravity (wind) + Friction.
//! Burst of 30 from the tree emitter when env.gust is set.

use super::{
    util::{clamp, hexa, Cv, Rng},
    Env, Part,
};
use femtovg::{Paint, Path};

/// alpha levels for batching: petals of one colour and level share one fill
const NA: usize = 8;

const RATE: f32 = 5.0;
const COLS: [&str; 3] = ["#ffb6dc", "#ffc8e6", "#f7a2d0"];

struct Petal {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    wx: f32,
    rot: f32,
    rv: f32,
    size: f32,
    age: f32,
    life: f32,
    col: u8,
}

pub struct Petals {
    ps: Vec<Petal>,
    rng: Rng,
    acc_tree: f32,
    /// petal outline as a unit polygon (beziers sampled once): no per-frame flattening
    poly: Vec<(f32, f32)>,
}

impl Petals {
    pub fn new() -> Self {
        // petal.svg shape in a 32x32 box, centred on the origin, unit size
        let k = 1.0 / 32.0;
        let pt = |x: f32, y: f32| ((x - 16.0) * k, (y - 16.0) * k);
        // two cubic halves of petal.svg, sampled to a 10-point polygon
        let cub = |a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32), t: f32| {
            let u = 1.0 - t;
            let (k0, k1, k2, k3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            (k0 * a.0 + k1 * b.0 + k2 * c.0 + k3 * d.0, k0 * a.1 + k1 * b.1 + k2 * c.1 + k3 * d.1)
        };
        let mut poly = Vec::with_capacity(10);
        for i in 0..5 {
            poly.push(cub(pt(16.0, 2.0), pt(25.0, 8.0), pt(27.0, 20.0), pt(16.0, 30.0), i as f32 / 5.0));
        }
        for i in 0..5 {
            poly.push(cub(pt(16.0, 30.0), pt(5.0, 20.0), pt(7.0, 8.0), pt(16.0, 2.0), i as f32 / 5.0));
        }
        Petals { ps: Vec::with_capacity(256), rng: Rng::new(77), acc_tree: 0.0, poly }
    }

    fn emit_tree(&mut self, env: &Env) {
        let wind = env.wind;
        let gx = clamp((wind - 0.4) / 0.8, 0.0, 1.0);
        let s = env.s;
        let r = &mut self.rng;
        let x = r.next() * 0.18 * env.w;
        let y = 0.45 * env.h + r.next() * 0.3 * env.h;
        let ang = (15.0 + (r.next() * 2.0 - 1.0) * 25.0f32).to_radians();
        let mag = ((25.0 + 70.0 * wind + 40.0 * gx) * s + (r.next() * 2.0 - 1.0) * 20.0 * s).max(0.0);
        let size = (11.0 + (r.next() * 2.0 - 1.0) * 5.0) * s;
        let life = 22.0 + (r.next() * 2.0 - 1.0) * 6.0;
        let rot = (r.next() * 2.0 - 1.0) * 180.0;
        let rv = 30.0 + (r.next() * 2.0 - 1.0) * 80.0;
        let col = (r.next() * 3.0) as u8 % 3;
        self.ps.push(Petal { x, y, vx: ang.cos() * mag, vy: ang.sin() * mag, wx: 0.0, rot, rv, size, age: 0.0, life, col });
    }
}

impl Part for Petals {
    fn step(&mut self, env: &mut Env, dt: f32) {
        let wind = env.wind;
        let gx = clamp((wind - 0.4) / 0.8, 0.0, 1.0);
        let s = env.s;
        if env.gust {
            for _ in 0..30 {
                self.emit_tree(env);
            }
        }
        self.acc_tree += dt * RATE * (0.4 + wind * 1.4 + 1.2 * gx);
        while self.acc_tree >= 1.0 {
            self.acc_tree -= 1.0;
            self.emit_tree(env);
        }
        let grav = (8.0 + 20.0 * wind + 55.0 * gx) * s;
        let thr = 5.0 * s;
        let (wvar, pace) = (60.0 * s, 80.0 * s);
        let (w, h) = (env.w, env.h);
        let r = &mut self.rng;
        self.ps.retain_mut(|p| {
            p.age += dt;
            if p.age >= p.life {
                return false;
            }
            // wander: random walk of an extra x velocity
            p.wx = clamp(p.wx + (r.next() * 2.0 - 1.0) * pace * dt * 4.0, -wvar, wvar);
            p.vx += grav * dt;
            p.vy += 3.0 * s * dt;
            // friction above threshold
            let sp = (p.vx * p.vx + p.vy * p.vy).sqrt();
            if sp > thr {
                let f = 1.0 - (0.3 * dt).min(1.0);
                p.vx *= f;
                p.vy *= f;
            }
            p.x += (p.vx + p.wx) * dt;
            p.y += p.vy * dt;
            p.rot += p.rv * dt;
            !(p.x > w * 1.1 + 40.0 || p.y > h * 1.1 + 40.0 || p.x < -w * 0.2)
        });
    }

    fn draw(&mut self, c: &mut Cv, _env: &Env) {
        // one path per (colour, alpha level): 3..~10 fills instead of one per petal
        let mut paths: [[Option<Path>; NA]; 3] = Default::default();
        for p in &self.ps {
            // ImageParticle.Fade entry effect: fade in over the first second
            let a = 0.9 * clamp(p.age, 0.0, 1.0) * clamp((p.life - p.age) * 2.0, 0.0, 1.0);
            if a <= 0.01 {
                continue;
            }
            let k = ((a / 0.9 * NA as f32).ceil() as usize).clamp(1, NA) - 1;
            let path = paths[p.col as usize][k].get_or_insert_with(Path::new);
            let (sn, cs) = p.rot.to_radians().sin_cos();
            let (ca, sa) = (cs * p.size, sn * p.size);
            for (i, &(x, y)) in self.poly.iter().enumerate() {
                let (px, py) = (p.x + ca * x - sa * y, p.y + sa * x + ca * y);
                if i == 0 {
                    path.move_to(px, py);
                } else {
                    path.line_to(px, py);
                }
            }
            path.close();
        }
        for (ci, row) in paths.iter().enumerate() {
            for (k, path) in row.iter().enumerate() {
                if let Some(path) = path {
                    let a = 0.9 * (k + 1) as f32 / NA as f32;
                    c.fill_path(path, &Paint::color(hexa(COLS[ci], a)));
                }
            }
        }
    }
}
