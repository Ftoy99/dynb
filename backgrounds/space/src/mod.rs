//! Space: the cheapest background. The star sky turns slowly around Polaris
//! (one oversized baked image, rotated per frame) above a fixed horizon. Everything static (gradient, Milky Way with
//! dust lanes, ~7000 stars, zodiac asterisms, far galaxies, the black hole) is
//! painted once into a Cache. Per frame: one image blit, ~40 twinkle sprites,
//! a few satellites (with a rare laser link), one hot spot orbiting the black
//! hole, and now and then one meteor line.

use crate::api::kit::{level, Atlas, Spr};
use crate::api::util::{bake_radial, blit_baked, fill_circle, hexa, Cache, Cv, Rng};

/// Star field turns once per this many seconds around the pole (Polaris).
/// Black hole, galaxies and constellations stay fixed (turning them all was dizzying).
const TURN: f32 = 20.0 * 60.0;
/// pole as screen fractions
const POLE: (f32, f32) = (0.5, 0.34);
/// sky rotation for this frame: pivot px, angle
fn sky_rot(env: &Env) -> (f32, f32, f32) {
    let a = (env.t % TURN) / TURN * 2.0 * PI;
    (POLE.0 * env.w, POLE.1 * env.h, a)
}
/// radius the rotating sky must cover: pole to the far corners above the horizon
fn sky_radius(w: f32, h: f32) -> f32 {
    let (px, py) = (POLE.0 * w, POLE.1 * h);
    let yb = 0.95 * h;
    [(0.0, 0.0), (w, 0.0), (0.0, yb), (w, yb)]
        .iter()
        .map(|(x, y)| ((x - px) * (x - px) + (y - py) * (y - py)).sqrt())
        .fold(0.0, f32::max)
        .ceil()
}
fn in_sky(c: &mut Cv, env: &Env) {
    let (px, py, a) = sky_rot(env);
    c.save();
    c.translate(px, py);
    c.rotate(a);
    c.translate(-px, -py);
}
use crate::api::{Config, Env, Part, Parts, World};
use femtovg::{Color, ImageFlags, ImageId, Paint, Path, PixelFormat, Quad, RenderTarget};

/// thin line without the 3-pass stencil stroke (nothing overlaps)
fn line(c: &mut Cv, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, col: Color) {
    let mut p = Path::new();
    p.move_to(x0, y0);
    p.line_to(x1, y1);
    c.stroke_path(&p, &Paint::color(col).with_line_width(width).with_stencil_strokes(false));
}

/// A radial glow baked at `LV` alpha levels into an atlas: every glow of a frame in one draw.
#[derive(Default)]
struct Glow {
    atlas: Atlas,
    cell: Spr,
    done: bool,
}
impl Glow {
    /// `w` x `h` cell; `paint(c, a)` draws it with alpha `a` (cell top-left = 0, 0)
    fn bake(&mut self, c: &mut Cv, w: f32, h: f32, paint: impl Fn(&mut Cv, f32)) {
        self.atlas.begin((w as usize + 2) as u32 * LV as u32);
        self.cell = self.atlas.alloc_levels(w, h, LV);
        self.atlas.create(c);
        for k in 0..LV {
            self.atlas.paint(c, self.cell.level(k), false, |c| paint(c, (k + 1) as f32 / LV as f32));
        }
        self.done = true;
    }
    fn radial(&mut self, c: &mut Cv, d: f32, stops: &[(f32, Color)]) {
        self.bake(c, d, d, |c, a| {
            let mut p = Path::new();
            p.rect(0.0, 0.0, d, d);
            let st = stops.iter().map(|&(o, col)| (o, Color { a: col.a * a, ..col }));
            c.fill_path(&p, &Paint::radial_gradient_stops(d / 2.0, d / 2.0, 0.0, d / 2.0, st));
        });
    }
    /// glow centred at (x, y) with radii (rx, ry) and alpha `a`; None when invisible
    fn quad(&self, x: f32, y: f32, rx: f32, ry: f32, a: f32) -> Option<Quad> {
        Some(self.atlas.quad(self.cell.level(level(a, 1.0, LV)?), x - rx, y - ry, x + rx, y + ry))
    }
    fn draw(&self, c: &mut Cv, quads: Vec<Quad>) {
        self.atlas.draw(c, quads, true, Color::white());
    }
}
use std::f32::consts::PI;

/// star colour by rough spectral class: blue-white .. orange
fn star_col(r: &mut Rng, a: f32) -> Color {
    let u = r.next();
    let hex = if u < 0.10 {
        "#9bb0ff"
    } else if u < 0.35 {
        "#cad7ff"
    } else if u < 0.70 {
        "#f8f7ff"
    } else if u < 0.88 {
        "#fff4e8"
    } else if u < 0.97 {
        "#ffd2a1"
    } else {
        "#ffb56c"
    };
    hexa(hex, a)
}

/// Milky Way centre line: y fraction at x fraction (a gentle diagonal arc)
fn band_y(u: f32) -> f32 {
    1.22 - 0.55 * u + 0.05 * (u * 3.0).sin()
}

fn soft(c: &mut Cv, x: f32, y: f32, r: f32, col: Color) {
    let mut e = col;
    e.a = 0.0;
    let mut p = Path::new();
    p.circle(x, y, r);
    c.fill_path(&p, &Paint::radial_gradient(x, y, 0.0, r, col, e));
}


/// zodiac asterisms: points in shape units (y down), edges by index
const ASTERISMS: &[(&str, (f32, f32), f32, &[(f32, f32)], &[(usize, usize)])] = &[
    // Leo: sickle + body
    ("leo", (0.07, 0.30), 0.30,
     &[(0.0, 0.0), (0.02, -0.12), (0.05, -0.22), (0.02, -0.32), (-0.06, -0.38), (-0.12, -0.33), (0.35, -0.25), (0.55, -0.15), (0.35, -0.08)],
     &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (2, 6), (6, 7), (7, 8), (8, 0), (6, 8)]),
    // Taurus: Hyades V + horns
    ("taurus", (0.40, 0.24), 0.30,
     &[(0.0, 0.0), (0.06, 0.04), (0.10, 0.0), (0.08, -0.06), (-0.20, -0.14), (-0.14, -0.26), (0.13, -0.05)],
     &[(0, 1), (1, 2), (2, 3), (0, 4), (3, 5), (2, 6)]),
    // Sagittarius: the teapot, sitting on the Milky Way
    ("sagittarius", (0.46, 0.66), 0.32,
     &[(0.0, 0.0), (0.10, -0.05), (0.20, -0.02), (0.22, 0.08), (0.12, 0.10), (0.02, 0.10), (0.06, -0.13), (-0.07, 0.07)],
     &[(0, 6), (6, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 0), (1, 4), (5, 7), (0, 7)]),
    // Scorpius: head arc, Antares, tail hook
    ("scorpius", (0.74, 0.50), 0.32,
     &[(-0.02, -0.14), (0.0, -0.04), (0.0, 0.08), (0.08, 0.03), (0.14, 0.06), (0.20, 0.10), (0.26, 0.20), (0.27, 0.32), (0.27, 0.42), (0.24, 0.50), (0.18, 0.55), (0.12, 0.55), (0.10, 0.50), (0.13, 0.46)],
     &[(0, 1), (1, 2), (1, 3), (3, 4), (4, 5), (5, 6), (6, 7), (7, 8), (8, 9), (9, 10), (10, 11), (11, 12), (12, 13)]),
];

