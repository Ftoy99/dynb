//! Port of common/Promenade.qml + common/Lamp.qml + sim.js createFlicker/stepFlicker.
//! Foreground promenade: tiled walkway, railing, overflowing bin, white flag on
//! the railing, 3 flickering street lamps with light cones and pools, the vending
//! machine (display flicker), and the owned tree / pigeons / people.
//!
//! Layers (same depth order as the QML items):
//!   fg sprite (walkway, tiles, railing, bin, litter, flag pole)
//!   tree -> flag -> lamp cones + pools -> post sprites (posts, collars, bases)
//!   -> halos + lanterns + moths (live) -> pigeons -> vend spill -> vend + display
//!   glow -> people

use super::city::{level, Atlas, Spr as Cell};
use super::people::People;
use super::pigeons::Pigeons;
use super::tree::Tree;
use super::util::{bake_image, fill_circle, fill_rect, hexa, rgba, Cv, Rng};
use super::{Env, Part};
use femtovg::{imgref::Img, rgb::RGBA8, Color, ImageFlags, ImageId, Paint, Path};

const WALK_Y: f32 = 0.905;
const RAIL_TOP: f32 = 0.842;
const VEND_X: f32 = 0.86;
const BIN_X: f32 = 0.405;
// user 12-19: 3 lamps, spaced wider (was 5: 0.2 0.36 0.53 0.7 0.975)
const LAMP_XS: [f32; 3] = [0.22, 0.52, 0.77];
const HEAD_Y: f32 = 0.47;
const POOL_Y: f32 = WALK_Y + 0.03;
/// lamp head (lantern + cap + fin) baked at this many light levels (+ one "off" cell)
const HEAD_LV: usize = 24;
/// lamp head box around the head point, in 1440p pixels (x0, y0, x1, y1)
const HEAD_BOX: (f32, f32, f32, f32) = (-19.0, -47.0, 19.0, 32.0);

static VENDING_PNG: &[u8] = include_bytes!("../assets/vending.png");

/// sim.js createFlicker / stepFlicker
struct Flicker {
    rng: Rng,
    rate: f32,
    depth: f32,
    base: f32,
    dip: f32,
    value: f32,
    out_rate: f32,
    phase: u8,
    pt: f32,
}
impl Flicker {
    fn new(seed: u32, rate: f32, depth: f32, out_rate: f32) -> Self {
        Flicker { rng: Rng::new(seed), rate, depth, base: 1.0, dip: 0.0, value: 1.0, out_rate, phase: 0, pt: 0.0 }
    }
    fn step(&mut self, dt: f32) -> f32 {
        let r = &mut self.rng;
        if self.phase > 0 {
            self.pt -= dt;
            if self.phase == 2 {
                self.value = self.base * 0.03;
            } else {
                self.value = if r.next() < 0.45 { self.base * 0.06 } else { self.base * (0.7 + 0.3 * r.next()) };
            }
            if self.pt <= 0.0 {
                if self.phase == 1 {
                    self.phase = 2;
                    self.pt = 1.2 + r.next() * 4.0;
                } else if self.phase == 2 {
                    self.phase = 3;
                    self.pt = 0.4 + r.next() * 0.9;
                } else {
                    self.phase = 0;
                    self.value = self.base;
                }
            }
            return self.value;
        }
        if self.out_rate > 0.0 && r.next() < self.out_rate * dt {
            self.phase = 1;
            self.pt = 0.3 + r.next() * 0.6;
            return self.value;
        }
        if self.dip > 0.0 {
            self.dip -= dt;
            self.value = self.base * (1.0 - self.depth * (0.5 + 0.5 * r.next()));
            if self.dip <= 0.0 {
                self.value = self.base;
            }
        } else if r.next() < self.rate * dt {
            self.dip = 0.05 + r.next() * 0.4;
        } else {
            self.value = self.base * (0.96 + 0.04 * r.next());
        }
        self.value
    }
}

struct Lamp {
    flick: Flicker,
    level: f32,
    moth_spread: f32,
}

