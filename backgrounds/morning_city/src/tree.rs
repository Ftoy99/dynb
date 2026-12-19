//! Port of common/Tree.qml: cherry tree as a branch hierarchy with forward
//! kinematics (wind + gust sway, per-branch oscillation), blossom clusters on the
//! branch ends.
//!
//! Drawing: the tree is split into rigid groups, the trunk with its main limbs
//! (depth <= 1) and one group per depth-2 limb with everything above it. Each group
//! is painted once in a rest pose, anti-aliased at BAKE_S x resolution, into a limb
//! sprite and a blossom sprite; each frame a group is blitted rotated about its
//! joint by how far its root limb has swayed from rest (15 blits for the tree).

use super::{
    util::{clamp, hexa, Cv, Rng},
    Env,
};
use femtovg::{Color, ImageFlags, ImageId, Paint, Path, PixelFormat, RenderTarget};

const SEED: u32 = 77;
const SIZE: f32 = 1.0;
const COLS: [&str; 6] = ["#ffb3dc", "#ff8fca", "#f472b6", "#ffd1ea", "#e85aa8", "#c86bd8"];

struct Branch {
    p: i32,
    rel: f32,
    len: f32,
    th: f32,
    d: u32,
    ph: f32,
    fr: f32,
    amp: f32,
}

/// supersampling of the baked tree sprites (drawn scaled down: smooth edges)
const BAKE_S: f32 = 2.0;
/// wind of the rest pose the sprites are painted in (typical calm value)
const REST_WIND: f32 = 0.25;

/// baked image covering the rest-pose box x0, y0, w, h (screen pixels)
struct Sprite {
    img: ImageId,
    x0: f32,
    y0: f32,
    w: f32,
    h: f32,
}

/// rigid part of the tree: `root` limb and its descendants (group 0 = trunk + depth-1 limbs)
struct Group {
    root: usize,
    limbs: Vec<usize>,
    tips: Vec<usize>,
    limb: Option<Sprite>,
    bloom: Option<Sprite>,
    /// live placement: rest pivot -> drawn pivot, rotated by `rot` degrees
    pivot: (f32, f32),
    at: (f32, f32),
    rot: f32,
}

pub struct Tree {
    base_x: f32,
    base_y: f32,
    t: f32,
    gx: f32,
    flutter: f32,
    br: Vec<Branch>,
    tips: Vec<usize>,
    perch_idx: Vec<usize>,
    phs: Vec<f32>,
    // live kinematics (pixels)
    ang: Vec<f32>,
    sx: Vec<f32>,
    sy: Vec<f32>,
    ex: Vec<f32>,
    ey: Vec<f32>,
    spots: Vec<(f32, f32)>,
    // rest pose (pixels) for the current screen size
    rest_key: (f32, f32),
    r_ang: Vec<f32>,
    r_sx: Vec<f32>,
    r_sy: Vec<f32>,
    r_ex: Vec<f32>,
    r_ey: Vec<f32>,
    groups: Vec<Group>,
    group_of: Vec<usize>,
    baked_key: (f32, f32),
}