fn paint_asterisms(c: &mut Cv, w: f32, h: f32, s: f32) {
    for (_, (ax, ay), k, pts, edges) in ASTERISMS {
        let at = |i: usize| (ax * w + pts[i].0 * k * h, ay * h + pts[i].1 * k * h);
        let gap = 7.0 * s;
        for &(a, b) in edges.iter() {
            let ((x0, y0), (x1, y1)) = (at(a), at(b));
            let (dx, dy) = (x1 - x0, y1 - y0);
            let l = (dx * dx + dy * dy).sqrt().max(1.0);
            let (ux, uy) = (dx / l * gap, dy / l * gap);
            line(c, x0 + ux, y0 + uy, x1 - ux, y1 - uy, 1.0 * s.max(0.7), hexa("#a9bcff", 0.22));
        }
        for i in 0..pts.len() {
            let (x, y) = at(i);
            soft(c, x, y, 7.0 * s, hexa("#dfe6ff", 0.22));
            fill_circle(c, x, y, 1.6 * s.max(0.6), hexa("#f6f8ff", 0.95));
        }
    }
    // Pleiades: tight little cluster near Taurus
    let (px, py) = (0.40 * w + 0.20 * 0.30 * h, 0.24 * h - 0.17 * 0.30 * h);
    let mut r = Rng::new(7);
    soft(c, px, py, 0.03 * h, hexa("#9fb8ff", 0.07));
    for _ in 0..7 {
        let (x, y) = (px + r.range(-0.012, 0.012) * h, py + r.range(-0.008, 0.008) * h);
        soft(c, x, y, 5.0 * s, hexa("#b9ccff", 0.3));
        fill_circle(c, x, y, 1.2 * s.max(0.6), hexa("#eef3ff", 0.9));
    }
}

/// far galaxies: one face-on spiral, one edge-on, many tiny smudges
fn paint_galaxies(c: &mut Cv, w: f32, h: f32, r: &mut Rng) {
    // spiral
    let (gx, gy, gr) = (0.63 * w, 0.17 * h, 0.07 * h);
    c.save();
    c.translate(gx, gy);
    c.rotate(0.5);
    c.scale(1.0, 0.5);
    soft(c, 0.0, 0.0, gr * 1.3, hexa("#b6a8ff", 0.10));
    soft(c, 0.0, 0.0, gr * 0.7, hexa("#d8ccff", 0.10));
    for i in 0..1100 {
        let t = r.next();
        let arm = (i % 2) as f32 * PI;
        let ang = arm + t * 4.2 + r.range(-0.25, 0.25);
        let rad = gr * (0.1 + 0.9 * t) + r.range(-0.03, 0.03) * gr;
        let col = if r.next() < 0.6 { "#bcd0ff" } else { "#ffc6e6" };
        soft(c, rad * ang.cos(), rad * ang.sin(), gr * r.range(0.1, 0.24), hexa(col, 0.035 * (1.0 - 0.6 * t)));
    }
    soft(c, 0.0, 0.0, gr * 0.3, hexa("#fff0dc", 0.45));
    soft(c, 0.0, 0.0, gr * 0.08, hexa("#fffaf0", 0.8));
    c.restore();
    // edge-on
    let (ex, ey, er) = (0.90 * w, 0.40 * h, 0.05 * h);
    c.save();
    c.translate(ex, ey);
    c.rotate(-0.35);
    c.scale(1.0, 0.13);
    soft(c, 0.0, 0.0, er, hexa("#d6ccff", 0.22));
    soft(c, 0.0, 0.0, er * 0.35, hexa("#fff0e0", 0.5));
    c.restore();
    line(c, ex - er * 0.8 * 0.94, ey + er * 0.8 * 0.34, ex + er * 0.8 * 0.94, ey - er * 0.8 * 0.34, 0.006 * h, hexa("#05060f", 0.35));
    // tiny distant smudges, kept off the Milky Way band
    let mut n = 0;
    while n < 40 {
        let (u, v) = (r.next(), r.next());
        if (v - band_y(u)).abs() < 0.18 {
            continue;
        }
        n += 1;
        let size = r.range(0.004, 0.011) * h;
        c.save();
        c.translate(u * w, v * h);
        c.rotate(r.range(0.0, PI));
        c.scale(1.0, r.range(0.3, 0.8));
        let col = if r.next() < 0.5 { "#c9c2ff" } else { "#ffd9ec" };
        soft(c, 0.0, 0.0, size, hexa(col, r.range(0.12, 0.25)));
        c.restore();
    }
}

const BH: (f32, f32, f32, f32) = (0.20, 0.56, 0.032, -0.2); // x, y fracs, shadow radius / h, disk tilt

fn paint_black_hole(c: &mut Cv, w: f32, h: f32) {
    let (cx, cy, rr) = (BH.0 * w, BH.1 * h, BH.2 * h);
    soft(c, cx, cy, rr * 6.0, hexa("#a77bff", 0.10));
    let disk = |c: &mut Cv| {
        let mut p = Path::new();
        p.circle(0.0, 0.0, rr * 3.4);
        let stops = [
            (0.0, hexa("#fff3fb", 1.0)),
            (0.12, hexa("#ffb3e2", 0.9)),
            (0.45, hexa("#b98aff", 0.45)),
            (1.0, hexa("#7a6bff", 0.0)),
        ];
        c.fill_path(&p, &Paint::radial_gradient_stops(0.0, 0.0, rr * 1.15, rr * 3.4, stops));
    };
    // whole disk (back half shows above the shadow)
    c.save();
    c.translate(cx, cy);
    c.rotate(BH.3);
    c.scale(1.0, 0.2);
    disk(c);
    c.restore();
    // halo, then the far side of the disk lensed into arcs over and under the shadow
    let mut p = Path::new();
    p.circle(cx, cy, rr * 2.2);
    c.fill_path(&p, &Paint::radial_gradient_stops(cx, cy, rr * 1.0, rr * 2.2,
        [(0.0, hexa("#ffe0f4", 0.9)), (0.12, hexa("#f0a8e8", 0.55)), (0.4, hexa("#a982ff", 0.18)), (1.0, hexa("#8f7bff", 0.0))]));
    for (a0, a1, alpha) in [(PI, 2.0 * PI, 1.0f32), (0.0, PI, 0.45)] {
        let mut p = Path::new();
        p.arc(cx, cy, rr * 1.28, a0 + 0.12, a1 - 0.12, femtovg::Solidity::Hole);
        let g = Paint::radial_gradient_stops(cx, cy, rr * 1.05, rr * 1.55,
            [(0.0, hexa("#fff4fb", alpha)), (0.4, hexa("#ffb8e6", 0.7 * alpha)), (1.0, hexa("#b98aff", 0.0))]);
        c.stroke_path(&p, &g.with_line_width(rr * 0.5).with_line_cap(femtovg::LineCap::Round));
    }
    // shadow
    fill_circle(c, cx, cy, rr, hexa("#000000", 1.0));
    let mut p = Path::new();
    p.circle(cx, cy, rr * 1.06);
    c.stroke_path(&p, &Paint::color(hexa("#fff0fa", 0.75)).with_line_width(rr * 0.07));
    // front half of the disk crosses in front of the shadow
    c.save();
    c.translate(cx, cy);
    c.rotate(BH.3);
    c.scissor(-rr * 4.0, 0.0, rr * 8.0, rr * 2.0);
    c.scale(1.0, 0.2);
    disk(c);
    c.restore();
}