/// pre-rendered image placed at integer screen coordinates
struct Spr {
    img: ImageId,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
struct LampSpr {
    ground: Spr,
    post: Spr,
    halo: Spr,
    /// head cells (HEAD_LV + 1 levels, cell 0 = off) and their screen top-left
    head: Cell,
    hx: f32,
    hy: f32,
}

/// paint `f` (local coordinates, origin = world point (ax, ay)) into an image covering
/// local box x0..x1, y0..y1. The image is later blitted at integer pixels, so the result
/// matches direct drawing at (ax, ay).
#[allow(clippy::too_many_arguments)]
fn bake(c: &mut Cv, ax: f32, ay: f32, x0: f32, y0: f32, x1: f32, y1: f32, f: impl FnOnce(&mut Cv)) -> Spr {
    let (ix, iy) = (ax.floor(), ay.floor());
    let (ox, oy) = ((x0 + ax - ix).floor() - 1.0, (y0 + ay - iy).floor() - 1.0);
    let (w, h) = (((x1 + ax - ix).ceil() + 1.0 - ox).max(2.0), ((y1 + ay - iy).ceil() + 1.0 - oy).max(2.0));
    let img = bake_image(c, w as u32, h as u32, |c| {
        c.save();
        c.translate(ax - ix - ox, ay - iy - oy);
        f(c);
        c.restore();
    });
    Spr { img, x: ix + ox, y: iy + oy, w, h }
}
fn blit(c: &mut Cv, s: &Spr, alpha: f32) {
    let mut p = Path::new();
    p.rect(s.x, s.y, s.w, s.h);
    let mut pi = Paint::image(s.img, s.x, s.y, s.w, s.h, 0.0, alpha);
    pi.set_anti_alias(false);
    c.fill_path(&p, &pi);
}

pub struct Promenade {
    seed: u32,
    tree: Tree,
    pigeons: Pigeons,
    people: People,
    lamps: Vec<Lamp>,
    spr: Vec<LampSpr>,
    spr_key: (f32, f32),
    heads: Atlas,
    /// moth disc (mask) in `heads`, baked at twice its size
    moth: Cell,
    vend_flick: Flicker,
    vend_level: f32,
    vend_flash: f32,
    vend_img: Option<ImageId>,
    flag_t: f32,
    /// static foreground (bottom band of the screen only)
    fg: Option<Spr>,
    flag_top: [(f32, f32); 9],
    flag_bot: [(f32, f32); 9],
}

impl Promenade {
    #[allow(clippy::too_many_arguments, unused_variables)]
    pub fn new(seed: u32) -> Self {
        // (seed offset, rate, depth, outRate); depth default 0.7
        let cfg = [(1, 0.04, 0.7, 0.004), (3, 0.35, 0.9, 0.03), (6, 0.08, 0.6, 0.008)]; // middle lamp = bad bulb
        let lamps = cfg
            .iter()
            .map(|&(o, rate, depth, out)| Lamp { flick: Flicker::new(seed + o, rate, depth, out), level: 1.0, moth_spread: 1.0 })
            .collect();
        Promenade {
            seed,
            tree: Tree::new(0.05, WALK_Y),
            pigeons: Pigeons::new(seed + 5, BIN_X, 2, 3, 3, WALK_Y + 0.006 - RAIL_TOP),
            people: People::new(seed, 7, VEND_X, 2),
            lamps,
            spr: vec![],
            spr_key: (0.0, 0.0),
            heads: Atlas::default(),
            moth: Cell::default(),
            vend_flick: Flicker::new(seed + 7, 0.08, 0.4, 0.0),
            vend_level: 1.0,
            vend_flash: 0.0,
            vend_img: None,
            flag_t: 0.0,
            fg: None,
            flag_top: [(0.0, 0.0); 9],
            flag_bot: [(0.0, 0.0); 9],
        }
    }
}

fn lane_y(h: f32, lane: f32) -> f32 {
    (0.918 + 0.06 * lane) * h
}

/// Qt context2d ellipse(x, y, w, h) = ellipse in that bounding box
fn qt_ellipse(c: &mut Cv, x: f32, y: f32, w: f32, h: f32, col: Color) {
    let mut p = Path::new();
    p.ellipse(x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0);
    c.fill_path(&p, &Paint::color(col));
}

fn rrect(c: &mut Cv, x: f32, y: f32, w: f32, h: f32, r: f32, col: Color) {
    let mut p = Path::new();
    p.rounded_rect(x, y, w, h, r);
    c.fill_path(&p, &Paint::color(col));
}

/// Promenade.qml `fg` canvas + the flag pole (static, painted once)
fn paint_fg(c: &mut Cv, seed: u32, w: f32, h: f32) {
    let s = h / 1440.0;
    // walkway
    let mut p = Path::new();
    p.rect(0.0, WALK_Y * h, w, h - WALK_Y * h);
    c.fill_path(&p, &Paint::linear_gradient(0.0, WALK_Y * h, 0.0, h, Color::hex("#2a2f66"), Color::hex("#14183a")));
    // paving tiles: rows grow toward the viewer, joints staggered
    let (mut y0, mut rh, mut row) = (WALK_Y * h, 0.011 * h, 0);
    let mut r = Rng::new(seed + 3);
    while y0 < h {
        let tw = rh * 3.4;
        let off = (row % 2) as f32 * tw * 0.5;
        fill_rect(c, 0.0, y0, w, (rh * 0.07).max(1.0), rgba(10, 12, 40, 0.55));
        fill_rect(c, 0.0, y0 + rh * 0.07, w, (rh * 0.05).max(1.0), rgba(255, 170, 220, 0.1 - row as f32 * 0.012));
        let mut joints = Path::new();
        let mut tx = -off;
        while tx < w {
            joints.rect(tx, y0, (rh * 0.07).max(1.0), rh);
            if r.next() < 0.25 {
                let a = 0.015 + r.next() * 0.03;
                fill_rect(c, tx + 2.0, y0 + 2.0, tw - 4.0, rh - 3.0, rgba(255, 255, 255, a));
            }
            tx += tw;
        }
        c.fill_path(&joints, &Paint::color(rgba(10, 12, 40, 0.45)));
        y0 += rh;
        rh *= 1.28;
        row += 1;
    }
    fill_rect(c, 0.0, WALK_Y * h, w, 2.0 * s, rgba(255, 150, 210, 0.55));
    // railing
    let rail = Color::hex("#1b2152");
    let mut rp = Path::new();
    rp.rect(0.0, RAIL_TOP * h, w, 5.0 * s);
    rp.rect(0.0, (WALK_Y - 0.012) * h, w, 4.0 * s);
    let mut x = 4.0 * s;
    while x < w {
        rp.rect(x, RAIL_TOP * h, 2.6 * s, (WALK_Y - RAIL_TOP) * h);
        x += 13.0 * s;
    }
    c.fill_path(&rp, &Paint::color(rail));
    fill_rect(c, 0.0, RAIL_TOP * h, w, 1.5 * s, rgba(255, 160, 215, 0.5));
    // overflowing bin
    let (bx, bb, bh, bw) = (BIN_X * w, (WALK_Y + 0.006) * h, 0.075 * h, 0.046 * h);
    let trash: [(&str, f32, f32, f32, f32); 6] = [
        ("#3a2550", -0.2, 0.05, 0.55, 0.4),
        ("#2c2f6e", 0.25, 0.08, 0.5, 0.36),
        ("#46306a", 0.0, 0.22, 0.48, 0.38),
        ("#ff6fb5", -0.32, 0.12, 0.14, 0.22),
        ("#6fe0ff", 0.34, 0.26, 0.12, 0.2),
        ("#d9c6ff", 0.12, 0.33, 0.3, 0.16),
    ];
    for &(col, a, b, cw, ch) in trash.iter() {
        qt_ellipse(c, bx + a * bw - cw * bw / 2.0, bb - bh - b * bh - ch * bh / 2.0 + 0.1 * bh, cw * bw, ch * bh, Color::hex(col));
    }
    let mut body = Path::new();
    body.move_to(bx - bw / 2.0, bb - bh);
    body.line_to(bx + bw / 2.0, bb - bh);
    body.line_to(bx + bw * 0.42, bb);
    body.line_to(bx - bw * 0.42, bb);
    body.close();
    let bg = Paint::linear_gradient_stops(
        bx - bw / 2.0,
        0.0,
        bx + bw / 2.0,
        0.0,
        [(0.0, Color::hex("#1a2150")), (0.7, Color::hex("#2a3378")), (1.0, Color::hex("#ff8cc6"))],
    );
    c.fill_path(&body, &bg);
    let mut ribs = Path::new();
    for rb in -2..=2 {
        ribs.rect(bx + rb as f32 * bw * 0.17 - 1.0, bb - bh * 0.85, (1.5 * s).max(1.0), bh * 0.75);
    }
    c.fill_path(&ribs, &Paint::color(rgba(10, 12, 40, 0.45)));
    fill_rect(c, bx - bw * 0.55, bb - bh - 0.08 * bh, bw * 1.1, 0.1 * bh, Color::hex("#151a44"));
    // litter on the ground
    qt_ellipse(c, bx + bw * 0.7, bb - 0.02 * h * 0.3, bw * 0.25, bw * 0.16, hexa("#d9c6ff", 0.8));
    qt_ellipse(c, bx - bw * 1.1, bb - 0.004 * h, bw * 0.2, bw * 0.13, hexa("#d9c6ff", 0.8));
    fill_rect(c, bx + bw * 1.15, bb - bw * 0.12, bw * 0.24, bw * 0.12, Color::hex("#6fe0ff"));
    // flag pole + knob: in QML it comes after the tree, but the tree (x 0.05)
    // never reaches x 0.615, so it can live in this cache.
    let (px, py) = (0.615 * w, (RAIL_TOP - 0.1) * h);
    fill_rect(c, px, py, 2.5 * s, 0.1 * h + 4.0 * s, Color::hex("#2c3b8e"));
    let mut k = Path::new();
    k.circle(px - 2.0 * s + 3.5 * s, py - 4.0 * s + 3.5 * s, 3.5 * s);
    c.fill_path(&k, &Paint::color(Color::hex("#ffd2ea")));
}

/// top of the fg sprite (flag pole knob; everything else in it is lower)
fn fg_top(h: f32) -> f32 {
    (RAIL_TOP - 0.1) * h - 12.0 * h / 1440.0
}

/// Lamp.qml static parts below the halo: post, collars, base, base rim
/// (local coordinates, origin = lamp foot)
fn paint_post(c: &mut Cv, h: f32) {
    let s = h / 1440.0;
    let head_off = (HEAD_Y - WALK_Y) * h;
    {
        c.save();
        // post: slim tapered column, rim light on the right
        let mut p = Path::new();
        p.move_to(-3.2 * s, head_off + 34.0 * s);
        p.line_to(3.2 * s, head_off + 34.0 * s);
        p.line_to(5.0 * s, -30.0 * s);
        p.line_to(-5.0 * s, -30.0 * s);
        p.close();
        let g = Paint::linear_gradient_stops(
            -5.0 * s,
            0.0,
            5.0 * s,
            0.0,
            [
                (0.0, Color::hex("#101438")),
                (0.55, Color::hex("#1c2258")),
                (0.85, Color::hex("#3a3a86")),
                (1.0, Color::hex("#ff9ad0")),
            ],
        );
        c.fill_path(&p, &g);
        // collars
        for m in [0.0f32, 0.5] {
            let y = head_off + 34.0 * s + m * (-head_off - 64.0 * s);
            rrect(c, -6.5 * s, y, 13.0 * s, 3.5 * s, 1.75 * s, Color::hex("#1a1f52"));
            rrect(c, -6.5 * s + 10.0 * s, y, 3.0 * s, 3.5 * s, 1.5 * s, hexa("#ff9ad0", 0.55));
        }
        // stepped, flared base
        let mut b = Path::new();
        b.move_to(-6.0 * s, -40.0 * s);
        b.line_to(6.0 * s, -40.0 * s);
        b.quad_to(6.0 * s, -12.0 * s, 14.0 * s, -6.0 * s);
        b.line_to(17.0 * s, -6.0 * s);
        b.line_to(17.0 * s, 0.0);
        b.line_to(-17.0 * s, 0.0);
        b.line_to(-17.0 * s, -6.0 * s);
        b.line_to(-14.0 * s, -6.0 * s);
        b.quad_to(-6.0 * s, -12.0 * s, -6.0 * s, -40.0 * s);
        b.close();
        c.fill_path(&b, &Paint::color(Color::hex("#141945")));
        fill_rect(c, 6.0 * s, -40.0 * s, 1.6 * s, 22.0 * s, hexa("#ff9ad0", 0.4));
        c.restore();
    }
}

/// Lamp.qml head at light level `lv` (local coordinates, origin = head point):
/// lantern body, glow, bulb, filament, highlight, cap + arm, fin
fn paint_head(c: &mut Cv, s: f32, lv: f32) {
    let shell_fill = Paint::linear_gradient_stops(
        -12.0 * s,
        0.0,
        12.0 * s,
        0.0,
        [(0.0, Color::hex("#1b2155")), (0.7, Color::hex("#283073")), (1.0, Color::hex("#4a4896"))],
    );
    let glow_fill = Paint::linear_gradient_stops(
        0.0,
        -17.0 * s,
        0.0,
        21.0 * s,
        [(0.0, Color::hex("#fff4fa")), (0.55, Color::hex("#ffb8de")), (1.0, Color::hex("#f080c0"))],
    );
    let shell = shell_path(s, 11.0, 8.0, -18.0, 14.0);
    let glow = shell_path(s, 10.5, 7.4, -17.0, 13.0);
    rrect(c, -9.0 * s, 24.0 * s, 18.0 * s, 6.0 * s, 3.0 * s, Color::hex("#181d4c"));
    c.fill_path(&shell, &shell_fill);
    c.stroke_path(&shell, &Paint::color(Color::hex("#171c4a")).with_line_width(2.2 * s));
    if lv > 0.001 {
        c.save();
        c.set_global_alpha(lv);
        c.fill_path(&glow, &glow_fill);
        c.restore();
        rrect(c, -3.0 * s, -10.0 * s, 6.0 * s, 20.0 * s, 3.0 * s, hexa("#ffffff", lv * 0.9));
    }
    if lv > 0.04 && lv < 0.5 {
        rrect(c, -1.6 * s, -3.0 * s, 3.2 * s, 7.0 * s, 1.6 * s, hexa("#ffd2ec", 0.85));
    }
    rrect(c, -8.0 * s, -14.0 * s, 2.2 * s, 26.0 * s, 1.1 * s, hexa("#ffffff", 0.16 + 0.22 * lv));
    let mut cap = Path::new();
    cap.move_to(-17.0 * s, -17.0 * s);
    cap.line_to(17.0 * s, -17.0 * s);
    cap.quad_to(10.0 * s, -28.0 * s, 0.0, -34.0 * s);
    cap.quad_to(-10.0 * s, -28.0 * s, -17.0 * s, -17.0 * s);
    cap.close();
    cap.rect(-s, -44.0 * s, 2.0 * s, 11.0 * s);
    c.fill_path(&cap, &Paint::color(Color::hex("#151a48")));
    // swept arm: 9x2.2 rect rotated 28 deg about its centre
    c.save();
    c.translate(6.0 * s + 4.5 * s, -28.0 * s + 1.1 * s);
    c.rotate(28f32.to_radians());
    rrect(c, -4.5 * s, -1.1 * s, 9.0 * s, 2.2 * s, 1.1 * s, hexa("#ff9ad0", 0.5));
    c.restore();
    let mut fin = Path::new();
    fin.circle(0.0, -46.0 * s + 2.6 * s, 2.6 * s);
    c.fill_path(&fin, &Paint::color(hexa("#ff9ad0", 0.5 + 0.5 * lv)));
}

fn shell_path(s: f32, half: f32, bot: f32, top: f32, ctrl: f32) -> Path {
    let mut p = Path::new();
    p.move_to(-half * s, top * s);
    p.line_to(half * s, top * s);
    let yb = (4.0 - top) * s; // 22 for the shell (top -18), 21 for the glow (top -17)
    p.quad_to(ctrl * s, 2.0 * s, bot * s, yb);
    p.line_to(-bot * s, yb);
    p.quad_to(-ctrl * s, 2.0 * s, -half * s, top * s);
    p.close();
    p
}

impl Promenade {
    fn draw_flag(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (env.w, env.h, env.s);
        let size = 0.055 * h;
        let ox = 0.615 * w + 3.0 * s;
        let oy = (RAIL_TOP - 0.1) * h - 0.0183 * h;
        let (l, fh, y0) = (size * 0.8, size * 0.36, size * 0.333);
        let wave = self.flag_t;
        let droop = (1.0 - (env.wind * 1.3).min(1.0)) * 1.05;
        let n = 8;
        for i in 0..=n {
            let u = i as f32 / n as f32;
            let ang = droop * u;
            let px = (std::f32::consts::FRAC_PI_2 - ang).sin() * l * u;
            let py = y0 + ang.sin() * l * u * 0.9;
            let wv = (wave * 6.0 - u * 5.0).sin() * fh * 0.22 * u;
            self.flag_top[i] = (ox + px, oy + py + wv);
            let k = fh * (1.0 - 0.3 * u);
            self.flag_bot[i] = (ox + px - ang.sin() * k, oy + py + wv + ang.cos() * k);
        }
        c.save();
        c.scissor(ox, oy, size, size);
        let mut p = Path::new();
        p.move_to(self.flag_top[0].0, self.flag_top[0].1);
        for a in 1..=n {
            p.line_to(self.flag_top[a].0, self.flag_top[a].1);
        }
        for b in (0..=n).rev() {
            p.line_to(self.flag_bot[b].0, self.flag_bot[b].1);
        }
        p.close();
        c.fill_path(&p, &Paint::linear_gradient(0.0, oy + y0, 0.0, oy + y0 + fh, Color::hex("#ffffff"), Color::hex("#eef0ff")));
        // shading bands give the cloth folds
        let mut sh = Path::new();
        let mut any = false;
        for k in 0..n {
            if (wave * 6.0 - (k as f32 + 0.5) / n as f32 * 5.0).sin() < 0.0 {
                let (t0, t1, b1, b0) = (self.flag_top[k], self.flag_top[k + 1], self.flag_bot[k + 1], self.flag_bot[k]);
                sh.move_to(t0.0, t0.1);
                sh.line_to(t1.0, t1.1);
                sh.line_to(b1.0, b1.1);
                sh.line_to(b0.0, b0.1);
                sh.close();
                any = true;
            }
        }
        if any {
            c.fill_path(&sh, &Paint::color(rgba(120, 110, 200, 0.22)));
        }
        c.restore();
    }