impl Tree {
    /// QML: Tree { baseX: 0.05; baseY: walkY (0.905); wind }
    pub fn new(base_x: f32, base_y: f32) -> Self {
        let mut r = Rng::new(SEED);
        let mut b: Vec<Branch> = vec![];
        let mut tips: Vec<usize> = vec![];
        grow(&mut r, &mut b, &mut tips, -1, 5.0, 0.15 * SIZE, 0.019 * SIZE, 0);
        // rest pose (height units) to pick perches right of the trunk, on screen
        let n = b.len();
        let mut ra = vec![0.0f32; n];
        let mut rx = vec![0.0f32; n];
        let mut c: Vec<usize> = vec![];
        for m in 0..n {
            let (pa, px) = if b[m].p < 0 { (0.0, 0.0) } else { (ra[b[m].p as usize], rx[b[m].p as usize]) };
            ra[m] = pa + b[m].rel;
            let s = (ra[m] * std::f32::consts::PI / 180.0).sin();
            let mid = px + 0.55 * b[m].len * s;
            rx[m] = px + b[m].len * s;
            let aa = ra[m].abs();
            if (b[m].d == 2 || b[m].d == 3) && mid > 0.03 && aa > 25.0 && aa < 110.0 && b[m].len > 0.025 {
                c.push(m);
            }
        }
        let mut pi = vec![];
        let step = (c.len() / 4).max(1);
        let mut cc = 0;
        while cc < c.len() && pi.len() < 4 {
            pi.push(c[cc]);
            cc += step;
        }
        let phs = b.iter().map(|x| x.ph).collect();
        // rigid groups: 0 = depth <= 1, then one per depth-2 limb (children follow parents)
        let mut group_of = vec![0usize; n];
        let mut groups = vec![Group { root: 0, limbs: vec![], tips: vec![], limb: None, bloom: None, pivot: (0.0, 0.0), at: (0.0, 0.0), rot: 0.0 }];
        for m in 0..n {
            if b[m].d == 2 {
                groups.push(Group { root: m, limbs: vec![], tips: vec![], limb: None, bloom: None, pivot: (0.0, 0.0), at: (0.0, 0.0), rot: 0.0 });
                group_of[m] = groups.len() - 1;
            } else if b[m].d > 2 {
                group_of[m] = group_of[b[m].p as usize];
            }
            groups[group_of[m]].limbs.push(m);
        }
        for (k, &ti) in tips.iter().enumerate() {
            groups[group_of[ti]].tips.push(k);
        }
        Tree {
            base_x,
            base_y,
            t: 0.0,
            gx: 0.0,
            flutter: 0.0,
            ang: vec![0.0; n],
            sx: vec![0.0; n],
            sy: vec![0.0; n],
            ex: vec![0.0; n],
            ey: vec![0.0; n],
            br: b,
            tips,
            perch_idx: pi,
            phs,
            spots: vec![],
            rest_key: (0.0, 0.0),
            r_ang: vec![0.0; n],
            r_sx: vec![0.0; n],
            r_sy: vec![0.0; n],
            r_ex: vec![0.0; n],
            r_ey: vec![0.0; n],
            groups,
            group_of,
            baked_key: (0.0, 0.0),
        }
    }

    /// forward kinematics: angles in degrees from vertical, clockwise positive
    pub fn step(&mut self, env: &Env, dt: f32) {
        self.t += dt;
        let n = self.br.len();
        if n == 0 {
            return;
        }
        let (w, h, wind) = (env.w, env.h, env.wind);
        let gt = clamp((wind - 0.4) / 0.8, 0.0, 1.0);
        self.gx += (gt - self.gx) * (dt * 1.5).min(1.0);
        self.flutter = self.gx.max(self.flutter * (-dt / 2.6).exp());
        let spd = 1.8 * (1.0 + 0.35 * self.flutter);
        for i in 0..n {
            let b = &self.br[i];
            self.phs[i] += dt * b.fr * spd;
            let d = b.d as f32;
            let sway = (wind * 1.5 + self.gx * 3.0) * (d * 0.8 + 0.25)
                + b.amp * (0.5 + wind + 0.9 * self.flutter) * self.phs[i].sin() * (0.4 + d * 0.55);
            let (bx, by, pa) = if b.p < 0 {
                (self.base_x * w, self.base_y * h, 0.0)
            } else {
                let p = b.p as usize;
                (self.ex[p], self.ey[p], self.ang[p])
            };
            let a = pa + b.rel + sway;
            self.ang[i] = a;
            self.sx[i] = bx;
            self.sy[i] = by;
            let rad = a.to_radians();
            let l = b.len * h;
            self.ex[i] = bx + l * rad.sin();
            self.ey[i] = by - l * rad.cos();
        }
        if self.rest_key != (w, h) {
            self.rest_pose(w, h);
        }
        // group placement: group 0 turns about the trunk base; a depth-2 group hangs
        // on the end of its parent as drawn by group 0 and turns about that joint
        let base = (self.base_x * w, self.base_y * h);
        let rot0 = self.ang[0] - self.r_ang[0];
        for g in self.groups.iter_mut() {
            let r = g.root;
            g.pivot = (self.r_sx[r], self.r_sy[r]);
            g.at = if r == 0 { base } else { xf(base, base, rot0, g.pivot) };
            g.rot = self.ang[r] - self.r_ang[r];
        }
        // perches on the limbs as drawn
        self.spots.clear();
        for &m in &self.perch_idx {
            let g = &self.groups[self.group_of[m]];
            let q = (self.r_sx[m] + 0.55 * (self.r_ex[m] - self.r_sx[m]), self.r_sy[m] + 0.55 * (self.r_ey[m] - self.r_sy[m]));
            let (x, y) = xf(g.pivot, g.at, g.rot, q);
            let y = (y - 0.5 * self.br[m].th * h) / h;
            self.spots.push((x / w, self.base_y + 0.006 - y));
        }
    }

