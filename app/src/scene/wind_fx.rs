//! Port of common/Wind.qml: thin white wind streaks (some curl) fading in/out.
//! The gust front is off in the QML (enableFront: false), so it is not ported.

use super::{
    util::{clamp, hexa, Cv},
    Env, Part,
};
use femtovg::{LineCap, Paint, Path};

const POOL: usize = 8;
const Y_MIN: f32 = 0.40;
const Y_MAX: f32 = 0.97;

#[derive(Clone, Copy, Default)]
struct Streak {
    on: bool,
    age: f32,
    life: f32,
    x: f32,
    y: f32,
    v: f32,
    peak: f32,
    len: f32,
    amp: f32,
    curl: bool,
}

pub struct WindFx {
    st: [Streak; POOL],
    rs: f64,
    base: f32,
    gust: f32,
    spawn_acc: f32,
}

impl WindFx {
    pub fn new() -> Self {
        WindFx { st: [Streak::default(); POOL], rs: 9.0, base: 0.3, gust: 0.0, spawn_acc: 0.0 }
    }

    fn rnd(&mut self) -> f32 {
        self.rs = (self.rs * 16807.0) % 2147483647.0;
        ((self.rs - 1.0) / 2147483646.0) as f32
    }

    fn spawn(&mut self, i: usize, env: &Env, w: f32, xs: f32) {
        let len = (0.07 + self.rnd() * 0.12) * env.w;
        let amp = (3.0 + self.rnd() * 7.0) * env.s;
        let curl = self.rnd() < 0.4;
        let life = 2.2 + self.rnd() * 1.4 - 0.5 * self.gust;
        let y = Y_MIN + self.rnd() * (Y_MAX - Y_MIN);
        let v = (0.06 + 0.2 * w + 0.16 * self.gust) * (0.85 + self.rnd() * 0.3);
        let a = &mut self.st[i];
        a.on = true;
        a.age = 0.0;
        a.life = life;
        a.x = xs;
        a.y = y;
        a.v = v;
        a.peak = 0.18 + 0.17 * self.gust;
        a.len = len;
        a.amp = amp;
        a.curl = curl;
    }
}

fn mk_path(l: f32, a: f32, curl: bool) -> Path {
    let h = a * 2.2 + if curl { l * 0.05 } else { 0.0 };
    let mut p = Path::new();
    p.move_to(0.0, h);
    let y1 = h - a;
    let y2 = h + a * 0.8;
    let ey = h - a * 0.2;
    p.bezier_to(l * 0.25, y1, l * 0.5, y2, l * 0.75, ey);
    if !curl {
        // S: first control point = reflection of previous second control point
        p.bezier_to(l * 1.0, 2.0 * ey - y2, l * 0.92, h + a * 0.5, l, h);
        return p;
    }
    let r = l * 0.06;
    p.bezier_to(l * 0.85, h - a * 0.5, l - r * 0.2, h - a * 0.2, l, h);
    p.bezier_to(l + r * 1.8, h + r * 0.1, l + r * 1.6, h - r * 2.6, l + r * 0.2, h - r * 2.2);
    p.bezier_to(l - r * 1.0, h - r * 1.9, l - r * 0.8, h - r * 0.3, l + r * 0.5, h - r * 0.2);
    p
}

impl Part for WindFx {
    fn step(&mut self, env: &mut Env, dt: f32) {
        let w = env.wind.max(0.0);
        self.base += (w - self.base) * (dt * 0.35).min(1.0);
        self.gust += (clamp((w - 0.4) / 0.8, 0.0, 1.0) - self.gust) * (dt * 3.0).min(1.0);
        self.spawn_acc += dt * (0.12 + 0.3 * w + 2.2 * self.gust);
        for i in 0..POOL {
            if !self.st[i].on {
                if self.spawn_acc >= 1.0 {
                    self.spawn_acc -= 1.0;
                    let xs = -0.15 + self.rnd() * 0.8;
                    self.spawn(i, env, w, xs);
                } else {
                    continue;
                }
            }
            let a = &mut self.st[i];
            a.age += dt;
            a.x += a.v * dt;
            if a.age > a.life {
                a.on = false;
            }
        }
        if self.spawn_acc > 3.0 {
            self.spawn_acc = 3.0;
        }
    }

    fn draw(&mut self, c: &mut Cv, env: &Env) {
        for a in self.st.iter().filter(|a| a.on) {
            let f = a.age / a.life;
            let op = (std::f32::consts::PI * f).sin() * a.peak;
            if op <= 0.002 {
                continue;
            }
            let path = mk_path(a.len, a.amp, a.curl);
            c.save();
            c.translate(a.x * env.w, a.y * env.h);
            c.stroke_path(&path, &Paint::color(hexa("#ffffff", op)).with_line_width(2.2 * env.s).with_line_cap(LineCap::Round));
            c.restore();
        }
    }
}
