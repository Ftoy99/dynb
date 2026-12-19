//! Port of common/SatMesh.qml + sim.js createSatMesh/meshDist/meshRelink/meshPath/stepSatMesh.
//! Satellite constellation along the top edge: faint laser mesh between nearest
//! neighbours (with link hysteresis), pink/cyan messages routed hop by hop (BFS)
//! with node flashes, and now and then an uplink beam from the radio tower.

use femtovg::{Color, Paint, Path};

use super::city::{Atlas, Spr};
use super::util::{clamp, fill_rect, hexa, rgba, Cv, Rng};
use super::{Env, Part};

const GROUND: (f32, f32) = (0.335, 0.31); // radio tower (groundX, groundY)
const LASER: [&str; 2] = ["#ff5fc4", "#5ff4ff"];

struct Sat {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    glint: f32,
}

#[derive(Clone)]
struct Slot {
    a: i32,
    b: i32,
    on: f32,
    hot: f32,
    color: usize,
    alive: bool,
}

struct Msg {
    path: Vec<usize>,
    at: usize,
    clock: f32,
    color: usize,
}

struct Uplink {
    on: f32,
    sat: i32,
    color: usize,
}

pub struct Mesh {
    rng: Rng,
    n: usize,
    y_min: f32,
    y_max: f32,
    range: f32,
    k: usize,
    aspect: f32,
    hop_every: f32,
    msg_rate: f32,
    max_msgs: usize,
    uplink_p: f32,
    sats: Vec<Sat>,
    slots: Vec<Slot>,
    /// (a, b, slot) in insertion order (JS object key order matters for BFS)
    edges: Vec<(usize, usize, usize)>,
    msgs: Vec<Msg>,
    color_idx: usize,
    uplink: Uplink,
    relink_clock: f32,
    inited: bool,
    /// satellite sprite (bar + dot, colour) and glint disc (mask), baked per size
    at: Atlas,
    sat_cell: Spr,
    /// sat centre inside its cell
    sat_o: (f32, f32),
    disc: Spr,
    /// disc radius baked into `disc`
    disc_r: f32,
    at_key: f32,
}

/// largest glint radius in 1440p px ((5 + 14) / 2)
const GLINT_R: f32 = 9.5;

/// Qt.lighter(color, f): HSV value * f, overflow bleeds into lower saturation.
fn lighter(hex: &str, f: f32, a: f32) -> Color {
    let c = Color::hex(hex);
    let (r, g, b) = (c.r, c.g, c.b);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let h = if d == 0.0 {
        0.0
    } else if mx == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    let mut s = if mx == 0.0 { 0.0 } else { d / mx };
    let mut v = mx * f;
    if v > 1.0 {
        s = (s - (v - 1.0)).max(0.0);
        v = 1.0;
    }
    let cc = v * s;
    let x = cc * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let m = v - cc;
    let (r1, g1, b1) = match h as i32 {
        0 => (cc, x, 0.0),
        1 => (x, cc, 0.0),
        2 => (0.0, cc, x),
        3 => (0.0, x, cc),
        4 => (x, 0.0, cc),
        _ => (cc, 0.0, x),
    };
    Color::rgbaf(r1 + m, g1 + m, b1 + m, clamp(a, 0.0, 1.0))
}

impl Mesh {
    pub fn new(n: usize) -> Self {
        let mut r = Rng::new(9);
        let (y_min, y_max) = (0.015f32, 0.17f32);
        let mut sats = Vec::with_capacity(n);
        for i in 0..n {
            let shell = i % 2;
            let x = -0.05 + 1.1 * (i as f32 + 0.2 + 0.6 * r.next()) / n as f32;
            let y = y_min + r.next() * (y_max - y_min);
            let vx = (0.005 + r.next() * 0.0006) * if shell == 1 { 1.0 } else { 0.9 };
            let vy = (if shell == 1 { 1.0 } else { -1.0 }) * (0.0006 + r.next() * 0.0004);
            sats.push(Sat { x, y, vx, vy, glint: 0.0 });
        }
        let k = 3usize;
        let max_links = (n as f32 * k as f32 * 1.6).ceil() as usize;
        let slots = vec![Slot { a: -1, b: -1, on: 0.0, hot: 0.0, color: 0, alive: false }; max_links];
        let mut m = Mesh {
            rng: r,
            n,
            y_min,
            y_max,
            range: 0.22,
            k,
            aspect: 16.0 / 9.0,
            hop_every: 0.09,
            msg_rate: 0.8,
            max_msgs: 4,
            uplink_p: 0.3,
            sats,
            slots,
            edges: Vec::new(),
            msgs: Vec::new(),
            color_idx: 0,
            uplink: Uplink { on: 0.0, sat: -1, color: 0 },
            relink_clock: 0.0,
            inited: false,
            at: Atlas::default(),
            sat_cell: Spr::default(),
            sat_o: (0.0, 0.0),
            disc: Spr::default(),
            disc_r: 0.0,
            at_key: 0.0,
        };
        m.relink();
        for s in m.slots.iter_mut() {
            if s.alive {
                s.on = 1.0;
            }
        }
        m
    }

