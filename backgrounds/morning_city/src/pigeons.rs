//! Port of sim.js createPigeons / stepPigeons / stepTreeBird plus the bird
//! drawing from Promenade.qml. Ground pigeons peck near the bin and flee from
//! walkers, birds perch on the railing, small birds land on the tree.

use super::{
    util::{bake_image, hexa, paint_into, rrect, Cv, Rng},
    Env,
};
use femtovg::{Color, DrawCommand, GlyphDrawCommands, ImageId, Paint, Quad};

#[derive(Clone, Copy, PartialEq)]
enum St {
    Peck,
    Hop,
    Fly,
    Away,
    Land,
}

struct Bird {
    rail: bool,
    tree: bool,
    home: f32,
    x: f32,
    hy: f32,
    base_hy: f32,
    state: St,
    timer: f32,
    face: f32,
    peck: f32,
    flap: f32,
    vx: f32,
    vy: f32,
    tx: f32,
    hop: f32,
    spot: usize,
    stay: f32,
}

pub struct Pigeons {
    rng: Rng,
    home: f32,
    birds: Vec<Bird>,
    atlas: Option<Atlas>,
}

/// All birds look alike, so one shared sprite atlas holds every pose: standing at
/// PECKS head angles and flying at FLAPS wing phases, for normal and tree (0.75)
/// size. Cells are painted lazily; a bird is then one blit at integer pixels.
const PECKS: u32 = 11;
const FLAPS: u32 = 16;
const KINDS: u32 = 2 * (PECKS + FLAPS);
const ACOLS: u32 = 9;
/// cell box around the feet, in units of u (0.011 h)
const BOX: (f32, f32, f32, f32) = (-2.5, -3.7, 2.6, 0.4);

struct Atlas {
    img: ImageId,
    h: f32,
    cw: f32,
    ch: f32,
    ox: f32,
    oy: f32,
    done: Vec<bool>,
}

impl Pigeons {
    /// QML: Sim.createPigeons({ seed, homeX: binX, n: 2, rail: 3, tree: 3, railHy })
    pub fn new(seed: u32, home_x: f32, n_ground: usize, n_rail: usize, n_tree: usize, rail_hy: f32) -> Self {
        let mut r = Rng::new(seed);
        let mut birds = vec![];
        for i in 0..n_ground + n_rail + n_tree {
            let rail = i >= n_ground && i < n_ground + n_rail;
            let tree = i >= n_ground + n_rail;
            let home = if rail { 0.12 + r.next() * 0.76 } else { home_x };
            let timer = r.next() * 2.0;
            let face = if r.next() < 0.5 { -1.0 } else { 1.0 };
            let mut b = Bird {
                rail,
                tree,
                home,
                x: 0.0,
                hy: if rail { rail_hy } else { 0.0 },
                base_hy: if rail { rail_hy } else { 0.0 },
                state: St::Peck,
                timer,
                face,
                peck: 0.0,
                flap: 0.0,
                vx: 0.0,
                vy: 0.0,
                tx: 0.0,
                hop: 0.0,
                spot: 0,
                stay: 0.0,
            };
            b.x = b.home + (r.next() - 0.5) * 0.04;
            if rail && r.next() < 0.5 {
                b.state = St::Away;
                b.timer = 3.0 + r.next() * 10.0;
            }
            if tree {
                b.spot = i - n_ground - n_rail;
                b.state = St::Away;
                b.timer = 2.0 + r.next() * 12.0;
            }
            birds.push(b);
        }
        Pigeons { rng: r, home: home_x, birds, atlas: None }
    }

