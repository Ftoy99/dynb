//! Balloons, planes, koi. Everything is a pure function of `env.t`, so
//! loops use periods that divide the 4 h wrap of `t`.

use super::{gfx::*, layout::*, util::Rng, Env, Layer};
use std::f32::consts::TAU;

/// radians per second of something that repeats `n` times in 4 h
fn w(n: f32) -> f32 {
    TAU * n / 14400.0
}

/// Balloon lanes: each lane runs 300 s cycles; in a cycle it sometimes sends one balloon across
/// with its own random start, speed, height, size, colour and direction.
const LANES: usize = 5;
const CYCLE: f32 = 300.0;
struct Pass {
    spr: usize,
    x: f32,
    y: f32,
    scale: f32,
    behind: bool,
    k: f32,
}
fn balloon_pass(lane: usize, t: f32, l: f32, r: f32) -> Option<Pass> {
    let c = (t / CYCLE).floor();
    let mut rng = Rng::new((c as u32).wrapping_mul(131).wrapping_add(lane as u32 * 7919 + 5));
    let (idle, dur, spr, y, scale, behind, left) = (rng.next(), 150.0 + rng.next() * 150.0, (rng.next() * 5.0) as usize, rng.next(), 0.8 + rng.next() * 0.55, rng.next() < 0.65, rng.next() < 0.5);
    let start = rng.next() * (CYCLE - dur);
    let f = (t - c * CYCLE - start) / dur;
    if idle < 0.35 || !(0.0..1.0).contains(&f) {
        return None;
    }
    let (l, r) = (l - 170.0, r + 170.0);
    let x = if left { r - f * (r - l) } else { l + f * (r - l) };
    let k = lane as f32 + c;
    // heights from the top sky down to just above the magic ball
    let base = -120.0 + y * 1280.0;
    Some(Pass { spr: spr.min(4), x, y: base + 26.0 * (t * w(13.0 + k % 7.0) + k * 2.0).sin() + 9.0 * (t * w(41.0) + k).sin(), scale, behind, k })
}

struct Fish {
    frames: Vec<&'static Spr>,
    school: usize,
    /// place in the school: how far behind the leader, in radians of path
    lag: f32,
    over: bool,
    scale: f32,
    /// swim cycle seconds
    beat: f32,
}

pub struct Air {
    balloons: Vec<&'static Spr>,
    fish: Vec<Fish>,
    planes: Vec<&'static Spr>,
    puffs: Vec<&'static Spr>,
    parcel: &'static Spr,
}

/// A school's closed curve through the sky: wide figure-eights that weave between the isles.
fn path(school: usize, th: f32) -> (f32, f32) {
    match school {
        0 => (1280.0 + 1250.0 * (th + 0.3).sin(), 720.0 + 600.0 * (2.0 * th + 0.4).sin()),
        _ => (1280.0 + 1150.0 * (2.0 * th + 1.0).sin(), 700.0 + 640.0 * (3.0 * th).sin() * (th * 0.5).cos().abs().max(0.35)),
    }
}
/// where fish `f` is at time `t`, and its heading
fn fish_at(f: &Fish, t: f32, k: f32) -> (f32, f32, f32) {
    let th = |t: f32| t * w(if f.school == 0 { 130.0 } else { 150.0 }) - f.lag;
    let (x, y) = path(f.school, th(t));
    let (x1, y1) = path(f.school, th(t) + 0.01);
    let h = (y1 - y).atan2(x1 - x);
    let off = 38.0 * (t * w(70.0 + 9.0 * k) + k * 2.0).sin();
    (x - h.sin() * off, y + h.cos() * off, h)
}
impl Default for Air {
    fn default() -> Self {
        // (frames, school, lag, over, scale, beat)
        let f = [
            ("koi_a", 0, 0.0, true, 1.0, 1.0),
            ("koi_a", 0, 0.3, true, 0.85, 0.8),
            ("koi_a", 0, 0.66, true, 0.95, 1.2),
            ("koi_a", 1, 0.0, false, 1.0, 1.25),
            ("koi_a", 1, 0.3, false, 0.8, 1.0),
            ("koi_a", 1, 0.7, false, 0.9, 0.8),
        ];
        let fish = f.map(|(n, school, lag, over, scale, beat)| {
            let mut frames = frames(n);
            frames.sort_by_key(|s| s.name);
            Fish { frames, school, lag, over, scale, beat }
        });
        let mut planes: Vec<_> = frames("plane_r").into_iter().chain(frames("plane_y")).collect();
        planes.sort_by_key(|s| s.name);
        Air { fish: fish.into(), planes, puffs: (0..4).map(|n| get(&format!("puff_{n}"))).collect(), parcel: get("plane_parcel"), balloons: (0..5).map(|n| get(&format!("balloon_{n}"))).collect() }
    }
}
impl Layer for Air {
    fn push(&self, env: &Env, out: &mut Out) {
        let t = env.t;
        let (l, _, r, _) = view(env);
        let dark = night(env.hour);
        self.fish(env, out, dark);
        self.plane(env, out, dark);
        for lane in 0..LANES {
            let Some(b) = balloon_pass(lane, t, l, r) else { continue };
            let (x, y, k) = (b.x, b.y, b.k);
            let swing = 0.045 * (t * w(1100.0 + 90.0 * (k % 5.0)) + k).sin();
            let z = if b.behind { -3e5 + y } else { z::OVER + y };
            let mut a = at(x, y, z);
            a.sx = b.scale;
            a.sy = b.scale;
            a.rot = swing;
            out.sprite(self.balloons[b.spr], a);
            if dark > 0.01 {
                let pulse = 0.75 + 0.25 * (t * w(900.0 + 70.0 * (k % 5.0)) + k * 1.3).sin();
                let s = b.scale;
                out.glow(x, y, 120.0 * s, [0.5 * pulse * dark, 0.32 * pulse * dark, 0.16 * pulse * dark, 1.0]);
                out.glow(x - swing * 60.0, y + 52.0 * s, 34.0 * s, [0.9 * pulse * dark, 0.55 * pulse * dark, 0.2 * pulse * dark, 1.0]);
            }
        }
    }
}