struct Sky {
    img: Option<ImageId>,
    key: (u32, u32),
}
impl Part for Sky {
    fn resize(&mut self, _env: &Env) {
        self.key = (0, 0);
    }
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (env.w, env.h, env.s);
        // fixed deep-sky gradient, a touch of airglow toward the bottom
        let mut p = Path::new();
        p.rect(0.0, 0.0, w, h);
        c.fill_path(&p, &Paint::linear_gradient(0.0, 0.0, 0.0, h, hexa("#03040b", 1.0), hexa("#0b0f24", 1.0)));
        let rad_sky = sky_radius(w, h);
        let d = (2.0 * rad_sky) as u32;
        let (px, py) = (POLE.0 * w, POLE.1 * h);
        if self.img.is_none() || self.key != (c.width(), c.height()) {
            if let Some(id) = self.img.take() {
                c.delete_image(id);
            }
            let id = c
                .create_image_empty(d as usize, d as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
                .expect("sky image");
            c.set_render_target(RenderTarget::Image(id));
            c.clear_rect(0, 0, d, d, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
            c.save();
            c.translate(rad_sky - px, rad_sky - py);
            let nfield = (7000.0 * 4.0 * rad_sky * rad_sky / (w * h)) as usize;
                let mut r = Rng::new(1977);
                // Milky Way as resolved stars only: a denser band of tiny points
                for _ in 0..17000 {
                    let u = r.range(-0.1, 1.1);
                    let off = (r.next() + r.next() + r.next() - 1.5) * 0.08;
                    let (x, y) = (u * w, (band_y(u) + off) * h);
                    fill_circle(c, x, y, 0.5 * s.max(0.6), hexa("#e8e6ff", 0.08 + 0.35 * r.next() * r.next()));
                }
                // field stars: many faint, few bright (rough power law)
                for _ in 0..nfield {
                    let (x, y) = (px - rad_sky + r.next() * 2.0 * rad_sky, py - rad_sky + r.next() * 2.0 * rad_sky);
                    let m = r.next().powf(7.0); // 0 = faint .. 1 = bright
                    let rad_s = (0.45 + 1.4 * m) * s.max(0.6);
                    let a = 0.18 + 0.82 * m.powf(0.5);
                    let col = star_col(&mut r, a);
                    if m > 0.35 {
                        soft(c, x, y, rad_s * 4.0, Color { a: a * 0.18, ..col });
                    }
                    fill_circle(c, x, y, rad_s, col);
                }
            // Polaris: the one star that never moves
            soft(c, px, py, 14.0 * s, hexa("#dfe6ff", 0.25));
            fill_circle(c, px, py, 2.4 * s, hexa("#ffffff", 1.0));
            c.restore();
            c.set_render_target(RenderTarget::Screen);
            self.img = Some(id);
            self.key = (c.width(), c.height());
        }
        let (_, _, a) = sky_rot(env);
        c.save();
        c.translate(px, py);
        c.rotate(a);
        let mut p = Path::new();
        p.rect(-rad_sky, -rad_sky, d as f32, d as f32);
        // edges are off-screen: no AA fringe pass
        let mut paint = Paint::image(self.img.unwrap(), -rad_sky, -rad_sky, d as f32, d as f32, 0.0, 1.0);
        paint.set_anti_alias(false);
        c.fill_path(&p, &paint);
        c.restore();
    }
}

/// Fixed landmarks: far galaxies, constellations, the black hole.
struct Landmarks {
    cache: Cache,
}
impl Part for Landmarks {
    fn resize(&mut self, _env: &Env) {
        self.cache.invalidate();
    }
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (env.w, env.h, env.s);
        self.cache.draw(c, |c| {
            let mut r = Rng::new(2024);
            paint_galaxies(c, w, h, &mut r);
            paint_asterisms(c, w, h, s);
            paint_black_hole(c, w, h);
        });
    }
}

/// The brightest few stars scintillate: baked glow sprite, alpha and size wobble.
struct Twinkle {
    glow: Glow,
    stars: Vec<(f32, f32, f32, f32, f32)>, // x, y fracs, size, rate, phase
}
impl Part for Twinkle {
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        if !self.glow.done {
            self.glow.radial(c, 64.0, &[(0.0, hexa("#ffffff", 1.0)), (0.12, hexa("#f2f4ff", 0.8)), (0.4, hexa("#cfd8ff", 0.12)), (1.0, hexa("#cfd8ff", 0.0))]);
        }
        in_sky(c, env);
        let quads = self.stars.iter().filter_map(|st| {
            let k = 0.5 + 0.5 * (env.t * st.3 + st.4).sin() * (env.t * st.3 * 0.37 + st.4 * 2.0).cos();
            let r = st.2 * env.s * (0.85 + 0.3 * k);
            self.glow.quad(st.0 * env.w, st.1 * env.h, r, r, 0.45 + 0.55 * k)
        });
        self.glow.draw(c, quads.collect());
        c.restore();
    }
}


/// One hot spot riding the accretion disk (hidden behind the shadow).
struct HoleSpot {
    img: Option<ImageId>,
    a: f32,
}
impl Part for HoleSpot {
    fn step(&mut self, _env: &mut Env, dt: f32) {
        self.a = (self.a + dt * 0.35) % (2.0 * PI);
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let img = *self.img.get_or_insert_with(|| {
            bake_radial(c, 32, &[(0.0, hexa("#ffffff", 1.0)), (0.3, hexa("#ffc4ec", 0.6)), (1.0, hexa("#ff9fd8", 0.0))])
        });
        let rr = BH.2 * env.h;
        let (lx, ly) = (2.2 * rr * self.a.cos(), 0.2 * 2.2 * rr * self.a.sin());
        let (sn, cs) = BH.3.sin_cos();
        let (x, y) = (BH.0 * env.w + lx * cs - ly * sn, BH.1 * env.h + lx * sn + ly * cs);
        let front = self.a.sin() > 0.0;
        if !front && lx.abs() < rr * 1.1 {
            return;
        }
        let k = 0.55 + 0.45 * (-self.a.cos()); // brighter on the approaching side
        blit_baked(c, img, x, y, rr * 0.45, rr * 0.2, k);
    }
}

/// A few satellites drifting across; now and then two nearby ones flash a laser link.
struct Sats {
    glow: Glow,
    rng: Rng,
    s: Vec<[f32; 5]>, // x, y fracs, vx, vy (frac/s), phase
    link: Option<(usize, usize, f32)>,
    wait: f32,
}
impl Sats {
    fn spawn(r: &mut Rng, any_x: bool) -> [f32; 5] {
        let ang = r.range(-0.5, 0.5) + if r.chance(0.5) { 0.0 } else { PI };
        let sp = r.range(1.0 / 140.0, 1.0 / 70.0);
        let x = if any_x { r.next() } else if ang.cos() > 0.0 { -0.02 } else { 1.02 };
        [x, r.range(0.04, 0.9), ang.cos() * sp, ang.sin() * sp * 0.6, r.range(0.0, 6.3)]
    }
}
impl Part for Sats {
    fn step(&mut self, _env: &mut Env, dt: f32) {
        for i in 0..self.s.len() {
            let st = &mut self.s[i];
            st[0] += st[2] * dt;
            st[1] += st[3] * dt;
            if st[0] < -0.03 || st[0] > 1.03 || st[1] < -0.03 || st[1] > 1.03 {
                self.s[i] = Sats::spawn(&mut self.rng, false);
                if matches!(self.link, Some((a, b, _)) if a == i || b == i) {
                    self.link = None;
                }
            }
        }
        if let Some(l) = &mut self.link {
            l.2 += dt;
            if l.2 > 2.2 {
                self.link = None;
            }
        } else {
            self.wait -= dt;
            if self.wait <= 0.0 {
                self.wait = self.rng.range(6.0, 16.0);
                let n = self.s.len();
                'f: for a in 0..n {
                    for b in a + 1..n {
                        let (dx, dy) = (self.s[a][0] - self.s[b][0], self.s[a][1] - self.s[b][1]);
                        if dx * dx + dy * dy < 0.4 * 0.4 {
                            self.link = Some((a, b, 0.0));
                            break 'f;
                        }
                    }
                }
            }
        }
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        if !self.glow.done {
            self.glow.radial(c, 32.0, &[(0.0, hexa("#ffffff", 1.0)), (0.25, hexa("#e6ecff", 0.5)), (1.0, hexa("#cfd8ff", 0.0))]);
        }
        let mut quads = vec![];
        if let Some((a, b, t)) = self.link {
            let fade = (t / 0.3).min(1.0) * ((2.2 - t) / 0.6).min(1.0);
            let (x0, y0) = (self.s[a][0] * env.w, self.s[a][1] * env.h);
            let (x1, y1) = (self.s[b][0] * env.w, self.s[b][1] * env.h);
            line(c, x0, y0, x1, y1, 1.2 * env.s, hexa("#ff8fd0", 0.45 * fade));
            let k = (t * 0.8).fract();
            let r = 5.0 * env.s;
            quads.extend(self.glow.quad(x0 + (x1 - x0) * k, y0 + (y1 - y0) * k, r, r, fade));
        }
        for st in &self.s {
            // slow glint as the panels catch the sun
            let g = (env.t * 0.25 + st[4]).sin();
            let a = 0.55 + 0.45 * g.max(0.0).powi(8);
            let r = (3.0 + 4.0 * g.max(0.0).powi(8)) * env.s;
            quads.extend(self.glow.quad(st[0] * env.w, st[1] * env.h, r, r, a));
        }
        self.glow.draw(c, quads);
    }
}

