//! Grass swaying in the foreground and a flock that passes now and then: baked poses.

use super::land::{lie, ridge};
use crate::api::kit::{Atlas, Spr};
use crate::api::util::{hexa, Cv, Rng};
use crate::api::{Env, Part};
use femtovg::{Paint, Path};

const KINDS: usize = 4;
const LEANS: usize = 21;
/// the wind (0.16..0.45) and the sway only ever lean the grass this far down the list
const BAKED: usize = 12;
const FLAPS: usize = 8;
const BANKS: usize = 3;

struct Tuft {
    x: f32,
    y: f32,
    kind: usize,
    size: f32,
    phase: f32,
}

#[derive(Default)]
pub struct Grass {
    atlas: Atlas,
    poses: Vec<Spr>,
    tufts: Vec<Tuft>,
    dirty: bool,
}

impl Grass {
    // 6.28 is not TAU here: the longer number would change the picture
    #[allow(clippy::approx_constant)]
    fn bake(&mut self, c: &mut Cv, env: &Env) {
        let s = env.s;
        let (bw, ch) = ((130.0 * s).ceil(), (120.0 * s).ceil());
        let cw = (bw * 1.4).ceil(); // room for the leaning tips
        self.atlas.begin((cw as u32 + 2) * BAKED as u32); // one kind per row
        self.poses = (0..KINDS * BAKED).map(|_| self.atlas.alloc(cw, ch)).collect();
        self.atlas.create(c);
        for kind in 0..KINDS {
            for l in 0..BAKED {
                let lean = (l as f32 / (LEANS - 1) as f32 - 0.5) * 2.0;
                let mut r = Rng::new(61 + kind as u32);
                self.atlas.paint(c, self.poses[kind * BAKED + l], false, |c| {
                    for i in 0..13 {
                        let base = cw * 0.5 + r.range(-0.22, 0.22) * bw;
                        let tall = ch * r.range(0.35, 0.92);
                        let tx = base + r.range(-0.22, 0.22) * bw + lean * tall * 0.24;
                        let ty = ch - tall + lean.abs() * tall * 0.05;
                        let half = 2.4 * s;
                        let mid = (base + (tx - base) * 0.25, ch - tall * 0.6);
                        let mut p = Path::new();
                        p.move_to(base - half, ch);
                        p.quad_to(mid.0 - half * 0.5, mid.1, tx, ty);
                        p.quad_to(mid.0 + half, mid.1, base + half, ch);
                        p.close();
                        c.fill_path(&p, &Paint::color(hexa("#ffffff", 1.0)));
                        // a few seed heads
                        if kind == 1 && i % 4 == 0 {
                            let mut e = Path::new();
                            e.ellipse(tx, ty + 4.0 * s, 2.6 * s, 7.0 * s);
                            c.fill_path(&e, &Paint::color(hexa("#ffffff", 1.0)));
                        }
                    }
                });
            }
        }
        let wide = env.w / env.h;
        let k = lie();
        let mut r = Rng::new(83);
        let n = (100.0 * wide) as usize;
        self.tufts = (0..n)
            .map(|i| {
                let x = (i as f32 + r.next()) / n as f32;
                let deep = r.next();
                let y = ridge(2, x, wide, k) + 0.008 + deep * deep * (1.0 - ridge(2, x, wide, k));
                // shorter round the leaning pine's foot
                let near = (-((x - super::KNOLL_X) * wide / 0.16).powi(2)).exp();
                let edge = ((x - 0.5).abs() * 2.0).powi(2);
                Tuft { x, y, kind: (r.next() * 4.0) as usize % KINDS, size: r.range(0.45, 0.85) * (1.0 + 0.45 * edge) * (1.0 - 0.45 * near) + deep * 0.2, phase: r.range(0.0, 6.28) }
            })
            .collect();
        // tall seed stems round the old pine
        for _ in 0..16 {
            let x = super::KNOLL_X + r.range(-0.09, 0.13);
            let y = ridge(2, x, wide, k) + r.range(0.010, 0.030);
            self.tufts.push(Tuft { x, y, kind: 1, size: r.range(0.7, 1.15), phase: r.range(0.0, 6.28) });
        }
        self.tufts.sort_by(|a, b| a.y.total_cmp(&b.y));
    }
}