    /// people_xs: x fractions of walkers (birds flee); tree_spots from Tree::spots().
    /// Lane/cyclist are not passed, so walkers count as front-lane pedestrians:
    /// ground birds flee at 0.045, railing birds (which only flee from back-lane
    /// walkers in sim.js) do not flee.
    pub fn step(&mut self, _env: &Env, dt: f32, people_xs: &[f32], tree_spots: &[(f32, f32)]) {
        let _ = self.home;
        let n = self.birds.len();
        for i in 0..n {
            let (peck, is_tree) = {
                let p = &mut self.birds[i];
                p.peck = (p.peck - dt * 3.0).max(0.0);
                (p.peck, p.tree)
            };
            let _ = peck;
            if is_tree {
                self.step_tree_bird(i, dt, tree_spots);
                continue;
            }
            let r = &mut self.rng;
            let p = &mut self.birds[i];
            if p.state == St::Peck || p.state == St::Hop {
                let close = if p.rail { 0.0 } else { 0.045 };
                for &ax in people_xs {
                    if (ax - p.x).abs() < close {
                        p.state = St::Fly;
                        p.vx = (if p.x < ax { -1.0 } else { 1.0 }) * (0.1 + r.next() * 0.05);
                        p.vy = 0.1 + r.next() * 0.05;
                        p.face = if p.vx > 0.0 { 1.0 } else { -1.0 };
                        break;
                    }
                }
            }
            match p.state {
                St::Peck => {
                    p.timer -= dt;
                    if p.timer <= 0.0 {
                        let q = r.next();
                        if q < if p.rail { 0.3 } else { 0.5 } {
                            p.peck = 1.0;
                            p.timer = 0.4 + r.next() * 0.9;
                        } else if q < if p.rail { 0.5 } else { 0.85 } {
                            p.state = St::Hop;
                            p.tx = p.home + (r.next() - 0.5) * if p.rail { 0.03 } else { 0.07 };
                            p.face = if p.tx > p.x { 1.0 } else { -1.0 };
                        } else {
                            p.face = -p.face;
                            p.timer = 0.5 + r.next();
                        }
                    }
                }
                St::Hop => {
                    p.hop += dt * 14.0;
                    p.hy = p.base_hy + 0.004 * p.hop.sin().abs();
                    let d = p.tx - p.x;
                    let stp = 0.025 * dt;
                    if d.abs() <= stp {
                        p.x = p.tx;
                        p.hy = p.base_hy;
                        p.state = St::Peck;
                        p.timer = 0.3 + r.next();
                    } else {
                        p.x += if d > 0.0 { stp } else { -stp };
                    }
                }
                St::Fly => {
                    p.flap += dt * 28.0;
                    p.x += p.vx * dt;
                    p.hy += p.vy * dt;
                    p.vy += 0.04 * dt;
                    if p.x < -0.05 || p.x > 1.05 || p.hy > 0.6 {
                        p.state = St::Away;
                        p.timer = 12.0 + r.next() * 15.0;
                    }
                }
                St::Away => {
                    p.timer -= dt;
                    if p.timer <= 0.0 {
                        let side = if r.next() < 0.5 { -1.0 } else { 1.0 };
                        if p.rail {
                            p.home = 0.12 + r.next() * 0.76;
                        }
                        p.state = St::Land;
                        p.x = p.home + side * 0.35;
                        p.hy = 0.3;
                        p.tx = p.home + (r.next() - 0.5) * if p.rail { 0.01 } else { 0.05 };
                        p.face = if p.tx > p.x { 1.0 } else { -1.0 };
                    }
                }
                St::Land => {
                    p.flap += dt * 22.0;
                    let k = (dt * 0.9).min(1.0);
                    p.x += (p.tx - p.x) * k;
                    p.hy += (p.base_hy - p.hy) * k * 1.2;
                    if (p.tx - p.x).abs() < 0.004 && (p.hy - p.base_hy).abs() < 0.003 {
                        p.hy = p.base_hy;
                        p.state = St::Peck;
                        p.timer = 1.0;
                    }
                }
            }
        }
    }

