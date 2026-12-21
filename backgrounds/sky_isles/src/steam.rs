//! Moving things on the steampunk mountain (isle 2): chimney smoke, steam jet, gears, airship, night glow.
//! Offsets are from the isle centre in design units, written by art/steam.py (layout.json).

use super::{
    gfx::*,
    layout::*,
    util::Rng,
    Env, Layer,
};

const ISLE: usize = 2;
/// chimney top x, y; puff period (s), phase, size: each burns at its own rhythm
const CHIMS: [(f32, f32, f32, f32, f32); 5] = [
    (-96.5, -124.4, 2.1, 0.0, 0.8),
    (129.1, -112.4, 2.7, 1.3, 0.7),
    (80.2, -170.8, 1.5, 0.4, 1.1),
    (-51.0, -246.4, 2.4, 2.0, 0.8),
    (-95.0, -314.1, 1.8, 0.9, 1.2),
];
const LIFE: f32 = 7.5;
/// steam jet valve on the boiler
const JET: (f32, f32) = (36.0, -134.0);
/// window / lamp glows: x, y, radius
const WINDOWS: [(f32, f32, f32); 12] = [
    (-120.5, -54.5, 14.0),
    (-87.6, -58.9, 14.0),
    (96.3, -64.1, 14.0),
    (122.3, -60.0, 14.0),
    (-77.3, -62.7, 14.0),
    (-38.7, -62.7, 14.0),
    (15.2, -61.2, 15.0),
    (43.1, -59.7, 15.0),
    (-68.0, -178.4, 14.0),
    (-38.2, -184.9, 14.0),
    (-90.0, 20.7, 14.0),
    (22.0, -228.0, 34.0),
];
const FURNACE: (f32, f32) = (70.9, -48.4);
/// gears set into the front cliff, meshing: x, y, sprite, teeth
const GEARS: [(f32, f32, &str, f32); 2] = [(-30.0, 10.3, "gear_a", 10.0), (21.5, 10.3, "gear_b", 7.0)];
/// ship moored here (centre), and the loop it flies
const DOCK: (f32, f32) = (128.0, -215.0);
const SHIP_PERIOD: f32 = 200.0;
const SHIP_START: f32 = 25.0;
const SHIP_FLIGHT: f32 = 100.0;