    /// bake the per-lamp sprites (cone + pool, halo, lantern body, glow, cap + arm)
    fn bake_lamps(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (env.w, env.h, env.s);
        let head_off = (HEAD_Y - WALK_Y) * h;
        let pool_off = (POOL_Y - WALK_Y) * h;
        let rr = 0.16 * h;
        let rw = 0.22 * h;
        let cone = Paint::linear_gradient_stops(
            0.0,
            head_off + 30.0 * s,
            0.0,
            pool_off,
            [(0.0, hexa("#ffc2e6", 0x40 as f32 / 255.0)), (0.6, hexa("#ffb0dc", 0x14 as f32 / 255.0)), (1.0, hexa("#ffb0dc", 0.0))],
        );
        let pool = Paint::radial_gradient_stops(
            0.0,
            0.0,
            0.0,
            rw,
            [
                (0.0, rgba(255, 200, 232, 0.42)),
                (0.35, rgba(255, 160, 214, 0.2)),
                (0.7, rgba(255, 150, 210, 0.06)),
                (1.0, rgba(255, 150, 210, 0.0)),
            ],
        );
        let halo = Paint::radial_gradient_stops(
            0.0,
            0.0,
            0.0,
            rr,
            [
                (0.0, rgba(255, 230, 244, 0.8)),
                (0.1, rgba(255, 186, 224, 0.5)),
                (0.3, rgba(255, 150, 208, 0.2)),
                (0.6, rgba(255, 140, 200, 0.06)),
                (1.0, rgba(255, 140, 200, 0.0)),
            ],
        );
        let gy = WALK_Y * h;
        let hy = gy + head_off;
        // head atlas: one row of HEAD_LV + 1 level cells per lamp, each cell at the
        // lamp's own sub-pixel offset so it maps 1:1 onto whole screen pixels
        let (bx0, by0, bx1, by1) = HEAD_BOX;
        let boxes: Vec<(f32, f32, f32, f32)> = LAMP_XS
            .iter()
            .map(|&lx| {
                let lx = lx * w;
                let (x0, y0) = ((lx + bx0 * s).floor(), (hy + by0 * s).floor());
                (x0, y0, (lx + bx1 * s).ceil() - x0, (hy + by1 * s).ceil() - y0)
            })
            .collect();
        let cw = boxes.iter().fold(0.0f32, |m, b| m.max(b.2));
        let chh = boxes.iter().fold(0.0f32, |m, b| m.max(b.3));
        self.heads.begin(((cw as u32 + 2) * (HEAD_LV as u32 + 1)).max(64));
        let cells: Vec<Cell> = boxes.iter().map(|_| self.heads.alloc_levels(cw, chh, HEAD_LV + 1)).collect();
        let md = (5.2 * s).ceil() + 2.0;
        self.moth = self.heads.alloc(md, md);
        self.heads.create(c);
        self.heads.paint(c, self.moth, false, |c| fill_circle(c, md / 2.0, md / 2.0, 2.6 * s, Color::white()));
        for (i, &lx) in LAMP_XS.iter().enumerate() {
            let (dx, dy) = (lx * w - boxes[i].0, hy - boxes[i].1);
            for k in 0..=HEAD_LV {
                let lv = k as f32 / HEAD_LV as f32;
                self.heads.paint(c, cells[i].level(k), false, |c| {
                    c.translate(dx, dy);
                    paint_head(c, s, lv);
                });
            }
        }
        let mut v = Vec::new();
        for &lx in LAMP_XS.iter() {
            let lx = lx * w;
            let post = bake(c, lx, gy, -18.0 * s, head_off + 30.0 * s, 18.0 * s, 1.0 * s, |c| paint_post(c, h));
            // ground group: cone then pool, baked at full level (blit alpha = level)
            let ground = bake(c, lx, gy, (-0.22 * h).min(-rw), head_off + 28.0 * s, rw, pool_off + rw * 0.17, |c| {
                c.save();
                c.set_global_alpha(0.85);
                let mut p = Path::new();
                p.move_to(-12.0 * s, head_off + 28.0 * s);
                p.line_to(12.0 * s, head_off + 28.0 * s);
                p.line_to(0.15 * h, pool_off);
                p.line_to(-0.15 * h, pool_off);
                p.close();
                c.fill_path(&p, &cone);
                c.set_global_alpha(1.0);
                c.translate(0.0, pool_off);
                c.scale(1.0, 0.17);
                let mut q = Path::new();
                q.rect(-rw, -rw, 2.0 * rw, 2.0 * rw);
                c.fill_path(&q, &pool);
                c.restore();
            });
            let halo_s = bake(c, lx, hy, -rr, -rr, rr, rr, |c| {
                let mut p = Path::new();
                p.rect(-rr, -rr, 2.0 * rr, 2.0 * rr);
                c.fill_path(&p, &halo);
            });
            let i = v.len();
            v.push(LampSpr { ground, post, halo: halo_s, head: cells[i], hx: boxes[i].0, hy: boxes[i].1 });
        }
        self.spr = v;
        self.spr_key = (w, h);
    }

