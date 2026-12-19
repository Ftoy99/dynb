//! Port of common/Plane.qml + sim.js createPlane/startPlane/stepPlane.
//! Airliner with nav lights (red/green + white strobe) and a sunrise-pink
//! double contrail; pitches to match its climb, contrail follows the sloped path.

use femtovg::{Color, Paint, Path};

use super::util::{fill_circle, hexa, Cv, Rng};
use super::{Env, Part};

pub struct Plane {
    rng: Rng,
    y_min: f32,
    y_max: f32,
    speed: f32,
    wait_min: f32,
    wait_max: f32,
    x: f32,
    y: f32,
    x0: f32,
    y0: f32,
    dir: f32,
    climb: f32,
    active: bool,
    wait: f32,
    trail_fade: f32,
    t: f32,
}

impl Plane {
    pub fn new() -> Self {
        let mut p = Plane {
            rng: Rng::new(41),
            y_min: 0.14,
            y_max: 0.32,
            speed: 0.022,
            wait_min: 25.0,
            wait_max: 80.0,
            x: -1.0,
            y: 0.0,
            x0: 0.0,
            y0: 0.0,
            dir: 1.0,
            climb: 0.0,
            active: false,
            wait: 0.0,
            trail_fade: 0.0,
            t: 0.0,
        };
        p.start(true);
        p
    }

    fn start(&mut self, inside: bool) {
        let r = &mut self.rng;
        self.dir = if r.next() < 0.5 { -1.0 } else { 1.0 };
        self.x0 = if self.dir > 0.0 { -0.04 } else { 1.04 };
        self.x = if inside { 0.2 + r.next() * 0.4 } else { self.x0 };
        if inside && self.dir < 0.0 {
            self.x = 1.0 - self.x;
        }
        self.y = self.y_min + r.next() * (self.y_max - self.y_min);
        self.y0 = self.y;
        self.climb = -(0.002 + r.next() * 0.004);
        self.active = true;
        self.trail_fade = 1.0;
        if inside {
            self.y0 = self.y - self.climb * (self.x - self.x0).abs() / self.speed;
        }
    }
}

fn poly(p: &mut Path, pts: &[(f32, f32)]) {
    p.move_to(pts[0].0, pts[0].1);
    for q in &pts[1..] {
        p.line_to(q.0, q.1);
    }
    p.close();
}

fn fill(c: &mut Cv, p: &Path, col: &str) {
    c.fill_path(p, &Paint::color(hexa(col, 1.0)));
}

/// QML "#aarrggbb" style colour
fn argb(a: u8, r: u8, g: u8, b: u8, mul: f32) -> Color {
    Color::rgbaf(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0 * mul)
}

impl Part for Plane {
    fn step(&mut self, _env: &mut Env, dt: f32) {
        self.t = (self.t + dt * 1.1) % 1.0;
        if !self.active {
            self.trail_fade = (self.trail_fade - dt / 12.0).max(0.0);
            self.wait -= dt;
            if self.wait <= 0.0 {
                self.start(false);
            }
            return;
        }
        self.x += self.dir * self.speed * dt;
        self.y += self.climb * dt;
        if self.x < -0.06 || self.x > 1.06 {
            self.active = false;
            self.wait = self.wait_min + self.rng.next() * (self.wait_max - self.wait_min);
        }
    }

    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (env.w, env.h, env.s);
        let blink = self.t;
        let vx = self.dir * self.speed * w;
        let vy = self.climb * h;
        let ang = vy.atan2(vx);
        let (px, py) = (self.x * w, self.y * h);
        let (sx, sy) = (self.x0 * w, self.y0 * h);
        let full = ((px - sx).powi(2) + (py - sy).powi(2)).sqrt();
        let tail = 17.0 * s;
        let len = (full - tail).min(0.55 * w).max(0.0);
        let vl = (vx * vx + vy * vy).sqrt();
        let (ux, uy) = (vx / vl, vy / vl);
        let op = if self.active { 0.9 } else { 0.9 * self.trail_fade };