/// Shooting stars: a single one every 6-20 s, a shower from one radiant about
/// every 2 min, and now and then a bright fireball with a glowing head.
struct Meteor {
    rng: Rng,
    img: Option<ImageId>,
    live: Vec<[f32; 8]>, // x0, y0 fracs, dx, dy (unit), t, dur, len (frac of h), kind (0 plain, 1 fireball)
    wait: f32,
    shower: f32,
}
impl Meteor {
    fn add(&mut self, from: (f32, f32), ang: f32, kind: f32, delay: f32) {
        let r = &mut self.rng;
        let dur = if kind > 0.5 { r.range(1.6, 2.4) } else { r.range(0.4, 1.0) };
        let len = if kind > 0.5 { r.range(0.45, 0.6) } else { r.range(0.15, 0.35) };
        self.live.push([from.0, from.1, ang.cos(), ang.sin(), -delay, dur, len, kind]);
    }
}
impl Part for Meteor {
    fn step(&mut self, _env: &mut Env, dt: f32) {
        for m in &mut self.live {
            m[4] += dt;
        }
        self.live.retain(|m| m[4] < m[5]);
        self.wait -= dt;
        if self.wait <= 0.0 {
            self.wait = self.rng.range(6.0, 20.0);
            let from = (self.rng.range(0.1, 0.95), self.rng.range(0.03, 0.45));
            let ang = self.rng.range(2.0, 2.9);
            let kind = if self.rng.chance(0.12) { 1.0 } else { 0.0 };
            self.add(from, ang, kind, 0.0);
        }
        self.shower -= dt;
        if self.shower <= 0.0 {
            self.shower = self.rng.range(90.0, 150.0);
            let rad = (self.rng.range(0.3, 0.8), self.rng.range(0.05, 0.25));
            let n = 5 + (self.rng.next() * 6.0) as usize;
            for _ in 0..n {
                let ang = self.rng.range(1.7, 2.9);
                let d = self.rng.range(0.03, 0.15);
                let from = (rad.0 + ang.cos() * d, rad.1 + ang.sin() * d);
                let delay = self.rng.range(0.0, 2.5);
                self.add(from, ang, 0.0, delay);
            }
        }
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        if self.live.is_empty() {
            return;
        }
        let img = *self.img.get_or_insert_with(|| {
            bake_radial(c, 32, &[(0.0, hexa("#ffffff", 1.0)), (0.25, hexa("#ffd6f2", 0.6)), (1.0, hexa("#b9a0ff", 0.0))])
        });
        for m in &self.live {
            if m[4] <= 0.0 {
                continue;
            }
            let k = m[4] / m[5];
            let len = m[6] * env.h;
            let (x, y) = (m[0] * env.w + m[2] * len * k, m[1] * env.h + m[3] * len * k);
            let a = (1.0 - k) * (k / 0.1).min(1.0);
            let fire = m[7] > 0.5;
            let tail = if fire { 0.5 } else { 0.4 } * len * (k / 0.25).min(1.0);
            let (tx, ty) = (x - m[2] * tail, y - m[3] * tail);
            if fire {
                line(c, x, y, tx, ty, 3.2 * env.s, hexa("#ff9fd8", 0.35 * a));
                line(c, x, y, x - m[2] * tail * 0.5, y - m[3] * tail * 0.5, 1.8 * env.s, hexa("#fff4fb", 0.9 * a));
                let r = 9.0 * env.s;
                blit_baked(c, img, x, y, r, r, a);
            } else {
                line(c, x, y, tx, ty, 3.0 * env.s, hexa("#c8b8ff", 0.25 * a));
                line(c, x, y, tx, ty, 1.6 * env.s, hexa("#ffffff", 0.95 * a));
                let r = 4.0 * env.s;
                blit_baked(c, img, x, y, r, r, 0.8 * a);
            }
        }
    }
}

/// Aurora: soft green curtains with pink tops above the mountains, now and then.
/// Schedule is a pure function of time, so the lake (in Horizon) can mirror it.
/// Cost: zero while off; ~28 textured quads while on.
const AUR_PERIOD: f32 = 220.0;
const AUR_LEN: f32 = 80.0;
fn aurora_amt(t: f32) -> f32 {
    let ph = (t - 20.0).rem_euclid(AUR_PERIOD);
    if t < 20.0 || ph > AUR_LEN {
        return 0.0;
    }
    let k = (ph / 14.0).min(1.0).min((AUR_LEN - ph) / 14.0);
    k * k * (3.0 - 2.0 * k)
}
/// Bake the curtain strip: transparent top, pink, green, bright green base, fade.
fn paint_curtain(c: &mut Cv, k: f32) {
    let mut p = Path::new();
    p.rect(0.0, 0.0, CURTAIN.0, CURTAIN.1);
    let g = Paint::linear_gradient_stops(
        0.0,
        0.0,
        0.0,
        CURTAIN.1,
        [
            (0.0, hexa("#ff7ad0", 0.0)),
            (0.35, hexa("#ff7ad0", 0.35 * k)),
            (0.62, hexa("#7dffb4", 0.55 * k)),
            (0.9, hexa("#b4ffd6", 0.9 * k)),
            (1.0, hexa("#7dffb4", 0.0)),
        ],
    );
    c.fill_path(&p, &g);
    // soft sides: keep alpha only toward the strip's centre
    c.global_composite_operation(femtovg::CompositeOperation::DestinationIn);
    let side = Paint::linear_gradient_stops(0.0, 0.0, CURTAIN.0, 0.0, [(0.0, hexa("#ffffff", 0.0)), (0.5, hexa("#ffffff", 1.0)), (1.0, hexa("#ffffff", 0.0))]);
    c.fill_path(&p, &side);
    c.global_composite_operation(femtovg::CompositeOperation::SourceOver);
}
/// one curtain strip at `LV` alpha levels up to `AUR_MAX`: all curtains in one draw
const CURTAIN: (f32, f32) = (32.0, 256.0);
const AUR_MAX: f32 = 0.45;
#[derive(Default)]
struct Aurora {
    atlas: Atlas,
    cell: Spr,
    ready: bool,
}
const AUR_N: usize = 30;
impl Part for Aurora {
    fn resize(&mut self, _env: &Env) {}
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let amt = aurora_amt(env.t);
        if amt <= 0.0 {
            return;
        }
        if !self.ready {
            self.atlas.begin((CURTAIN.0 + 2.0) as u32 * LV as u32);
            self.cell = self.atlas.alloc_levels(CURTAIN.0, CURTAIN.1, LV);
            self.atlas.create(c);
            for k in 0..LV {
                self.atlas.paint(c, self.cell.level(k), false, |c| paint_curtain(c, AUR_MAX * (k + 1) as f32 / LV as f32));
            }
            self.ready = true;
        }
        let (w, h, t) = (env.w, env.h, env.t);
        let sw = 0.6 * w / AUR_N as f32;
        let mut quads = Vec::with_capacity(AUR_N);
        for i in 0..AUR_N {
            let u = i as f32 / (AUR_N - 1) as f32;
            // curtain runs left-centre to right-centre, folding slowly
            let x = (0.18 + 0.6 * u) * w + 0.03 * w * (u * 9.0 + t * 0.05).sin();
            let base = (0.80 + 0.03 * (u * 5.0 + t * 0.03).sin()) * h;
            let tall = (0.26 + 0.12 * (u * 7.0 - t * 0.07).sin().abs()) * h;
            let a = amt * (0.28 + 0.14 * (u * 13.0 + t * 0.4).sin()) * (1.0 - (2.0 * u - 1.0).powi(4));
            if let Some(k) = level(a, AUR_MAX, LV) {
                quads.push(self.atlas.quad(self.cell.level(k), x - sw * 1.5, base - tall, x + sw * 1.5, base));
            }
        }
        self.atlas.draw(c, quads, true, Color::white());
    }
}

