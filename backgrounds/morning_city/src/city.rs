//! Port of common/City.qml (+ sim.js createTrain/stepTrain, stepWindows).
//! Far skyline + radio tower and the near buildings (office, glass, apartment,
//! house, art-deco tower, construction site, drone-pad tower) + viaduct are
//! painted once into a Cache. Per frame: tower beacon, window lights, neon
//! signs, drone-pad chase lights, crane jib + load, roof steam, train.
//! Dead QML paths (dome, futA, futB, bridges, holo billboard) are not ported.

use super::util::{hexa, hsla, rgba, Cv, Rng};
use super::{Env, Part};
use femtovg::{Color, DrawCommand, GlyphDrawCommands, ImageFlags, ImageId, Paint, Path, PixelFormat, Quad, RenderTarget, Solidity};
use std::f32::consts::PI;

const BASE_Y: f64 = 0.87; // skyline base (hidden behind the railing)
const VIA_Y: f64 = 0.818; // viaduct deck top

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Office,
    Glass,
    Apartment,
    House,
    Deco,
    Crane,
    FutC,
}

#[derive(Clone, Copy)]
struct Zone {
    x: f64,
    w: f64,
    y0: f64,
    cw: f64,
    ch: f64,
    ww: f64,
    wh: f64,
    p: f64,
}
impl Zone {
    fn new(x: f64, w: f64, y0: f64) -> Self {
        Zone { x, w, y0, cw: 11.0, ch: 16.0, ww: 4.0, wh: 6.0, p: 0.16 }
    }
    fn g(mut self, cw: f64, ch: f64, ww: f64, wh: f64) -> Self {
        self.cw = cw;
        self.ch = ch;
        self.ww = ww;
        self.wh = wh;
        self
    }
    fn p(mut self, p: f64) -> Self {
        self.p = p;
        self
    }
}

struct Bld {
    kind: Kind,
    x: f64,
    w: f64,
    top: f64,
    roof: f64,
    roof_h: f64,
    tiers: Vec<(f64, f64)>,
    zones: Vec<Zone>,
    mast: (f64, f64),
}

/// one window cell (fractions)
#[derive(Clone, Copy)]
struct Cell {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

struct Spot {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    col: usize,
    on: bool,
    op: f32,
    rate: f32,
}

struct Sign {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    v: bool,
    off: f32,
    lit: f32,
}

struct Pad {
    x0: f32,
    x1: f32,
    y: f32,
}

struct Steam {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    ax: f32,
    ay: f32,
    wv: f32,
    wt: f32,
    age: f32,
    life: f32,
    s0: f32,
    s1: f32,
}

struct Train {
    rng: Rng,
    cars: usize,
    car_len: f32,
    speed: f32,
    wait_min: f32,
    wait_max: f32,
    x: f32,
    dir: f32,
    active: bool,
    wait: f32,
}
impl Train {
    fn new(seed: u32) -> Self {
        Train {
            rng: Rng::new(seed),
            cars: 6,
            car_len: 0.075,
            speed: 0.16,
            wait_min: 18.0,
            wait_max: 50.0,
            x: -10.0,
            dir: 1.0,
            active: false,
            wait: 6.0,
        }
    }
    /// sim.js stepTrain
    fn step(&mut self, dt: f32) {
        let l = self.cars as f32 * self.car_len;
        if !self.active {
            self.wait -= dt;
            if self.wait <= 0.0 {
                self.dir = if self.rng.next() < 0.5 { -1.0 } else { 1.0 };
                self.x = if self.dir > 0.0 { -l - 0.02 } else { 1.02 };
                self.active = true;
            }
            return;
        }
        self.x += self.dir * self.speed * dt;
        if (self.dir > 0.0 && self.x > 1.02) || (self.dir < 0.0 && self.x < -l - 0.02) {
            self.active = false;
            self.wait = self.wait_min + self.rng.next() * (self.wait_max - self.wait_min);
        }
    }
}

const SPOT_COLS: [&str; 3] = ["#ffd9a8", "#ff9fd6", "#9fe8ff"];

pub struct City {
    seed: u32,
    w: f32,
    h: f32,
    near: Vec<Bld>,
    spots: Vec<Spot>,
    vents: Vec<(f32, f32)>,
    signs: Vec<Sign>,
    pads: Vec<Pad>,
    crane: Option<(f32, f32)>,
    rng: Rng,
    steam_rng: Rng,
    train: Train,
    hue: f32,
    emit: Vec<f32>,
    steam: Vec<Steam>,
    roofs_dirty: bool,
    cache: BoxCache,
    atlas: Atlas,
    sp: Option<Sprites>,
}

/// atlas cells of the per-frame layers (see `City::bake`)
struct Sprites {
    steam: Spr,
    /// per window spot: cell + screen top-left
    wins: Vec<(Spr, f32, f32)>,
    /// per sign: tinted glow + body mask, front (highlight + glyphs), screen top-left
    signs: Vec<(Spr, Spr, f32, f32)>,
    /// red lights (tower beacon, crane light) and pad chase lights: level row + screen top-left
    red: Vec<(Spr, f32, f32)>,
    dots: Vec<(Spr, f32, f32)>,
    train: (Spr, f32),
    /// crane: jib sprite (local x origin, screen y top), cable, load box
    jib: (Spr, f32, f32),
    cable: Spr,
    load: Spr,
}

const STEAM_LV: usize = 16;
const LIGHT_LV: usize = 32;

impl City {
    #[allow(clippy::too_many_arguments, unused_variables)]
    pub fn new(seed: u32) -> Self {
        City {
            seed,
            w: 0.0,
            h: 0.0,
            near: vec![],
            spots: vec![],
            vents: vec![],
            signs: vec![],
            pads: vec![],
            crane: None,
            rng: Rng::new(seed * 7 + 1),
            steam_rng: Rng::new(seed * 13 + 5),
            train: Train::new(seed + 5),
            hue: 0.0,
            emit: vec![],
            steam: Vec::with_capacity(160),
            roofs_dirty: true,
            cache: BoxCache::default(),
            atlas: Atlas::default(),
            sp: None,
        }
    }

    fn win_grid(&self, z: &Zone, out: &mut Vec<Cell>) {
        win_grid(z, self.w as f64, self.h as f64, out)
    }

    fn mk(&self, t: Kind, x: f64, r: &mut Rng) -> Bld {
        let roof = r.next_f64();
        let low_x = x >= 0.73;
        let mut o = Bld { kind: t, x, w: 0.0, top: 0.0, roof, roof_h: 0.0, tiers: vec![], zones: vec![], mast: (0.0, 0.0) };
        match t {
            Kind::Office | Kind::Glass | Kind::Apartment => {
                if t == Kind::Office {
                    o.w = 0.026 + r.next_f64() * 0.034;
                    o.top = if low_x { 0.72 + r.next_f64() * 0.05 } else { 0.60 + r.next_f64() * 0.16 };
                    if !low_x && r.next_f64() < 0.14 {
                        o.top = 0.52 + r.next_f64() * 0.08;
                    }
                } else if t == Kind::Glass {
                    o.w = 0.022 + r.next_f64() * 0.016;
                    o.top = if low_x { 0.70 + r.next_f64() * 0.06 } else { 0.50 + r.next_f64() * 0.17 };
                } else {
                    o.w = 0.034 + r.next_f64() * 0.02;
                    o.top = if low_x { 0.725 + r.next_f64() * 0.04 } else { 0.66 + r.next_f64() * 0.08 };
                }
                // keep the radio tower base visible
                if x + o.w > 0.305 && x < 0.365 && o.top < 0.68 {
                    o.top = 0.68 + r.next_f64() * 0.04;
                }
                let z = Zone::new(x, o.w, 0.0);
                o.zones.push(match t {
                    Kind::Office => Zone { y0: o.top + 0.02, ..z },
                    Kind::Glass => Zone { y0: o.top + 0.035, ..z }.g(6.0, 18.0, 2.5, 9.0).p(0.12),
                    _ => Zone { y0: o.top + 0.028, ..z }.g(14.0, 21.0, 6.0, 9.0).p(0.2),
                });
            }
            Kind::House => {
                o.w = 0.02 + r.next_f64() * 0.014;
                o.roof_h = 0.024 + r.next_f64() * 0.012;
                o.top = 0.722 + r.next_f64() * 0.03;
                o.zones.push(Zone::new(x, o.w, o.top + o.roof_h + 0.007).g(9.0, 14.0, 4.0, 6.0).p(0.3));
            }
            Kind::Deco => {
                o.w = 0.064;
                o.top = 0.50 + r.next_f64() * 0.03;
                let body_top = o.top + 0.07;
                let bh = BASE_Y - body_top;
                let cx = x + o.w / 2.0;
                let tf = [(0.46, 1.0), (0.70, 0.76), (0.88, 0.54), (1.0, 0.32)];
                for &(a, wf) in tf.iter() {
                    o.tiers.push((body_top + (1.0 - a) * bh, wf));
                }
                for k in 0..tf.len() {
                    let wk = o.w * tf[k].1;
                    let z = |x: f64, w: f64, y0: f64| Zone { cw: 8.0, ww: 3.0, ..Zone::new(x, w, y0) };
                    if k < tf.len() - 1 {
                        let bw = (wk - o.w * tf[k + 1].1) / 2.0;
                        o.zones.push(z(cx - wk / 2.0, bw, o.tiers[k].0 + 0.012));
                        o.zones.push(z(cx + o.w * tf[k + 1].1 / 2.0, bw, o.tiers[k].0 + 0.012));
                    } else {
                        o.zones.push(z(cx - wk / 2.0, wk, o.tiers[k].0 + 0.014));
                    }
                }
            }
            Kind::Crane => {
                o.w = 0.05;
                o.top = 0.712;
                o.zones.push(Zone::new(x, o.w, o.top + 0.052).p(0.3));
                o.mast = (x + o.w * 0.78, 0.575);
            }
            Kind::FutC => {
                o.w = 0.03;
                o.top = 0.625 + r.next_f64() * 0.02;
                o.zones.push(Zone::new(x, o.w, o.top + 0.03).g(8.0, 16.0, 3.0, 6.0));
            }
        }
        o
    }