    fn step_tree_bird(&mut self, i: usize, dt: f32, spots: &[(f32, f32)]) {
        let ns = spots.len();
        let sp_of = |s: usize| if ns > 0 { Some(spots[s % ns]) } else { None };
        let sp = sp_of(self.birds[i].spot);
        if let Some(s) = sp {
            self.birds[i].base_hy = s.1;
        }
        let state = self.birds[i].state;
        match state {
            St::Peck => {
                let r = &mut self.rng;
                let p = &mut self.birds[i];
                let Some(s) = sp else {
                    p.state = St::Away;
                    p.timer = 5.0;
                    return;
                };
                p.x = s.0;
                p.hy = s.1;
                p.stay -= dt;
                p.timer -= dt;
                if p.timer <= 0.0 {
                    let q = r.next();
                    if q < 0.4 {
                        p.peck = 1.0;
                    } else if q < 0.7 {
                        p.face = -p.face;
                    }
                    p.timer = 0.6 + r.next() * 1.6;
                }
                if p.stay <= 0.0 {
                    p.state = St::Fly;
                    p.face = if r.next() < 0.5 { -1.0 } else { 1.0 };
                    p.vx = p.face * (0.08 + r.next() * 0.05);
                    p.vy = 0.08 + r.next() * 0.05;
                }
            }
            St::Fly => {
                let r = &mut self.rng;
                let p = &mut self.birds[i];
                p.flap += dt * 28.0;
                p.x += p.vx * dt;
                p.hy += p.vy * dt;
                p.vy += 0.03 * dt;
                if p.x < -0.05 || p.x > 1.05 || p.hy > 0.7 {
                    p.state = St::Away;
                    p.timer = 10.0 + r.next() * 25.0;
                }
            }
            St::Away => {
                self.birds[i].timer -= dt;
                if self.birds[i].timer <= 0.0 && ns > 0 {
                    let mut taken = vec![false; ns];
                    for (j, b) in self.birds.iter().enumerate() {
                        if j != i && b.tree && b.state != St::Away {
                            taken[b.spot % ns] = true;
                        }
                    }
                    let r = &mut self.rng;
                    let mut tries = 0;
                    let mut spot;
                    loop {
                        spot = (r.next() * ns as f32) as usize;
                        tries += 1;
                        if !(taken[spot.min(ns - 1)] && tries < 6) {
                            break;
                        }
                    }
                    let spot = spot.min(ns - 1);
                    let s = spots[spot];
                    let p = &mut self.birds[i];
                    p.spot = spot;
                    p.state = St::Land;
                    p.x = s.0 + 0.3 + r.next() * 0.15;
                    p.hy = s.1 + 0.25;
                }
            }
            St::Land => {
                let r = &mut self.rng;
                let p = &mut self.birds[i];
                let Some(s) = sp else {
                    p.state = St::Away;
                    p.timer = 5.0;
                    return;
                };
                p.flap += dt * 22.0;
                let k = (dt * 1.1).min(1.0);
                p.x += (s.0 - p.x) * k;
                p.hy += (s.1 - p.hy) * k * 1.2;
                p.face = if s.0 > p.x { 1.0 } else { -1.0 };
                if (s.0 - p.x).abs() < 0.004 && (s.1 - p.hy).abs() < 0.004 {
                    p.x = s.0;
                    p.hy = s.1;
                    p.state = St::Peck;
                    p.timer = 0.5;
                    p.stay = 12.0 + r.next() * 30.0;
                }
            }
            St::Hop => {}
        }
    }

    /// draw all birds; walk_y = ground line fraction (0.905)
    pub fn draw(&mut self, c: &mut Cv, env: &Env, walk_y: f32) {
        self.ensure_atlas(c, env.h);
        let gy = (walk_y + 0.006) * env.h;
        // railing birds that sit still go first (QML z 0.3 vs 0.45); one textured draw per pass
        for pass in 0..2 {
            let mut quads = Vec::with_capacity(self.birds.len());
            for b in &self.birds {
                if b.state == St::Away {
                    continue;
                }
                let flying = b.state == St::Fly || b.state == St::Land;
                let behind = b.rail && !flying;
                if (pass == 0) != behind {
                    continue;
                }
                let (x, y) = ((b.x * env.w).round(), (gy - b.hy * env.h).round());
                let cell = if flying {
                    let tau = std::f32::consts::TAU;
                    PECKS + ((b.flap.rem_euclid(tau) / tau * FLAPS as f32).round() as u32) % FLAPS
                } else {
                    (b.peck.clamp(0.0, 1.0) * (PECKS - 1) as f32).round() as u32
                } + if b.tree { PECKS + FLAPS } else { 0 };
                quads.push(cell_quad(c, self.atlas.as_mut().unwrap(), cell, x, y, b.face));
            }
            if !quads.is_empty() {
                let cmd = vec![DrawCommand { image_id: self.atlas.as_ref().unwrap().img, quads }];
                c.draw_glyph_commands(GlyphDrawCommands { alpha_glyphs: vec![], color_glyphs: cmd }, &Paint::color(Color::white()));
            }
        }
    }

    fn ensure_atlas(&mut self, c: &mut Cv, h: f32) {
        if self.atlas.as_ref().is_some_and(|a| a.h == h) {
            return;
        }
        if let Some(a) = self.atlas.take() {
            c.delete_image(a.img);
        }
        let u = 0.011 * h;
        let (ox, oy) = ((-BOX.0 * u).ceil() + 1.0, (-BOX.1 * u).ceil() + 1.0);
        let (cw, ch) = (ox + (BOX.2 * u).ceil() + 1.0, oy + (BOX.3 * u).ceil() + 1.0);
        let (aw, ah) = (cw as u32 * ACOLS, ch as u32 * KINDS.div_ceil(ACOLS));
        let img = bake_image(c, aw, ah, |_| {});
        self.atlas = Some(Atlas { img, h, cw, ch, ox, oy, done: vec![false; KINDS as usize] });
    }
}

