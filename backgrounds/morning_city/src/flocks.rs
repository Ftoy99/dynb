//! Port of common/Flock.qml + sim.js createFlock/spawnFlock/stepFlock (boids flocks).

use super::{
    city::{Atlas, Spr},
    util::{clamp, hexa, Cv, Rng, Xf},
    Env, Part,
};
use femtovg::{Color, Paint, Path, Quad};
use std::f32::consts::PI;

/// baked wing poses (flap -1..1) and body angles (-25..25 degrees, 5 degree steps)
const NF: usize = 13;
const NR: usize = 11;
/// largest bird scale (`Bird::size`): cells are baked at it and only scaled down
const SMAX: f32 = 1.3;

#[derive(Clone, Copy)]
struct Bird {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    phase: f32,
    flap: f32,
    size: f32,
}

pub struct Flock {
    n: usize,
    bird_size: f32,
    rng: Rng,
    aspect: f32,
    y_min: f32,
    y_max: f32,
    speed: f32,
    view: f32,
    sep: f32,
    w_sep: f32,
    w_ali: f32,
    w_coh: f32,
    w_mig: f32,
    w_bound: f32,
    respawn_min: f32,
    respawn_max: f32,
    birds: Vec<Bird>,
    wait: f32,
    dir: f32,
    active: bool,
    /// bird masks: row per flap level, NR angles per row; baked for `at_s`
    at: Atlas,
    rows: [Spr; NF],
    at_s: f32,
    /// cell half size (screen px at scale SMAX)
    half: f32,
}

impl Flock {
    #[allow(clippy::too_many_arguments)]
    pub fn new(seed: u32, n: usize, y_min: f32, y_max: f32, speed: Option<f32>, bird_size: Option<f32>, start_active: bool) -> Self {
        let mut f = Flock {
            n,
            bird_size: bird_size.unwrap_or(9.0),
            rng: Rng::new(seed),
            aspect: 16.0 / 9.0,
            y_min,
            y_max,
            speed: speed.unwrap_or(0.045),
            view: 0.06,
            sep: 0.012,
            w_sep: 1.6,
            w_ali: 0.9,
            w_coh: 0.6,
            w_mig: 0.5,
            w_bound: 2.0,
            respawn_min: 4.0,
            respawn_max: 14.0,
            birds: Vec::with_capacity(n),
            wait: 0.0,
            dir: 1.0,
            active: false,
            at: Atlas::default(),
            rows: [Spr::default(); NF],
            at_s: 0.0,
            half: 0.0,
        };
        if !start_active {
            f.wait = f.respawn_min + f.rng.next() * (f.respawn_max - f.respawn_min);
        } else {
            f.spawn(true);
        }
        f
    }

    fn spawn(&mut self, inside: bool) {
        let r = &mut self.rng;
        self.dir = if r.next() < 0.5 { -1.0 } else { 1.0 };
        let cx = if inside {
            0.15 + r.next() * 0.7
        } else if self.dir > 0.0 {
            -0.12
        } else {
            1.12
        };
        let cy = self.y_min + (0.2 + r.next() * 0.6) * (self.y_max - self.y_min);
        self.birds.clear();
        for _ in 0..self.n {
            let a = (r.next() - 0.5) * 0.6;
            let b = Bird {
                x: cx + (r.next() - 0.5) * 0.08,
                y: cy + (r.next() - 0.5) * 0.06,
                vx: self.dir * self.speed * a.cos(),
                vy: self.speed * a.sin() * self.aspect,
                phase: r.next() * PI * 2.0,
                flap: 7.0 + r.next() * 4.0,
                size: 0.7 + r.next() * 0.6,
            };
            self.birds.push(b);
        }
        self.active = true;
    }

    fn step_sim(&mut self, dt: f32) {
        if !self.active {
            self.wait -= dt;
            if self.wait <= 0.0 {
                self.spawn(false);
            }
            return;
        }
        let a = self.aspect;
        let n = self.birds.len();
        let view2 = self.view * self.view;
        let sep2 = self.sep * self.sep;
        let mut all_out = true;
        for i in 0..n {
            let p = self.birds[i];
            let py = p.y / a;
            let pvy = p.vy / a;
            let (mut ax, mut ay) = (0.0f32, 0.0f32);
            let (mut cx, mut cy, mut avx, mut avy, mut sx, mut sy) = (0.0f32, 0.0, 0.0, 0.0, 0.0, 0.0);
            let mut cnt = 0.0f32;
            for j in 0..n {
                if j == i {
                    continue;
                }
                let q = &self.birds[j];
                let dx = q.x - p.x;
                let dy = q.y / a - py;
                let d2 = dx * dx + dy * dy;
                if d2 < view2 {
                    cnt += 1.0;
                    cx += dx;
                    cy += dy;
                    avx += q.vx;
                    avy += q.vy / a;
                    if d2 < sep2 && d2 > 1e-12 {
                        let inv = 1.0 / d2;
                        sx -= dx * inv;
                        sy -= dy * inv;
                    }
                }
            }
            if cnt > 0.0 {
                ax += self.w_coh * (cx / cnt) * 4.0;
                ay += self.w_coh * (cy / cnt) * 4.0;
                ax += self.w_ali * (avx / cnt - p.vx);
                ay += self.w_ali * (avy / cnt - pvy);
                ax += self.w_sep * sx * 2e-4;
                ay += self.w_sep * sy * 2e-4;
            }
            ax += self.w_mig * (self.dir * self.speed - p.vx);
            ay += 0.02 * (p.phase * 0.07 + i as f32).sin() * self.speed;
            if p.y < self.y_min {
                ay += self.w_bound * (self.y_min - p.y) / a;
            } else if p.y > self.y_max {
                ay -= self.w_bound * (p.y - self.y_max) / a;
            }
            let mut nvx = p.vx + ax * dt;
            let mut nvy = pvy + ay * dt;
            let sp = (nvx * nvx + nvy * nvy).sqrt();
            let smax = self.speed * 1.6;
            let smin = self.speed * 0.55;
            if sp > smax {
                nvx *= smax / sp;
                nvy *= smax / sp;
            } else if sp < smin && sp > 0.0 {
                nvx *= smin / sp;
                nvy *= smin / sp;
            }
            let b = &mut self.birds[i];
            b.vx = nvx;
            b.vy = nvy * a;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.phase += b.flap * dt;
            if b.x > -0.15 && b.x < 1.15 {
                all_out = false;
            }
        }
        if all_out {
            self.active = false;
            self.wait = self.respawn_min + self.rng.next() * (self.respawn_max - self.respawn_min);
        }
    }
}