    fn build(&mut self) {
        if self.w <= 0.0 || self.h <= 0.0 {
            return;
        }
        let mut r = Rng::new(self.seed);
        let mut b: Vec<Bld> = vec![];
        let mut x = -0.02f64;
        // (x, kind, chain)
        let feats: [(f64, Kind, bool); 8] = [
            (0.185, Kind::Glass, false),
            (0.235, Kind::Apartment, false),
            (0.37, Kind::Deco, false),
            (0.455, Kind::Glass, false),
            (0.0, Kind::Office, true),
            (0.60, Kind::Apartment, false),
            (0.655, Kind::FutC, false),
            (0.715, Kind::Crane, false),
        ];
        let mut fi = 0;
        let mut pads = vec![];
        let mut crane = None;
        while x < 1.02 {
            let t = if fi < feats.len() && (feats[fi].2 || x >= feats[fi].0) {
                fi += 1;
                feats[fi - 1].1
            } else {
                pick(x, &mut r)
            };
            let bb = self.mk(t, x, &mut r);
            if t == Kind::FutC {
                pads.push(Pad { x0: (bb.x - 0.012) as f32, x1: (bb.x + bb.w + 0.012) as f32, y: bb.top as f32 });
            }
            if t == Kind::Crane {
                crane = Some((bb.mast.0 as f32, bb.mast.1 as f32));
            }
            x += bb.w + r.next_f64() * 0.008;
            b.push(bb);
        }
        // window light spots follow each building's zones
        let mut sp: Vec<Spot> = vec![];
        let mut vs: Vec<(f64, f64)> = vec![];
        let mut g = vec![];
        for q in b.iter() {
            for z in q.zones.iter() {
                g.clear();
                self.win_grid(z, &mut g);
                for cell in g.iter() {
                    if r.next_f64() < z.p {
                        let hue = r.next_f64();
                        let col = if hue < 0.55 { 0 } else if hue < 0.8 { 1 } else { 2 };
                        let on = r.next_f64() < 0.55;
                        sp.push(Spot {
                            x: cell.x as f32,
                            y: cell.y as f32,
                            w: cell.w as f32,
                            h: cell.h as f32,
                            col,
                            on,
                            op: if on { 0.95 } else { 0.0 },
                            rate: 0.0,
                        });
                    }
                }
            }
            if (q.kind == Kind::Office || q.kind == Kind::Apartment) && q.roof > 0.55 {
                vs.push((q.x + q.w * (0.3 + 0.4 * r.next_f64()), q.top - 0.004));
            }
        }
        // neon signs / ads (above the viaduct, never behind the vending machine)
        let mut signs = vec![];
        for q in b.iter() {
            if signs.len() >= 7 {
                break;
            }
            if !matches!(q.kind, Kind::Office | Kind::Glass | Kind::Apartment | Kind::Deco) || q.w < 0.03 || q.x > 0.74 {
                continue;
            }
            if r.next_f64() > 0.55 {
                continue;
            }
            let lo = VIA_Y - 0.05;
            let hi = q.top + 0.03;
            if lo - hi < 0.06 {
                continue;
            }
            if r.next_f64() < 0.5 {
                let sx = q.x + if r.next_f64() < 0.5 { 0.004 } else { q.w - 0.013 };
                let sy = hi + r.next_f64() * (lo - hi - 0.07);
                let off = r.next_f64();
                signs.push(Sign { x: sx as f32, y: sy as f32, w: 0.009, h: 0.07, v: true, off: off as f32, lit: 1.0 });
            } else {
                let bw = q.w * (0.5 + 0.3 * r.next_f64());
                let sy = hi + r.next_f64() * (lo - hi - 0.03);
                let off = r.next_f64();
                signs.push(Sign { x: (q.x + (q.w - bw) / 2.0) as f32, y: sy as f32, w: bw as f32, h: 0.022, v: false, off: off as f32, lit: 1.0 });
            }
        }
        // spread the caps evenly across the whole skyline
        while sp.len() > 320 {
            let i = (r.next_f64() * sp.len() as f64).floor() as usize;
            sp.remove(i);
        }
        vs.retain(|v| v.0 < 0.7); // no roof steam behind the vending machine (user)
        while vs.len() > 4 {
            let i = (r.next_f64() * vs.len() as f64).floor() as usize;
            vs.remove(i);
        }
        self.near = b;
        self.spots = sp;
        self.vents = vs.iter().map(|v| (v.0 as f32, v.1 as f32)).collect();
        self.emit = vec![0.0; self.vents.len()];
        self.signs = signs;
        self.pads = pads;
        self.crane = crane;
        self.steam.clear();
        self.roofs_dirty = true;
        self.cache.invalidate();
        self.sp = None;
    }