    fn dist(&self, a: usize, b: usize) -> f32 {
        let (p, q) = (&self.sats[a], &self.sats[b]);
        let dx = (p.x - q.x) * self.aspect;
        let dy = p.y - q.y;
        (dx * dx + dy * dy).sqrt() / self.aspect
    }

    fn vis_x(&self, i: usize) -> bool {
        let x = self.sats[i].x;
        x >= -0.04 && x <= 1.04
    }

    fn edge_slot(&self, a: usize, b: usize) -> Option<usize> {
        self.edges.iter().find(|e| e.0 == a && e.1 == b).map(|e| e.2)
    }

    fn relink(&mut self) {
        let n = self.n;
        let mut want: Vec<(usize, usize)> = Vec::new();
        let mut near: Vec<(f32, usize)> = Vec::new();
        for i in 0..n {
            if !self.vis_x(i) {
                continue;
            }
            near.clear();
            for j in 0..n {
                if j == i || !self.vis_x(j) {
                    continue;
                }
                let d = self.dist(i, j);
                if d < self.range {
                    near.push((d, j));
                }
            }
            near.sort_by(|p, q| p.0.partial_cmp(&q.0).unwrap());
            for e in near.iter().take(self.k) {
                let key = (i.min(e.1), i.max(e.1));
                if !want.contains(&key) {
                    want.push(key);
                }
            }
        }
        // links that broke (with hysteresis): fade out
        let mut kept = Vec::with_capacity(self.edges.len());
        for &(a, b, si) in &self.edges {
            let w = want.contains(&(a, b));
            let (ea, eb) = (self.slots[si].a as usize, self.slots[si].b as usize);
            let keep = w || (self.dist(ea, eb) < self.range * 1.25 && self.vis_x(ea) && self.vis_x(eb));
            if keep {
                kept.push((a, b, si));
            } else {
                self.slots[si].alive = false;
            }
        }
        self.edges = kept;
        // new links take a free slot
        for &(a, b) in &want {
            if self.edge_slot(a, b).is_some() {
                continue;
            }
            for i in 0..self.slots.len() {
                let sl = &mut self.slots[i];
                if !sl.alive && sl.on <= 0.01 && sl.hot <= 0.01 {
                    sl.a = a as i32;
                    sl.b = b as i32;
                    sl.alive = true;
                    sl.on = 0.0;
                    sl.hot = 0.0;
                    self.edges.push((a, b, i));
                    break;
                }
            }
        }
    }