    /// FK at a steady REST_WIND, no gust, no oscillation: the pose the sprites show
    fn rest_pose(&mut self, w: f32, h: f32) {
        for i in 0..self.br.len() {
            let b = &self.br[i];
            let sway = REST_WIND * 1.5 * (b.d as f32 * 0.8 + 0.25);
            let (bx, by, pa) = if b.p < 0 {
                (self.base_x * w, self.base_y * h, 0.0)
            } else {
                let p = b.p as usize;
                (self.r_ex[p], self.r_ey[p], self.r_ang[p])
            };
            let a = pa + b.rel + sway;
            self.r_ang[i] = a;
            self.r_sx[i] = bx;
            self.r_sy[i] = by;
            let (sn, cs) = a.to_radians().sin_cos();
            self.r_ex[i] = bx + b.len * h * sn;
            self.r_ey[i] = by - b.len * h * cs;
        }
        self.rest_key = (w, h);
    }

    /// live branch perch points for tree birds, as sim.js P.treeSpots:
    /// (x fraction of width, hy = height above ground as fraction of height)
    pub fn spots(&self) -> Vec<(f32, f32)> {
        self.spots.clone()
    }

    /// blossom cluster radius of tip branch `ti`
    fn bloom_rad(&self, ti: usize, h: f32) -> f32 {
        (0.035 + 0.025 * if self.br[ti].d >= 4 { 1.0 } else { 1.3 }) * h * SIZE
    }