    fn step_steam(&mut self, dt: f32) {
        let (w, h, s) = (self.w, self.h, self.h / 1440.0);
        let r = &mut self.steam_rng;
        for (i, v) in self.vents.iter().enumerate() {
            self.emit[i] += 4.0 * dt;
            while self.emit[i] >= 1.0 {
                self.emit[i] -= 1.0;
                let ang = (272.0 + (r.next() * 2.0 - 1.0) * 6.0).to_radians();
                let mag = (9.0 + (r.next() * 2.0 - 1.0) * 3.0) * s;
                let sv = (r.next() * 2.0 - 1.0) * 3.0 * s;
                self.steam.push(Steam {
                    x: v.0 * w + r.next() * 5.0 * s,
                    y: v.1 * h + r.next() * 2.0,
                    vx: ang.cos() * mag,
                    vy: ang.sin() * mag,
                    ax: (2.5 + (r.next() * 2.0 - 1.0)) * s,
                    ay: 1.0 * s,
                    wv: 0.0,
                    wt: (r.next() * 2.0 - 1.0) * 25.0 * s,
                    age: 0.0,
                    life: 8.0 + (r.next() * 2.0 - 1.0) * 1.5,
                    s0: 7.0 * s + sv,
                    s1: 42.0 * s + sv,
                });
            }
        }
        let pace = 10.0 * s;
        let xvar = 25.0 * s;
        for p in self.steam.iter_mut() {
            p.age += dt;
            p.vx += p.ax * dt;
            p.vy += p.ay * dt;
            // Wander: drift towards a random sideways speed, pick a new one when reached
            let d = p.wt - p.wv;
            let stepv = pace * dt;
            if d.abs() <= stepv {
                p.wv = p.wt;
                p.wt = (r.next() * 2.0 - 1.0) * xvar;
            } else {
                p.wv += stepv * d.signum();
            }
            p.x += (p.vx + p.wv) * dt;
            p.y += p.vy * dt;
        }
        self.steam.retain(|p| p.age < p.life);
    }
}

fn pick(x: f64, r: &mut Rng) -> Kind {
    let v = r.next_f64();
    if x >= 0.73 {
        if v < 0.22 {
            Kind::Office
        } else if v < 0.36 {
            Kind::Glass
        } else if v < 0.66 {
            Kind::Apartment
        } else {
            Kind::House
        }
    } else if v < 0.32 {
        Kind::Office
    } else if v < 0.56 {
        Kind::Glass
    } else if v < 0.84 {
        Kind::Apartment
    } else {
        Kind::House
    }
}

/// window grid of one zone (fractions of the scene)
fn win_grid(z: &Zone, w: f64, h: f64, out: &mut Vec<Cell>) {
    let s = h / 1440.0;
    let gx = z.cw * s / w;
    let gy = z.ch * s / h;
    let ww = z.ww * s / w;
    let wh = z.wh * s / h;
    let cols = ((z.w - 0.006) / gx).floor().max(1.0) as usize;
    let lim = VIA_Y - 0.01;
    let mut yy = z.y0;
    while yy < lim {
        for c in 0..cols {
            out.push(Cell { x: z.x + 0.004 + c as f64 * gx, y: yy, w: ww, h: wh });
        }
        yy += gy;
    }
}

// ---------------------------------------------------------------- paint helpers

fn rect(c: &mut Cv, x: f32, y: f32, w: f32, h: f32, col: Color) {
    let mut p = Path::new();
    p.rect(x, y, w, h);
    c.fill_path(&p, &Paint::color(col));
}
fn rrect(c: &mut Cv, x: f32, y: f32, w: f32, h: f32, r: f32, col: Color) {
    let mut p = Path::new();
    p.rounded_rect(x, y, w, h, r.min(w / 2.0).min(h / 2.0).max(0.0));
    c.fill_path(&p, &Paint::color(col));
}
fn poly(c: &mut Cv, pts: &[(f32, f32)], paint: &Paint) {
    if pts.len() < 3 {
        return;
    }
    let mut p = Path::new();
    p.move_to(pts[0].0, pts[0].1);
    for q in &pts[1..] {
        p.line_to(q.0, q.1);
    }
    p.close();
    c.fill_path(&p, paint);
}
fn hex(h: &str) -> Color {
    Color::hex(h)
}
fn vgrad(y0: f32, y1: f32, stops: &[(f32, Color)]) -> Paint {
    Paint::linear_gradient_stops(0.0, y0, 0.0, y1, stops.iter().copied())
}
fn body(c: &mut Cv, x: f32, y: f32, w: f32, h: f32, c0: &str, c1: &str) {
    let mut p = Path::new();
    p.rect(x, y, w, h);
    c.fill_path(&p, &vgrad(y, y + h, &[(0.0, hex(c0)), (1.0, hex(c1))]));
}
fn edges(c: &mut Cv, s: f32, x: f32, y: f32, w: f32, h: f32) {
    rect(c, x + w - 3.0 * s, y, 3.0 * s, h, rgba(255, 170, 220, 0.35));
    rect(c, x, y, 2.0 * s, h, rgba(20, 25, 80, 0.25));
}
/// clip a convex polygon to the half plane f(p) >= 0
fn clip_half(pts: &[(f32, f32)], f: impl Fn(f32, f32) -> f32) -> Vec<(f32, f32)> {
    let mut out = vec![];
    let n = pts.len();
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let (fa, fb) = (f(a.0, a.1), f(b.0, b.1));
        if fa >= 0.0 {
            out.push(a);
        }
        if (fa >= 0.0) != (fb >= 0.0) {
            let t = fa / (fa - fb);
            out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    }
    out
}

struct Painter<'a> {
    w: f32,
    h: f32,
    s: f32,
    seed: u32,
    near: &'a [Bld],
    signs: &'a [Sign],
    pads: &'a [Pad],
}