    /// light cones + ground pools (behind the posts)
    fn draw_lamp_light(&mut self, c: &mut Cv, env: &Env) {
        if self.spr_key != (env.w, env.h) {
            self.bake_lamps(c, env);
        }
        for (i, lamp) in self.lamps.iter().enumerate() {
            let lv = lamp.level.clamp(0.0, 1.0);
            if lv > 0.001 {
                blit(c, &self.spr[i].ground, lv);
            }
        }
    }

    /// halos, then all lamp heads (one batched draw of baked level cells), then moths
    fn draw_lamp_heads(&self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (env.w, env.h, env.s);
        let head_off = (HEAD_Y - WALK_Y) * h;
        let mut quads = Vec::with_capacity(self.lamps.len());
        // moths: orbit the lantern, scatter away in the dark (two brightness classes)
        let mut moths = [vec![], vec![]];
        let e = self.moth.w / 4.0;
        for (i, lamp) in self.lamps.iter().enumerate() {
            let lv = lamp.level.clamp(0.0, 1.0);
            let sp = &self.spr[i];
            if lv > 0.001 {
                blit(c, &sp.halo, lv);
            }
            // at lv <= 0.04 the original shows no filament and a near-invisible glow: use the off cell
            let k = if lv > 0.04 { level(lv, 1.0, HEAD_LV).map_or(1, |k| k + 1) } else { 0 };
            quads.push(self.heads.at(sp.head.level(k), sp.hx, sp.hy));
            let (lx, ly) = (LAMP_XS[i] * w, WALK_Y * h + head_off);
            let spread = lamp.moth_spread;
            let t = env.t;
            let m = (lv > 0.5) as usize;
            for k in 0..3 {
                let kf = k as f32;
                let ph = kf * 2.1;
                let mx = (t * (1.7 + kf * 0.6) + ph).sin() * (22.0 + 8.0 * kf) * s * spread;
                let my = (t * (2.3 + kf * 0.4) + ph * 1.3).cos() * (16.0 + 6.0 * kf) * s * spread;
                let (x, y) = (lx + mx + 1.3 * s, ly + my + 1.3 * s);
                moths[m].push(self.heads.quad(self.moth, x - e, y - e, x + e, y + e));
            }
        }
        self.heads.draw(c, quads, true, Color::white());
        for (m, q) in moths.into_iter().enumerate() {
            self.heads.draw(c, q, false, hexa("#fff4fb", if m == 1 { 0.85 } else { 0.18 }));
        }
    }

