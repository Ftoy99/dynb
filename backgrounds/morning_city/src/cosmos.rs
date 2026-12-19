//! Alien-world sky: a faint pink/violet galaxy band (painted once into the stars
//! Cache, under the stars), one big banded gas giant with a thin ring, and four
//! small moons slowly orbiting it in the ring plane, passing in front of and
//! behind the disc. Planet and moons are baked once as sprites; per frame that
//! is one planet blit plus one blit per moon. A rare shooting star is drawn live.

use super::util::{blit_baked, rgba, Cv, Rng};
use femtovg::{Color, CompositeOperation, ImageFlags, ImageId, Paint, Path, PixelFormat, RenderTarget};
use std::f32::consts::{PI, TAU};

/// big planet: centre (x frac, y frac), radius / h (diameter 12 % of the height; far away)
const PLANET: (f32, f32, f32) = (0.24, 0.2, 0.06);
/// atmospheric haze over planet and moons (1 = none)
const HAZE: f32 = 0.72;
/// tilt of the bands, ring and orbit plane (rad)
const TILT: f32 = -0.2;
/// direction the light comes from, toward the low sun at lower right (rad, screen y down)
const LIGHT: f32 = 0.67;
/// ring plane flattening (minor / major axis)
const FLAT: f32 = 0.3;

/// (orbit major axis / R, flattening, radius / R, period s, start phase, lit colour, shade colour)
const MOONS: [(f32, f32, f32, f32, f32, &str, &str); 4] = [
    (1.5, 0.34, 0.085, 170.0, 1.3, "#ece6fa", "#8f86cc"),
    (2.05, 0.3, 0.14, 260.0, 3.9, "#f6cade", "#a678b6"),
    (2.6, 0.27, 0.07, 350.0, 5.6, "#d4ecff", "#6f8fcf"),
    (3.25, 0.31, 0.115, 500.0, 0.4, "#f2dccc", "#a38aa8"),
];
/// moon sprite half-size / moon radius (room for the halo)
const MOON_PAD: f32 = 1.9;
/// planet sprite half-size / R (room for ring and rim glow)
const PLANET_PAD: f32 = 2.0;

fn soft(c: &mut Cv, x: f32, y: f32, r: f32, col: Color) {
    let mut e = col;
    e.a = 0.0;
    let mut p = Path::new();
    p.circle(x, y, r);
    c.fill_path(&p, &Paint::radial_gradient(x, y, 0.0, r, col, e));
}

/// galaxy band: soft pink/violet puffs along a gentle arc across the upper sky,
/// dust lane and a dense sprinkle of faint stars; everything fades toward the horizon
pub fn back(c: &mut Cv, w: f32, h: f32, s: f32) {
    let mut r = Rng::new(0x6A1A);
    // band centre line: from upper left to the right, sagging a little
    let band = |u: f32| (u * w, h * (0.02 + 0.30 * u + 0.07 * (u * PI).sin() - 0.10 * u * u));
    let fade = |y: f32| (1.0 - y / (h * 0.46)).clamp(0.0, 1.0).powf(1.3);
    for i in 0..170 {
        let u = -0.05 + 1.1 * (i as f32 + r.next()) / 170.0;
        let (bx, by) = band(u);
        let off = (r.next() - 0.5) * 0.09 * h;
        let (x, y) = (bx + off * 0.35, by + off);
        let rad = (0.035 + r.next() * 0.05) * h;
        let a = 0.085 * fade(y) * (0.5 + r.next() * 0.5);
        let col = if r.next() < 0.5 { rgba(236, 170, 255, a) } else { rgba(255, 178, 226, a) };
        soft(c, x, y, rad, col);
    }
    // a few brighter knots
    for _ in 0..14 {
        let u = r.next();
        let (bx, by) = band(u);
        let (x, y) = (bx, by + (r.next() - 0.5) * 0.03 * h);
        soft(c, x, y, (0.015 + r.next() * 0.02) * h, rgba(255, 226, 250, 0.08 * fade(y)));
    }
    // dust lane: slightly darker violet streaks along the band core
    for i in 0..60 {
        let u = (i as f32 + r.next()) / 60.0;
        let (bx, by) = band(u);
        let y = by + 0.006 * h + (r.next() - 0.5) * 0.01 * h;
        soft(c, bx, y, (0.012 + r.next() * 0.014) * h, rgba(52, 40, 140, 0.05 * fade(y)));
    }
    // star dust in the band
    let mut dots: [Path; 4] = std::array::from_fn(|_| Path::new());
    for _ in 0..900 {
        let u = r.next() * 1.05 - 0.02;
        let (bx, by) = band(u);
        let g = (r.next() + r.next() + r.next() - 1.5) * 0.08 * h;
        let (x, y) = (bx + g * 0.35, by + g);
        let k = ((fade(y) * (0.4 + 0.6 * r.next())) * 3.99) as usize;
        let d = (0.5 + r.next() * 0.9) * s;
        dots[k.min(3)].rect(x, y, d, d);
    }
    for (k, p) in dots.iter().enumerate() {
        c.fill_path(p, &Paint::color(rgba(255, 236, 252, 0.12 + 0.16 * k as f32)));
    }
}


