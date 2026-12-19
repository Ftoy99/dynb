//! Delivery drones: common/Drones.qml + sim.js createDrones/droneGo/stepDrones.
//! Fly in from a screen edge to a rooftop (env.roofs), hover, lower a parcel on
//! a tether, then fly off. Hover cars are OFF in this preset (not ported).

use super::{
    city::{level, Atlas, Spr},
    util::{fill_circle, hexa, Cv, Rng},
    Env, Part,
};
use femtovg::{Color, Paint, Path, Quad};

const LV: usize = 16;
/// parts are baked at 2x and drawn at half size (stays sharp under rotation)
const SS: f32 = 2.0;

/// baked drone parts (drone-local px, drawn 1 px larger on every side)
struct Parts {
    glow: Spr,
    arms: Spr,
    rotor: Spr,
    hub: Spr,
    body: Spr,
    pupil: Spr,
    strobe_l: Spr,
    strobe_r: Spr,
    tether: Spr,
    parcel: Spr,
}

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
    atlas: Atlas,
    parts: Option<(f32, Parts)>,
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
        Drones { rng: r, drones, atlas: Atlas::default(), parts: None }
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
            // every blink and bob below repeats after 10 PI s
            a.ph = (a.ph + dt) % (10.0 * std::f32::consts::PI);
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
        if self.drones.iter().all(|a| a.st == St::Wait) {
            return;
        }
        if self.parts.as_ref().map(|p| p.0) != Some(u) {
            self.parts = Some((u, bake(&mut self.atlas, c, u)));
        }
        let pt = &self.parts.as_ref().unwrap().1;
        let at = &self.atlas;
        // cell drawn with its part's top-left at local (x, y) (cells carry a 1 texel border)
        let put = |q: &mut Vec<Quad>, cell: Spr, x: f32, y: f32| {
            let (x0, y0) = (x - 1.0 / SS, y - 1.0 / SS);
            q.push(at.quad(cell, x0, y0, x0 + cell.w / SS, y0 + cell.h / SS))
        };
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
            let mut q = Vec::with_capacity(12);
            // soft glow under body
            if let Some(k) = level(0.10 + 0.05 * (a.ph * 3.0).sin(), 0.15, LV) {
                put(&mut q, pt.glow.level(k), 8.0 * u, 14.0 * u);
            }
            // arms + masts
            put(&mut q, pt.arms, 6.0 * u, 4.0 * u);
            // rotor blur discs
            for i in 0..2 {
                let fi = i as f32;
                let x = if i == 0 { 0.0 } else { 38.0 } * u;
                if let Some(k) = level(0.22 + 0.12 * (a.ph * 47.0 + fi * 2.0).sin().abs(), 0.34, LV) {
                    put(&mut q, pt.rotor.level(k), x, 0.0);
                }
                let iw = 18.0 * u * 0.8;
                if let Some(k) = level(0.35 + 0.35 * (a.ph * 61.0 + fi).sin().abs(), 0.7, LV) {
                    put(&mut q, pt.hub.level(k), x + (18.0 * u - iw) / 2.0, 2.0 * u);
                }
            }
            // fuselage + camera eye
            let fw = 24.0 * u;
            let (fx, fy) = ((w - fw) / 2.0, 5.0 * u);
            put(&mut q, pt.body, fx, fy);
            if let Some(k) = level(0.65 + 0.35 * (a.ph * 6.0).sin(), 1.0, LV) {
                let (ex, ey) = (fx + (fw - 6.0 * u) / 2.0, fy + 4.0 * u);
                put(&mut q, pt.pupil.level(k), ex + 1.5 * u, ey + 1.5 * u);
            }
            // nav strobes
            let pa = if (a.ph * 4.4).sin() > 0.2 { 1 } else { 0 };
            put(&mut q, pt.strobe_l.level(pa), 2.0 * u, 9.0 * u);
            let sa = if (a.ph * 4.4 + 3.1).sin() > 0.2 { 1 } else { 0 };
            put(&mut q, pt.strobe_r.level(sa), w - 6.0 * u, 9.0 * u);
            if a.has_pkg {
                // tether (stretched) + parcel
                let tc = pt.tether;
                let mid = Spr { y: tc.y + 2.0, h: tc.h - 4.0, ..tc };
                q.push(at.quad(mid, w / 2.0 - tc.w / SS / 2.0, 17.0 * u, w / 2.0 + tc.w / SS / 2.0, 20.0 * u + drop));
                let pw = 14.0 * u;
                put(&mut q, pt.parcel, (w - pw) / 2.0, 20.0 * u + drop);
            }
            at.draw(c, q, true, Color::white());
            c.restore();
        }
    }
}