    /// paint every group in the rest pose: limbs (+ sunrise rim) and blossoms
    fn bake(&mut self, c: &mut Cv, env: &Env) {
        let h = env.h;
        let sc = env.s;
        let trunk = hexa("#241a3e", 1.0);
        let rim = hexa("#ff8cc6", 0.35);
        for gi in 0..self.groups.len() {
            for sp in [self.groups[gi].limb.take(), self.groups[gi].bloom.take()].into_iter().flatten() {
                c.delete_image(sp.img);
            }
            // limbs: box around the rest segments
            let mut bb = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for &i in &self.groups[gi].limbs {
                let r = (self.br[i].th * h).max(1.5);
                for (x, y) in [(self.r_sx[i], self.r_sy[i]), (self.r_ex[i], self.r_ey[i])] {
                    bb = (bb.0.min(x - r), bb.1.min(y - r), bb.2.max(x + r), bb.3.max(y + r));
                }
            }
            let limbs = self.groups[gi].limbs.clone();
            let limb = bake_box(c, bb, |c| {
                let mut tp = Path::new();
                let mut rp = Path::new();
                for &i in &limbs {
                    let b = &self.br[i];
                    let w = (b.th * h).max(1.5);
                    let (sn, cs) = self.r_ang[i].to_radians().sin_cos();
                    let (ox, oy) = (self.r_sx[i], self.r_sy[i]);
                    let tf = |x: f32, y: f32| (ox + x * cs - y * sn, oy + x * sn + y * cs);
                    // tapered limb (base width -> child width) with round joints, so
                    // limbs flow into each other instead of meeting as square sticks
                    let (l, wt) = (b.len * h, (w * 0.62).max(1.2));
                    let q = [tf(-w / 2.0, 0.0), tf(w / 2.0, 0.0), tf(wt / 2.0, -l), tf(-wt / 2.0, -l)];
                    tp.move_to(q[0].0, q[0].1);
                    for v in &q[1..] {
                        tp.line_to(v.0, v.1);
                    }
                    tp.close();
                    if b.p >= 0 {
                        tp.circle(ox, oy, w / 2.0); // the trunk foot stays flat on the ground
                    }
                    let e = tf(0.0, -l);
                    tp.circle(e.0, e.1, wt / 2.0);
                    // sunrise rim on the right side (under ~1 px wide it is invisible: skipped)
                    // (tapers with the limb, stays inside its right edge)
                    let rw = w * 0.28;
                    if rw >= 0.9 {
                        let k = wt / w;
                        let q = [tf(0.12 * w, 0.0), tf(0.4 * w, 0.0), tf(0.4 * w * k, -l), tf(0.12 * w * k, -l)];
                        rp.move_to(q[0].0, q[0].1);
                        for v in &q[1..] {
                            rp.line_to(v.0, v.1);
                        }
                        rp.close();
                    }
                }
                c.fill_path(&tp, &Paint::color(trunk));
                c.fill_path(&rp, &Paint::color(rim));
            });
            self.groups[gi].limb = Some(limb);
            // blossoms: same clusters (seeded per tip) as the old per-tip sprites
            let tips = self.groups[gi].tips.clone();
            if tips.is_empty() {
                continue;
            }
            let mut bb = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for &k in &tips {
                let ti = self.tips[k];
                let r = self.bloom_rad(ti, h) * 1.15 + 7.0 * sc;
                let (x, y) = (self.r_ex[ti], self.r_ey[ti]);
                bb = (bb.0.min(x - r), bb.1.min(y - r), bb.2.max(x + r), bb.3.max(y + r));
            }
            let bloom = bake_box(c, bb, |c| {
                for &k in &tips {
                    let ti = self.tips[k];
                    let rad = self.bloom_rad(ti, h);
                    let rot = (self.r_ang[ti] - self.br[ti].rel) * 0.35;
                    c.save();
                    c.translate(self.r_ex[ti], self.r_ey[ti]);
                    c.rotate(rot.to_radians());
                    let mut r = Rng::new(SEED * 31 + k as u32 * 7 + 1);
                    for _ in 0..120 {
                        let a = r.next_f64() as f32 * std::f32::consts::TAU;
                        let d = (r.next_f64() as f32).sqrt() * rad;
                        let x = a.cos() * d * 1.15;
                        let y = a.sin() * d * 0.8;
                        let top = y / rad;
                        let alpha = 0.5 + r.next() * 0.45;
                        let ci = if top < -0.25 { (r.next() * 2.0) as usize * 3 } else { (r.next() * 6.0) as usize };
                        let sz = (4.0 + r.next() * 9.0) * sc;
                        let mut p = Path::new();
                        // QML ellipse(x - sz/2, y - sz/2, sz, sz*0.8): bounding box
                        p.ellipse(x, y - 0.1 * sz, sz / 2.0, sz * 0.4);
                        c.fill_path(&p, &Paint::color(hexa(COLS[ci.min(5)], alpha)));
                    }
                    c.restore();
                }
            });
            self.groups[gi].bloom = Some(bloom);
        }
        self.baked_key = (env.w, env.h);
    }