    fn path(&self, src: usize, dst: usize) -> Option<Vec<usize>> {
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); self.n];
        for &(_, _, si) in &self.edges {
            let sl = &self.slots[si];
            adj[sl.a as usize].push(sl.b as usize);
            adj[sl.b as usize].push(sl.a as usize);
        }
        let mut prev: Vec<Option<i32>> = vec![None; self.n];
        let mut q = std::collections::VecDeque::new();
        q.push_back(src);
        prev[src] = Some(-1);
        let mut last = src;
        let mut dst = dst;
        while let Some(u) = q.pop_front() {
            last = u;
            if u == dst {
                break;
            }
            for &v in &adj[u] {
                if prev[v].is_none() {
                    prev[v] = Some(u as i32);
                    q.push_back(v);
                }
            }
        }
        if prev[dst].is_none() {
            dst = last;
        }
        if dst == src {
            return None;
        }
        let mut path = Vec::new();
        let mut c = dst as i32;
        while c != -1 {
            path.push(c as usize);
            c = prev[c as usize].unwrap();
        }
        path.reverse();
        Some(path)
    }

    fn sim_step(&mut self, dt: f32) {
        let n = self.n;
        for i in 0..n {
            let (y_min, y_max) = (self.y_min, self.y_max);
            let p = &mut self.sats[i];
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            if p.y < y_min || p.y > y_max {
                p.vy = -p.vy;
                p.y = p.y.min(y_max).max(y_min);
            }
            if p.x > 1.06 {
                p.x = -0.06;
                p.y = y_min + self.rng.next() * (y_max - y_min);
            }
            p.glint = (p.glint - dt * 1.6).max(0.0);
        }
        self.relink_clock += dt;
        if self.relink_clock > 0.25 {
            self.relink_clock = 0.0;
            self.relink();
        }
        for sl in self.slots.iter_mut() {
            sl.on = if sl.alive { (sl.on + dt * 0.7).min(1.0) } else { (sl.on - dt * 1.2).max(0.0) };
            sl.hot = (sl.hot - dt * 0.6).max(0.0);
            if !sl.alive && sl.on <= 0.01 && sl.hot <= 0.01 {
                sl.a = -1;
            }
        }
        self.uplink.on = (self.uplink.on - dt * 0.9).max(0.0);

        // start a message: left side -> right side, or a ground uplink -> far sat
        if self.msgs.len() < self.max_msgs && self.rng.next() < self.msg_rate * dt {
            let mut vis: Vec<usize> = (0..n).filter(|&i| self.sats[i].x > 0.02 && self.sats[i].x < 0.98).collect();
            if vis.len() > 3 {
                vis.sort_by(|&a, &b| self.sats[a].x.partial_cmp(&self.sats[b].x).unwrap());
                self.color_idx = 1 - self.color_idx;
                let (src, dst, up);
                if self.rng.next() < self.uplink_p {
                    let mut best = vis[0];
                    let mut bd = 1e9f32;
                    for &v in &vis {
                        let dd = (self.sats[v].x - GROUND.0).abs();
                        if dd < bd {
                            bd = dd;
                            best = v;
                        }
                    }
                    src = best;
                    up = true;
                    let j = (self.rng.next() * 3.0) as usize;
                    dst = if self.sats[best].x > 0.5 { vis[j] } else { vis[vis.len() - 1 - j] };
                } else {
                    let fwd = self.rng.next() < 0.5;
                    let l = vis.len();
                    let i1 = (self.rng.next() * 3.0) as usize;
                    let i2 = (self.rng.next() * 3.0) as usize;
                    // lo = vis[0..3], hi = vis[l-3..]
                    src = if fwd { vis[i1] } else { vis[l - 3 + i1] };
                    dst = if fwd { vis[l - 3 + i2] } else { vis[i2] };
                    up = false;
                }
                let path = self.path(src, dst);
                if let Some(path) = path {
                    if path.len() > 1 {
                        self.msgs.push(Msg { path, at: 0, clock: if up { -0.35 } else { 0.0 }, color: self.color_idx });
                        if up {
                            self.uplink = Uplink { on: 1.0, sat: src as i32, color: self.color_idx };
                        } else {
                            self.sats[src].glint = 1.0;
                        }
                    }
                }
            }
        }
        let mut k = self.msgs.len();
        while k > 0 {
            k -= 1;
            self.msgs[k].clock += dt;
            let p0 = self.msgs[k].path[0];
            if self.msgs[k].clock >= 0.0 && self.msgs[k].at == 0 && self.sats[p0].glint < 0.5 {
                self.sats[p0].glint = 1.0;
            }
            while self.msgs[k].clock >= self.hop_every && self.msgs[k].at < self.msgs[k].path.len() - 1 {
                self.msgs[k].clock -= self.hop_every;
                let at = self.msgs[k].at;
                let a = self.msgs[k].path[at];
                let b = self.msgs[k].path[at + 1];
                match self.edge_slot(a.min(b), a.max(b)) {
                    None => {
                        self.msgs[k].at = self.msgs[k].path.len();
                        break;
                    }
                    Some(si) => {
                        self.slots[si].hot = 1.0;
                        self.slots[si].color = self.msgs[k].color;
                        self.sats[b].glint = 1.0;
                        self.msgs[k].at += 1;
                    }
                }
            }
            if self.msgs[k].at >= self.msgs[k].path.len() - 1 {
                self.msgs.remove(k);
            }
        }
    }
}

/// translate to (x1,y1), rotate toward (x2,y2); returns length
fn place(c: &mut Cv, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    c.translate(x1, y1);
    c.rotate((y2 - y1).atan2(x2 - x1));
    ((x2 - x1) * (x2 - x1) + (y2 - y1) * (y2 - y1)).sqrt()
}