/// paint every drone part once (levels: alpha steps for the animated ones)
fn bake(at: &mut Atlas, c: &mut Cv, u: f32) -> Parts {
    at.begin(1024);
    let k = SS;
    let glow = at.alloc_levels(40.0 * u * k, 8.0 * u * k, LV);
    let arms = at.alloc(44.0 * u * k, 5.0 * u * k);
    let rotor = at.alloc_levels(18.0 * u * k, 6.0 * u * k, LV);
    let iw = 18.0 * u * 0.8;
    let hub = at.alloc_levels(iw * k, 2.0 * u * k, LV);
    let body = at.alloc(24.0 * u * k, 12.0 * u * k);
    let pupil = at.alloc_levels(3.0 * u * k, 3.0 * u * k, LV);
    let strobe_l = at.alloc_levels(4.0 * u * k, 4.0 * u * k, 2);
    let strobe_r = at.alloc_levels(4.0 * u * k, 4.0 * u * k, 2);
    let tether = at.alloc(1.2 * u * k + 2.0, 8.0);
    let parcel = at.alloc(14.0 * u * k, 11.0 * u * k);
    at.create(c);
    let at = &*at;
    // paint in part units: local (1, 1) = the cell's first texel, scaled by SS around it
    let paint = |c: &mut Cv, cell: Spr, f: &dyn Fn(&mut Cv)| {
        at.paint(c, cell, false, |c| {
            c.translate(1.0, 1.0);
            c.scale(SS, SS);
            c.translate(-1.0, -1.0);
            f(c)
        })
    };
    let col = |hex: &str, al: f32| Paint::color(hexa(hex, al));
    let lv = |k: usize, n: usize| (k + 1) as f32 / n as f32;
    // every cell is painted with its own top-left at (1, 1)
    for k in 0..LV {
        paint(c, glow.level(k), &|c| rrect(c, 1.0, 1.0, 40.0 * u, 8.0 * u, 4.0 * u, &col("#5ff4ff", 0.15 * lv(k, LV))));
        paint(c, rotor.level(k), &|c| rrect(c, 1.0, 1.0, 18.0 * u, 6.0 * u, 3.0 * u, &col("#cfe9ff", 0.34 * lv(k, LV))));
        paint(c, hub.level(k), &|c| rrect(c, 1.0, 1.0, iw, 2.0 * u, u, &col("#ffffff", 0.7 * lv(k, LV))));
        paint(c, pupil.level(k), &|c| fill_circle(c, 1.0 + 1.5 * u, 1.0 + 1.5 * u, 1.5 * u, hexa("#5ff4ff", lv(k, LV))));
    }
    for (k, a) in [0.12f32, 1.0].iter().enumerate() {
        paint(c, strobe_l.level(k), &|c| fill_circle(c, 1.0 + 2.0 * u, 1.0 + 2.0 * u, 2.0 * u, hexa("#ff3d8a", *a)));
        paint(c, strobe_r.level(k), &|c| fill_circle(c, 1.0 + 2.0 * u, 1.0 + 2.0 * u, 2.0 * u, hexa("#5ff4ff", *a)));
    }
    paint(c, arms, &|c| {
        let p = col("#2c3376", 1.0);
        rrect(c, 1.0, 1.0 + 3.0 * u, 44.0 * u, 2.0 * u, u, &p);
        for mx in [2.0, 40.0] {
            rrect(c, 1.0 + mx * u, 1.0, 2.0 * u, 4.0 * u, 0.0, &p);
        }
    });
    paint(c, body, &|c| {
        let (fw, fh) = (24.0 * u, 12.0 * u);
        let g = Paint::linear_gradient_stops(
            0.0,
            1.0,
            0.0,
            1.0 + fh,
            [(0.0, hexa("#f2f5ff", 1.0)), (0.55, hexa("#9aa7ee", 1.0)), (1.0, hexa("#4c58b4", 1.0))],
        );
        rrect(c, 1.0, 1.0, fw, fh, 5.0 * u, &g);
        let (ex, ey) = (1.0 + (fw - 6.0 * u) / 2.0, 1.0 + 4.0 * u);
        fill_circle(c, ex + 3.0 * u, ey + 3.0 * u, 3.0 * u, hexa("#232a6e", 1.0));
    });
    paint(c, tether, &|c| super::util::fill_rect(c, 1.0, 0.0, 1.2 * u, 4.5, hexa("#e6e9ff", 1.0)));
    paint(c, parcel, &|c| {
        let (pw, ph) = (14.0 * u, 11.0 * u);
        let (px, py) = (1.0, 1.0);
        rrect(c, px, py, pw, ph, 1.5 * u, &col("#c0558f", 1.0));
        rrect(c, px + u, py + u, pw - 2.0 * u, ph - 2.0 * u, 0.5 * u, &col("#ffc6e4", 1.0));
        super::util::fill_rect(c, px + (pw - 2.5 * u) / 2.0, py, 2.5 * u, ph, hexa("#c0558f", 1.0));
        super::util::fill_rect(c, px, py + 2.0 * u, pw, 2.0 * u, hexa("#ffffff", 0.45));
    });
    Parts { glow, arms, rotor, hub, body, pupil, strobe_l, strobe_r, tether, parcel }
}