    pub fn draw(&mut self, c: &mut Cv, env: &Env) {
        if self.baked_key != (env.w, env.h) || self.rest_key != (env.w, env.h) {
            if self.rest_key != (env.w, env.h) {
                self.rest_pose(env.w, env.h);
            }
            self.bake(c, env);
        }
        // all limbs first, then all blossoms (as the vector version drew them)
        for pass in 0..2 {
            for g in &self.groups {
                let sp = if pass == 0 { g.limb.as_ref() } else { g.bloom.as_ref() };
                let Some(sp) = sp else { continue };
                c.save();
                c.translate(g.at.0, g.at.1);
                c.rotate(g.rot.to_radians());
                c.translate(-g.pivot.0, -g.pivot.1);
                let mut p = Path::new();
                p.rect(sp.x0, sp.y0, sp.w, sp.h);
                let mut pi = Paint::image(sp.img, sp.x0, sp.y0, sp.w, sp.h, 0.0, 1.0);
                pi.set_anti_alias(false); // transparent margins: no edge to smooth
                c.fill_path(&p, &pi);
                c.restore();
            }
        }
    }
}

/// rotate point `q` by `deg` about `pivot`, then move `pivot` to `at`
fn xf(pivot: (f32, f32), at: (f32, f32), deg: f32, q: (f32, f32)) -> (f32, f32) {
    let (sn, cs) = deg.to_radians().sin_cos();
    let (dx, dy) = (q.0 - pivot.0, q.1 - pivot.1);
    (at.0 + dx * cs - dy * sn, at.1 + dx * sn + dy * cs)
}

/// paint `f` (screen coordinates) inside box (x0, y0, x1, y1) into a BAKE_S x image
fn bake_box(c: &mut Cv, bb: (f32, f32, f32, f32), f: impl FnOnce(&mut Cv)) -> Sprite {
    let (x0, y0) = ((bb.0).floor() - 2.0, (bb.1).floor() - 2.0);
    let (iw, ih) = (((bb.2 - x0 + 2.0) * BAKE_S).ceil(), ((bb.3 - y0 + 2.0) * BAKE_S).ceil());
    let img = c
        .create_image_empty(iw as usize, ih as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
        .expect("tree sprite");
    c.set_render_target(RenderTarget::Image(img));
    c.clear_rect(0, 0, iw as u32, ih as u32, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
    c.save();
    c.reset_transform();
    c.scale(BAKE_S, BAKE_S);
    c.translate(-x0, -y0);
    f(c);
    c.restore();
    c.set_render_target(RenderTarget::Screen);
    Sprite { img, x0, y0, w: iw / BAKE_S, h: ih / BAKE_S }
}

#[allow(clippy::too_many_arguments)]
fn grow(r: &mut Rng, b: &mut Vec<Branch>, t: &mut Vec<usize>, parent: i32, rel: f32, len: f32, th: f32, d: u32) {
    let i = b.len();
    let ph = r.next() * std::f32::consts::TAU;
    let fr = 0.6 + r.next() * 0.7;
    let amp = 0.4 + r.next() * 0.6;
    b.push(Branch { p: parent, rel, len, th, d, ph, fr, amp });
    if d >= 4 || len < 0.022 {
        t.push(i);
        return;
    }
    let kids = if d == 0 {
        3
    } else if r.next() < 0.65 {
        2
    } else {
        3
    };
    for k in 0..kids {
        let spread = if kids == 2 {
            (if k > 0 { 1.0 } else { -1.0 }) * (18.0 + r.next() * 18.0)
        } else {
            (k as f32 - 1.0) * (26.0 + r.next() * 12.0)
        };
        let jitter = (r.next() - 0.5) * 8.0;
        let nrel = spread + jitter + if d == 0 { 6.0 } else { 0.0 };
        let nlen = len * (0.66 + r.next() * 0.14);
        grow(r, b, t, i as i32, nrel, nlen, th * 0.62, d + 1);
    }
    if d >= 2 && r.next() < 0.45 {
        t.push(i);
    }
}