impl Painter<'_> {
    fn unlit(&self, c: &mut Cv, bb: &Bld, col: Color) {
        let mut g = vec![];
        for z in bb.zones.iter() {
            win_grid(z, self.w as f64, self.h as f64, &mut g);
        }
        let mut p = Path::new();
        for q in g.iter() {
            p.rect(q.x as f32 * self.w, q.y as f32 * self.h, q.w as f32 * self.w, q.h as f32 * self.h);
        }
        c.fill_path(&p, &Paint::color(col));
    }

    fn far(&self, c: &mut Cv) {
        let (w, h, s) = (self.w, self.h, self.s);
        let mut r = Rng::new(self.seed + 100);
        let mut x = -0.01f64;
        let bt = h * BASE_Y as f32;
        let paint = vgrad(h * 0.55, bt, &[(0.0, hex("#a9b0f0")), (1.0, hex("#d6b2ea"))]);
        let mut p = Path::new();
        while x < 1.01 {
            let wf = 0.015 + r.next_f64() * 0.035;
            let mut top = 0.66 + r.next_f64() * 0.12;
            let v = r.next_f64();
            if x < 0.7 && r.next_f64() < 0.12 {
                top = 0.57 + r.next_f64() * 0.07;
            }
            let (xx, pw, y) = (x as f32 * w, wf as f32 * w + 1.0, top as f32 * h);
            let ph = bt - y;
            if v < 0.2 {
                p.rect(xx, y, pw, ph);
                if r.next_f64() < 0.4 {
                    p.rect(xx + pw * 0.3, y - 0.02 * h, pw * 0.4, 0.02 * h);
                }
            } else if v < 0.34 {
                p.rect(xx, y + 0.03 * h, pw, ph - 0.03 * h);
                p.rect(xx + pw * 0.2, y + 0.012 * h, pw * 0.6, 0.02 * h);
                p.rect(xx + pw * 0.34, y - 0.012 * h, pw * 0.32, 0.026 * h);
            } else if v < 0.44 {
                p.move_to(xx, y + 0.02 * h);
                p.line_to(xx + pw, y - 0.01 * h);
                p.line_to(xx + pw, bt);
                p.line_to(xx, bt);
                p.close();
            } else if v < 0.54 {
                p.rect(xx, y + 0.022 * h, pw, ph - 0.022 * h);
                p.move_to(xx - 2.0 * s, y + 0.023 * h);
                p.line_to(xx + pw / 2.0, y - 0.008 * h);
                p.line_to(xx + pw + 2.0 * s, y + 0.023 * h);
                p.close();
            } else if v < 0.64 {
                p.rect(xx, y, pw, ph);
                p.rect(xx + pw / 2.0 - 1.2 * s, y - 0.05 * h, 2.4 * s, 0.05 * h);
                p.rect(xx + pw * 0.2, y - 0.006 * h, pw * 0.6, 0.006 * h);
            } else if v < 0.74 {
                let dr = (pw * 0.4).min(0.03 * h);
                p.rect(xx, y + dr, pw, ph - dr);
                p.move_to(xx + pw / 2.0 - dr, y + dr);
                p.arc(xx + pw / 2.0, y + dr, dr, PI, 2.0 * PI, Solidity::Hole);
                p.close();
            } else if v < 0.88 {
                p.move_to(xx, bt);
                p.line_to(xx + pw * 0.2, y);
                p.line_to(xx + pw * 0.8, y);
                p.line_to(xx + pw, bt);
                p.close();
                p.rect(xx + pw / 2.0 - s, y - 0.025 * h, 2.0 * s, 0.025 * h);
            } else {
                let rr = pw / 2.0;
                p.move_to(xx, bt);
                p.line_to(xx, y + rr);
                p.arc(xx + rr, y + rr, rr, PI, 2.0 * PI, Solidity::Hole);
                p.line_to(xx + pw, bt);
                p.close();
            }
            x += wf;
        }
        c.fill_path(&p, &paint);

        // lattice radio tower
        let (tx, tb, tt, tw) = (0.335 * w, BASE_Y as f32 * h, 0.36 * h, 0.024 * w);
        let mut p = Path::new();
        p.move_to(tx - tw, tb);
        p.line_to(tx - 1.5 * s, tt);
        p.move_to(tx + tw, tb);
        p.line_to(tx + 1.5 * s, tt);
        let steps = 14;
        for i in 0..=steps {
            let f = i as f32 / steps as f32;
            let yy = tb + (tt - tb) * f;
            let half = tw * (1.0 - f) + 1.5 * s * f;
            p.move_to(tx - half, yy);
            p.line_to(tx + half, yy);
            if i < steps {
                let f2 = (i + 1) as f32 / steps as f32;
                let y2 = tb + (tt - tb) * f2;
                let h2 = tw * (1.0 - f2) + 1.5 * s * f2;
                p.move_to(tx - half, yy);
                p.line_to(tx + h2, y2);
                p.move_to(tx + half, yy);
                p.line_to(tx - h2, y2);
            }
        }
        c.stroke_path(&p, &Paint::color(hex("#8f8ee0")).with_line_width(1.6 * s));
        let fc = hex("#9c98e6");
        rect(c, tx - tw * 0.55, tb + (tt - tb) * 0.42, tw * 1.1, 6.0 * s, fc);
        rect(c, tx - tw * 0.3, tb + (tt - tb) * 0.72, tw * 0.6, 4.0 * s, fc);
        rect(c, tx - s, tt - 0.05 * h, 2.0 * s, 0.05 * h, fc);
    }

    fn office(&self, c: &mut Cv, bb: &Bld) {
        let s = self.s;
        let (x, w, y, h) = (bb.x as f32 * self.w, bb.w as f32 * self.w, bb.top as f32 * self.h, (BASE_Y - bb.top) as f32 * self.h);
        body(c, x, y, w, h, if bb.roof > 0.5 { "#5b78d8" } else { "#4a6ad0" }, "#2c3f92");
        edges(c, s, x, y, w, h);
        self.unlit(c, bb, rgba(25, 35, 95, 0.45));
        let k = hex("#3a52b0");
        if bb.roof < 0.3 {
            rect(c, x + w * 0.2, y - 8.0 * s, w * 0.25, 8.0 * s, k);
        } else if bb.roof < 0.55 {
            rect(c, x + w * 0.6, y - 16.0 * s, 2.0 * s, 16.0 * s, k);
            rect(c, x + w * 0.6 - 3.0 * s, y - 16.0 * s, 8.0 * s, 2.0 * s, k);
        } else if bb.roof > 0.8 {
            rect(c, x + w * 0.25, y - 12.0 * s, 9.0 * s, 12.0 * s, k);
        } else {
            rect(c, x + w * 0.15, y - 6.0 * s, w * 0.7, 6.0 * s, k);
            rect(c, x + w * 0.3, y - 12.0 * s, w * 0.4, 6.0 * s, k);
        }
    }

    fn glass(&self, c: &mut Cv, bb: &Bld) {
        let s = self.s;
        let (x, w, y, h) = (bb.x as f32 * self.w, bb.w as f32 * self.w, bb.top as f32 * self.h, (BASE_Y - bb.top) as f32 * self.h);
        let dh = 0.014 * self.h;
        let shape = [(x, y + dh), (x + w, y), (x + w, y + h), (x, y + h)];
        poly(c, &shape, &vgrad(y, y + h, &[(0.0, hex("#8fd4fa")), (0.5, hex("#4f82e0")), (1.0, hex("#2f4cb8"))]));
        // clipped to the slanted top: f >= 0 below the slant
        let f = |px: f32, py: f32| py - (y + dh - dh * (px - x) / w);
        let mut p = Path::new();
        let mut xx = x + 4.0 * s;
        while xx < x + w {
            p.move_to(xx, y + dh - dh * (xx - x) / w);
            p.line_to(xx, y + h);
            xx += 6.0 * s;
        }
        c.stroke_path(&p, &Paint::color(rgba(215, 242, 255, 0.3)).with_line_width(s));
        let hl = Paint::color(rgba(255, 255, 255, 0.17));
        let h1 = [(x + w * 0.5, y), (x + w, y), (x, y + w * 1.1), (x, y + w * 0.55)];
        poly(c, &clip_half(&h1, f), &hl);
        let h2 = [(x + w, y + w * 0.9), (x + w, y + w * 1.2), (x, y + w * 2.3), (x, y + w * 1.95)];
        poly(c, &clip_half(&h2, f), &hl);
        edges(c, s, x, y + dh, w, h - dh);
        let mut p = Path::new();
        p.move_to(x, y + dh);
        p.line_to(x + w, y);
        c.stroke_path(&p, &Paint::color(hex("#ffd0ec")).with_line_width(2.0 * s));
        rect(c, x + w * 0.7, y - 18.0 * s, 1.6 * s, 18.0 * s, hex("#e9ecfb"));
        self.unlit(c, bb, rgba(20, 45, 130, 0.4));
    }

    fn apartment(&self, c: &mut Cv, bb: &Bld) {
        let s = self.s;
        let (x, w, y, h) = (bb.x as f32 * self.w, bb.w as f32 * self.w, bb.top as f32 * self.h, (BASE_Y - bb.top) as f32 * self.h);
        body(c, x, y, w, h, "#8a74d8", "#4a3d9e");
        edges(c, s, x, y, w, h);
        self.unlit(c, bb, rgba(40, 28, 105, 0.45));
        let mut g = vec![];
        win_grid(&bb.zones[0], self.w as f64, self.h as f64, &mut g);
        let mut last_y = f64::NAN;
        let mut slab = Path::new();
        let mut rail = Path::new();
        let mut ac = Path::new();
        let mut acl = Path::new();
        for (i, q) in g.iter().enumerate() {
            let (gy, gx, gw, gh) = (q.y as f32 * self.h, q.x as f32 * self.w, q.w as f32 * self.w, q.h as f32 * self.h);
            if q.y != last_y {
                slab.rect(x, gy + gh + 1.5 * s, w, 2.5 * s);
                rail.rect(x, gy + gh - 3.0 * s, w, 3.0 * s);
                last_y = q.y;
            }
            if (i * 7 + 3) % 11 == 0 {
                ac.rect(gx + gw + 2.0 * s, gy + gh - 4.5 * s, 5.0 * s, 4.5 * s);
                acl.rect(gx + gw + 2.0 * s, gy + gh - 2.0 * s, 5.0 * s, s);
            }
        }
        // QML paints slab, rail, AC per floor in order; floors do not overlap, so batch
        c.fill_path(&slab, &Paint::color(rgba(255, 205, 238, 0.55)));
        c.fill_path(&rail, &Paint::color(rgba(255, 205, 238, 0.2)));
        c.fill_path(&ac, &Paint::color(hex("#d3d6f6")));
        c.fill_path(&acl, &Paint::color(hex("#8a8fd8")));
        let ry = y - 3.0 * s;
        rect(c, x - 1.5 * s, ry, w + 3.0 * s, 3.0 * s, hex("#6a5cc0"));
        // water tank on legs
        let tx = x + w * (0.1 + 0.12 * bb.roof as f32);
        let leg = hex("#4a3d9e");
        rect(c, tx + s, ry - 5.0 * s, 1.5 * s, 5.0 * s, leg);
        rect(c, tx + 8.5 * s, ry - 5.0 * s, 1.5 * s, 5.0 * s, leg);
        let tank = hex("#e4e8ff");
        rect(c, tx, ry - 16.0 * s, 11.0 * s, 11.0 * s, tank);
        let mut p = Path::new();
        p.move_to(tx, ry - 16.0 * s);
        p.arc(tx + 5.5 * s, ry - 16.0 * s, 5.5 * s, PI, 2.0 * PI, Solidity::Hole);
        p.close();
        c.fill_path(&p, &Paint::color(tank));
        rect(c, tx + 8.0 * s, ry - 16.0 * s, 3.0 * s, 11.0 * s, rgba(255, 150, 210, 0.55));
        // solar water heater: tilted panel + small tank
        let sx = x + w * 0.52;
        rect(c, sx + s, ry - 16.0 * s, 12.0 * s, 4.5 * s, tank);
        rect(c, sx + 3.0 * s, ry - 12.0 * s, 1.5 * s, 9.0 * s, leg);
        let mut p = Path::new();
        p.move_to(sx, ry - 2.0 * s);
        p.line_to(sx + 16.0 * s, ry - 2.0 * s);
        p.line_to(sx + 14.0 * s, ry - 11.0 * s);
        p.line_to(sx - 2.0 * s, ry - 11.0 * s);
        p.close();
        c.fill_path(&p, &Paint::color(hex("#26359a")));
        let st = Paint::color(hex("#bfe9ff")).with_line_width(s);
        c.stroke_path(&p, &st);
        let mut p = Path::new();
        p.move_to(sx + 4.0 * s, ry - 11.0 * s);
        p.line_to(sx + 5.5 * s, ry - 2.0 * s);
        p.move_to(sx + 8.0 * s, ry - 11.0 * s);
        p.line_to(sx + 10.5 * s, ry - 2.0 * s);
        c.stroke_path(&p, &st);
    }

    fn house(&self, c: &mut Cv, bb: &Bld) {
        let s = self.s;
        let (x, w, y, rh) = (bb.x as f32 * self.w, bb.w as f32 * self.w, bb.top as f32 * self.h, bb.roof_h as f32 * self.h);
        let by = y + rh;
        let bh = BASE_Y as f32 * self.h - by;
        let (wall, roof) = if bb.roof < 0.34 {
            ("#ffa6cf", "#8a52c8")
        } else if bb.roof < 0.67 {
            ("#c9a8f2", "#e65b86")
        } else {
            ("#a9ccff", "#3f5cd2")
        };
        rect(c, x, by, w, bh, hex(wall));
        rect(c, x, by, 2.0 * s, bh, rgba(60, 40, 140, 0.25));
        rect(c, x + w - 3.0 * s, by, 3.0 * s, bh, rgba(255, 255, 255, 0.28));
        // chimney behind the roof
        rect(c, x + w * 0.68, y + rh * 0.1, 4.0 * s, rh * 0.6, hex("#6a4fb8"));
        poly(c, &[(x - 3.0 * s, by), (x + w / 2.0, y), (x + w + 3.0 * s, by)], &Paint::color(hex(roof)));
        poly(c, &[(x + w / 2.0, y), (x + w + 3.0 * s, by), (x + w / 2.0, by)], &Paint::color(rgba(255, 255, 255, 0.18)));
        self.unlit(c, bb, rgba(70, 40, 130, 0.45));
    }

    fn deco(&self, c: &mut Cv, bb: &Bld) {
        let s = self.s;
        let (x, w, hh) = (bb.x as f32 * self.w, bb.w as f32 * self.w, self.h);
        let cx = x + w / 2.0;
        let bt = BASE_Y as f32 * hh;
        let fins = Paint::color(rgba(255, 140, 205, 0.5));
        for (k, t) in bb.tiers.iter().enumerate() {
            let tw = w * t.1 as f32;
            let ty = t.0 as f32 * hh;
            body(c, cx - tw / 2.0, ty, tw, bt - ty, if k % 2 == 1 { "#6a8be8" } else { "#5b78d8" }, "#2c3f92");
            edges(c, s, cx - tw / 2.0, ty, tw, bt - ty);
            rect(c, cx - tw / 2.0 - 1.5 * s, ty - 1.5 * s, tw + 3.0 * s, 3.0 * s, hex("#ffd0ec"));
            let mut p = Path::new();
            let mut fx = cx - tw / 2.0 + 5.0 * s;
            while fx < cx + tw / 2.0 - 3.0 * s {
                p.rect(fx, ty + 4.0 * s, 1.5 * s, (bt - ty).min(0.06 * hh));
                fx += 10.0 * s;
            }
            c.fill_path(&p, &fins);
        }
        let last = bb.tiers[bb.tiers.len() - 1];
        let ty0 = last.0 as f32 * hh;
        let tw0 = w * last.1 as f32;
        let top = bb.top as f32 * hh;
        let pink = hex("#ffd0ec");
        poly(
            c,
            &[(cx - tw0 * 0.5, ty0), (cx - 3.0 * s, ty0 - 0.02 * hh), (cx + 3.0 * s, ty0 - 0.02 * hh), (cx + tw0 * 0.5, ty0)],
            &Paint::color(pink),
        );
        poly(c, &[(cx - 4.0 * s, ty0 - 0.02 * hh), (cx, top), (cx + 4.0 * s, ty0 - 0.02 * hh)], &Paint::color(hex("#5b78d8")));
        rect(c, cx - 0.8 * s, top, 1.6 * s, (ty0 - top - 0.02 * hh) * 0.6, pink);
        self.unlit(c, bb, rgba(25, 35, 95, 0.45));
    }

    fn crane(&self, c: &mut Cv, bb: &Bld) {
        let s = self.s;
        let hh = self.h;
        let (x, w, y) = (bb.x as f32 * self.w, bb.w as f32 * self.w, bb.top as f32 * hh);
        let bt = BASE_Y as f32 * hh;
        let cy = y + 0.044 * hh;
        body(c, x, cy, w, bt - cy, "#5e6fd0", "#2c3f92");
        edges(c, s, x, cy, w, bt - cy);
        self.unlit(c, bb, rgba(25, 35, 95, 0.45));
        // open concrete frame above the clad part
        let mut p = Path::new();
        p.rect(x, y, w, 3.0 * s);
        p.rect(x, y + 0.022 * hh, w, 3.0 * s);
        p.rect(x, cy - 2.0 * s, w, 3.0 * s);
        for i in 0..=4 {
            p.rect(x + i as f32 * (w - 2.5 * s) / 4.0, y, 2.5 * s, cy - y);
        }
        c.fill_path(&p, &Paint::color(hex("#4a4fa8")));
        let mut p = Path::new();
        for j in [0.0f32, 2.0] {
            let bx = x + j * w / 4.0;
            let bw = w / 4.0;
            p.move_to(bx, y + 3.0 * s);
            p.line_to(bx + bw, y + 0.022 * hh);
            p.move_to(bx + bw, y + 0.022 * hh + 3.0 * s);
            p.line_to(bx + 2.0 * bw, cy - 2.0 * s);
        }
        c.stroke_path(&p, &Paint::color(hex("#ffa6d2")).with_line_width(1.2 * s));
        // lattice mast + head
        let (mx, my) = (bb.mast.0 as f32 * self.w, bb.mast.1 as f32 * hh);
        let mc = hex("#ff7aa8");
        rect(c, mx - 3.0 * s, my, 1.8 * s, bt - my, mc);
        rect(c, mx + 1.2 * s, my, 1.8 * s, bt - my, mc);
        let mut p = Path::new();
        let mut yy = my;
        while yy < bt - 8.0 * s {
            p.move_to(mx - 3.0 * s, yy);
            p.line_to(mx + 3.0 * s, yy + 9.0 * s);
            p.move_to(mx + 3.0 * s, yy);
            p.line_to(mx - 3.0 * s, yy + 9.0 * s);
            yy += 9.0 * s;
        }
        c.stroke_path(&p, &Paint::color(hex("#e85d92")).with_line_width(s));
        rect(c, mx - 4.0 * s, my + 5.0 * s, 8.0 * s, 9.0 * s, hex("#ffb6d8"));
        let mut p = Path::new();
        p.move_to(mx - 3.0 * s, my);
        p.line_to(mx, my - 18.0 * s);
        p.line_to(mx + 3.0 * s, my);
        c.stroke_path(&p, &Paint::color(mc).with_line_width(1.5 * s));
    }

    fn fut_c(&self, c: &mut Cv, bb: &Bld) {
        let s = self.s;
        let (x, w, y, h) = (bb.x as f32 * self.w, bb.w as f32 * self.w, bb.top as f32 * self.h, (BASE_Y - bb.top) as f32 * self.h);
        body(c, x, y, w, h, "#7da4f0", "#33409c");
        edges(c, s, x, y, w, h);
        rect(c, x + w * 0.5 - s, y, 2.0 * s, h, rgba(255, 140, 205, 0.55));
        self.unlit(c, bb, rgba(20, 35, 120, 0.4));
        // rooftop drone pad
        let mut px0 = (bb.x as f32 - 0.012) * self.w;
        let mut px1 = (bb.x as f32 + bb.w as f32 + 0.012) * self.w;
        if let Some(p) = self.pads.iter().find(|p| (p.y - bb.top as f32).abs() < 1e-6).or(self.pads.first()) {
            px0 = p.x0 * self.w;
            px1 = p.x1 * self.w;
        }
        let mut p = Path::new();
        p.move_to(px0 + 4.0 * s, y + 6.0 * s);
        p.line_to(x + w * 0.25, y + 18.0 * s);
        p.move_to(px1 - 4.0 * s, y + 6.0 * s);
        p.line_to(x + w * 0.75, y + 18.0 * s);
        c.stroke_path(&p, &Paint::color(hex("#cfd6ff")).with_line_width(1.5 * s));
        rect(c, px0, y + 3.0 * s, px1 - px0, 2.5 * s, hex("#7a86d8"));
        rect(c, px0, y - 2.0 * s, px1 - px0, 4.0 * s, hex("#e6ebff"));
        let (ex, ey) = ((px0 + px1) / 2.0, y - 2.5 * s);
        let mut p = Path::new();
        p.ellipse(ex, ey, w * 0.28, w * 0.28 * 0.18);
        c.fill_path(&p, &Paint::color(hex("#ff6fb5")));
        let mut p = Path::new();
        p.ellipse(ex, ey, w * 0.16, w * 0.16 * 0.18);
        c.fill_path(&p, &Paint::color(hex("#e6ebff")));
    }

    fn all(&self, c: &mut Cv) {
        let (w, h, s) = (self.w, self.h, self.s);
        self.far(c);
        for bb in self.near.iter() {
            match bb.kind {
                Kind::Office => self.office(c, bb),
                Kind::Glass => self.glass(c, bb),
                Kind::Apartment => self.apartment(c, bb),
                Kind::House => self.house(c, bb),
                Kind::Deco => self.deco(c, bb),
                Kind::Crane => self.crane(c, bb),
                Kind::FutC => self.fut_c(c, bb),
            }
        }
        // sign back plates
        for d in self.signs.iter() {
            let (x, y, sw, sh) = (d.x * w, d.y * h, d.w * w, d.h * h);
            rrect(c, x - 2.0 * s, y - 2.0 * s, sw + 4.0 * s, sh + 4.0 * s, 3.0 * s, hex("#2a2f7a"));
        }
        // viaduct: deck + pillars
        let vy = VIA_Y as f32 * h;
        rect(c, 0.0, vy, w, 0.011 * h, hex("#2a3478"));
        rect(c, 0.0, vy, w, 1.5 * s, rgba(255, 160, 215, 0.45));
        let mut p = Path::new();
        let mut px = 0.02f64;
        while px < 1.0 {
            p.rect(px as f32 * w, vy, 0.008 * w, (BASE_Y - VIA_Y) as f32 * h);
            px += 0.085;
        }
        c.fill_path(&p, &Paint::color(hex("#26306e")));
    }
}

