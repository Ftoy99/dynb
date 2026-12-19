//! The far-away black hole with its galaxy under the isles that holds them up. The picture is the shader
//! (`orb.glsl`); here ribbons of light climb from it to the big isles.

use super::{gfx::*, layout::*, Env, Layer};
use std::f32::consts::TAU;

/// behind every cloud, so they pass in front of it
const Z: f32 = z::BELOW - 10.0;
/// half width of the galaxy in design units
const W: f32 = 165.0;
const Q: [[f32; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];

fn pulse(k: f32, p: f32) -> f32 {
    let d = (k - p) / 0.07;
    (-d * d).exp()
}
fn bez(p: [(f32, f32); 4], k: f32) -> (f32, f32) {
    let m = 1.0 - k;
    let w = [m * m * m, 3.0 * m * m * k, 3.0 * m * k * k, k * k * k];
    (0..4).fold((0.0, 0.0), |s, i| (s.0 + p[i].0 * w[i], s.1 + p[i].1 * w[i]))
}

#[derive(Default)]
pub struct Orb {}
impl Layer for Orb {
    fn push(&self, env: &Env, out: &mut Out) {
        let t = env.t;
        let (cx, cy) = ORB;
        out.quad(Z, Kind::Orb, Q.map(|c| [cx + c[0] * W * 1.35, cy + c[1] * W * 0.8]), Q.map(|c| [c[0] * 1.35, c[1] * 0.8]), WHITE);
        let nt = night(env.hour);
        // the band shader darkens at night; undo it so the light stays light
        let lift = |c: [f32; 3]| [c[0] / (1.0 - 0.58 * nt), c[1] / (1.0 - 0.58 * nt), c[2] / (1.0 - 0.22 * nt)];
        let base = 0.5 + 0.06 * nt;
        for (i, a) in ISLES.iter().enumerate().take(7) {
            let e = (a.x + 0.08 * a.r * (i as f32 - 3.0) / 3.0, a.y + bob(i, t) + a.r * SQUASH * 0.55 + a.depth * 0.8);
            let (dx, dy) = (e.0 - cx, e.1 - cy);
            let l = dx.hypot(dy);
            let (ux, uy) = (dx / l, dy / l);
            let s = (cx + ux * 34.0, cy + uy * 34.0);
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            // whole cycles in the 4 h loop
            let sway = l * (0.14 + 0.03 * (t * TAU * (600.0 + i as f32 * 20.0) / 14400.0).sin()) * side;
            let p = [s, (s.0 + ux * l * 0.3 - uy * sway, s.1 + uy * l * 0.3 + ux * sway), (e.0 + sway * 0.6, e.1 + l * 0.3), e];
            let p1 = (t / 7.2 + i as f32 * 0.37).fract();
            let p2 = (p1 + 0.5).fract();
            for (wd, al) in [(13.0, 0.35), (5.0, 1.0)] {
                let pts: Vec<_> = (0..=36)
                    .map(|n| {
                        let k = n as f32 / 36.0;
                        let (x, y) = bez(p, k);
                        // in and out beyond the ends, so a pulse never pops
                        let pu = pulse(k, p1 * 1.3 - 0.15).max(pulse(k, p2 * 1.3 - 0.15));
                        let col = lift([0.55 + 0.45 * k + 0.4 * pu, 0.95 - (0.45 - 0.2 * nt) * k + 0.05 * pu, 0.95 - 0.05 * k]);
                        let fade = (k * 8.0).min(1.0) * (1.0 - (k - 0.85).max(0.0) * 6.0).max(0.0);
                        // a thread at the far end, broad near the isle
                        (x, y, wd * (0.18 + 0.82 * k) * (1.0 + 0.6 * pu), [col[0], col[1], col[2], ((base + 0.55 * pu) * al * fade).min(1.0)])
                    })
                    .collect();
                out.strip(z::PLATE - 100.0 + i as f32, Kind::Band, &pts);
            }
        }
    }
}
