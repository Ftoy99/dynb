//! Moving things fixed on isles 0, 3, 4: waterwheel, smoke, flags, sparkles, petals, snow.
//! Site numbers (offsets from the isle centre at rest) are printed by art/isles_a.py.

use super::{gfx::*, layout::*, Env, Layer};
use std::sync::OnceLock;

/// isle, dx, dy of chimney tops
const SMOKE: &[(usize, f32, f32)] = &[(0, -297.2, -150.7), (0, -134.9, -138.0), (0, -314.5, -4.6), (0, -76.1, 38.2), (0, 137.6, -203.3), (0, 374.7, -69.8), (0, 336.6, -7.4), (0, 302.0, -220.6), (0, -188.7, -287.8), (0, -239.6, -219.6), (0, -19.6, -119.4), (4, 72.2, -50.3)];
/// isle, dx, dy of the flag pole top, cloth colour
const FLAGS: &[(usize, f32, f32, Rgba)] = &[(0, 172.0, -1.3, [0.92, 0.35, 0.33, 1.0])];
/// isle, dx, dy of the wheel axle's ground point
const WHEEL: (usize, f32, f32) = (0, 10.6, -33.0);
/// isle, dx, dy of a blue crown centre, radius
const TREES: &[(usize, f32, f32, f32)] = &[(0, 103.1, -260.1, 40.0), (0, 257.3, -130.0, 43.0), (0, -240.4, 58.7, 32.0), (0, 68.5, 12.2, 25.0), (3, -131.5, -69.9, 38.0), (4, 66.2, -7.7, 37.0), (4, -148.7, -88.8, 32.0), (8, 18.4, -100.5, 43.0), (2, -200.0, -24.0, 28.0), (2, 146.0, -8.0, 42.0), (2, -28.0, -240.0, 18.0), (5, 46.0, -86.0, 36.0), (6, 69.0, -46.0, 32.0), (6, -98.0, 24.0, 24.0), (12, -10.0, -30.0, 30.0), (14, 52.0, -156.0, 28.0), (1, 5.9, -30.6, 34.0), (1, 119.4, -17.6, 24.0), (1, 173.5, -106.2, 28.0)];

fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    (x & 0xFF_FFFF) as f32 / 16_777_216.0
}

static SPARK: OnceLock<&'static Spr> = OnceLock::new();

/// Twinkling four-point stars over a round crown at (x, y) of radius r: 5 at a time, each with its own rhythm
/// (in, peak, out, a slight turn), a tiny glow, and one speck of glitter falling slowly.
pub fn sparkle(out: &mut Out, x: f32, y: f32, r: f32, seed: u32, t: f32) {
    let spark = SPARK.get_or_init(|| get("spark_0"));
    let z = z::STAND + 1e4 + y;
    for k in 0..5u32 {
        let id = seed.wrapping_mul(64).wrapping_add(k);
        let (cyc, f) = cycle(t, 1.4 + 2.2 * hash(id), hash(id ^ 0x55));
        let a = (f * std::f32::consts::PI).sin().powi(2);
        let n = id.wrapping_mul(31).wrapping_add(cyc);
        let (ang, d) = (hash(n) * std::f32::consts::TAU, hash(n ^ 0x77).sqrt() * r * 0.9);
        let (px, py) = (x + d * ang.cos(), y + d * ang.sin() * 0.85);
        let s = (7.0 + r * 0.14) * (0.45 + 0.55 * a);
        let mut st = at(px, py, z);
        st.sx = s / 10.0;
        st.sy = s / 10.0;
        st.rot = f * 0.9 - 0.45;
        st.col = [0.85, 1.0, 1.0, 0.95 * a];
        out.sprite(spark, st);
        out.glow(px, py, s * 1.6, [0.35 * a, 0.6 * a, 0.7 * a, 1.0]);
    }
    // glitter: starts on the crown, sinks and fades
    let id = seed.wrapping_mul(977).wrapping_add(3);
    let (cyc, f) = cycle(t, 4.5, hash(id));
    let n = id.wrapping_add(cyc.wrapping_mul(13));
    let gx = x + (hash(n) - 0.5) * r * 1.5 + (f * 6.0 + hash(n ^ 9) * 6.0).sin() * 3.0;
    let gy = y + r * 0.3 + f * r * 1.1;
    let mut st = at(gx, gy, z);
    st.sx = 0.4;
    st.sy = 0.4;
    st.rot = f * 3.0;
    st.col = [0.85, 1.0, 1.0, 0.8 * (f * std::f32::consts::PI).sin()];
    out.sprite(spark, st);
}