impl Part for Grass {
    fn resize(&mut self, _env: &Env) {
        self.dirty = true;
    }
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        if self.dirty {
            self.bake(c, env);
            self.dirty = false;
        }
        let (w, h) = (env.w, env.h);
        let mut lit = Vec::with_capacity(self.tufts.len() / 3);
        let mut dark = Vec::with_capacity(self.tufts.len());
        for (i, t) in self.tufts.iter().enumerate() {
            let sway = -env.wind * 1.3 + 0.28 * (env.t * std::f32::consts::TAU / 3.2 + t.phase + t.x * 9.0).sin();
            let l = (((sway * 0.5 + 0.5) * (LEANS - 1) as f32).round().max(0.0) as usize).min(BAKED - 1);
            let cell = self.poses[t.kind * BAKED + l];
            let (tw, th) = (cell.w * t.size, cell.h * t.size);
            let (x, y) = (t.x * w - tw / 2.0, t.y * h - th);
            // the ones on the crest catch the light
            if i < self.tufts.len() / 3 {
                lit.push(self.atlas.quad(cell, x + 2.0 * env.s, y - 1.5 * env.s, x + tw + 2.0 * env.s, y + th));
            }
            dark.push(self.atlas.quad(cell, x, y, x + tw, y + th));
        }
        self.atlas.draw(c, lit, false, hexa("#b01e30", 0.55));
        self.atlas.draw(c, dark, false, hexa("#030609", 1.0));
    }
}

#[derive(Default)]
pub struct Birds {
    atlas: Atlas,
    poses: Vec<Spr>,
    dirty: bool,
}

impl Part for Birds {
    fn resize(&mut self, _env: &Env) {
        self.dirty = true;
    }
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (env.w, env.h, env.s);
        let d = (36.0 * s).ceil();
        if self.dirty {
            self.atlas.begin(1024);
            self.poses = (0..FLAPS * BANKS).map(|_| self.atlas.alloc(d, d)).collect();
            self.atlas.create(c);
            for n in 0..FLAPS * BANKS {
                let (k, bank) = (n % FLAPS, (n / FLAPS) as f32 - 1.0);
                let lift = (k as f32 / FLAPS as f32 * std::f32::consts::TAU).sin();
                self.atlas.paint(c, self.poses[n], false, |c| {
                    c.translate(d * 0.5, d * 0.5);
                    c.rotate(bank * 0.3);
                    c.scale(0.92, 0.92);
                    c.translate(-d * 0.5, -d * 0.5);
                    let (m, tip) = (d * 0.5, d * 0.5 - lift * d * 0.3);
                    let mut p = Path::new();
                    p.move_to(1.0, tip);
                    p.quad_to(d * 0.3, m - d * 0.16 - lift * d * 0.1, m, m);
                    p.quad_to(d * 0.7, m - d * 0.16 - lift * d * 0.1, d - 1.0, tip);
                    p.quad_to(d * 0.68, m + d * 0.02, m, m + d * 0.13);
                    p.quad_to(d * 0.32, m + d * 0.02, 1.0, tip);
                    p.close();
                    c.fill_path(&p, &Paint::color(hexa("#ffffff", 1.0)));
                });
            }
            self.dirty = false;
        }
        // a long loose skein low over the lake, off screen at both ends of every 96 s
        let lap = (env.t / 96.0) as u32;
        let go = (env.t - lap as f32 * 96.0) / 90.0;
        if go > 1.0 {
            return;
        }
        let dir = if lap % 2 == 0 { -1.0 } else { 1.0 };
        let mut r = Rng::new(301 + lap % 7);
        let base = r.range(0.735, 0.765);
        let over = 0.45f32.max(0.42 * h / w); // room for the whole skein on narrow screens
        let q = (0..19)
            .map(|i| {
                let (k, k2) = (r.next(), r.next());
                // strung out behind the leader
                let back = (i as f32 + r.range(-0.7, 0.7)) * 0.021 * h;
                let lead = if dir < 0.0 { 1.0 - go } else { go };
                let x = (lead * (1.0 + 2.0 * over) - over) * w - dir * back;
                let line = (back / h * 9.0 + env.t * 0.35).sin() * 0.018 + (r.next() - 0.5) * 0.016;
                let y = h * (base + line - i as f32 * 0.0012) + 3.0 * s * (env.t * (0.6 + k) + k * 9.0).sin();
                let size = d * (0.45 + 0.55 * k * k);
                // flap a while, then glide
                let glide = (env.t * 0.45 + k2 * 6.0).sin() > 0.55;
                let f = if glide { 1 } else { ((env.t * (1.3 + k2) + k) * FLAPS as f32) as usize % FLAPS };
                let bank = (r.next() * BANKS as f32) as usize % BANKS;
                self.atlas.quad(self.poses[bank * FLAPS + f], x, y, x + size, y + size)
            })
            .collect();
        self.atlas.draw(c, q, false, hexa("#17060f", 0.95));
    }
}
