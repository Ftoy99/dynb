//! Clouds (a sea far below, medium ones, a few thin ones over the corners) and the sky whale.

use super::{gfx::*, layout::*, util::Rng, Env, Layer};

/// Clouds drift along a loop this long, so they only wrap far off screen. 4 h = 14400 s is the
/// scene's time wrap: a speed of `k * SPAN / 14400`, k whole, brings a cloud back to the same place.
const SPAN: f32 = 5760.0;
const X0: f32 = -1450.0;
const V: f32 = SPAN / 14400.0;

fn wrap(x: f32) -> f32 {
    X0 + (x - X0).rem_euclid(SPAN)
}

struct Cloud {
    shape: usize,
    x: f32,
    y: f32,
    /// speed in units of `V`
    k: f32,
    z: f32,
    sx: f32,
    sy: f32,
    a: f32,
}

pub struct Clouds {
    shapes: Vec<&'static Spr>,
    list: Vec<Cloud>,
    whale: &'static Spr,
}
impl Default for Clouds {
    fn default() -> Self {
        let mut r = Rng::new(7);
        let mut list = vec![];
        let mut add = |r: &mut Rng, n: usize, shapes: &[usize], y: (f32, f32), k: f32, sc: (f32, f32), a: f32, zb: f32| {
            for _ in 0..n {
                let y = y.0 + (y.1 - y.0) * r.next();
                let s = sc.0 + (sc.1 - sc.0) * r.next();
                let flip = if r.next() < 0.5 { -1.0 } else { 1.0 };
                list.push(Cloud { shape: shapes[(r.next() * shapes.len() as f32) as usize % shapes.len()], x: X0 + SPAN * r.next(), y, k: (k * (0.8 + 0.4 * r.next())).round(), z: zb + y, sx: flip * s, sy: s * (0.85 + 0.3 * r.next()), a });
            }
        };
        // sea far below: big, pale, slow (kept above the galaxy)
        add(&mut r, 11, &[0, 1, 2], (200.0, 1150.0), 12.0, (1.5, 2.3), 0.8, z::BELOW);
        add(&mut r, 7, &[2, 3, 4, 5, 6], (150.0, 1150.0), 26.0, (0.9, 1.2), 0.92, -3e5);
        // the free sky above the isles
        add(&mut r, 12, &[2, 3, 4, 5], (-130.0, 20.0), 20.0, (0.8, 1.1), 1.0, -3e5);
        // over the corners and the lower edge: thin, half see-through
        add(&mut r, 1, &[1], (-120.0, -40.0), 44.0, (1.3, 1.5), 0.5, z::OVER);
        add(&mut r, 1, &[0], (1500.0, 1560.0), 44.0, (1.2, 1.4), 0.4, z::OVER);
        add(&mut r, 2, &[6, 7], (1590.0, 1620.0), 50.0, (1.0, 1.3), 0.5, z::OVER);
        // thin ones drift in front of the far galaxy
        add(&mut r, 3, &[3, 4, 6], (1440.0, 1510.0), 16.0, (0.6, 0.85), 0.75, z::BELOW);
        Clouds { shapes: frames("cloud_"), list, whale: get("whale") }
    }
}

/// Whale: crosses every `WHALE_EVERY` s, the first time at 10 s, alternating direction.
const WHALE_EVERY: f32 = 300.0;
const WHALE_TIME: f32 = 170.0;

impl Layer for Clouds {
    fn push(&self, env: &Env, out: &mut Out) {
        let t = env.t;
        let shape = |i: usize| self.shapes[i.min(self.shapes.len() - 1)];
        for c in &self.list {
            let mut a = at(wrap(c.x + V * c.k * t), c.y, c.z);
            (a.sx, a.sy, a.col[3]) = (c.sx, c.sy, c.a);
            out.sprite(shape(c.shape), a);
        }
        let u = (t - 10.0).rem_euclid(WHALE_EVERY);
        if u < WHALE_TIME {
            let (l, _, r, _) = view(env);
            let n = ((t - 10.0) / WHALE_EVERY).floor() as i32;
            let (s, ph) = (u / WHALE_TIME, n as f32 * 1.7);
            let (x0, x1) = (l - 300.0, r + 300.0);
            let path = |s: f32| (x0 + (x1 - x0) * s, 800.0 + 170.0 * (s * 4.7 + ph).sin());
            let (p, q) = (path(s), path(s + 0.01));
            let dir = if n % 2 == 0 { 1.0 } else { -1.0 };
            let x = if dir > 0.0 { p.0 } else { x0 + x1 - p.0 };
            let (vx, vy) = ((q.0 - p.0) * dir, q.1 - p.1);
            let mut a = at(x, p.1 + 4.0 * (t * turn(0.4)).sin(), -3.6e5);
            (a.sx, a.rot) = (dir, 0.5 * vy.atan2(vx) * dir);
            // a slow wave runs to the tail and grows on the way
            out.bent(self.whale, a, 32, |u| 34.0 * (1.0 - u).powi(2) * (t * turn(1.1) + u * 2.2).sin());
        }
    }
}