/// Fixed foreground, baked once: three mountain ranges (snow caps on the far one,
/// mist between), near hills with pines, a lake, a cabin, an observatory and a
/// radio mast. Per frame only small lights: mast beacon, cabin window, campfire,
/// lake shimmer, the telescope tube slowly tracking, and now and then the
/// observatory's orange laser guide star.
struct Horizon {
    cache: Cache,
    glow: Option<ImageId>,
    warm: Option<ImageId>,
    glints: Glow,
    rng: Rng,
    laser: f32, // >0: seconds left of a laser run
    wait: f32,
}
/// ridged noise: sharp peaks, soft valleys. Height above `base` as frac of h.
fn peaks(x: f32, seed: f32, amp: f32) -> f32 {
    let mut y = 0.0;
    let mut a = 1.0;
    let mut f = 7.0;
    for i in 0..6 {
        let ph = seed * (1.7 + i as f32 * 0.91);
        let v = 1.0 - (x * f + ph).sin().abs();
        y += a * v * v;
        a *= 0.48;
        f *= 2.1;
    }
    amp * y / 1.9
}
fn near_y(x: f32) -> f32 {
    0.935 + 0.012 * (x * 4.3 + 1.1).sin() + 0.006 * (x * 11.0).sin() - 0.03 * (-(x - 0.16) * (x - 0.16) / 0.004).exp()
}
const OBS: f32 = 0.79; // observatory x
const MAST: f32 = 0.16; // mast x (on a knoll)
const CABIN: f32 = 0.27;
const LAKE: (f32, f32) = (0.36, 0.62); // lake x range
const FIRE: f32 = 0.66;
fn ridge_path(w: f32, h: f32, n: usize, f: impl Fn(f32) -> f32) -> Path {
    let mut p = Path::new();
    p.move_to(0.0, h);
    for i in 0..=n {
        let x = i as f32 / n as f32;
        p.line_to(x * w, f(x) * h);
    }
    p.line_to(w, h);
    p.close();
    p
}
impl Part for Horizon {
    fn resize(&mut self, _env: &Env) {
        self.cache.invalidate();
    }
    fn step(&mut self, _env: &mut Env, dt: f32) {
        if self.laser > 0.0 {
            self.laser -= dt;
        } else {
            self.wait -= dt;
            if self.wait <= 0.0 {
                self.wait = self.rng.range(120.0, 220.0);
                self.laser = self.rng.range(35.0, 55.0);
            }
        }
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (env.w, env.h, env.s);
        let obs_g = near_y(OBS) * h + 1.0;
        let dome_r = 0.03 * h;
        let dome_c = (OBS * w, obs_g - 0.03 * h);
        self.cache.draw(c, |c| {
            // violet-pink airglow hugging the horizon
            let mut p = Path::new();
            p.rect(0.0, 0.62 * h, w, 0.38 * h);
            c.fill_path(&p, &Paint::linear_gradient(0.0, 0.62 * h, 0.0, 0.86 * h, hexa("#ff8fd0", 0.0), hexa("#b07cff", 0.18)));
            // far range: tall, pale, snow-capped
            let far = |x: f32| 0.865 - peaks(x, 1.3, 0.2) * (0.75 + 0.25 * (x * 2.3 + 0.5).sin());
            c.fill_path(&ridge_path(w, h, 420, far), &Paint::linear_gradient(0.0, 0.68 * h, 0.0, 0.9 * h, hexa("#2a2c5c", 1.0), hexa("#161a3e", 1.0)));
            // snow: one soft cap per peak, crest down to a ragged snowline
            let n = 600;
            let snow = 0.775;
            let depth = |x: f32, y: f32| ((snow - y) * 1.3).min(0.04) + 0.006 * (x * 83.0).sin().abs() + 0.004 * (x * 191.0).sin();
            let mut i = 0;
            while i < n {
                let x = i as f32 / n as f32;
                if far(x) >= snow {
                    i += 1;
                    continue;
                }
                let start = i;
                while i < n && far(i as f32 / n as f32) < snow {
                    i += 1;
                }
                let mut p = Path::new();
                for k in start..=i {
                    let x = k as f32 / n as f32;
                    if k == start {
                        p.move_to(x * w, far(x) * h);
                    } else {
                        p.line_to(x * w, far(x) * h);
                    }
                }
                for k in (start..=i).rev() {
                    let x = k as f32 / n as f32;
                    let y = far(x);
                    p.line_to(x * w, (y + depth(x, y).max(0.0)) * h);
                }
                p.close();
                let top = (snow - 0.12) * h;
                c.fill_path(&p, &Paint::linear_gradient(0.0, top, 0.0, snow * h, hexa("#d8d2f6", 0.75), hexa("#8f88c8", 0.25)));
            }
            // mist between ranges
            let mut p = Path::new();
            p.rect(0.0, 0.78 * h, w, 0.12 * h);
            c.fill_path(&p, &Paint::linear_gradient(0.0, 0.78 * h, 0.0, 0.88 * h, hexa("#9a86d8", 0.0), hexa("#9a86d8", 0.22)));
            // mid range
            let mid = |x: f32| 0.895 - peaks(x + 7.0, 4.1, 0.09);
            c.fill_path(&ridge_path(w, h, 300, mid), &Paint::linear_gradient(0.0, 0.8 * h, 0.0, 0.92 * h, hexa("#141634", 1.0), hexa("#0c0e24", 1.0)));
            let mut p = Path::new();
            p.rect(0.0, 0.87 * h, w, 0.08 * h);
            c.fill_path(&p, &Paint::linear_gradient(0.0, 0.87 * h, 0.0, 0.94 * h, hexa("#7f6cc4", 0.0), hexa("#7f6cc4", 0.14)));
            // near hills
            let near = hexa("#05060f", 1.0);
            c.fill_path(&ridge_path(w, h, 200, near_y), &Paint::color(near));
            // lake: reflects the glow, mirrored peaks very faint
            let ly = 0.952 * h;
            let mut p = Path::new();
            p.move_to(LAKE.0 * w, ly);
            p.bezier_to(LAKE.0 * w + 0.03 * w, ly - 0.008 * h, LAKE.1 * w - 0.03 * w, ly - 0.008 * h, LAKE.1 * w, ly);
            p.bezier_to(LAKE.1 * w - 0.02 * w, ly + 0.03 * h, LAKE.0 * w + 0.02 * w, ly + 0.03 * h, LAKE.0 * w, ly);
            c.fill_path(&p, &Paint::linear_gradient(0.0, ly - 0.008 * h, 0.0, ly + 0.03 * h, hexa("#3a2f6e", 1.0), hexa("#0a0a1c", 1.0)));
            // pines, denser toward the edges, none on the lake
            let mut r = Rng::new(77);
            let mut x: f32 = 0.0;
            while x < 1.0 {
                let edge = (x - 0.5).abs() * 2.0;
                let clear = (x - OBS).abs() < 0.04 || (x > LAKE.0 - 0.01 && x < LAKE.1 + 0.01) || (x - CABIN).abs() < 0.02 || (x - MAST).abs() < 0.012 || (x - FIRE).abs() < 0.012;
                if !clear && r.chance(0.3 + 0.7 * edge) {
                    let gy = near_y(x) * h + 2.0;
                    let th = r.range(0.025, 0.065) * h * (0.6 + 0.7 * edge);
                    let tw = th * r.range(0.22, 0.32);
                    let mut p = Path::new();
                    p.move_to(x * w, gy - th);
                    for k in 1..=5 {
                        let f = k as f32 / 5.0;
                        p.line_to(x * w + tw * f, gy - th + th * f * 0.93);
                        p.line_to(x * w + tw * f * 0.45, gy - th + th * f * 0.93);
                    }
                    p.line_to(x * w, gy);
                    for k in (1..=5).rev() {
                        let f = k as f32 / 5.0;
                        p.line_to(x * w - tw * f * 0.45, gy - th + th * f * 0.93);
                        p.line_to(x * w - tw * f, gy - th + th * f * 0.93);
                    }
                    p.close();
                    c.fill_path(&p, &Paint::color(near));
                }
                x += r.range(0.003, 0.010);
            }
            // cabin: walls, roof, chimney; window lit per frame
            let cg = near_y(CABIN) * h + 2.0;
            let (cw, ch) = (0.035 * h, 0.02 * h);
            let cx = CABIN * w;
            let mut p = Path::new();
            p.rect(cx - cw / 2.0, cg - ch, cw, ch);
            p.move_to(cx - cw * 0.62, cg - ch);
            p.line_to(cx, cg - ch - 0.016 * h);
            p.line_to(cx + cw * 0.62, cg - ch);
            p.close();
            p.rect(cx + cw * 0.22, cg - ch - 0.016 * h, 0.004 * h, 0.012 * h);
            c.fill_path(&p, &Paint::color(near));
            // observatory: drum + dome with the slit open
            let mut p = Path::new();
            p.rect(OBS * w - dome_r * 1.05, obs_g - 0.03 * h, 2.1 * dome_r, 0.03 * h + 2.0);
            p.rect(OBS * w - dome_r * 1.4, obs_g - 0.004 * h, 2.8 * dome_r, 0.004 * h + 2.0);
            c.fill_path(&p, &Paint::color(near));
            let mut p = Path::new();
            p.circle(dome_c.0, dome_c.1, dome_r);
            c.fill_path(&p, &Paint::color(near));
            // the slit: a dim wedge of inner light
            let mut p = Path::new();
            p.move_to(dome_c.0 - 0.18 * dome_r, dome_c.1 - 0.98 * dome_r);
            p.line_to(dome_c.0 + 0.18 * dome_r, dome_c.1 - 0.98 * dome_r);
            p.line_to(dome_c.0 + 0.22 * dome_r, dome_c.1);
            p.line_to(dome_c.0 - 0.22 * dome_r, dome_c.1);
            p.close();
            c.fill_path(&p, &Paint::color(hexa("#2b1838", 1.0)));
            // small dish next to it
            let dx = OBS * w + 0.05 * w;
            let dg = near_y(OBS + 0.05) * h + 2.0;
            line(c, dx, dg, dx, dg - 0.02 * h, 2.0 * s, near);
            let mut p = Path::new();
            p.arc(dx - 0.004 * h, dg - 0.026 * h, 0.012 * h, 0.2, PI + 0.2, femtovg::Solidity::Solid);
            p.close();
            c.fill_path(&p, &Paint::color(near));
            // radio mast on its knoll: thin lattice
            let gy = near_y(MAST) * h + 2.0;
            let mh = 0.17 * h;
            let mw = 0.006 * h;
            line(c, MAST * w - mw, gy, MAST * w, gy - mh, 1.6 * s, near);
            line(c, MAST * w + mw, gy, MAST * w, gy - mh, 1.6 * s, near);
            let mut y = gy;
            let mut left = true;
            while y > gy - mh + 8.0 * s {
                let y2 = y - 10.0 * s;
                let (a, b) = (mw * (1.0 - (gy - y) / mh), mw * (1.0 - (gy - y2) / mh));
                if left {
                    line(c, MAST * w - a, y, MAST * w + b, y2, 1.0 * s, near);
                } else {
                    line(c, MAST * w + a, y, MAST * w - b, y2, 1.0 * s, near);
                }
                left = !left;
                y = y2;
            }
        });
        let glow = *self.glow.get_or_insert_with(|| {
            bake_radial(c, 32, &[(0.0, hexa("#ffd0d0", 1.0)), (0.2, hexa("#ff4a5a", 0.7)), (1.0, hexa("#ff2a40", 0.0))])
        });
        let warm = *self.warm.get_or_insert_with(|| {
            bake_radial(c, 48, &[(0.0, hexa("#fff0c8", 1.0)), (0.2, hexa("#ffb35c", 0.6)), (1.0, hexa("#ff7a3a", 0.0))])
        });
        let t = env.t;
        // telescope tube: tracks slowly, peeks out of the slit
        let ang = -PI / 2.0 + 0.18 * (t * 0.02).sin();
        let (tx, ty) = (dome_c.0 + 0.55 * dome_r * ang.cos(), dome_c.1 + 0.55 * dome_r * ang.sin());
        let (bx, by) = (dome_c.0 + 0.15 * dome_r * ang.cos(), dome_c.1 + 0.15 * dome_r * ang.sin());
        line(c, bx, by, tx, ty, 0.22 * dome_r, hexa("#0b0c18", 1.0));
        line(c, bx, by, tx, ty, 0.08 * dome_r, hexa("#3d3560", 0.8));
        // laser guide star: orange beam from the dome up into the sky
        if self.laser > 0.0 {
            let fade = (self.laser / 2.0).min(1.0) * ((50.0 - self.laser) / 2.0).clamp(0.3, 1.0);
            let la = ang;
            let len = 0.6 * h;
            let (ex, ey) = (tx + la.cos() * len, ty + la.sin() * len);
            line(c, tx, ty, ex, ey, 5.0 * s, hexa("#ffb347", 0.08 * fade));
            line(c, tx, ty, ex, ey, 1.4 * s, hexa("#ffcf70", 0.3 * fade));
            blit_baked(c, warm, ex, ey, 7.0 * s, 7.0 * s, 0.8 * fade);
        }
        // mast beacon: slow red blink
        let ph = (t / 1.6).fract();
        let k = if ph < 0.18 { (1.0 - ph / 0.18).sqrt() } else { 0.0 } * 0.9 + 0.1;
        let my = near_y(MAST) * h + 2.0 - 0.17 * h;
        blit_baked(c, glow, MAST * w, my, 9.0 * s, 9.0 * s, k);
        // cabin window, warm and flickering a little
        let cg = near_y(CABIN) * h + 2.0;
        let fl = 0.85 + 0.1 * (t * 7.3).sin() * (t * 3.1).sin();
        let mut p = Path::new();
        p.rect(CABIN * w - 0.009 * h, cg - 0.014 * h, 0.007 * h, 0.006 * h);
        c.fill_path(&p, &Paint::color(hexa("#ffcf80", 0.9 * fl)));
        blit_baked(c, warm, CABIN * w - 0.0055 * h, cg - 0.011 * h, 0.02 * h, 0.014 * h, 0.35 * fl);
        // campfire by the lake, with its reflection
        let fg = near_y(FIRE) * h + 2.0;
        let ff = 0.7 + 0.3 * ((t * 9.0).sin() * (t * 4.3 + 1.0).sin()).abs();
        blit_baked(c, warm, FIRE * w, fg - 0.004 * h, 0.03 * h * ff, 0.02 * h * ff, 0.6 * ff);
        blit_baked(c, warm, FIRE * w, fg - 0.003 * h, 0.006 * h, 0.009 * h * ff, 0.95);
        // lake shimmer: a few glints sliding slowly (one 4 px tall cell, 1 px line in its middle)
        if !self.glints.done {
            self.glints.bake(c, 8.0, 4.0, |c, a| line(c, 0.0, 2.0, 8.0, 2.0, 1.0, hexa("#c9b8ff", 0.25 * a)));
        }
        let ly = 0.952 * h;
        let mut glints = vec![];
        for i in 0..14 {
            let fi = i as f32;
            let u = LAKE.0 + 0.03 + (LAKE.1 - LAKE.0 - 0.06) * ((fi * 0.618 + t * 0.004 * (1.0 + fi % 3.0)).fract());
            let yy = ly + (0.004 + 0.02 * ((fi * 0.37).fract())) * h;
            let a = 0.5 + 0.5 * (t * 0.8 + fi * 1.7).sin();
            let half = (0.004 + 0.006 * ((fi * 0.53).fract())) * w * (1.0 - (yy - ly) / (0.03 * h));
            glints.extend(self.glints.quad(u * w, yy, half, 2.0 * s, a));
        }
        self.glints.draw(c, glints);
        // reflections: aurora colour and laser/fire warmth on the water (few quads)
        let am = aurora_amt(t);
        if am > 0.0 {
            for i in 0..6 {
                let fi = i as f32;
                let u = 0.40 + 0.035 * fi + 0.006 * (t * 0.05 + fi).sin();
                let ww = 0.012 * w;
                let a = am * (0.10 + 0.05 * (t * 0.4 + fi * 2.1).sin());
                let mut p = Path::new();
                p.rect(u * w - ww / 2.0, ly + 0.002 * h, ww, 0.016 * h);
                c.fill_path(&p, &Paint::linear_gradient(0.0, ly, 0.0, ly + 0.018 * h, hexa("#9dffc8", a), hexa("#ff8fd0", 0.0)));
            }
        }
        if self.laser > 0.0 {
            let fade = (self.laser / 2.0).min(1.0);
            blit_baked(c, warm, LAKE.1 * w - 0.03 * w, ly + 0.006 * h, 0.03 * w, 0.004 * h, 0.25 * fade);
        }
        blit_baked(c, warm, LAKE.1 * w - 0.012 * w, ly + 0.004 * h, 0.012 * w, 0.003 * h, 0.22 * ff);
    }
}