/// QML SequentialAnimation on opacity: up to 1, hold, down to lo, pause
fn blink(t: f32, up: f32, hold: f32, down: f32, pause: f32, lo: f32) -> f32 {
    let p = t.rem_euclid(up + hold + down + pause);
    if p < up {
        lo + (1.0 - lo) * p / up
    } else if p < up + hold {
        1.0
    } else if p < up + hold + down {
        1.0 - (1.0 - lo) * (p - up - hold) / down
    } else {
        lo
    }
}

impl Part for City {
    fn resize(&mut self, env: &Env) {
        if env.w != self.w || env.h != self.h {
            self.w = env.w;
            self.h = env.h;
            self.build();
        }
    }

    fn step(&mut self, env: &mut Env, dt: f32) {
        if self.roofs_dirty {
            env.roofs = self
                .near
                .iter()
                .map(|b| ((b.x + b.w / 2.0) as f32, b.top as f32))
                .filter(|r| r.0 > 0.03 && r.0 < 0.97)
                .collect();
            self.roofs_dirty = false;
        }
        self.train.step(dt);
        self.hue = (self.hue + dt / 24.0) % 1.0;
        // neon: rare stutter (a sign blinks off for a moment)
        for sg in self.signs.iter_mut() {
            if sg.lit < 1.0 {
                let k = if self.rng.next() < 0.3 { 0.0 } else { 6.0 };
                sg.lit = (sg.lit + dt * k).min(1.0);
            } else if self.rng.next() < 0.02 * dt {
                sg.lit = 0.15;
            }
        }
        // sim.js stepWindows; QML Behavior fades opacity over 700 ms
        if !self.spots.is_empty() && self.rng.next() < 1.2 * dt {
            let i = ((self.rng.next() * self.spots.len() as f32) as usize).min(self.spots.len() - 1);
            let sp = &mut self.spots[i];
            sp.on = !sp.on;
            let target = if sp.on { 0.95 } else { 0.0 };
            sp.rate = (target - sp.op).abs() / 0.7;
        }
        for sp in self.spots.iter_mut() {
            let target = if sp.on { 0.95 } else { 0.0 };
            if sp.op != target {
                let d = sp.rate * dt;
                sp.op = if (target - sp.op).abs() <= d { target } else { sp.op + d * (target - sp.op).signum() };
            }
        }
        self.step_steam(dt);
    }

