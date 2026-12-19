//! Delivery drones: common/Drones.qml + sim.js createDrones/droneGo/stepDrones.
//! Fly in from a screen edge to a rooftop (env.roofs), hover, lower a parcel on
//! a tether, then fly off. Hover cars are OFF in this preset (not ported).

use super::{
    util::{fill_circle, hexa, Cv, Rng},
    Env, Part,
};
use femtovg::{Paint, Path};

#[derive(PartialEq, Clone, Copy)]
enum St {
    Wait,
    Fly,
    Hover,
    Drop,
    Leave,
}

struct Drone {
    st: St,
    t: f32,
    x: f32,
    y: f32,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    dur: f32,
    p: f32,
    pkg: f32,
    has_pkg: bool,
    ph: f32,
}

pub struct Drones {
    rng: Rng,
    drones: Vec<Drone>,
}

impl Drones {
    pub fn new() -> Self {
        let mut r = Rng::new(41);
        let drones = (0..4)
            .map(|_| Drone {
                st: St::Wait,
                t: 1.0 + r.next() * 8.0,
                x: -1.0,
                y: -1.0,
                x0: 0.0,
                y0: 0.0,
                x1: 0.0,
                y1: 0.0,
                dur: 1.0,
                p: 0.0,
                pkg: 0.0,
                has_pkg: true,
                ph: r.next() * 6.0,
            })
            .collect();
        Drones { rng: r, drones }
    }
}

fn go(a: &mut Drone, x1: f32, y1: f32) {
    a.x0 = a.x;
    a.y0 = a.y;
    a.x1 = x1;
    a.y1 = y1;
    a.p = 0.0;
    a.dur = 3.0 + (x1 - a.x).abs() * 18.0;
}

fn rrect(c: &mut Cv, x: f32, y: f32, w: f32, h: f32, r: f32, paint: &Paint) {
    let mut p = Path::new();
    p.rounded_rect(x, y, w, h, r.min(w / 2.0).min(h / 2.0));
    c.fill_path(&p, paint);
}