        // contrail: right end (tail) at the plane, extends back along the path
        if op > 0.01 && len > 0.0 {
            c.save();
            c.translate(px - ux * tail, py - uy * tail + 0.5);
            c.rotate(ang);
            let stops = [
                (0.0, argb(0, 255, 143, 200, op)),
                (0.65, argb(0xa0, 255, 166, 214, op)),
                (0.97, argb(0xf0, 255, 240, 250, op)),
                (1.0, argb(0, 255, 240, 250, op)),
            ];
            let g = Paint::linear_gradient_stops(-len, 0.0, 0.0, 0.0, stops);
            for y in [-2.6 * s, 1.2 * s] {
                let mut p = Path::new();
                p.rounded_rect(-len, y - 0.5, len, 2.2 * s, 1.1 * s);
                c.fill_path(&p, &g);
            }
            let mut p = Path::new();
            p.rounded_rect(-len, -6.0 * s - 0.5, len * 0.8, 12.0 * s, 6.0 * s);
            let mut col = hexa("#ffb3dc", 0.12 * op);
            col.a = 0.12 * op;
            c.fill_path(&p, &Paint::color(col));
            c.restore();
        }

        if !self.active {
            return;
        }
        c.save();
        c.translate(px, py);
        c.rotate(self.dir * (vy.atan2(self.speed * w)));
        c.scale(self.dir * s, s);
        // far wing + stabilizer
        let mut p = Path::new();
        poly(&mut p, &[(2.0, -0.5), (-5.0, -5.0), (-2.5, -5.0), (6.0, -0.5)]);
        poly(&mut p, &[(-13.0, -0.8), (-17.0, -3.0), (-15.5, -3.0), (-10.0, -0.8)]);
        fill(c, &p, "#1d2250");
        // fuselage + fin
        let mut p = Path::new();
        p.move_to(14.0, 0.0);
        p.quad_to(13.5, -2.0, 10.0, -2.0);
        for q in [(-12.0, -2.0), (-16.5, -8.5), (-18.5, -8.5), (-17.0, -1.0), (-16.0, 1.4), (10.0, 1.6)] {
            p.line_to(q.0, q.1);
        }
        p.quad_to(13.5, 1.6, 14.0, 0.0);
        p.close();
        fill(c, &p, "#2a2f66");
        // near wing + engine + stabilizer
        let mut p = Path::new();
        poly(&mut p, &[(3.0, 0.8), (-6.0, 7.5), (-3.0, 7.5), (7.0, 0.8)]);
        poly(&mut p, &[(1.0, 2.6), (5.0, 2.6), (5.0, 4.4), (1.0, 4.4)]);
        poly(&mut p, &[(-13.0, 0.6), (-17.5, 3.5), (-15.5, 3.5), (-10.0, 0.6)]);
        fill(c, &p, "#343a7a");
        // sunrise rim on the belly
        let mut p = Path::new();
        poly(&mut p, &[(10.0, 1.0), (-14.0, 1.0), (-14.0, 1.6), (10.0, 1.6)]);
        fill(c, &p, "#ff8cc6");
        c.scale(1.0 / s, 1.0 / s);
        // nav lights (still in the flipped frame)
        let f = blink < 0.5;
        fill_circle(c, (-6.0 + 1.1) * s, (6.5 + 1.1) * s, 1.1 * s, hexa("#ff3b5c", if f { 1.0 } else { 0.25 }));
        fill_circle(c, (-4.0 + 1.1) * s, (-6.0 + 1.1) * s, 1.1 * s, hexa("#4dff9a", if f { 0.25 } else { 1.0 }));
        if blink < 0.08 {
            fill_circle(c, (-19.0 + 1.5) * s, (-10.0 + 1.5) * s, 1.5 * s, hexa("#ffffff", 1.0));
            fill_circle(c, (-19.0 + 1.5) * s, (-10.0 + 1.5) * s, 6.0 * s, hexa("#ffffff", 0.25));
        }
        c.restore();
    }
}