    fn draw(&mut self, c: &mut Cv, env: &Env) {
        if self.near.is_empty() {
            return;
        }
        let (w, h, s, t) = (env.w, env.h, env.s, env.t);
        {
            let pt = Painter { w, h, s, seed: self.seed, near: &self.near, signs: &self.signs, pads: &self.pads };
            // everything sits between the radio tower tip and the skyline base
            self.cache.draw(c, (0.0, 0.3 * h - 4.0 * s, w, BASE_Y as f32 * h + 2.0), |c| pt.all(c));
        }
        if self.sp.is_none() {
            self.bake(c, w, h, s);
        }
        let Some(sp) = self.sp.as_ref() else { return };
        let at = &self.atlas;

        // window lights: each window is a baked cell (its own sub-pixel offset);
        // all fully lit ones in one draw, the few fading ones one draw each
        let mut q = vec![];
        for (spt, &(cell, x0, y0)) in self.spots.iter().zip(sp.wins.iter()) {
            if spt.op >= 0.95 {
                q.push(at.at(cell, x0, y0));
            } else if spt.op > 0.002 {
                at.draw(c, vec![at.at(cell, x0, y0)], true, Color::rgbaf(1.0, 1.0, 1.0, spt.op / 0.95));
            }
        }
        at.draw(c, q, true, Color::white());

        // neon signs / ads (colour drifts cyan -> violet -> pink): glow + body = one
        // tinted mask per sign, then all highlight + glyph fronts in one draw
        for (d, &(body, _, x0, y0)) in self.signs.iter().zip(sp.signs.iter()) {
            let col = hsla(0.5 + 0.42 * (0.5 + 0.5 * (2.0 * PI * (self.hue + d.off)).sin()), 0.9, 0.66, d.lit);
            at.draw(c, vec![at.at(body, x0, y0)], false, col);
        }
        let mut lits: Vec<f32> = vec![];
        for d in self.signs.iter() {
            if !lits.contains(&d.lit) {
                lits.push(d.lit);
            }
        }
        for lit in lits {
            let q = self.signs.iter().zip(sp.signs.iter()).filter(|(d, _)| d.lit == lit).map(|(_, &(_, front, x0, y0))| at.at(front, x0, y0)).collect();
            at.draw(c, q, true, Color::rgbaf(1.0, 1.0, 1.0, lit));
        }

        // red lights (tower beacon, crane light) + drone pad chase lights, one draw
        let mut q = vec![];
        let ops = [blink(t, 0.12, 0.5, 0.4, 1.1, 0.1), blink(t, 0.15, 0.7, 0.4, 0.9, 0.15)];
        for (&(cell, x0, y0), &op) in sp.red.iter().zip(ops.iter()) {
            if let Some(k) = level(op, 1.0, LIGHT_LV) {
                q.push(at.at(cell.level(k), x0, y0));
            }
        }
        let pulse = (t / 1.8).rem_euclid(1.0);
        for (j, &(cell, x0, y0)) in sp.dots.iter().enumerate() {
            let i = j % 7;
            let a = 0.2 + 0.8 * ((pulse - i as f32 / 7.0) * PI * 2.0).sin().max(0.0);
            if let Some(k) = level(a, 1.0, LIGHT_LV) {
                q.push(at.at(cell.level(k), x0, y0));
            }
        }
        at.draw(c, q, true, Color::white());

        // construction crane: turning jib, swinging load
        if let Some((cxf, cyf)) = self.crane {
            let ang = 2.0 * PI * (t / 150.0).rem_euclid(1.0);
            let cs = ang.cos();
            let sway = {
                let p = t.rem_euclid(4.6);
                let e = |u: f32| 0.5 - 0.5 * (PI * u).cos();
                if t < 2.3 {
                    5.0 * e(t / 2.3)
                } else if p < 2.3 {
                    -5.0 + 10.0 * e(p / 2.3)
                } else {
                    5.0 - 10.0 * e((p - 2.3) / 2.3)
                }
            };
            let jib_l = 0.058 * w;
            let (mx, my) = (cxf * w, cyf * h);
            // jib: x scaled by cos(ang)
            let (jc, lx0, y0) = sp.jib;
            if cs.abs() * jc.w > 0.05 {
                at.draw(c, vec![at.quad(jc, mx + lx0 * cs, y0, mx + (lx0 + jc.w) * cs, y0 + jc.h)], true, Color::white());
            }
            // hanging load: cable (stretched) + box
            c.save();
            c.translate(mx + 0.72 * jib_l * cs, my + 5.0 * s);
            c.rotate(sway.to_radians());
            let l = (24.0 + 10.0 * (ang * 6.0).sin()) * s;
            let cb = sp.cable;
            let mid = Spr { y: cb.y + 2.0, h: cb.h - 4.0, ..cb };
            let ld = sp.load;
            let q = vec![at.quad(mid, -cb.w / 2.0, 0.0, cb.w / 2.0, l), at.at(ld, -ld.w / 2.0, l - 1.0)];
            at.draw(c, q, true, Color::white());
            c.restore();
        }

        // rooftop steam (ImageParticle puff.svg, alpha 0.03, opacity 0.45, Fade):
        // all puffs in one draw, per-puff fade from the level cells
        let mut q = Vec::with_capacity(self.steam.len());
        for p in self.steam.iter() {
            let u = (p.age / p.life).clamp(0.0, 1.0);
            let fade = (u * 10.0).min(1.0) * (1.0 - ((u - 0.75) * 4.0).clamp(0.0, 1.0));
            let a = 0.03 * 0.45 * fade;
            let r = (p.s0 + (p.s1 - p.s0) * u) * 0.5;
            if a <= 0.002 || r <= 0.0 {
                continue;
            }
            if let Some(k) = level(fade, 1.0, STEAM_LV) {
                q.push(at.quad(sp.steam.level(k), p.x - r, p.y - r, p.x + r, p.y + r));
            }
        }
        at.draw(c, q, false, hexa("#c9c3e3", 0.03 * 0.45));

        // train: one baked sprite
        let tr = &self.train;
        if tr.active {
            let (cell, y0) = sp.train;
            at.draw(c, vec![at.at(cell, tr.x * w - 1.0, y0)], true, Color::white());
        }
    }
}