    fn draw_vend(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (env.w, env.h, env.s);
        if self.vend_img.is_none() {
            self.vend_img = load_png(c, VENDING_PNG);
        }
        let mh = 0.2 * h; // art is 512x768
        let vh = mh / (1245.0 / 1536.0);
        let vw = vh * 1024.0 / 1536.0;
        let vx = VEND_X * w - vw / 2.0;
        let vy = lane_y(h, 0.0) - 4.0 * s - vh * (1390.0 / 1536.0);
        // light spill on the ground (z 0.4)
        let sh = 0.03 * h;
        rrect(c, vx + vw * 0.1, lane_y(h, 0.0) - 6.0 * s, vw * 0.8, sh, sh / 2.0, hexa("#9fe6ff", 0.08 * self.vend_level + 0.25 * self.vend_flash));
        // machine (z 0.5)
        if let Some(id) = self.vend_img {
            let mut p = Path::new();
            p.rect(vx, vy, vw, vh);
            c.fill_path(&p, &Paint::image(id, vx, vy, vw, vh, 0.0, 1.0));
        }
        // display glow
        let op = 0.12 + 0.25 * (1.0 - self.vend_level) + 0.5 * self.vend_flash;
        rrect(c, vx + vw * 0.21, vy + vh * 0.2, vw * 0.45, vh * 0.38, 4.0 * s, hexa("#d8f4ff", op));
    }
}

fn load_png(c: &mut Cv, bytes: &[u8]) -> Option<ImageId> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    let px: Vec<RGBA8> = buf[..info.buffer_size()].as_chunks::<4>().0.iter().map(|p| RGBA8::new(p[0], p[1], p[2], p[3])).collect();
    let img = Img::new(px, info.width as usize, info.height as usize);
    c.create_image(img.as_ref(), ImageFlags::GENERATE_MIPMAPS).ok()
}

