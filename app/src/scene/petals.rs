//! Port of common/Petals.qml: cherry petals (QtQuick.Particles) as an explicit particle Vec.
//! Emitter from the tree area, a few from above, Wander + Gravity (wind) + Friction.
//! Burst of 30 from the tree emitter when env.gust is set.

use super::{
    util::{clamp, hexa, Cv, Rng},
    Env, Part,
};
use femtovg::{Color, Paint, Path};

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
    acc_top: f32,
    path: Path,
}

impl Petals {
    pub fn new() -> Self {
        // petal.svg shape in a 32x32 box, centred on the origin, unit size
        let k = 1.0 / 32.0;
        let pt = |x: f32, y: f32| ((x - 16.0) * k, (y - 16.0) * k);
        let mut p = Path::new();
        let (x, y) = pt(16.0, 2.0);
        p.move_to(x, y);
        let b = |p: &mut Path, a: (f32, f32), b: (f32, f32), c: (f32, f32)| p.bezier_to(a.0, a.1, b.0, b.1, c.0, c.1);
        b(&mut p, pt(25.0, 8.0), pt(27.0, 20.0), pt(16.0, 30.0));
        b(&mut p, pt(5.0, 20.0), pt(7.0, 8.0), pt(16.0, 2.0));
        p.close();
        Petals { ps: Vec::with_capacity(256), rng: Rng::new(77), acc_tree: 0.0, acc_top: 0.0, path: p }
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

    fn emit_top(&mut self, env: &Env) {
        let s = env.s;
        let r = &mut self.rng;
        let x = r.next() * env.w;
        let y = -20.0 + r.next() * 10.0;
        let ang = (70.0 + (r.next() * 2.0 - 1.0) * 25.0f32).to_radians();
        let mag = (35.0 * s + (r.next() * 2.0 - 1.0) * 15.0 * s).max(0.0);
        let size = (9.0 + (r.next() * 2.0 - 1.0) * 4.0) * s;
        let rot = (r.next() * 2.0 - 1.0) * 180.0;
        let rv = 30.0 + (r.next() * 2.0 - 1.0) * 80.0;
        let col = (r.next() * 3.0) as u8 % 3;
        self.ps.push(Petal { x, y, vx: ang.cos() * mag, vy: ang.sin() * mag, wx: 0.0, rot, rv, size, age: 0.0, life: 30.0, col });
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
        self.acc_top += dt * RATE * 0.4;
        while self.acc_top >= 1.0 {
            self.acc_top -= 1.0;
            self.emit_top(env);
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
        for p in &self.ps {
            // ImageParticle.Fade entry effect: fade in over the first second
            let a = 0.9 * clamp(p.age, 0.0, 1.0) * clamp((p.life - p.age) * 2.0, 0.0, 1.0);
            let col: Color = hexa(COLS[p.col as usize], a);
            c.save();
            c.translate(p.x, p.y);
            c.rotate(p.rot.to_radians());
            c.scale(p.size, p.size);
            c.fill_path(&self.path, &Paint::color(col));
            c.restore();
        }
    }
}
