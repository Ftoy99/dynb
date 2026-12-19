//! Rope bridges, the river, waterfalls, lake ripples.

use super::{gfx::*, layout::*, Env, Layer};

pub struct Links {
    post: &'static Spr,
    /// points of each river at rest: x, y, half width
    rivers: [[(f32, f32, f32); 31]; RIVERS.len()],
}
impl Default for Links {
    fn default() -> Self {
        let rivers = std::array::from_fn(|n| {
            std::array::from_fn(|k| {
                let k = k as f32 / 30.0;
                let (u, v) = river(n, k);
                let (x, y) = surf(RIVERS[n].isle, u, v);
                (x, y + 6.0, river_w(n, k) * 0.9)
            })
        });
        Links { post: get("bridge_post"), rivers }
    }
}
impl Layer for Links {
    fn push(&self, env: &Env, out: &mut Out) {
        let t = env.t;
        for b in 0..BRIDGES.len() {
            let (p, q) = bridge_ends(b, t);
            let len = (q.0 - p.0).hypot(q.1 - p.1);
            let n = ((len / 13.0) as usize).max(2);
            let rope = [0.97, 0.88, 0.70, 1.0];
            // sags in the middle
            let deck = |k: f32| (p.0 + (q.0 - p.0) * k, p.1 + (q.1 - p.1) * k + 0.22 * len * k * (1.0 - k));
            let cross = |k: f32| {
                let (x, y) = deck(k);
                let (x1, y1) = deck(k + 0.01);
                let l = (x1 - x).hypot(y1 - y).max(1e-3);
                let (dx, dy) = ((x1 - x) / l, (y1 - y) / l);
                (x, y, -dy * 12.0, dx * 12.0 * SQUASH + dy.abs() * 1.0)
            };
            // rails sag from post tops; each stretch is sorted by the deck under it
            const STEPS: usize = 24;
            for side in [-1.0f32, 1.0] {
                let pt = |s: usize| {
                    let k = s as f32 / STEPS as f32;
                    let (x, y, ax, ay) = cross(k);
                    let lift = -(15.0 + 20.0 * (2.0 * k - 1.0).powi(2)) + 1.2 * (t * turn(1.3) + k * 7.0).sin() * (k * (1.0 - k) * 4.0);
                    (x + ax * side * 0.95, y + ay * side * 0.95 + lift, 1.7, rope)
                };
                for s0 in (0..STEPS).step_by(3) {
                    let pts: Vec<_> = (s0..=s0 + 3).map(pt).collect();
                    let (_, ym, ..) = cross((s0 as f32 + 1.5) / STEPS as f32);
                    out.strip(z::STAND + ym + side * 8.0, Kind::Band, &pts);
                }
                // hangers from rail to deck edge
                for j in (1..n).step_by(3) {
                    let k = j as f32 / n as f32;
                    let top = pt((k * STEPS as f32).round() as usize);
                    let (x, y, ax, ay) = cross(k);
                    let low = (x + ax * side * 0.95, y + ay * side * 0.95 - 2.0, 0.9, [0.8, 0.62, 0.46, 1.0]);
                    out.strip(z::STAND + y + side * 8.0, Kind::Band, &[(top.0, top.1, 0.9, rope), low]);
                }
            }
            for j in 0..=n {
                let (x, y, ax, ay) = cross(j as f32 / n as f32);
                let tone = if j % 2 == 0 { 1.0 } else { 0.93 };
                let wood = [0.88 * tone, 0.66 * tone, 0.45 * tone, 1.0];
                let at = |o: f32| [(x - ax, y - ay + o, 4.8, wood), (x + ax, y + ay + o, 4.8, wood)];
                let dark = at(3.5).map(|p| (p.0, p.1, p.2, [0.62, 0.42, 0.36, 1.0]));
                // under whatever stands at this y
                out.strip(z::STAND + y - 9.0, Kind::Band, &dark);
                out.strip(z::STAND + y - 8.9, Kind::Band, &at(0.0));
            }
            for (k, side) in [(0.0, -1.0), (0.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                let (x, y, ax, ay) = cross(k);
                let mut a = at(x + ax * side * 0.95, y + ay * side * 0.95 + 2.0, z::STAND + y + side * 8.0);
                (a.sx, a.sy) = (0.85, 0.85);
                out.sprite(self.post, a);
            }
        }
        // calm ripples on the lake
        let (li, lu, lv, lw, lh) = LAKE;
        for r in 0..4 {
            let ph = (t / 7.2 + r as f32 * 0.27).fract();
            let c = (r as f32 * 2.399).sin();
            let d = (r as f32 * 1.7 + 0.6).cos();
            let (x, y) = surf(li, lu + lw * 0.5 * c, lv + lh * 0.5 * d);
            let y = y + bob(li, t);
            let rad = 3.0 + 15.0 * ph;
            let a = 0.55 * (ph * std::f32::consts::PI).sin();
            let ring: Vec<_> = (0..=20)
                .map(|k| {
                    let w = k as f32 / 20.0 * std::f32::consts::TAU;
                    (x + rad * w.cos(), y + rad * SQUASH * w.sin(), 0.9, [1.0, 1.0, 1.0, a])
                })
                .collect();
            out.strip(z::plate(li) + 0.1, Kind::Band, &ring);
        }
        for g in 0..3 {
            let a = (t * turn(0.5) + g as f32 * 2.1).sin().max(0.0).powi(3);
            let (x, y) = surf(li, lu + lw * 0.6 * (g as f32 * 1.9).cos(), lv + lh * 0.6 * (g as f32 * 2.7 + 1.0).sin());
            out.glow(x, y + bob(li, t), 6.0, [0.5 * a, 0.5 * a, 0.5 * a, 0.0]);
        }
        for n in 0..RIVERS.len() {
            let i = RIVERS[n].isle;
            let dy = bob(i, t);
            let pts = self.rivers[n].map(|(x, y, w)| (x, y + dy, w, WHITE));
            out.strip(z::plate(i) + 0.1, Kind::River, &pts);
            let ((x, y0), (_, y1)) = fall(n, t);
            let w = RIVERS[n].w.1;
            let pts: Vec<_> = (0..=20)
                .map(|k| {
                    let k = k as f32 / 20.0;
                    (x, y0 + 2.0 + (y1 - y0) * k, w * (1.05 + 0.6 * k * k), [1.0, 1.0, 1.0, 1.0 - k])
                })
                .collect();
            out.strip(z::plate(i) + 0.2, Kind::Fall, &pts);
            // fine mist hangs where the water thins out, sinks and spreads
            for m in 0..7 {
                let f = m as f32;
                let ph = (t / 6.0 + f / 7.0 + n as f32 * 0.13).fract();
                let (mx, my) = (x + w * (f * 2.4).sin() * (0.5 + 0.9 * ph), y0 + (y1 - y0) * (0.5 + 0.5 * ph));
                let r = w * (0.7 + 0.9 * ph);
                let a = 0.3 * (ph * std::f32::consts::PI).sin() * (1.0 - 0.6 * night(env.hour));
                let q = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
                out.quad(z::plate(i) + 0.3, Kind::Glow, q.map(|c| [mx + c[0] * r, my + c[1] * r]), q, [0.85, 0.95, 1.0, a]);
            }
        }
    }
}