impl City {
    /// paint the per-frame sprites into the atlas (after every rebuild)
    fn bake(&mut self, c: &mut Cv, w: f32, h: f32, s: f32) {
        let at = &mut self.atlas;
        let tr = &self.train;
        let train_w = tr.cars as f32 * tr.car_len * w;
        at.begin(((train_w + 4.0).ceil() as u32).max(1024));
        // box around (x0, y0)-(x1, y1) with a 1 px margin, whole-pixel top-left
        let bx = |x0: f32, y0: f32, x1: f32, y1: f32| {
            let (a, b) = ((x0 - 1.0).floor(), (y0 - 1.0).floor());
            (a, b, (x1 + 1.0).ceil() - a, (y1 + 1.0).ceil() - b)
        };
        let steam = at.alloc_levels(64.0, 64.0, STEAM_LV);
        let mut wins = vec![];
        for spt in self.spots.iter() {
            let b = bx(spt.x * w, spt.y * h, (spt.x + spt.w) * w, (spt.y + spt.h) * h);
            wins.push((at.alloc(b.2, b.3), b.0, b.1));
        }
        let mut signs = vec![];
        let mut sbox = vec![];
        for d in self.signs.iter() {
            let (x, y, sw, sh) = (d.x * w, d.y * h, d.w * w, d.h * h);
            let b = bx(x - 4.0 * s, y - 4.0 * s, x + sw + 4.0 * s, y + sh + 4.0 * s);
            let body = at.alloc(b.2, b.3);
            let front = at.alloc(b.2, b.3);
            signs.push((body, front, b.0, b.1));
            sbox.push(b);
        }
        let circ = |cx: f32, cy: f32, r: f32| {
            let b = bx(cx - r, cy - r, cx + r, cy + r);
            (b, cx, cy, r)
        };
        let mut reds = vec![circ(0.335 * w, 0.31 * h, 3.0 * s)];
        if let Some((cxf, cyf)) = self.crane {
            reds.push(circ(cxf * w, cyf * h - 19.0 * s, 2.0 * s));
        }
        let mut dots = vec![];
        for d in self.pads.iter() {
            let (px, py, pw) = (d.x0 * w, d.y * h - 5.0 * s, (d.x1 - d.x0) * w);
            for i in 0..7 {
                let cx = px + i as f32 * (pw - 3.0 * s) / 6.0 + 1.5 * s;
                dots.push((circ(cx, py + 1.5 * s, 1.5 * s), if i % 2 == 1 { "#ff6fb5" } else { "#9fe8ff" }));
            }
        }
        let red_cells: Vec<Spr> = reds.iter().map(|r| at.alloc_levels(r.0 .2, r.0 .3, LIGHT_LV)).collect();
        let dot_cells: Vec<Spr> = dots.iter().map(|d| at.alloc_levels(d.0 .0 .2, d.0 .0 .3, LIGHT_LV)).collect();
        let th = 0.024 * h;
        let ty = VIA_Y as f32 * h - th;
        let tb = bx(0.0, ty, train_w, ty + th);
        let train = at.alloc(train_w + 2.0, tb.3);
        // crane jib (local frame at the mast top)
        let (jib_l, cj_l) = (0.058 * w, 0.018 * w);
        let my = self.crane.map(|c| c.1 * h).unwrap_or(0.0);
        let jy0 = (my - 1.5 * s - 1.0).floor();
        let jib = at.alloc(jib_l + cj_l + 2.0, (my + 10.5 * s + 1.0).ceil() - jy0);
        let cable = at.alloc(s + 2.0, 8.0);
        let load = at.alloc(12.0 * s + 2.0, 8.0 * s + 2.0);
        at.create(c);

        let at = &self.atlas;
        let k_of = |k: usize, n: usize| (k + 1) as f32 / n as f32;
        for k in 0..STEAM_LV {
            at.paint(c, steam.level(k), false, |c| paint_puff(c, 64.0, &[(0.0, 1.0), (0.6, 0.35), (1.0, 0.0)], k_of(k, STEAM_LV)));
        }
        for (spt, &(cell, x0, y0)) in self.spots.iter().zip(wins.iter()) {
            at.paint(c, cell, false, |c| rect(c, spt.x * w - x0, spt.y * h - y0, spt.w * w, spt.h * h, hexa(SPOT_COLS[spt.col], 0.95)));
        }
        let glyph = hex("#1d1f5c");
        for ((d, &(body, front, _, _)), b) in self.signs.iter().zip(signs.iter()).zip(sbox.iter()) {
            let (x, y, sw, sh) = (d.x * w - b.0, d.y * h - b.1, d.w * w, d.h * h);
            let white = |a: f32| Color::rgbaf(1.0, 1.0, 1.0, a);
            at.paint(c, body, false, |c| {
                rrect(c, x - 4.0 * s, y - 4.0 * s, sw + 8.0 * s, sh + 8.0 * s, 5.0 * s, white(0.22));
                rrect(c, x, y, sw, sh, 2.0 * s, white(if d.v { 0.95 } else { 0.8 }));
            });
            at.paint(c, front, false, |c| {
                rrect(c, x + 2.0 * s, y + 2.0 * s, sw - 4.0 * s, sh * 0.4, 1.5 * s, white(0.35));
                let mut p = Path::new();
                if d.v {
                    let cell = sh / 4.0;
                    for i in 0..4 {
                        p.rounded_rect(x + sw * 0.22, y + i as f32 * cell + cell * 0.18, sw * 0.56, cell * 0.64, s);
                    }
                } else {
                    let n = (sw / (9.0 * s)).round().max(3.0);
                    let cell = sw / n;
                    for i in 0..n as usize {
                        let gw = cell * (0.45 + 0.3 * ((i * 7 + 3) % 5) as f32 / 4.0);
                        p.rounded_rect(x + i as f32 * cell + cell * 0.2, y + sh * 0.25, gw, sh * 0.5, s);
                    }
                }
                let mut g = glyph;
                g.a = 0.55;
                c.fill_path(&p, &Paint::color(g));
            });
        }
        let mut red = vec![];
        let mut dot_out = vec![];
        for (list, cells, out) in [
            (reds.iter().map(|r| (*r, "#ff4d7a")).collect::<Vec<_>>(), &red_cells, &mut red),
            (dots.clone(), &dot_cells, &mut dot_out),
        ] {
            for (&((b, cx, cy, r), col), &cell) in list.iter().zip(cells.iter()) {
                for k in 0..LIGHT_LV {
                    at.paint(c, cell.level(k), false, |c| {
                        let mut p = Path::new();
                        p.circle(cx - b.0, cy - b.1, r);
                        c.fill_path(&p, &Paint::color(hexa(col, k_of(k, LIGHT_LV))));
                    });
                }
                out.push((cell, b.0, b.1));
            }
        }
        // train (QML car layout), x origin 1 px into the cell
        at.paint(c, train, false, |c| {
            let ty = ty - tb.1;
            let mut bodyp = Path::new();
            let mut stripe = Path::new();
            let mut bottom = Path::new();
            let mut warm = Path::new();
            let mut cool = Path::new();
            for ci in 0..tr.cars {
                let car_x = ci as f32 * tr.car_len * w;
                let x = 1.0 + car_x;
                let cw = tr.car_len * w - 3.0 * s;
                bodyp.rounded_rect(x, ty, cw, th, 3.0 * s);
                stripe.rect(x, ty + th * 0.68, cw, th * 0.12);
                bottom.rect(x, ty + th - 2.0 * s, cw, 2.0 * s);
                for i in 0..6 {
                    let wx = x + 6.0 * s + i as f32 * 14.0 * s;
                    let target = if (i as f32 * 7.0 + car_x) % 3.0 < 1.0 { &mut warm } else { &mut cool };
                    target.rounded_rect(wx, ty + th * 0.18, 9.0 * s, th * 0.36, 1.5 * s);
                }
            }
            c.fill_path(&bodyp, &Paint::color(hex("#e9ecfb")));
            c.fill_path(&stripe, &Paint::color(hex("#ff6fb5")));
            c.fill_path(&bottom, &Paint::color(hex("#b9bde0")));
            c.fill_path(&warm, &Paint::color(hex("#ffe2b0")));
            c.fill_path(&cool, &Paint::color(hex("#bfe9ff")));
        });
        at.paint(c, jib, false, |c| {
            c.translate(cj_l + 1.0, my - jy0);
            rect(c, 0.0, -1.5 * s, jib_l, 3.0 * s, hex("#ff7aa8"));
            rect(c, 0.0, 4.0 * s, jib_l, 1.5 * s, hex("#e85d92"));
            rect(c, -cj_l, -1.5 * s, cj_l, 3.0 * s, hex("#ff7aa8"));
            rect(c, -cj_l, 1.5 * s, 8.0 * s, 9.0 * s, hex("#3a2f86"));
        });
        at.paint(c, cable, false, |c| rect(c, 1.0, -1.0, s, 10.0, hex("#3a2f86")));
        at.paint(c, load, false, |c| {
            rect(c, 1.0, 1.0, 12.0 * s, 8.0 * s, hex("#ff6fb5"));
            rect(c, 1.0, 1.0 + 6.0 * s, 12.0 * s, 2.0 * s, hex("#c8387f"));
        });
        self.sp = Some(Sprites { steam, wins, signs, red, dots: dot_out, train: (train, tb.1), jib: (jib, -cj_l - 1.0, jy0), cable, load });
    }
}