/// Starlink train: a string of dots crossing together every few minutes,
/// packets hopping along pink laser links between neighbours.
#[derive(Default)]
struct Train {
    img: Option<ImageId>,
    atlas: Atlas,
    /// dot, link, packet link along a row, packet link across rows: `LV` alpha levels each
    cells: [Spr; 4],
    /// `env.s` the cells were painted for
    at_s: f32,
    rng: Rng,
    t: f32,
    wait: f32,
    from: (f32, f32),
    dir: (f32, f32),
    n: usize,
    rows: usize,
    dur: f32,
}
const LV: usize = 32;
/// line widths of `Train::cells[1..]`
const LINKS: [(&str, f32); 3] = [("#ff8fd0", 1.0), ("#ff8fd0", 1.4), ("#8fe8ff", 1.4)];
impl Train {
    fn paint_cells(&mut self, c: &mut Cv, s: f32) {
        let img = *self.img.get_or_insert_with(|| {
            bake_radial(c, 32, &[(0.0, hexa("#ffffff", 1.0)), (0.25, hexa("#e6ecff", 0.5)), (1.0, hexa("#cfd8ff", 0.0))])
        });
        self.atlas.begin(34 * LV as u32);
        self.cells[0] = self.atlas.alloc_levels(32.0, 32.0, LV);
        for (cell, (_, lw)) in self.cells[1..].iter_mut().zip(LINKS) {
            *cell = self.atlas.alloc_levels(8.0, 2.0 * (lw * s + 3.0), LV); // twice the size: smooth when tilted
        }
        self.atlas.create(c);
        for k in 0..LV {
            let a = (k + 1) as f32 / LV as f32;
            self.atlas.paint(c, self.cells[0].level(k), false, |c| blit_baked(c, img, 16.0, 16.0, 16.0, 16.0, a));
            for (cell, (col, lw)) in self.cells[1..].iter().zip(LINKS) {
                let y = cell.h / 2.0;
                self.atlas.paint(c, cell.level(k), false, |c| line(c, 0.0, y, 8.0, y, 2.0 * lw * s, hexa(col, 0.5 * a)));
            }
        }
        self.at_s = s;
    }
    /// All links of one direction in one draw: `(from, to, cell, alpha)`.
    fn draw_links(&self, c: &mut Cv, links: &[((f32, f32), (f32, f32), usize, f32)]) {
        let Some(&(a, b, ..)) = links.first() else { return };
        let ang = (b.1 - a.1).atan2(b.0 - a.0);
        let (sn, cs) = ang.sin_cos();
        let quads = links.iter().filter_map(|&(a, b, i, al)| {
            let cell = self.cells[i].level(level(al, 0.5, LV)?);
            let (x, y) = (a.0 * cs + a.1 * sn, a.1 * cs - a.0 * sn);
            let (len, hh) = ((b.0 - a.0).hypot(b.1 - a.1), cell.h / 4.0);
            // without the outer pixels, which would fade the ends when stretched
            Some(self.atlas.quad(Spr { x: cell.x + 1.0, w: cell.w - 2.0, ..cell }, x, y - hh, x + len, y + hh))
        });
        let quads = quads.collect();
        c.save();
        c.rotate(ang);
        self.atlas.draw(c, quads, true, Color::white());
        c.restore();
    }
}
impl Part for Train {
    fn step(&mut self, _env: &mut Env, dt: f32) {
        if self.t >= 0.0 {
            self.t += dt;
            if self.t > self.dur {
                self.t = -1.0;
            }
            return;
        }
        self.wait -= dt;
        if self.wait <= 0.0 {
            self.wait = self.rng.range(90.0, 170.0);
            let r = &mut self.rng;
            let ang = r.range(-0.35, 0.25) + if r.chance(0.5) { 0.0 } else { PI };
            self.dir = (ang.cos(), ang.sin() * 0.6);
            self.from = (if self.dir.0 > 0.0 { -0.05 } else { 1.05 }, r.range(0.12, 0.6));
            self.n = 8 + (r.next() * 5.0) as usize;
            self.rows = 3 + r.chance(0.5) as usize;
            self.dur = r.range(55.0, 80.0);
            self.t = 0.0;
        }
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        if self.t < 0.0 {
            return;
        }
        let (w, h, sc) = (env.w, env.h, env.s);
        if self.at_s != sc {
            self.paint_cells(c, sc);
        }
        let gap = 0.028; // along track, frac of w
        let span = 1.3 + gap * (self.n + self.rows) as f32;
        let head = self.t / self.dur * span;
        // unit track direction in px, and its normal for the row offset
        let (dx, dy) = (self.dir.0 * w, self.dir.1 * w);
        let dl = (dx * dx + dy * dy).sqrt();
        let (ux, uy) = (dx / dl, dy / dl);
        let (nx, ny) = (-uy, ux);
        let row_gap = 0.045 * h;
        // positions: rows side by side, each row staggered half a gap back
        let mut pos: Vec<(f32, f32, f32)> = Vec::with_capacity(self.rows * self.n);
        for row in 0..self.rows {
            let off = row as f32 - (self.rows - 1) as f32 / 2.0;
            for i in 0..self.n {
                let d = head - (i as f32 + 0.5 * row as f32) * gap;
                let along = d * w;
                let x = self.from.0 * w + ux * along + nx * off * row_gap;
                let y = self.from.1 * h + uy * along + ny * off * row_gap;
                let on = d > 0.0 && x > -40.0 && x < w + 40.0 && y > -40.0 && y < h * 0.9;
                let a = if on { (d / 0.06).min(1.0) * (0.8 + 0.2 * (env.t * 0.9 + (i + row * 7) as f32).sin().max(0.0)) } else { 0.0 };
                pos.push((x, y, a));
            }
        }
        let n = self.n;
        // mesh: links along each row and across to the neighbour row
        let mut links: Vec<(usize, usize)> = Vec::new();
        for row in 0..self.rows {
            for i in 0..n {
                let k = row * n + i;
                if i + 1 < n {
                    links.push((k, k + 1));
                }
                if row + 1 < self.rows {
                    links.push((k, k + n));
                }
            }
        }
        // [along a row, across rows]
        let mut lines = [vec![], vec![]];
        let mut dots = vec![];
        let mut dot = |x: f32, y: f32, r: f32, a: f32| {
            if let Some(k) = level(a, 1.0, LV) {
                dots.push(self.atlas.quad(self.cells[0].level(k), x - r, y - r, x + r, y + r));
            }
        };
        for (li, &(p, q)) in links.iter().enumerate() {
            let (a, b) = (pos[p], pos[q]);
            let al = a.2.min(b.2);
            if al < 0.02 {
                continue;
            }
            let pulse = ((env.t * 1.1 + li as f32 * 0.73).sin() * 0.5 + 0.5).powi(8);
            lines[(q == p + n) as usize].push(((a.0, a.1), (b.0, b.1), 1, (0.05 + 0.35 * pulse) * al));
        }
        // packets hopping across the mesh: each picks a new link every hop
        let hop = 0.9;
        for k in 0..(4 + self.rows * 2) {
            let tt = env.t / hop + k as f32 * 0.37;
            let step = tt.floor() as u32;
            let mut hsh = step.wrapping_mul(2654435761).wrapping_add(k as u32 * 40503);
            hsh ^= hsh >> 13;
            let (p, q) = links[(hsh as usize) % links.len()];
            let (a, b) = (pos[p], pos[q]);
            let al = a.2.min(b.2);
            if al < 0.05 {
                continue;
            }
            let f = tt.fract();
            let cross = (q == p + n) as usize; // between rows: cyan, along a row: pink
            lines[cross].push(((a.0, a.1), (b.0, b.1), 2 + cross, 0.5 * al));
            dot(a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f, 4.5 * sc, al);
        }
        for &(x, y, a) in &pos {
            dot(x, y, 5.0 * sc, a);
        }
        for l in &lines {
            self.draw_links(c, l);
        }
        self.atlas.draw(c, dots, true, Color::white());
    }
}

