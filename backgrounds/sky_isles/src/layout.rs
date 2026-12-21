//! Where everything is. The camera looks down on the isles from high up (2.5D): tops are
//! ellipses half as tall as wide, things stand upright on them, the cliff shows below the
//! front edge, and under everything is a sea of clouds.
//!
//! Design units: y down, isles within 2560x1440; the screen shows more than that, see `view`.

use super::Env;

pub struct Isle {
    /// centre of the top
    pub x: f32,
    pub y: f32,
    /// half width of the top (half height is `SQUASH` of it), height of the cliff
    pub r: f32,
    pub depth: f32,
}
const fn isle(x: f32, y: f32, r: f32, depth: f32) -> Isle {
    Isle { x, y, r, depth }
}
/// a circle on the ground looks this much flatter
pub const SQUASH: f32 = 0.52;
pub const N: usize = 15;
/// 0 main, 1 left, 2 right, 3 upper right, 4 upper left, 5 lower left, 6 lower right, 7..13 islets with only trees,
/// 14 windmill.
/// They float at different heights: long and short cliffs, bridges that climb.
pub const ISLES: [Isle; N] = [
    isle(1270.0, 690.0, 430.0, 200.0),
    isle(400.0, 640.0, 250.0, 90.0),
    isle(2150.0, 510.0, 270.0, 190.0),
    isle(1730.0, 220.0, 190.0, 85.0),
    isle(780.0, 210.0, 205.0, 130.0),
    isle(560.0, 1120.0, 190.0, 75.0),
    isle(1980.0, 1130.0, 210.0, 150.0),
    isle(1250.0, 105.0, 72.0, 60.0),
    isle(125.0, 265.0, 92.0, 120.0),
    isle(2430.0, 215.0, 88.0, 70.0),
    isle(120.0, 985.0, 78.0, 85.0),
    isle(2455.0, 965.0, 95.0, 130.0),
    isle(890.0, 1330.0, 80.0, 55.0),
    isle(1650.0, 1370.0, 66.0, 95.0),
    isle(2560.0, 1330.0, 195.0, 100.0),
];

/// `env.t` starts over every 4 h: motion must close its loop by then, or it jumps.
pub const WRAP: f32 = 14400.0;
/// The angular speed next to `w` that makes whole turns per `WRAP`.
pub fn turn(w: f32) -> f32 {
    let one = std::f32::consts::TAU / WRAP;
    (w / one).round() * one
}
/// Endless repeat about every `period` s: which round this is (same again after `WRAP`) and how far in, 0..1.
pub fn cycle(t: f32, period: f32, off: f32) -> (u32, f32) {
    let n = (WRAP / period).round();
    let ph = t * (n / WRAP) + off;
    (ph.floor().rem_euclid(n) as u32, ph - ph.floor())
}

/// Vertical float of an isle at time `t`: add it to the y of everything standing on it.
pub fn bob(i: usize, t: f32) -> f32 {
    let k = i as f32;
    (4.0 + (k * 1.7) % 3.5) * (t * turn(0.32 + 0.02 * k) + k * 1.9).sin()
}

/// Point on an isle's top at rest. The shore is at about length 1: see `rim`.
/// `u` -1 left .. 1 right, `v` -1 back .. 1 front.
pub fn surf(i: usize, u: f32, v: f32) -> (f32, f32) {
    let a = &ISLES[i];
    (a.x + u * a.r, a.y + v * a.r * SQUASH)
}

/// Shore of an isle in the direction `ang` (0 right, PI/2 front, PI left), as (u, v).
pub fn rim(i: usize, ang: f32) -> (f32, f32) {
    let p = i as f32 * 2.3;
    let k = 1.0 + 0.045 * (3.0 * ang + p).sin() + 0.03 * (5.0 * ang + 1.7 * p).sin() + 0.015 * (9.0 * ang + p).sin();
    (k * ang.cos(), k * ang.sin())
}

/// Rope bridge from the shore of isle `a` at angle `out` to the shore of isle `b` at angle `land`.
pub struct Link {
    pub a: usize,
    pub b: usize,
    pub out: f32,
    pub land: f32,
}
const fn link(a: usize, b: usize, out: f32, land: f32) -> Link {
    Link { a, b, out, land }
}
/// Only the isles around the main one are joined; 2, 4 and the islets float free.
pub const BRIDGES: [Link; 4] = [link(1, 0, 0.15, 3.05), link(0, 3, -0.95, 2.3), link(0, 5, 2.4, -0.7), link(0, 6, 0.75, -2.4)];