/// screen quad of `cell` with its anchor at (x, y), mirrored when `face` < 0 (bakes the cell on first use)
fn cell_quad(c: &mut Cv, at: &mut Atlas, cell: u32, x: f32, y: f32, face: f32) -> Quad {
    let (cx, cy) = ((cell % ACOLS) as f32 * at.cw, (cell / ACOLS) as f32 * at.ch);
    if !at.done[cell as usize] {
        // the pose of this cell, drawn by the original vector code (facing right)
        let tree = cell >= PECKS + FLAPS;
        let k = cell % (PECKS + FLAPS);
        let flying = k >= PECKS;
        let mut b = Bird {
            rail: false,
            tree,
            home: 0.0,
            x: 0.0,
            hy: 0.0,
            base_hy: 0.0,
            state: St::Peck,
            timer: 0.0,
            face: 1.0,
            peck: if flying { 0.0 } else { k as f32 / (PECKS - 1) as f32 },
            flap: 0.0,
            vx: 0.0,
            vy: 0.0,
            tx: 0.0,
            hop: 0.0,
            spot: 0,
            stay: 0.0,
        };
        if flying {
            b.flap = (k - PECKS) as f32 / FLAPS as f32 * std::f32::consts::TAU;
        }
        paint_into(c, at.img, |c| {
            c.save();
            c.reset_transform();
            c.scissor(cx, cy, at.cw, at.ch);
            draw_bird(c, at.h, &b, cx + at.ox, cy + at.oy, flying);
            c.restore();
        });
        at.done[cell as usize] = true;
    }
    let (aw, ah) = (at.cw * ACOLS as f32, at.ch * KINDS.div_ceil(ACOLS) as f32);
    let (mut s0, mut s1) = (cx / aw, (cx + at.cw) / aw);
    // mirrored: flip the texture coords, keep the winding (back faces are culled)
    if face < 0.0 {
        std::mem::swap(&mut s0, &mut s1);
    }
    let x0 = if face < 0.0 { x + at.ox - at.cw } else { x - at.ox };
    // baked images are stored bottom-up
    Quad { x0, y0: y - at.oy, x1: x0 + at.cw, y1: y - at.oy + at.ch, s0, t0: 1.0 - cy / ah, s1, t1: 1.0 - (cy + at.ch) / ah }
}


fn draw_bird(c: &mut Cv, hpx: f32, b: &Bird, x: f32, y: f32, flying: bool) {
    let u = 0.011 * hpx;
    c.save();
    c.translate(x, y);
    if b.tree {
        c.scale(0.75, 0.75);
    }
    c.scale(b.face, 1.0);
    if !flying {
        let leg = hexa("#ff8fb0", 1.0);
        rrect(c, -0.2 * u, -0.5 * u, 0.12 * u, 0.5 * u, 0.0, leg);
        rrect(c, 0.25 * u, -0.5 * u, 0.12 * u, 0.5 * u, 0.0, leg);
    }
    // tail, rotated -15 deg about its centre
    c.save();
    c.translate(-1.1 * u, -u);
    c.rotate((-15.0f32).to_radians());
    rrect(c, -0.5 * u, -0.25 * u, 1.0 * u, 0.5 * u, 0.2 * u, hexa("#2e3680", 1.0));
    c.restore();
    rrect(c, -u, -1.6 * u, 2.0 * u, 1.2 * u, 0.6 * u, hexa("#3a4290", 1.0));
    rrect(c, -0.6 * u, -1.55 * u, 1.3 * u, 0.25 * u, 0.12 * u, hexa("#ff92cc", 0.5));
    // head + neck
    c.save();
    c.translate(0.75 * u, -1.4 * u);
    c.rotate((70.0 * b.peck).to_radians());
    rrect(c, -0.35 * u, -0.95 * u, 0.7 * u, 0.9 * u, 0.35 * u, hexa("#3f4aa0", 1.0));
    rrect(c, -0.3 * u, -0.35 * u, 0.6 * u, 0.3 * u, 0.15 * u, hexa("#5ff4ff", 0.55));
    rrect(c, 0.3 * u, -0.7 * u, 0.35 * u, 0.15 * u, 0.0, hexa("#ffb0d0", 1.0));
    c.restore();
    // wings: flapping in flight, folded otherwise
    for index in 0..2 {
        if !flying && index == 0 {
            continue;
        }
        let rot = if flying {
            180.0 + if index == 1 { 10.0 } else { -10.0 } + 70.0 * b.flap.sin()
        } else {
            75.0
        };
        let wh = if flying { 1.9 } else { 0.9 } * u;
        c.save();
        c.translate(-0.4 * u + 0.225 * u, -1.4 * u);
        c.rotate(rot.to_radians());
        rrect(c, -0.225 * u, 0.0, 0.45 * u, wh, 0.2 * u, hexa(if index == 1 { "#4651a8" } else { "#2a3170" }, 1.0));
        c.restore();
    }
    c.restore();
}