/// Space station: the brightest thing in the sky, steady, crossing every few
/// minutes and fading out as it slips into Earth's shadow.
struct Station {
    img: Option<ImageId>,
    rng: Rng,
    t: f32,
    wait: f32,
    y0: f32,
    y1: f32,
    ltr: bool,
    dur: f32,
}
impl Part for Station {
    fn step(&mut self, _env: &mut Env, dt: f32) {
        if self.t >= 0.0 {
            self.t += dt;
            if self.t > self.dur {
                self.t = -1.0;
            }
            return;
        }
        self.wait -= dt;
        if self.wait <= 0.0 {
            self.wait = self.rng.range(150.0, 280.0);
            self.y0 = self.rng.range(0.35, 0.7);
            self.y1 = self.rng.range(0.05, 0.3);
            self.ltr = self.rng.chance(0.5);
            self.dur = self.rng.range(60.0, 80.0);
            self.t = 0.0;
        }
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        if self.t < 0.0 {
            return;
        }
        let img = *self.img.get_or_insert_with(|| {
            bake_radial(c, 48, &[(0.0, hexa("#ffffff", 1.0)), (0.18, hexa("#fff3dc", 0.75)), (0.5, hexa("#ffe2b8", 0.12)), (1.0, hexa("#ffd9a8", 0.0))])
        });
        let k = self.t / self.dur;
        let u = if self.ltr { -0.04 + 1.08 * k } else { 1.04 - 1.08 * k };
        // shallow arc, highest mid-way
        let y = self.y0 + (self.y1 - self.y0) * (k * PI).sin().max(0.0).powf(0.7);
        let a = (k / 0.12).min(1.0) * ((0.9 - k) / 0.2).clamp(0.0, 1.0);
        if a > 0.01 {
            blit_baked(c, img, u * env.w, y * env.h, 11.0 * env.s, 11.0 * env.s, a);
        }
    }
}