/// small circle as a polygon (n sides): looks the same at a few px, no bezier flattening
fn ngon(p: &mut Path, x: f32, y: f32, r: f32, n: usize) {
    for i in 0..n {
        let (sn, cs) = (i as f32 * std::f32::consts::TAU / n as f32).sin_cos();
        if i == 0 {
            p.move_to(x + cs * r, y + sn * r)
        } else {
            p.line_to(x + cs * r, y + sn * r)
        }
    }
    p.close();
}

/// capsule (rounded-end bar) of half-width r from (x, y) along unit (ux, uy) for len
fn capsule(p: &mut Path, x: f32, y: f32, ux: f32, uy: f32, len: f32, r: f32) {
    let r = r.min(len / 2.0);
    let (ax, ay) = (x + ux * r, y + uy * r);
    let (bx, by) = (x + ux * (len - r), y + uy * (len - r));
    let base = uy.atan2(ux);
    // end cap at b: -90..90 deg, start cap at a: 90..270 deg (5 points each)
    for i in 0..5 {
        let t = base - std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::FRAC_PI_4;
        let (sn, cs) = t.sin_cos();
        if i == 0 {
            p.move_to(bx + cs * r, by + sn * r)
        } else {
            p.line_to(bx + cs * r, by + sn * r)
        }
    }
    for i in 0..5 {
        let t = base + std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::FRAC_PI_4;
        let (sn, cs) = t.sin_cos();
        p.line_to(ax + cs * r, ay + sn * r);
    }
    p.close();
}

fn rrect(c: &mut Cv, x: f32, y: f32, w: f32, h: f32, col: Color) {
    let mut p = Path::new();
    p.rounded_rect(x, y, w, h, h / 2.0);
    c.fill_path(&p, &Paint::color(col));
}

impl Mesh {
    /// bake the satellite sprite and the glint disc for pixel scale `s`
    fn bake(&mut self, c: &mut Cv, s: f32) {
        // sat: bar (-3.5..3.5, -0.5..0.5) + dot (r 1.7 around +0.4, +0.4), in s units
        let (ox, oy) = ((3.5 * s).ceil() + 1.0, (1.3 * s).ceil() + 1.0);
        let (cw, ch) = (ox + (3.5 * s).ceil() + 1.0, oy + (2.1 * s).ceil() + 1.0);
        let r = (GLINT_R * s).ceil();
        let d = 2.0 * r + 2.0;
        self.at.begin((cw + d + 8.0) as u32);
        self.sat_cell = self.at.alloc(cw, ch);
        self.disc = self.at.alloc(d, d);
        self.at.create(c);
        self.at.paint(c, self.sat_cell, false, |c| {
            let mut bars = Path::new();
            bars.rect(ox - 3.5 * s, oy - 0.5 * s, 7.0 * s, 1.0 * s);
            c.fill_path(&bars, &Paint::color(hexa("#c9d4ff", 0.42)));
            let mut dots = Path::new();
            ngon(&mut dots, ox + 0.4 * s, oy + 0.4 * s, 1.7 * s, 8);
            c.fill_path(&dots, &Paint::color(rgba(255, 255, 255, 0.8)));
        });
        self.at.paint(c, self.disc, false, |c| {
            let mut p = Path::new();
            ngon(&mut p, d / 2.0, d / 2.0, r, 16);
            c.fill_path(&p, &Paint::color(Color::white()));
        });
        self.sat_o = (ox, oy);
        self.disc_r = r;
        self.at_key = s;
    }
}

impl Part for Mesh {
    fn resize(&mut self, env: &Env) {
        self.at_key = 0.0;
        if env.w > 0.0 && env.h > 0.0 {
            let a = env.w / env.h;
            if (a - self.aspect).abs() > 1e-4 {
                self.aspect = a;
                self.relink();
            }
            if !self.inited {
                self.inited = true;
                for s in self.slots.iter_mut() {
                    if s.alive {
                        s.on = 1.0;
                    }
                }
            }
        }
    }