pub struct Village {
    wheel: Vec<&'static Spr>,
    smoke: Vec<&'static Spr>,
    flag: Vec<&'static Spr>,
}
impl Default for Village {
    fn default() -> Self {
        SPARK.get_or_init(|| get("spark_0"));
        Village { wheel: frames("wheel_"), smoke: frames("smoke_"), flag: frames("flag_") }
    }
}
fn origin(i: usize, t: f32) -> (f32, f32) {
    (ISLES[i].x, ISLES[i].y + bob(i, t))
}
impl Layer for Village {
    fn push(&self, env: &Env, out: &mut Out) {
        let (t, wind) = (env.t, env.wind);
        let dark = night(env.hour);
        let pi = std::f32::consts::PI;
        // waterwheel: 12 frames over one spoke step, 3 s per step
        let (i, dx, dy) = WHEEL;
        let (ox, oy) = origin(i, t);
        let f = ((t / 3.0).fract() * self.wheel.len() as f32) as usize % self.wheel.len();
        out.sprite(self.wheel[f], at(ox + dx, oy + dy, z::STAND + oy + dy + 6.0));
        // chimney smoke
        for (n, &(i, dx, dy)) in SMOKE.iter().enumerate() {
            let (ox, oy) = origin(i, t);
            for p in 0..4u32 {
                let (c, f) = cycle(t, 6.0, p as f32 / 4.0 + hash(n as u32 * 7 + 1));
                let k = c.wrapping_add(p * 5 + n as u32 * 11);
                let x = ox + dx + 2.0 + f * (14.0 + 30.0 * wind) + (f * 5.0 + hash(k) * 6.0).sin() * 3.0;
                let y = oy + dy - f * 46.0;
                let s = 0.35 + f * 0.8;
                let mut a = at(x, y, z::STAND + 1e4 + oy + dy);
                a.sx = s;
                a.sy = s;
                let c = 1.0 - 0.45 * dark;
                a.col = [c, c, c + 0.05 * dark, (f * 6.0).min(1.0) * (1.0 - f) * 0.7];
                out.sprite(self.smoke[k as usize % self.smoke.len()], a);
            }
        }
        // flags: cloth frames, tinted
        for (n, &(i, dx, dy, col)) in FLAGS.iter().enumerate() {
            let (ox, oy) = origin(i, t);
            let fr = ((t * 3.5 + n as f32 * 3.0) as usize) % self.flag.len();
            let mut a = at(ox + dx, oy + dy + 9.0, z::STAND + 1e4 + oy + dy);
            a.col = col;
            out.sprite(self.flag[fr], a);
        }
        // blue magic trees
        for (n, &(i, dx, dy, r)) in TREES.iter().enumerate() {
            let (ox, oy) = origin(i, t);
            sparkle(out, ox + dx, oy + dy, r, n as u32 + 1, t);
            if dark > 0.01 {
                out.glow(ox + dx, oy + dy, r * 1.7, [0.1 * dark, 0.28 * dark, 0.5 * dark, 1.0]);
            }
        }
        // petals leave isle 3, drifting down-right; a little snow falls on isle 4
        let (ox, oy) = origin(3, t);
        for n in 0..14u32 {
            let (c, f) = cycle(t, 14.0 + 6.0 * hash(n), hash(n ^ 0x31));
            let k = n.wrapping_mul(17).wrapping_add(c);
            let x = ox + (hash(k) - 0.5) * 280.0 + f * (160.0 + 220.0 * wind);
            let y = oy - 40.0 + hash(k ^ 5) * 60.0 + f * 190.0 + (f * 9.0 + n as f32).sin() * 10.0;
            let a = (f * pi).sin().min(0.9);
            let d = (f * 7.0 + n as f32).sin() * 3.0;
            let col = [1.0, 0.78, 0.86, a];
            out.strip(z::STAND + 1e4 + oy, Kind::Band, &[(x - 3.0, y - d * 0.4, 1.8, col), (x + 3.0, y + d * 0.4, 1.8, col)]);
        }
        let (ox, oy) = origin(4, t);
        for n in 0..36u32 {
            let (c, f) = cycle(t, 9.0 + 5.0 * hash(n), hash(n ^ 0x61));
            let k = n.wrapping_mul(23).wrapping_add(c);
            let x = ox + (hash(k) - 0.5) * 340.0 + f * 40.0 * (0.5 + wind) + (f * 11.0 + n as f32).sin() * 5.0;
            let y = oy - 230.0 + f * 330.0;
            let col = [1.0, 1.0, 1.0, (f * pi).sin().min(0.85)];
            out.strip(z::STAND + 1e4 + oy, Kind::Band, &[(x, y - 1.0, 1.3, col), (x, y + 1.0, 1.3, col)]);
        }
    }
}