/// A night flight now and then: red/green nav lights and a white strobe.
struct Plane {
    img: Option<ImageId>,
    rng: Rng,
    t: f32,
    wait: f32,
    y: f32,
    ltr: bool,
    dur: f32,
}
impl Part for Plane {
    fn step(&mut self, _env: &mut Env, dt: f32) {
        if self.t >= 0.0 {
            self.t += dt;
            if self.t > self.dur {
                self.t = -1.0;
            }
            return;
        }
        self.wait -= dt;
        if self.wait <= 0.0 {
            self.wait = self.rng.range(70.0, 140.0);
            self.y = self.rng.range(0.45, 0.78);
            self.ltr = self.rng.chance(0.5);
            self.dur = self.rng.range(90.0, 130.0);
            self.t = 0.0;
        }
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        if self.t < 0.0 {
            return;
        }
        let img = *self.img.get_or_insert_with(|| {
            bake_radial(c, 32, &[(0.0, hexa("#ffffff", 1.0)), (0.2, hexa("#ffffff", 0.5)), (1.0, hexa("#ffffff", 0.0))])
        });
        let k = self.t / self.dur;
        let u = if self.ltr { -0.03 + 1.06 * k } else { 1.03 - 1.06 * k };
        let (x, y) = (u * env.w, (self.y - 0.04 * k) * env.h);
        let sp = 4.0 * env.s * if self.ltr { 1.0 } else { -1.0 };
        let r = 2.2 * env.s;
        // red on the left wing, green on the right, as seen from below
        fill_circle(c, x - sp, y, r * 0.6, hexa("#ff4a5a", 0.9));
        fill_circle(c, x + sp, y, r * 0.6, hexa("#5affa0", 0.9));
        let ph = (self.t / 1.3).fract();
        if ph < 0.06 || (ph > 0.14 && ph < 0.2) {
            blit_baked(c, img, x, y, 8.0 * env.s, 8.0 * env.s, 0.95);
        }
    }
}

pub fn world(cfg: &Config, w: f32, h: f32) -> World {
    let mut r = Rng::new(42);
    // twinkling stars anywhere on the turning sky disc
    let rad = sky_radius(w, h);
    let (px, py) = (POLE.0 * w, POLE.1 * h);
    let mut stars = Vec::new();
    while stars.len() < 60 {
        let (x, y) = (r.range(-1.0, 1.0), r.range(-1.0, 1.0));
        if x * x + y * y < 1.0 {
            stars.push(((px + x * rad) / w, (py + y * rad) / h, r.range(5.0, 12.0), r.range(1.5, 4.0), r.range(0.0, 6.3)));
        }
    }
    let parts: Parts = vec![
        ("sky", Box::new(Sky { img: None, key: (0, 0) })),
        ("landmarks", Box::new(Landmarks { cache: Cache::default() })),
        ("twinkle", Box::new(Twinkle { glow: Glow::default(), stars })),
        ("hole", Box::new(HoleSpot { img: None, a: 1.0 })),
        ("sats", Box::new({
            let mut rng = Rng::new(31);
            let s = (0..11).map(|_| Sats::spawn(&mut rng, true)).collect();
            Sats { glow: Glow::default(), rng, s, link: None, wait: 4.0 }
        })),
        ("train", Box::new(Train { rng: Rng::new(5), t: -1.0, wait: 20.0, ..Train::default() })),
        ("station", Box::new(Station { img: None, rng: Rng::new(8), t: -1.0, wait: 50.0, y0: 0.5, y1: 0.2, ltr: true, dur: 1.0 })),
        ("plane", Box::new(Plane { img: None, rng: Rng::new(12), t: -1.0, wait: 35.0, y: 0.6, ltr: true, dur: 1.0 })),
        ("meteor", Box::new(Meteor { rng: Rng::new(9), img: None, live: Vec::new(), wait: 4.0, shower: 40.0 })),
        ("aurora", Box::new(Aurora::default())),
        ("horizon", Box::new(Horizon { cache: Cache::default(), glow: None, warm: None, glints: Glow::default(), rng: Rng::new(21), laser: 0.0, wait: 25.0 })),
    ];
    World::new(cfg, w, h, parts)
}