impl Part for Promenade {
    fn resize(&mut self, _env: &Env) {
        self.spr_key = (0.0, 0.0);
    }
    fn step(&mut self, env: &mut Env, dt: f32) {
        self.tree.step(env, dt);
        self.people.step(env, dt);
        if self.people.vended() { self.vend_flash = 1.0; }
        let xs = self.people.xs();
        let spots = self.tree.spots();
        self.pigeons.step(env, dt, &xs, &spots);
        // vend flash needs crowd "vend" events (not exposed by people::People)
        self.vend_flash = (self.vend_flash - dt * 1.2).max(0.0);
        self.vend_level = self.vend_flick.step(dt);
        self.flag_t = (self.flag_t + dt * (0.3 + 0.7 * env.wind)) % std::f32::consts::TAU;
        for l in self.lamps.iter_mut() {
            l.level = l.flick.step(dt);
            let lv = l.level.clamp(0.0, 1.0);
            let target = if lv > 0.5 { 1.0 } else { 2.6 };
            // Behavior NumberAnimation 700 ms (linear)
            let rate = 1.6 / 0.7 * dt;
            l.moth_spread += (target - l.moth_spread).clamp(-rate, rate);
        }
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let seed = self.seed;
        if self.spr_key != (env.w, env.h) {
            if let Some(f) = self.fg.take() {
                c.delete_image(f.img);
            }
            for sp in self.spr.drain(..) {
                for s in [sp.ground, sp.post, sp.halo] {
                    c.delete_image(s.img);
                }
            }
            let (w, h) = (env.w, env.h);
            self.fg = Some(bake(c, 0.0, 0.0, 0.0, fg_top(h), w, h, |c| paint_fg(c, seed, w, h)));
            self.bake_lamps(c, env);
        }
        blit(c, self.fg.as_ref().unwrap(), 1.0);
        self.tree.draw(c, env);
        self.draw_flag(c, env);
        self.draw_lamp_light(c, env);
        for sp in &self.spr {
            blit(c, &sp.post, 1.0);
        }
        self.draw_lamp_heads(c, env);
        self.pigeons.draw(c, env, WALK_Y);
        self.draw_vend(c, env);
        self.people.draw(c, env, WALK_Y);
    }
}