    fn step(&mut self, _env: &mut Env, dt: f32) {
        self.sim_step(dt);
    }

    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (env.w, env.h, env.s);
        // idle links: one stroke per alpha bucket (user 12-19: fainter, 0.18 instead of 0.3)
        const NB: usize = 6;
        let mut buckets: [Path; NB] = std::array::from_fn(|_| Path::new());
        let mut used = [false; NB];
        let lw = (1.0 * s).max(1.0);
        for sl in &self.slots {
            if sl.a < 0 || sl.on <= 0.01 {
                continue;
            }
            let (a, b) = (&self.sats[sl.a as usize], &self.sats[sl.b as usize]);
            let k = ((sl.on * NB as f32).ceil() as usize).clamp(1, NB) - 1;
            buckets[k].move_to(a.x * w, a.y * h);
            buckets[k].line_to(b.x * w, b.y * h);
            used[k] = true;
        }
        for k in 0..NB {
            if used[k] {
                let on = (k + 1) as f32 / NB as f32;
                let mut p = Paint::color(hexa("#e4eaff", 0.18 * on)).with_line_width(lw);
                p.set_line_cap(femtovg::LineCap::Butt);
                c.stroke_path(&buckets[k], &p);
            }
        }
        // hot links (laser messages): glow capsules + cores built as polygons and
        // batched per colour and brightness level (2 fills per level instead of 2 per link)
        const NH: usize = 6;
        let mut glow: [[Option<Path>; NH]; 2] = Default::default();
        let mut core: [[Option<Path>; NH]; 2] = Default::default();
        for sl in &self.slots {
            if sl.a < 0 || sl.hot <= 0.01 {
                continue;
            }
            let (a, b) = (&self.sats[sl.a as usize], &self.sats[sl.b as usize]);
            let (x1, y1, x2, y2) = (a.x * w, a.y * h, b.x * w, b.y * h);
            let len = ((x2 - x1).powi(2) + (y2 - y1).powi(2)).sqrt();
            if len < 0.5 {
                continue;
            }
            let k = ((sl.hot * NH as f32).ceil() as usize).clamp(1, NH) - 1;
            let (ux, uy) = ((x2 - x1) / len, (y2 - y1) / len);
            capsule(glow[sl.color][k].get_or_insert_with(Path::new), x1, y1, ux, uy, len, 3.5 * s);
            // core: 2 px bar
            let p = core[sl.color][k].get_or_insert_with(Path::new);
            let (nx, ny) = (-uy * s, ux * s);
            p.move_to(x1 - nx, y1 - ny);
            p.line_to(x2 - nx, y2 - ny);
            p.line_to(x2 + nx, y2 + ny);
            p.line_to(x1 + nx, y1 + ny);
            p.close();
        }
        for ci in 0..2 {
            for k in 0..NH {
                let hot = (k as f32 + 0.5) / NH as f32;
                if let Some(p) = &glow[ci][k] {
                    c.fill_path(p, &Paint::color(hexa(LASER[ci], 0.3 * hot)));
                }
            }
            for k in 0..NH {
                let hot = (k as f32 + 0.5) / NH as f32;
                if let Some(p) = &core[ci][k] {
                    c.fill_path(p, &Paint::color(lighter(LASER[ci], 1.35, hot)));
                }
            }
        }
        // uplink beam
        let u = &self.uplink;
        if u.on > 0.01 && u.sat >= 0 {
            let sat = &self.sats[u.sat as usize];
            c.save();
            let len = place(c, GROUND.0 * w, GROUND.1 * h, sat.x * w, sat.y * h);
            rrect(c, 0.0, -3.0 * s, len, 6.0 * s, hexa(LASER[u.color], 0.25 * u.on));
            fill_rect(c, 0.0, -0.75 * s, len, 1.5 * s, lighter(LASER[u.color], 1.4, u.on));
            c.restore();
        }
        // satellites: baked bar + dot sprite, all in one textured-quad draw
        if self.at_key != s {
            self.bake(c, s);
        }
        let (ox, oy) = self.sat_o;
        let quads = self.sats.iter().filter(|p| p.x > -0.01 && p.x < 1.01).map(|p| self.at.at(self.sat_cell, p.x * w - ox, p.y * h - oy)).collect();
        self.at.draw(c, quads, true, Color::white());
        // glints: the baked disc scaled to each radius, one draw per alpha level
        const NG: usize = 8;
        let mut gl: [Vec<femtovg::Quad>; NG] = Default::default();
        let half = self.disc.w / 2.0;
        for p in &self.sats {
            if p.glint > 0.003 {
                let k = ((p.glint * NG as f32).ceil() as usize).clamp(1, NG) - 1;
                let r = (5.0 + 14.0 * p.glint) * s / 2.0;
                let e = half * r / self.disc_r;
                let (x, y) = (p.x * w, p.y * h);
                gl[k].push(self.at.quad(self.disc, x - e, y - e, x + e, y + e));
            }
        }
        for (k, q) in gl.into_iter().enumerate() {
            if !q.is_empty() {
                let g = (k as f32 + 0.5) / NG as f32;
                self.at.draw(c, q, false, rgba(255, 255, 255, 0.55 * g));
            }
        }
    }
}