impl Part for Drones {
    fn step(&mut self, env: &mut Env, dt: f32) {
        let r = &mut self.rng;
        for a in self.drones.iter_mut() {
            a.ph += dt;
            match a.st {
                St::Wait => {
                    a.t -= dt;
                    if a.t <= 0.0 && !env.roofs.is_empty() {
                        let i = ((r.next() * env.roofs.len() as f32) as usize).min(env.roofs.len() - 1);
                        let roof = env.roofs[i];
                        a.x = if r.next() < 0.5 { -0.04 } else { 1.04 };
                        a.y = 0.3 + r.next() * 0.2;
                        a.has_pkg = true;
                        a.pkg = 0.0;
                        go(a, roof.0, roof.1 - 0.045);
                        a.st = St::Fly;
                    }
                }
                St::Fly | St::Leave => {
                    a.p = (a.p + dt / a.dur).min(1.0);
                    let e = a.p * a.p * (3.0 - 2.0 * a.p);
                    a.x = a.x0 + (a.x1 - a.x0) * e;
                    a.y = a.y0 + (a.y1 - a.y0) * e - (std::f32::consts::PI * a.p).sin() * 0.05;
                    if a.p >= 1.0 {
                        if a.st == St::Fly {
                            a.st = St::Hover;
                            a.t = 1.0 + r.next();
                        } else {
                            a.st = St::Wait;
                            a.t = 3.0 + r.next() * 9.0;
                            a.x = -1.0;
                        }
                    }
                }
                St::Hover => {
                    a.t -= dt;
                    if a.t <= 0.0 {
                        a.st = St::Drop;
                        a.t = 0.0;
                    }
                }
                St::Drop => {
                    a.t += dt;
                    a.pkg = (a.t / 1.6).min(1.0);
                    if a.t > 2.2 {
                        a.has_pkg = false;
                        a.pkg = 0.0;
                        let tx = if r.next() < 0.5 { -0.06 } else { 1.06 };
                        let ty = 0.25 + r.next() * 0.2;
                        go(a, tx, ty);
                        a.st = St::Leave;
                    }
                }
            }
        }
    }

    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let u = env.s * 0.6;
        let (w, h) = (56.0 * u, 20.0 * u);
        for a in &self.drones {
            if a.st == St::Wait {
                continue;
            }
            let cx = a.x * env.w;
            let cy = (a.y + 0.002 * (a.ph * 3.0).sin()) * env.h + h / 2.0;
            let rot = if a.st == St::Fly || a.st == St::Leave {
                9.0f32.to_radians() * if a.x1 > a.x0 { 1.0 } else { -1.0 } * (std::f32::consts::PI * a.p).sin()
            } else {
                0.0
            };
            let drop = a.pkg * 0.045 * env.h;
            c.save();
            c.translate(cx, cy);
            c.rotate(rot);
            c.translate(-w / 2.0, -h / 2.0);
            let col = |hex: &str, al: f32| Paint::color(hexa(hex, al));
            // soft glow under body
            rrect(c, 8.0 * u, 14.0 * u, 40.0 * u, 8.0 * u, 4.0 * u, &col("#5ff4ff", 0.10 + 0.05 * (a.ph * 3.0).sin()));
            // arms + masts
            rrect(c, 6.0 * u, 7.0 * u, 44.0 * u, 2.0 * u, u, &col("#2c3376", 1.0));
            for mx in [8.0, 46.0] {
                rrect(c, mx * u, 4.0 * u, 2.0 * u, 4.0 * u, 0.0, &col("#2c3376", 1.0));
            }
            // rotor blur discs
            for i in 0..2 {
                let fi = i as f32;
                let x = if i == 0 { 0.0 } else { 38.0 } * u;
                rrect(c, x, 0.0, 18.0 * u, 6.0 * u, 3.0 * u, &col("#cfe9ff", 0.22 + 0.12 * (a.ph * 47.0 + fi * 2.0).sin().abs()));
                let iw = 18.0 * u * 0.8;
                rrect(c, x + (18.0 * u - iw) / 2.0, 2.0 * u, iw, 2.0 * u, u, &col("#ffffff", 0.35 + 0.35 * (a.ph * 61.0 + fi).sin().abs()));
            }
            // fuselage
            let (fw, fh) = (24.0 * u, 12.0 * u);
            let (fx, fy) = ((w - fw) / 2.0, 5.0 * u);
            let g = Paint::linear_gradient_stops(
                0.0,
                fy,
                0.0,
                fy + fh,
                [(0.0, hexa("#f2f5ff", 1.0)), (0.55, hexa("#9aa7ee", 1.0)), (1.0, hexa("#4c58b4", 1.0))],
            );
            rrect(c, fx, fy, fw, fh, 5.0 * u, &g);
            // camera eye
            let (ex, ey) = (fx + (fw - 6.0 * u) / 2.0, fy + 4.0 * u);
            fill_circle(c, ex + 3.0 * u, ey + 3.0 * u, 3.0 * u, hexa("#232a6e", 1.0));
            fill_circle(c, ex + 3.0 * u, ey + 3.0 * u, 1.5 * u, hexa("#5ff4ff", 0.65 + 0.35 * (a.ph * 6.0).sin()));
            // nav strobes
            let pa = if (a.ph * 4.4).sin() > 0.2 { 1.0 } else { 0.12 };
            fill_circle(c, 4.0 * u, 11.0 * u, 2.0 * u, hexa("#ff3d8a", pa));
            let sa = if (a.ph * 4.4 + 3.1).sin() > 0.2 { 1.0 } else { 0.12 };
            fill_circle(c, w - 4.0 * u, 11.0 * u, 2.0 * u, hexa("#5ff4ff", sa));
            if a.has_pkg {
                // tether
                super::util::fill_rect(c, w / 2.0 - 0.6 * u, 17.0 * u, 1.2 * u, 3.0 * u + drop, hexa("#e6e9ff", 1.0));
                // parcel (border inside the rect)
                let (pw, ph) = (14.0 * u, 11.0 * u);
                let (px, py) = ((w - pw) / 2.0, 20.0 * u + drop);
                rrect(c, px, py, pw, ph, 1.5 * u, &col("#c0558f", 1.0));
                rrect(c, px + u, py + u, pw - 2.0 * u, ph - 2.0 * u, 0.5 * u, &col("#ffc6e4", 1.0));
                super::util::fill_rect(c, px + (pw - 2.5 * u) / 2.0, py, 2.5 * u, ph, hexa("#c0558f", 1.0));
                super::util::fill_rect(c, px, py + 2.0 * u, pw, 2.0 * u, hexa("#ffffff", 0.45));
            }
            c.restore();
        }
    }
}