impl Part for Flock {
    fn resize(&mut self, env: &Env) {
        self.at_s = 0.0;
        if env.w > 0.0 && env.h > 0.0 {
            self.aspect = env.w / env.h;
        }
    }

    fn step(&mut self, _env: &mut Env, dt: f32) {
        self.step_sim(dt);
    }

    fn draw(&mut self, c: &mut Cv, env: &Env) {
        if !self.active {
            return;
        }
        if self.at_s != env.s {
            self.bake(c, env.s);
        }
        let mut q: Vec<Quad> = Vec::with_capacity(self.birds.len());
        for p in &self.birds {
            if !(p.x > -0.05 && p.x < 1.05) {
                continue;
            }
            let rot = clamp(
                (p.vy / self.aspect).atan2(p.vx.abs()) * 57.3 * if p.vx < 0.0 { -1.0 } else { 1.0 },
                -25.0,
                25.0,
            );
            let fi = ((p.phase.sin() + 1.0) * 0.5 * (NF - 1) as f32).round() as usize;
            let ri = ((rot + 25.0) / 50.0 * (NR - 1) as f32).round() as usize;
            let (x, y, e) = (p.x * env.w, p.y * env.h, self.half * p.size / SMAX);
            q.push(self.at.quad(self.rows[fi.min(NF - 1)].level(ri.min(NR - 1)), x - e, y - e, x + e, y + e));
        }
        // one textured draw for the whole flock instead of a stencil fill of 3 contours per bird
        self.at.draw(c, q, false, hexa("#1d2356", 1.0));
    }
}

impl Flock {
    fn bake(&mut self, c: &mut Cv, s: f32) {
        let sz = self.bird_size * s;
        let wh = (sz * 0.2).max(1.2);
        // convex polygons instead of rounded rects: same look at 1-3 px, no bezier
        // flattening; kept as separate convex contours (femtovg would rasterize a
        // merged concave outline this thin on the CPU through its thin-fill mask)
        let r = wh / 2.0;
        let wl = [(-sz, r), (-sz + r * 0.6, 0.0), (-r * 0.6, 0.0), (0.0, r), (-r * 0.6, wh), (-sz + r * 0.6, wh)];
        let wr = [(0.0, r), (r * 0.6, 0.0), (sz - r * 0.6, 0.0), (sz, r), (sz - r * 0.6, wh), (r * 0.6, wh)];
        let hw = sz * 0.12;
        let (yt, yb) = (-sz * 0.05, sz * 0.25);
        let body = [(-hw, yt + hw), (0.0, yt), (hw, yt + hw), (hw, yb - hw), (0.0, yb), (-hw, yb - hw)];
        // every point lies within sz + wh of the bird origin, whatever the pose
        let half = ((sz + wh) * SMAX).ceil() + 1.0;
        self.half = half;
        self.at.begin(((2.0 * half + 2.0) * NR as f32) as u32 + 8);
        for row in self.rows.iter_mut() {
            *row = self.at.alloc_levels(2.0 * half, 2.0 * half, NR);
        }
        self.at.create(c);
        let add = |all: &mut Path, m: &Xf, pts: &[(f32, f32)]| {
            let [a, b, c, d, e, f] = m.0;
            for (i, &(x, y)) in pts.iter().enumerate() {
                let (px, py) = (a * x + c * y + e, b * x + d * y + f);
                if i == 0 {
                    all.move_to(px, py)
                } else {
                    all.line_to(px, py)
                }
            }
            all.close();
        };
        for (fi, row) in self.rows.iter().enumerate() {
            let flap = fi as f32 / (NF - 1) as f32 * 2.0 - 1.0;
            for ri in 0..NR {
                let rot = ri as f32 / (NR - 1) as f32 * 50.0 - 25.0;
                let m = Xf::translate(half, half).rotate(rot.to_radians()).scale(SMAX, SMAX);
                // left wing: pivot at right-middle (0, wh/2); right wing: pivot at left-middle
                let mut all = Path::new();
                add(&mut all, &m.tr(0.0, r).rotate((18.0 + 32.0 * flap).to_radians()).tr(0.0, -r), &wl);
                add(&mut all, &m.tr(0.0, r).rotate((-18.0 - 32.0 * flap).to_radians()).tr(0.0, -r), &wr);
                add(&mut all, &m, &body);
                self.at.paint(c, row.level(ri), false, |c| c.fill_path(&all, &Paint::color(Color::white())));
            }
        }
        self.at_s = s;
    }
}
