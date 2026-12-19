//! Port of common/Tree.qml: cherry tree as a branch hierarchy with forward
//! kinematics (wind + gust sway, per-branch oscillation), blossom clusters on the
//! branch ends. Blossoms are painted once into small sprites and blitted rotated
//! and scaled each frame; limbs are drawn directly (about a hundred small paths).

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

struct Sprite {
    img: ImageId,
    w: f32,
    h: f32,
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
    sprites: Vec<Sprite>,
    sprite_h: f32,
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
            sprites: vec![],
            sprite_h: 0.0,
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
        self.spots.clear();
        for &m in &self.perch_idx {
            let x = (self.sx[m] + 0.55 * (self.ex[m] - self.sx[m])) / w;
            let y = (self.sy[m] + 0.55 * (self.ey[m] - self.sy[m]) - 0.5 * self.br[m].th * h) / h;
            self.spots.push((x, self.base_y + 0.006 - y));
        }
    }

    /// live branch perch points for tree birds, as sim.js P.treeSpots:
    /// (x fraction of width, hy = height above ground as fraction of height)
    pub fn spots(&self) -> Vec<(f32, f32)> {
        self.spots.clone()
    }

    fn rebuild_sprites(&mut self, c: &mut Cv, env: &Env) {
        for s in self.sprites.drain(..) {
            c.delete_image(s.img);
        }
        let sc = env.s;
        for (index, &ti) in self.tips.iter().enumerate() {
            let rad = (0.035 + 0.025 * if self.br[ti].d >= 4 { 1.0 } else { 1.3 }) * env.h * SIZE;
            let (cw, ch) = ((rad * 2.4).ceil().max(2.0), (rad * 2.0).ceil().max(2.0));
            let img = c
                .create_image_empty(cw as usize, ch as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
                .expect("bloom sprite");
            c.set_render_target(RenderTarget::Image(img));
            c.clear_rect(0, 0, cw as u32, ch as u32, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
            let mut r = Rng::new((SEED * 31 + index as u32 * 7 + 1) as u32);
            let (cx, cy) = (cw / 2.0, ch / 2.0);
            for _ in 0..120 {
                let a = r.next_f64() as f32 * 6.283;
                let d = (r.next_f64() as f32).sqrt() * rad;
                let x = cx + a.cos() * d * 1.15;
                let y = cy + a.sin() * d * 0.8;
                let top = (y - cy) / rad;
                let alpha = 0.5 + r.next() * 0.45;
                let ci = if top < -0.25 { (r.next() * 2.0) as usize * 3 } else { (r.next() * 6.0) as usize };
                let sz = (4.0 + r.next() * 9.0) * sc;
                let mut p = Path::new();
                // QML ellipse(x - sz/2, y - sz/2, sz, sz*0.8): bounding box
                p.ellipse(x, y - 0.1 * sz, sz / 2.0, sz * 0.4);
                c.fill_path(&p, &Paint::color(hexa(COLS[ci.min(5)], alpha)));
            }
            c.set_render_target(RenderTarget::Screen);
            self.sprites.push(Sprite { img, w: cw, h: ch });
        }
        self.sprite_h = env.h;
    }

    pub fn draw(&mut self, c: &mut Cv, env: &Env) {
        if self.sprites.len() != self.tips.len() || self.sprite_h != env.h {
            self.rebuild_sprites(c, env);
        }
        let h = env.h;
        let trunk = hexa("#241a3e", 1.0);
        let rim = hexa("#ff8cc6", 0.35);
        // all limbs of one colour go into ONE path (points rotated on the CPU): one draw call
        let mut tp = Path::new();
        let mut rp = Path::new();
        for (i, b) in self.br.iter().enumerate() {
            let w = (b.th * h).max(1.5);
            let hh = b.len * h + w * 0.4;
            let (sn, cs) = self.ang[i].to_radians().sin_cos();
            let (ox, oy) = (self.sx[i], self.sy[i]);
            let tf = |x: f32, y: f32| (ox + x * cs - y * sn, oy + x * sn + y * cs);
            // thin twigs: the round ends are sub-pixel, a plain rect looks the same
            add_rrect(&mut tp, &tf, -w / 2.0, -hh, w, hh, if w < 3.0 { 0.0 } else { w / 2.0 });
            // sunrise rim on the right side (under ~1 px wide it is invisible: skipped)
            let rw = w * 0.28;
            if rw >= 0.9 {
                add_rrect(&mut rp, &tf, -w / 2.0 + w * 0.62, -hh, rw, hh, rw / 2.0);
            }
        }
        let mut pt = Paint::color(trunk);
        pt.set_anti_alias(false);
        c.fill_path(&tp, &pt);
        c.fill_path(&rp, &Paint::color(rim));
        let wind = env.wind;
        for (k, &j) in self.tips.iter().enumerate() {
            let sp = &self.sprites[k];
            let sc = 1.0 + (0.03 * wind + 0.02 * self.flutter) * (self.phs[j] * 2.5).sin();
            let rot = (self.ang[j] - self.br[j].rel) * 0.35 + 2.5 * self.flutter * (self.phs[j] * 1.7 + 1.0).sin();
            c.save();
            c.translate(self.ex[j], self.ey[j]);
            c.rotate(rot.to_radians());
            c.scale(sc, sc);
            let mut p = Path::new();
            p.rect(-sp.w / 2.0, -sp.h / 2.0, sp.w, sp.h);
            let mut pi = Paint::image(sp.img, -sp.w / 2.0, -sp.h / 2.0, sp.w, sp.h, 0.0, 1.0);
            pi.set_anti_alias(false); // transparent margins: no edge to smooth
            c.fill_path(&p, &pi);
            c.restore();
        }
    }
}

/// rounded rect (radius r, 0 = plain rect) with every point mapped through `tf`
fn add_rrect(p: &mut Path, tf: &impl Fn(f32, f32) -> (f32, f32), x: f32, y: f32, w: f32, h: f32, r: f32) {
    let mut m = |v: (f32, f32), first: bool| {
        let q = tf(v.0, v.1);
        if first {
            p.move_to(q.0, q.1);
        } else {
            p.line_to(q.0, q.1);
        }
    };
    if r <= 0.0 {
        m((x, y), true);
        m((x + w, y), false);
        m((x + w, y + h), false);
        m((x, y + h), false);
        p.close();
        return;
    }
    let mut lp = Path::new();
    lp.rounded_rect(x, y, w, h, r);
    for v in lp.verbs() {
        match v {
            femtovg::Verb::MoveTo(a, b) => {
                let q = tf(a, b);
                p.move_to(q.0, q.1)
            }
            femtovg::Verb::LineTo(a, b) => {
                let q = tf(a, b);
                p.line_to(q.0, q.1)
            }
            femtovg::Verb::BezierTo(a, b, c, d, e, f) => {
                let (q1, q2, q3) = (tf(a, b), tf(c, d), tf(e, f));
                p.bezier_to(q1.0, q1.1, q2.0, q2.1, q3.0, q3.1)
            }
            femtovg::Verb::Close => p.close(),
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn grow(r: &mut Rng, b: &mut Vec<Branch>, t: &mut Vec<usize>, parent: i32, rel: f32, len: f32, th: f32, d: u32) {
    let i = b.len();
    let ph = r.next() * 6.28;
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