impl Air {
    fn fish(&self, env: &Env, out: &mut Out, dark: f32) {
        let t = env.t;
        for (i, f) in self.fish.iter().enumerate() {
            let k = i as f32;
            let (x, y, h) = fish_at(f, t, k);
            let n = f.frames.len();
            // 14400 / beat is a whole number for the beats used here, so the loop closes at the wrap
            let c = ((t / f.beat + k * 0.37).fract() * n as f32) as usize % n;
            let z = if f.over { z::OVER + y } else { -3e5 + y };
            let mut a = at(x, y, z);
            a.rot = h;
            a.sx = f.scale;
            a.sy = f.scale;
            out.sprite(f.frames[c], a);
            if dark > 0.01 {
                out.glow(x, y, 80.0 * f.scale, [0.16 * dark, 0.2 * dark, 0.3 * dark, 1.0]);
            }
        }
    }
}

/// The plane that flies at time `t`, if any: x, y, dx, dy per second, right to left?, cycle number.
fn flight(t: f32, view: (f32, f32, f32, f32)) -> Option<(f32, f32, f32, f32, bool, u32)> {
    const CYCLE: f32 = 100.0;
    let c = (t / CYCLE).floor();
    let f = (t - c * CYCLE) / (CYCLE * 0.72);
    if !(0.0..1.0).contains(&f) {
        return None;
    }
    let mut rng = Rng::new(c as u32 + 17);
    let (y0, amp, ph) = (60.0 + rng.next() * 900.0, 70.0 + rng.next() * 110.0, rng.next());
    let left = rng.next() < 0.5;
    let (l, r) = (view.0 - 130.0, view.2 + 130.0);
    let sp = (r - l) / (CYCLE * 0.72);
    let x = if left { r - f * (r - l) } else { l + f * (r - l) };
    let a = std::f32::consts::TAU * (f * 1.3 + ph);
    let y = y0 + amp * a.sin();
    let dy = amp * a.cos() * std::f32::consts::TAU * 1.3 / (CYCLE * 0.72);
    Some((x, y, if left { -sp } else { sp }, dy, left, c as u32))
}

impl Air {
    fn plane(&self, env: &Env, out: &mut Out, dark: f32) {
        let t = env.t;
        let v = view(env);
        let Some((x, y, dx, dy, left, c)) = flight(t, v) else { return };
        // red or yellow plane, 4 propeller frames each
        let n = self.planes.len() / 2;
        let spr = self.planes[(c as usize % 2) * n + (t * 20.0) as usize % n];
        let mut a = at(x, y, z::OVER + y);
        let h = dy.atan2(dx);
        // side picture: it only tips its nose with the path
        a.rot = if left { -(dy.atan2(-dx)) } else { h } * 0.7;
        a.sx = if left { -1.0 } else { 1.0 };
        out.sprite(spr, a);
        // little clay clouds pop out of the tail, stay where they were born, swell and shrink away
        const STEP: f32 = 0.45;
        for i in 0..14 {
            let n = (t / STEP).floor() - i as f32;
            let f = (t - n * STEP) / (14.0 * STEP);
            let Some((px, py, ..)) = flight(n * STEP, v) else { break };
            let k = (n as i32).rem_euclid(997) as f32;
            let mut a = at(px - dx.signum() * 66.0, py + 4.0 + 5.0 * (k * 2.4).sin() - 14.0 * f, z::OVER + y - 1.0 - f);
            let s = (1.0 + 0.15 * (k * 1.7).sin()) * (0.3 + f * 3.5).min(1.0) * (f * 14.0).min(1.0) * (1.0 - f * f);
            (a.sx, a.sy, a.rot) = (s, s, 0.25 * (k * 1.3).sin());
            out.sprite(self.puffs[k as usize % 4], a);
        }
        if dark > 0.01 {
            out.glow(x, y, 50.0, [0.12 * dark, 0.12 * dark, 0.16 * dark, 1.0]);
        }
        // every third plane drops a parcel on a parachute towards an isle
        if c % 3 == 0 {
            let tg = [3usize, 5, 6, 1, 4][(c / 3) as usize % 5];
            let t0 = (t / 100.0).floor() * 100.0 + 100.0 * 0.72 * 0.4;
            let age = t - t0;
            if (0.0..26.0).contains(&age) {
                if let Some((sx, sy, ..)) = flight(t0, v) {
                    let k = age / 26.0;
                    let e = k * k * (3.0 - 2.0 * k);
                    let (tx, ty) = (ISLES[tg].x + 20.0, ISLES[tg].y - 20.0 + bob(tg, t));
                    let (px, py) = (sx + (tx - sx) * e + 18.0 * (age * 0.9).sin(), sy + (ty - sy) * e);
                    let mut a = at(px, py, z::OVER + py);
                    a.rot = 0.08 * (age * 0.9).cos();
                    a.col[3] = (1.0 - k) * 6.0f32.min(1.0).min((1.0 - k) * 8.0).min(age);
                    out.sprite(self.parcel, a);
                }
            }
        }
    }
}