// ---------------------------------------------------------------- sprites
// Shared by city, skyway, drones, reactor: static or slowly changing shapes are
// painted once into a small atlas image, and many of them are drawn per frame as
// textured quads in ONE femtovg command (`draw_glyph_commands`). Per-item alpha
// comes from "level" cells: the same shape baked at N alpha levels.

/// A rect inside an atlas, in atlas pixels.
#[derive(Clone, Copy, Default)]
pub(super) struct Spr {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Spr {
    /// level cell `k` of a row of `n` cells allocated by `Atlas::alloc_levels`
    pub fn level(self, k: usize) -> Spr {
        Spr { x: self.x + k as f32 * (self.w + 2.0), ..self }
    }
}

/// Shelf-packed atlas image with a 1 px transparent border around every cell.
#[derive(Default)]
pub(super) struct Atlas {
    img: Option<ImageId>,
    size: (u32, u32),
    maxw: u32,
    cx: u32,
    cy: u32,
    row: u32,
}
impl Atlas {
    /// start a new layout (call `create` after the allocations)
    pub fn begin(&mut self, maxw: u32) {
        self.maxw = maxw.max(64);
        self.cx = 0;
        self.cy = 0;
        self.row = 0;
    }
    pub fn alloc(&mut self, w: f32, h: f32) -> Spr {
        let (aw, ah) = (w.ceil().max(1.0) as u32 + 2, h.ceil().max(1.0) as u32 + 2);
        if self.cx + aw > self.maxw && self.cx > 0 {
            self.cx = 0;
            self.cy += self.row;
            self.row = 0;
        }
        let cell = Spr { x: self.cx as f32 + 1.0, y: self.cy as f32 + 1.0, w: (aw - 2) as f32, h: (ah - 2) as f32 };
        self.cx += aw;
        self.row = self.row.max(ah);
        cell
    }
    /// `n` cells of the same size in one row (see `Spr::level`)
    pub fn alloc_levels(&mut self, w: f32, h: f32, n: usize) -> Spr {
        let aw = w.ceil().max(1.0) as u32 + 2;
        let first = self.alloc(w, h);
        // the rest of the row: reserve it as one block right after the first cell
        if n > 1 {
            let rest = aw * (n as u32 - 1);
            if self.cx + rest > self.maxw {
                // does not fit: restart on a new shelf with all n cells
                self.cx = 0;
                self.cy += self.row;
                self.row = 0;
                let first = self.alloc(w, h);
                self.cx += rest;
                return first;
            }
            self.cx += rest;
        }
        first
    }
    /// create (or recreate) the image for the current layout, fully transparent
    pub fn create(&mut self, c: &mut Cv) {
        if let Some(id) = self.img.take() {
            c.delete_image(id);
        }
        let (w, h) = (self.maxw, (self.cy + self.row).max(1));
        let id = c
            .create_image_empty(w as usize, h as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
            .expect("atlas image");
        c.set_render_target(RenderTarget::Image(id));
        c.clear_rect(0, 0, w, h, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
        c.set_render_target(RenderTarget::Screen);
        self.img = Some(id);
        self.size = (w, h);
    }
    /// paint into `cell` (local coordinates: cell top-left = 0, 0); `clear` wipes it first
    pub fn paint(&self, c: &mut Cv, cell: Spr, clear: bool, f: impl FnOnce(&mut Cv)) {
        let Some(id) = self.img else { return };
        c.set_render_target(RenderTarget::Image(id));
        if clear {
            c.clear_rect(cell.x as u32 - 1, cell.y as u32 - 1, cell.w as u32 + 2, cell.h as u32 + 2, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
        }
        c.save();
        c.reset_transform();
        c.reset_scissor();
        c.translate(cell.x, cell.y);
        f(c);
        c.restore();
        c.set_render_target(RenderTarget::Screen);
    }
    /// screen rect (x0, y0)-(x1, y1) showing `cell` (x1 < x0 mirrors)
    pub fn quad(&self, cell: Spr, x0: f32, y0: f32, x1: f32, y1: f32) -> Quad {
        let (iw, ih) = (self.size.0 as f32, self.size.1 as f32);
        let (mut s0, mut s1) = (cell.x / iw, (cell.x + cell.w) / iw);
        let (mut x0, mut x1) = (x0, x1);
        // keep the winding (back faces are culled): mirror through the texture coords
        if x1 < x0 {
            std::mem::swap(&mut x0, &mut x1);
            std::mem::swap(&mut s0, &mut s1);
        }
        // render-target images are stored bottom-up
        Quad { x0, y0, x1, y1, s0, t0: 1.0 - cell.y / ih, s1, t1: 1.0 - (cell.y + cell.h) / ih }
    }
    /// `cell` 1:1 with its top-left at (x, y)
    pub fn at(&self, cell: Spr, x: f32, y: f32) -> Quad {
        self.quad(cell, x, y, x + cell.w, y + cell.h)
    }
    /// One draw: `color` = cells keep their colours, drawn with `alpha`;
    /// otherwise cells are alpha masks tinted with `col`.
    pub fn draw(&self, c: &mut Cv, quads: Vec<Quad>, color: bool, col: Color) {
        let Some(id) = self.img else { return };
        if quads.is_empty() {
            return;
        }
        let cmd = vec![DrawCommand { image_id: id, quads }];
        let gc = if color {
            GlyphDrawCommands { alpha_glyphs: vec![], color_glyphs: cmd }
        } else {
            GlyphDrawCommands { alpha_glyphs: cmd, color_glyphs: vec![] }
        };
        c.draw_glyph_commands(gc, &Paint::color(col));
    }
}

/// level index for `a` in 0..=amax with `n` levels (cell k holds alpha amax*(k+1)/n);
/// None when it rounds to nothing
pub(super) fn level(a: f32, amax: f32, n: usize) -> Option<usize> {
    let k = (a / amax * n as f32).round() as isize;
    if k <= 0 {
        None
    } else {
        Some((k as usize).min(n) - 1)
    }
}

/// Like util::Cache but sized to a bounding box instead of the whole screen.
#[derive(Default)]
pub(super) struct BoxCache {
    img: Option<ImageId>,
    rect: (i32, i32, u32, u32),
    stale: bool,
}
impl BoxCache {
    pub fn invalidate(&mut self) {
        self.stale = true;
    }
    /// `(x0, y0, x1, y1)` screen box (rounded out to whole pixels); paint in screen coordinates
    pub fn draw(&mut self, c: &mut Cv, bx: (f32, f32, f32, f32), paint: impl FnOnce(&mut Cv)) {
        let (cw, ch) = (c.width() as i32, c.height() as i32);
        let x0 = (bx.0.floor() as i32).clamp(0, cw);
        let y0 = (bx.1.floor() as i32).clamp(0, ch);
        let x1 = (bx.2.ceil() as i32).clamp(0, cw);
        let y1 = (bx.3.ceil() as i32).clamp(0, ch);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let rect = (x0, y0, (x1 - x0) as u32, (y1 - y0) as u32);
        if self.img.is_none() || self.rect != rect || self.stale {
            if let Some(id) = self.img.take() {
                c.delete_image(id);
            }
            let id = c
                .create_image_empty(rect.2 as usize, rect.3 as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
                .expect("box cache image");
            c.set_render_target(RenderTarget::Image(id));
            c.clear_rect(0, 0, rect.2, rect.3, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
            c.save();
            c.reset_transform();
            c.reset_scissor();
            c.translate(-x0 as f32, -y0 as f32);
            paint(c);
            c.restore();
            c.set_render_target(RenderTarget::Screen);
            self.img = Some(id);
            self.rect = rect;
            self.stale = false;
        }
        let id = self.img.unwrap();
        let (x, y, w, h) = (x0 as f32, y0 as f32, rect.2 as f32, rect.3 as f32);
        let mut p = Path::new();
        p.rect(x, y, w, h);
        let mut pt = Paint::image(id, x, y, w, h, 0.0, 1.0);
        pt.set_anti_alias(false);
        c.fill_path(&p, &pt);
    }
}

/// soft round puff (radial, stops in `stops`, alpha scaled by `k`) filling a d x d cell
pub(super) fn paint_puff(c: &mut Cv, d: f32, stops: &[(f32, f32)], k: f32) {
    let r = d / 2.0;
    let mut p = Path::new();
    p.rect(0.0, 0.0, d, d);
    let st: Vec<(f32, Color)> = stops.iter().map(|&(o, a)| (o, Color::rgbaf(1.0, 1.0, 1.0, a * k))).collect();
    c.fill_path(&p, &Paint::radial_gradient_stops(r, r, 0.0, r, st));
}