pub struct Steam {
    puffs: Vec<&'static Spr>,
    gears: Vec<&'static Spr>,
    ship: &'static Spr,
}
impl Default for Steam {
    fn default() -> Self {
        Steam {
            puffs: (0..4).map(|k| get(&format!("puff_{k}"))).collect(),
            gears: GEARS.iter().map(|g| get(g.2)).collect(),
            ship: get("ship_0"),
        }
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Steam {
    /// one rising puff `age` seconds old, started at (x, y)
    #[allow(clippy::too_many_arguments)]
    fn puff(&self, out: &mut Out, seed: u32, x: f32, y: f32, age: f32, life: f32, size: f32, rise: f32, wind: f32, z: f32) {
        let mut r = Rng::new(seed);
        let s = self.puffs[(r.next() * 4.0) as usize % 4];
        let (mirror, turn, wob) = (if r.next() < 0.5 { -1.0 } else { 1.0 }, r.range(-0.4, 0.4), r.range(0.0, std::f32::consts::TAU));
        let k = age / life;
        let sc = size * 1.25 * (0.3 + 1.2 * smooth(0.0, 1.0, k).sqrt());
        let alpha = smooth(0.0, 0.1, k) * (1.0 - smooth(0.5, 1.0, k)) * 0.92;
        let px = x + wind * 55.0 * age.powf(1.15) + 5.0 * (age * 0.8 + wob).sin();
        let py = y - rise * (1.0 - (-age / (life * 0.45)).exp());
        let grey = 1.0 - 0.14 * k;
        let mut a = at(px, py, z);
        a.sx = sc * mirror;
        a.sy = sc;
        a.rot = turn + 0.2 * k * mirror;
        a.col = [grey, grey * 0.98, 1.0, alpha];
        out.sprite(s, a);
    }
}

impl Layer for Steam {
    fn push(&self, env: &Env, out: &mut Out) {
        let t = env.t;
        let (ox, oy) = (ISLES[ISLE].x, ISLES[ISLE].y + bob(ISLE, t));
        let z = z::STAND + ISLES[ISLE].y + 800.0;
        let wind = env.wind;
        for (c, &(cx, cy, period, phase, size)) in CHIMS.iter().enumerate() {
            // the fire breathes: puffs come thicker or thinner over a minute
            let tt = t - phase;
            let rounds = (WRAP / period).round();
            let period = WRAP / rounds;
            let n0 = (tt / period).floor() as i64;
            for k in 0..(LIFE / period) as i64 + 2 {
                let n = n0 - k;
                let age = tt - n as f32 * period;
                if !(0.0..LIFE).contains(&age) {
                    continue;
                }
                let n = n.rem_euclid(rounds as i64);
                let seed = (c as u32 + 1).wrapping_mul(7919) ^ (n as u32).wrapping_mul(2654435761);
                let mut r = Rng::new(seed ^ 0x55);
                let strength = 0.75 + 0.25 * (n as f32 * 0.37 + c as f32 * 2.0).sin();
                let kick = r.range(-4.0, 4.0);
                self.puff(out, seed, ox + cx + kick, oy + cy, age, LIFE, size * strength, 120.0, wind, z);
            }
        }
        // steam jet: a short hard burst now and then
        let cyc = 12.0;
        let ts = (t + 4.0) % cyc;
        for q in 0..9 {
            let age = ts - q as f32 * 0.16;
            if (0.0..2.2).contains(&age) {
                let n = ((t + 4.0) / cyc).floor() as u32 % 1200;
                self.puff(out, 900 + q + n * 17, ox + JET.0 + age * 14.0, oy + JET.1, age, 2.2, 0.45, 55.0, wind * 0.6, z + 1.0);
            }
        }
        // gears: the pair meshes, each turns against the other
        let w = std::f32::consts::TAU * 210.0 / WRAP; // whole turns per wrap for both gears (10 : 7 teeth)
        let (da, db) = ((GEARS[1].1 - GEARS[0].1), (GEARS[1].0 - GEARS[0].0));
        let th = da.atan2(db);
        let rots = [th + w * t, th + std::f32::consts::PI + std::f32::consts::PI / GEARS[1].3 - w * t * GEARS[0].3 / GEARS[1].3];
        for (i, &(gx, gy, _, _)) in GEARS.iter().enumerate() {
            let mut a = at(ox + gx, oy + gy, z - 300.0);
            a.rot = rots[i];
            out.sprite(self.gears[i], a);
        }
        self.ship(env, out, ox, oy);
        // lit windows, furnace and clock face by night
        let night = night(env.hour);
        if night > 0.02 {
            for &(x, y, r) in &WINDOWS {
                out.glow(ox + x, oy + y, r * 1.5, [1.0, 0.72, 0.35, 0.55 * night]);
            }
            let flick = 0.8 + 0.2 * (t * turn(7.0)).sin() * (t * turn(3.1)).cos();
            out.glow(ox + FURNACE.0, oy + FURNACE.1, 34.0, [1.0, 0.45, 0.15, 0.8 * night * flick]);
        }
    }
}

impl Steam {
    fn ship(&self, env: &Env, out: &mut Out, ox: f32, oy: f32) {
        let t = env.t;
        let ph = (t - SHIP_START).rem_euclid(SHIP_PERIOD);
        let (mut x, mut y, mut sx, mut tilt) = (DOCK.0, DOCK.1 + 2.5 * (t * turn(0.7)).sin(), 1.0, 0.0);
        if ph < SHIP_FLIGHT {
            let s = ph / SHIP_FLIGHT;
            let e = smooth(0.0, 1.0, s);
            let a = std::f32::consts::TAU * e;
            x = DOCK.0 + 190.0 * (1.0 - a.cos());
            y = DOCK.1 - 110.0 * a.sin() + 6.0 * (t * turn(0.6)).sin();
            let base = (a.sin() * 6.0).clamp(-1.0, 1.0);
            let w = smooth(0.93, 1.0, s);
            sx = base * (1.0 - w) + w;
            tilt = 0.06 * a.cos() * sx.signum();
        }
        let mut a = at(ox + x, oy + y, z::OVER - 1000.0);
        a.sx = sx;
        a.rot = tilt;
        out.sprite(self.ship, a);
    }
}
