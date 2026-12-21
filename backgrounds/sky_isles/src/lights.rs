//! Night show: paper lanterns rising from the main isle, fireflies, soft light pools.

use super::{gfx::*, layout::*, util::Rng, Env, Layer};

const LANTERNS: usize = 9;
/// Periods that divide 4 h, so the loop is seamless at the time wrap.
const PERIODS: [f32; 6] = [60.0, 72.0, 80.0, 90.0, 96.0, 120.0];
const FLY_ISLES: [usize; 3] = [1, 5, 3];
const FLIES: usize = 7;

struct Lantern {
    u: f32,
    v: f32,
    period: f32,
    off: f32,
    spr: usize,
}
struct Fly {
    isle: usize,
    r: [f32; 4],
    f: [f32; 3],
    p: [f32; 3],
}

pub struct Lights {
    lanterns: Vec<Lantern>,
    flies: Vec<Fly>,
    spr: Vec<&'static Spr>,
}
impl Default for Lights {
    fn default() -> Self {
        let mut r = Rng::new(11);
        let lanterns = (0..LANTERNS)
            .map(|i| {
                let period = PERIODS[i % PERIODS.len()];
                Lantern { u: r.next() * 1.2 - 0.6, v: r.next() * 0.8 - 0.4, period, off: r.next() * period, spr: i % 2 }
            })
            .collect();
        let flies = FLY_ISLES
            .iter()
            .flat_map(|&isle| (0..FLIES).map(move |_| isle))
            .map(|isle| Fly {
                isle,
                r: [r.next() * 1.4 - 0.7, r.next() * 1.2 - 0.6, 0.5 + 0.5 * r.next(), 12.0 + 22.0 * r.next()],
                f: [0.2 + 0.2 * r.next(), 0.25 + 0.2 * r.next(), 0.6 + 0.8 * r.next()],
                p: [r.next() * 6.3, r.next() * 6.3, r.next() * 6.3],
            })
            .collect();
        Lights { lanterns, flies, spr: vec![get("lantern_0"), get("lantern_1")] }
    }
}

impl Layer for Lights {
    fn push(&self, env: &Env, out: &mut Out) {
        let n = night(env.hour);
        if n < 0.01 {
            return;
        }
        let t = env.t;
        for l in &self.lanterns {
            let s = ((t + l.off) / l.period).fract();
            let (x0, y0) = surf(0, l.u, l.v);
            let x = x0 + 40.0 * (s * 5.0 + l.off).sin() + 90.0 * s;
            let y = y0 + bob(0, t) - 30.0 - 900.0 * s;
            let a = n * (s * 8.0).min(1.0) * ((1.0 - s) * 3.0).min(1.0);
            let mut p = at(x, y, z::OVER - 1000.0);
            p.col[3] = a;
            out.sprite(self.spr[l.spr], p);
            out.glow(x, y, 46.0, [1.0, 0.68, 0.3, 0.55 * a]);
        }
        for f in &self.flies {
            let i = f.isle;
            let (cx, cy) = surf(i, 0.0, 0.0);
            let k = |j: usize| (t * turn(f.f[j]) + f.p[j]).sin();
            let (u, v) = (f.r[0] + 0.25 * k(0), f.r[1] + 0.25 * k(1));
            let x = cx + u * ISLES[i].r * 0.8;
            let y = cy + v * ISLES[i].r * SQUASH * 0.8 - f.r[3] + 6.0 * k(2) + bob(i, t);
            let b = (k(2) * 0.5 + 0.5).powi(3);
            out.glow(x, y, 15.0, [0.85, 1.0, 0.4, 0.9 * b * n]);
        }
        // pools on the ground: ellipses, warm on the village, cool on the grove
        for (i, u, v, rr, c) in [(0, -0.35, 0.1, 150.0, [1.0, 0.7, 0.35]), (0, 0.4, 0.15, 150.0, [1.0, 0.7, 0.35]), (5, 0.0, 0.0, 110.0, [0.5, 0.8, 1.0]), (3, 0.0, 0.0, 100.0, [1.0, 0.6, 0.8])] {
            let (x, y) = surf(i, u, v);
            let y = y + bob(i, t);
            let e = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
            out.quad(z::GLOW, Kind::Glow, e.map(|e| [x + e[0] * rr, y + e[1] * rr * SQUASH]), e, [c[0], c[1], c[2], 0.22 * n]);
        }
    }
}