/// The two ends of a bridge on their shores at time `t`.
pub fn bridge_ends(b: usize, t: f32) -> ((f32, f32), (f32, f32)) {
    let l = &BRIDGES[b];
    let end = |i: usize, ang: f32| {
        let (u, v) = rim(i, ang);
        let (x, y) = surf(i, u * 0.95, v * 0.95);
        (x, y + bob(i, t))
    };
    (end(l.a, l.out), end(l.b, l.land))
}

pub struct River {
    pub isle: usize,
    /// half width at the spring and at the shore, design units
    pub w: (f32, f32),
    /// u, v of the curve from the spring; it ends on the shore at angle `end`
    pub pts: &'static [(f32, f32)],
    pub end: f32,
    /// its waterfall drops this far through open air, then is mist: never onto another isle
    pub drop: f32,
}
/// Isles 0, 4, 1, 5. Art copy: `RIVERS` in common.py.
pub const RIVERS: [River; 4] = [
    River { isle: 0, w: (10.0, 28.0), pts: &[(0.02, -0.62), (0.1, -0.35), (-0.02, 0.0), (0.04, 0.4)], end: 1.3, drop: 320.0 },
    River { isle: 4, w: (7.0, 12.0), pts: &[(-0.28, -0.12), (-0.34, 0.2), (-0.18, 0.5)], end: 1.7, drop: 320.0 },
    River { isle: 1, w: (10.0, 14.0), pts: &[(-0.34, -0.2), (-0.3, 0.2), (-0.46, 0.5)], end: 2.2, drop: 380.0 },
    River { isle: 5, w: (9.0, 13.0), pts: &[(-0.1, -0.62), (-0.26, -0.3), (-0.32, 0.2)], end: 2.0, drop: 230.0 },
];
/// Lake: isle, centre u, v, half width in u and v. River 2 flows out of it.
pub const LAKE: (usize, f32, f32, f32, f32) = (1, -0.34, -0.26, 0.4, 0.34);
/// Point (u, v) on river `n`, `k` 0 (spring) .. 1 (shore).
pub fn river(n: usize, k: f32) -> (f32, f32) {
    let r = &RIVERS[n];
    let m = r.pts.len();
    let p = |j: usize| if j < m { r.pts[j] } else { rim(r.isle, r.end) };
    let j = ((k * m as f32) as usize).min(m - 1);
    let t = k * m as f32 - j as f32;
    let (a, b, c, d) = (p(j.saturating_sub(1)), p(j), p(j + 1), p(j + 2));
    let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
    (f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1))
}
pub fn river_w(n: usize, k: f32) -> f32 {
    RIVERS[n].w.0 + (RIVERS[n].w.1 - RIVERS[n].w.0) * k
}
/// Waterfall of river `n` at time `t`: top and bottom point.
pub fn fall(n: usize, t: f32) -> ((f32, f32), (f32, f32)) {
    let r = &RIVERS[n];
    let (u, v) = rim(r.isle, r.end);
    let (x, y) = surf(r.isle, u, v);
    let y = y + bob(r.isle, t);
    ((x, y), (x, y + r.drop))
}

/// 0 by day .. 1 by night
pub fn night(hour: f32) -> f32 {
    let up = ((hour - 5.0) / 2.5).clamp(0.0, 1.0);
    let down = ((hour - 18.0) / 2.5).clamp(0.0, 1.0);
    let k = 1.0 - up + down;
    k * k * (3.0 - 2.0 * k)
}

/// How much of the world shows: below 1 = farther away.
pub const ZOOM: f32 = 0.8;
/// Visible world: left, top, right, bottom in design units (-320, -180, 2880, 1620 at 16:9; wider screens see more).
pub fn view(env: &Env) -> (f32, f32, f32, f32) {
    let (w, h) = (env.w / env.s / 2.0 / ZOOM, 720.0 / ZOOM);
    (1280.0 - w, 720.0 - h, 1280.0 + w, 720.0 + h)
}
/// The far galaxy that keeps the isles in the air: centre x, y. Below the main isle.
pub const ORB: (f32, f32) = (1230.0, 1440.0);