/// paint into a new transparent size x size image (then back to the screen)
fn bake(c: &mut Cv, size: usize, paint: impl FnOnce(&mut Cv)) -> ImageId {
    let id = c
        .create_image_empty(size, size, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
        .expect("cosmos sprite");
    c.save();
    c.reset_transform();
    c.set_render_target(RenderTarget::Image(id));
    c.clear_rect(0, 0, size as u32, size as u32, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
    paint(c);
    c.set_render_target(RenderTarget::Screen);
    c.restore();
    id
}

fn circle(x: f32, y: f32, r: f32) -> Path {
    let mut p = Path::new();
    p.circle(x, y, r);
    p
}

/// annulus r0..r1 (for rim glows: a radial gradient fills inside r0 with its first stop)
fn ring_path(x: f32, y: f32, r0: f32, r1: f32) -> Path {
    let mut p = Path::new();
    p.circle(x, y, r1);
    p.circle(x, y, r0);
    p.solidity(femtovg::Solidity::Hole);
    p
}

/// a point of the ring/orbit plane ellipse (major a, minor a*flat) at angle t, around (x, y)
fn orbit(x: f32, y: f32, a: f32, flat: f32, t: f32) -> (f32, f32) {
    let (ex, ey) = (a * t.cos(), a * flat * t.sin());
    let (sn, cs) = TILT.sin_cos();
    (x + ex * cs - ey * sn, y + ex * sn + ey * cs)
}

fn stroke_ring(c: &mut Cv, x: f32, y: f32, rr: f32, front: bool) {
    let n = 72;
    let (t0, t1) = if front { (0.0, PI) } else { (PI, TAU) };
    let mut p = Path::new();
    for i in 0..=n {
        let (px, py) = orbit(x, y, rr * 1.78, FLAT * 0.62, t0 + (t1 - t0) * i as f32 / n as f32);
        if i == 0 {
            p.move_to(px, py)
        } else {
            p.line_to(px, py)
        }
    }
    let mut wide = Paint::color(rgba(236, 200, 250, if front { 0.2 } else { 0.14 })).with_line_width(rr * 0.16);
    wide.set_line_cap(femtovg::LineCap::Butt);
    c.stroke_path(&p, &wide);
    let mut thin = Paint::color(rgba(250, 232, 255, if front { 0.75 } else { 0.5 })).with_line_width((rr * 0.03).max(1.0));
    thin.set_line_cap(femtovg::LineCap::Butt);
    c.stroke_path(&p, &thin);
    let mut gap = Paint::color(rgba(255, 214, 240, 0.32)).with_line_width((rr * 0.018).max(1.0));
    gap.set_line_cap(femtovg::LineCap::Butt);
    let mut q = Path::new();
    for i in 0..=n {
        let (px, py) = orbit(x, y, rr * 1.95, FLAT * 0.62, t0 + (t1 - t0) * i as f32 / n as f32);
        if i == 0 {
            q.move_to(px, py)
        } else {
            q.line_to(px, py)
        }
    }
    c.stroke_path(&q, &gap);
}

/// the gas giant, centred in its sprite: back ring, banded body, storms, terminator,
/// limb darkening, lit limb, atmosphere rim; the front ring half is a separate sprite
fn paint_planet(c: &mut Cv, x: f32, y: f32, r: f32) {
    let disc = circle(x, y, r);
    // bands across the tilted axis
    let (sn, cs) = TILT.sin_cos();
    let (nx, ny) = (-sn, cs); // band normal
    let bands = [
        (0.00, "#b4aef0"),
        (0.10, "#d2b6ee"),
        (0.17, "#f0bcdc"),
        (0.23, "#c6a8ec"),
        (0.31, "#a69ae6"),
        (0.39, "#e6c0e6"),
        (0.46, "#f6d4ea"),
        (0.53, "#d2a8e2"),
        (0.60, "#a2b4f0"),
        (0.67, "#b8a6e8"),
        (0.75, "#ecb6da"),
        (0.85, "#aa9ee2"),
        (1.00, "#9290da"),
    ];
    let g = Paint::linear_gradient_stops(
        x - nx * r,
        y - ny * r,
        x + nx * r,
        y + ny * r,
        bands.iter().map(|(p, h)| (*p, Color::hex(h))),
    );
    c.fill_path(&disc, &g);
    // soft band streaks and one rose storm oval, kept on the disc (atop)
    c.global_composite_operation(CompositeOperation::Atop);
    let mut rng = Rng::new(0xB16);
    for _ in 0..26 {
        let along = (rng.next() - 0.5) * 1.8 * r;
        let across = (rng.next() - 0.5) * 1.8 * r;
        let (px, py) = (x + cs * along + nx * across, y + sn * along + ny * across);
        let len = r * (0.25 + rng.next() * 0.45);
        let col = match (rng.next() * 3.0) as u32 {
            0 => rgba(255, 220, 240, 0.22),
            1 => rgba(150, 130, 220, 0.18),
            _ => rgba(250, 190, 224, 0.2),
        };
        c.save();
        c.translate(px, py);
        c.rotate(TILT);
        c.scale(1.0, 0.13 + rng.next() * 0.1);
        let mut e = col;
        e.a = 0.0;
        c.fill_path(&circle(0.0, 0.0, len), &Paint::radial_gradient(0.0, 0.0, 0.0, len, col, e));
        c.restore();
    }
    c.save();
    let (sx, sy) = (x + cs * 0.28 * r + nx * 0.34 * r, y + sn * 0.28 * r + ny * 0.34 * r);
    c.translate(sx, sy);
    c.rotate(TILT);
    c.scale(1.0, 0.55);
    let sr = r * 0.16;
    c.fill_path(&circle(0.0, 0.0, sr), &Paint::radial_gradient(0.0, 0.0, sr * 0.2, sr, rgba(244, 150, 196, 0.5), rgba(244, 150, 196, 0.0)));
    c.restore();
    c.global_composite_operation(CompositeOperation::SourceOver);
    // ring back half goes behind the body
    c.global_composite_operation(CompositeOperation::DestinationOver);
    stroke_ring(c, x, y, r, false);
    c.global_composite_operation(CompositeOperation::SourceOver);
    // terminator: night side toward the upper left, soft
    let (lx, ly) = LIGHT.sin_cos();
    let (lx, ly) = (ly, lx); // (cos, sin)
    c.fill_path(
        &disc,
        &Paint::linear_gradient_stops(
            x + lx * 0.15 * r,
            y + ly * 0.15 * r,
            x - lx * r,
            y - ly * r,
            [(0.0, rgba(40, 30, 110, 0.0)), (0.45, rgba(40, 30, 110, 0.45)), (1.0, rgba(30, 22, 92, 0.8))],
        ),
    );
    // limb darkening
    c.fill_path(&disc, &Paint::radial_gradient(x, y, r * 0.65, r, rgba(60, 40, 130, 0.0), rgba(60, 40, 130, 0.32)));
    // lit limb highlight
    let (hx, hy) = (x + lx * 0.5 * r, y + ly * 0.5 * r);
    c.fill_path(&disc, &Paint::radial_gradient(hx, hy, 0.0, r * 0.8, rgba(255, 240, 252, 0.3), rgba(255, 240, 252, 0.0)));
    // atmosphere rim: faint all round, brighter on the lit side
    c.fill_path(
        &ring_path(x, y, r, r * 1.16),
        &Paint::radial_gradient(x, y, r, r * 1.16, rgba(214, 186, 255, 0.26), rgba(214, 186, 255, 0.0)),
    );
    c.fill_path(
        &ring_path(x, y, r * 0.97, r * 1.1),
        &Paint::linear_gradient(x - lx * 0.2 * r, y - ly * 0.2 * r, x + lx * r, y + ly * r, rgba(255, 220, 246, 0.0), rgba(255, 220, 246, 0.4)),
    );
}

/// moon sprite: lit disc with soft terminator (full/gibbous), small halo behind
fn paint_moon(c: &mut Cv, x: f32, y: f32, r: f32, lit: &str, shade: &str) {
    let disc = circle(x, y, r);
    let (ly, lx) = LIGHT.sin_cos();
    let (lit, shade) = (Color::hex(lit), Color::hex(shade));
    c.fill_path(&disc, &Paint::radial_gradient(x + lx * 0.35 * r, y + ly * 0.35 * r, 0.0, r * 1.5, lit, shade));
    let mut sh = shade;
    sh.a = 0.0;
    let sd = Color::rgbaf(shade.r * 0.55, shade.g * 0.5, shade.b * 0.75, 0.7);
    c.fill_path(&disc, &Paint::linear_gradient(x - lx * 0.1 * r, y - ly * 0.1 * r, x - lx * r, y - ly * r, sh, sd));
    // halo behind
    c.global_composite_operation(CompositeOperation::DestinationOver);
    let mut g = lit;
    g.a = 0.22;
    let mut e = lit;
    e.a = 0.0;
    c.fill_path(&circle(x, y, r * MOON_PAD), &Paint::radial_gradient(x, y, r * 0.9, r * MOON_PAD, g, e));
    c.global_composite_operation(CompositeOperation::SourceOver);
}

/// planet + moons, baked per screen size, drawn per frame
#[derive(Default)]
pub struct Bodies {
    size: (u32, u32),
    planet: Option<ImageId>,
    ring_front: Option<ImageId>,
    moons: Vec<ImageId>,
}

impl Bodies {
    fn free(&mut self, c: &mut Cv) {
        for id in self.planet.take().into_iter().chain(self.ring_front.take()).chain(self.moons.drain(..)) {
            c.delete_image(id);
        }
    }

    pub fn draw(&mut self, c: &mut Cv, t: f32, w: f32, h: f32) {
        let (cw, ch) = (c.width(), c.height());
        let r = PLANET.2 * h;
        if self.size != (cw, ch) || self.planet.is_none() {
            self.free(c);
            self.size = (cw, ch);
            let half = (r * PLANET_PAD).ceil();
            let n = (2.0 * half) as usize;
            self.planet = Some(bake(c, n, |c| paint_planet(c, half, half, r)));
            self.ring_front = Some(bake(c, n, |c| stroke_ring(c, half, half, r, true)));
            for m in &MOONS {
                let mr = m.2 * r;
                let mh = (mr * MOON_PAD).ceil() + 1.0;
                self.moons.push(bake(c, (2.0 * mh) as usize, |c| paint_moon(c, mh, mh, mr, m.5, m.6)));
            }
        }
        let (px, py) = (PLANET.0 * w, PLANET.1 * h);
        // moon positions: angle on the orbit ellipse; sin > 0 = near half (in front)
        let mut pos = [(0.0f32, 0.0f32, 0.0f32, false); 4];
        for (i, m) in MOONS.iter().enumerate() {
            let th = m.4 + TAU * t / m.3;
            let (x, y) = orbit(px, py, m.0 * r, m.1, th);
            // a touch larger on the near side
            let k = 1.0 + 0.05 * th.sin();
            pos[i] = (x, y, m.2 * r * MOON_PAD * k, th.sin() > 0.0);
        }
        let blit_moon = |c: &mut Cv, i: usize, front: bool, ids: &[ImageId]| {
            let (x, y, rr, f) = pos[i];
            if f == front {
                blit_baked(c, ids[i], x, y, rr, rr, HAZE);
            }
        };
        for i in 0..4 {
            blit_moon(c, i, false, &self.moons);
        }
        let half = r * PLANET_PAD;
        blit_baked(c, self.planet.unwrap(), px, py, half, half, HAZE);
        for i in 0..4 {
            blit_moon(c, i, true, &self.moons);
        }
        blit_baked(c, self.ring_front.unwrap(), px, py, half, half, HAZE);
    }
}

/// a rare shooting star: one tapered streak, drawn only while active
pub struct Meteor {
    rng: Rng,
    next: f32,
    t0: f32,
    x: f32,
    y: f32,
    ang: f32,
    len: f32,
}

const METEOR_T: f32 = 0.9;

impl Meteor {
    pub fn new() -> Self {
        // first one shortly before 40 s, then every 50..130 s
        Meteor { rng: Rng::new(0x5EED), next: 39.55, t0: -10.0, x: 0.0, y: 0.0, ang: 0.0, len: 0.0 }
    }
    pub fn step(&mut self, t: f32) {
        self.next = self.next.min(t + 130.0); // `t` starts over every 4 h
        if t >= self.next {
            let r = &mut self.rng;
            self.t0 = self.next;
            self.next += 50.0 + r.next() * 80.0;
            self.x = 0.25 + r.next() * 0.55;
            self.y = 0.04 + r.next() * 0.16;
            self.ang = (148.0 + r.next() * 20.0f32).to_radians();
            self.len = 0.10 + r.next() * 0.06;
        }
    }
    pub fn draw(&self, c: &mut Cv, t: f32, w: f32, h: f32, s: f32) {
        let u = (t - self.t0) / METEOR_T;
        if !(0.0..1.0).contains(&u) {
            return;
        }
        let (dx, dy) = (self.ang.cos(), self.ang.sin());
        let travel = self.len * w * 1.6 * u;
        let (hx, hy) = (self.x * w + dx * travel, self.y * h + dy * travel);
        let tl = self.len * w * (0.35 + 0.65 * (u * 3.0).min(1.0));
        let (tx, ty) = (hx - dx * tl, hy - dy * tl);
        let a = (u * 6.0).min(1.0) * (1.0 - u).powf(0.7) * 0.85;
        let hw = 1.1 * s;
        let (nx, ny) = (-dy * hw, dx * hw);
        let mut p = Path::new();
        p.move_to(tx, ty);
        p.line_to(hx + nx, hy + ny);
        p.line_to(hx + dx * hw, hy + dy * hw);
        p.line_to(hx - nx, hy - ny);
        p.close();
        c.fill_path(&p, &Paint::linear_gradient(tx, ty, hx, hy, rgba(255, 200, 240, 0.0), rgba(255, 250, 255, a)));
    }
}
