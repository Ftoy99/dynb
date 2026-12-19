//! Port of common/Rocket.qml: launch from a pad behind the skyline every
//! PERIOD seconds: pad glow, 4 s ignition, climb with a gravity turn to the
//! upper left, flickering flame, stage separation, exhaust trail that drifts
//! with the wind. QtQuick.Particles become a small Vec stepped in `step`.

use femtovg::{Color, ImageFlags, ImageId, Paint, Path, PixelFormat, RenderTarget};

use super::city::{level, Atlas, Spr};
use super::util::{bake_radial, blit_baked, clamp, hexa, Cv, Rng};
use super::{Env, Part};

const PERIOD: f32 = 300.0;
// QML firstAt is 40; the port shows the first launch after ~20 s (brief).
const FIRST_AT: f32 = 20.0;
const PAD_X: f32 = 0.62;
const PAD_Y: f32 = 0.86;
const FLIGHT_T: f32 = 55.0;
const IGNITE_T: f32 = 4.0;
const SEP_T: f32 = 26.0;

#[derive(Clone, Copy, PartialEq)]
enum Group {
    Smoke,
    Hi,
    Fire,
}

struct P {
    g: Group,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    size: f32,
    end: f32,
}

pub struct Rocket {
    rng: Rng,
    clock: f32,
    ft: f32, // time since ignition, -1 = idle
    launches: u32,
    pad_k: f32,
    // booster after separation
    sep_k: f32,
    bx: f32,
    by: f32,
    bvx: f32,
    bvy: f32,
    brot: f32,
    // rocket pose
    rx: f32,
    ry: f32,
    ang: f32, // degrees
    flame_f: f32,
    staged: bool,
    // emitter accumulators / params
    acc_smoke: f32,
    acc_pad: f32,
    acc_fire: f32,
    smoke_group: Group,
    smoke_rate: f32,
    smoke_size: f32,
    smoke_end: f32,
    parts: Vec<P>,
    imgs: Option<[ImageId; 3]>, // smoke, hi, glow
    /// smoke trail layer (half res), repainted every TRAIL_EVERY frames: the slow
    /// soft puffs cost one blit per frame instead of one per particle
    trail: Option<(ImageId, usize, usize)>,
    trail_tick: u32,
    /// particle sprites: smoke, hi, fire glow, each at NL alpha levels (colour cells)
    at: Atlas,
    rows: [Spr; 3],
}

const NL: usize = 16;
/// max particle alpha per group (smoke, hi, fire): level k = AMAX * (k+1)/NL
const AMAX: [f32; 3] = [0.16, 0.18, 0.7];

const TRAIL_EVERY: u32 = 4;
const TRAIL_SCALE: f32 = 0.5;

fn pos(t: f32) -> (f32, f32) {
    let u = (t - IGNITE_T).max(0.0) / FLIGHT_T;
    (PAD_X - 0.34 * u.powf(2.4), PAD_Y - 1.0 * u.powf(1.25))
}

impl Rocket {
    pub fn new() -> Self {
        Rocket {
            rng: Rng::new(0x20C4E7),
            clock: 0.0,
            ft: -1.0,
            launches: 0,
            pad_k: 0.0,
            sep_k: 0.0,
            bx: 0.0,
            by: 0.0,
            bvx: 0.0,
            bvy: 0.0,
            brot: 0.0,
            rx: 0.0,
            ry: 0.0,
            ang: 0.0,
            flame_f: 1.0,
            staged: false,
            acc_smoke: 0.0,
            acc_pad: 0.0,
            acc_fire: 0.0,
            smoke_group: Group::Smoke,
            smoke_rate: 5.0,
            smoke_size: 16.0,
            smoke_end: 45.0,
            parts: Vec::with_capacity(400),
            imgs: None,
            trail: None,
            trail_tick: 0,
            at: Atlas::default(),
            rows: [Spr::default(); 3],
        }
    }

    fn sym(&mut self) -> f32 {
        self.rng.next() * 2.0 - 1.0
    }

    #[allow(clippy::too_many_arguments)]
    fn emit(&mut self, g: Group, x: f32, y: f32, ang_deg: f32, ang_var: f32, mag: f32, mag_var: f32, life: f32, life_var: f32, size: f32, size_var: f32, end: f32) {
        let a = (ang_deg + self.sym() * ang_var).to_radians();
        let m = mag + self.sym() * mag_var;
        let l = (life + self.sym() * life_var).max(0.05);
        let sz = (size + self.sym() * size_var).max(1.0);
        self.parts.push(P { g, x, y, vx: a.cos() * m, vy: a.sin() * m, age: 0.0, life: l, size: sz, end });
    }
}

fn fade(u: f32) -> f32 {
    clamp(u / 0.15, 0.0, 1.0) * clamp((1.0 - u) / 0.3, 0.0, 1.0)
}

/// glow.svg: baked radial gradient ellipse centred at (x, y)
fn glow(c: &mut Cv, img: ImageId, x: f32, y: f32, rx: f32, ry: f32, a: f32) {
    if a <= 0.003 || rx <= 0.0 {
        return;
    }
    blit_baked(c, img, x, y, rx, ry, a);
}

/// vertical-gradient (horizontal = false) or horizontal-gradient rounded rect
fn grad_rect(c: &mut Cv, x: f32, y: f32, w: f32, h: f32, r: f32, horiz: bool, stops: [(f32, femtovg::Color); 3]) {
    let mut p = Path::new();
    p.rounded_rect(x, y, w, h, r);
    let g = if horiz {
        Paint::linear_gradient_stops(x, 0.0, x + w, 0.0, stops)
    } else {
        Paint::linear_gradient_stops(0.0, y, 0.0, y + h, stops)
    };
    c.fill_path(&p, &g);
}

fn body_stops(a: &str, b: &str, d: &str) -> [(f32, femtovg::Color); 3] {
    [(0.0, hexa(a, 1.0)), (0.6, hexa(b, 1.0)), (1.0, hexa(d, 1.0))]
}

impl Rocket {
    fn bake_parts(&mut self, c: &mut Cv) {
        let soft = |hex: &str| {
            let col = hexa(hex, 1.0);
            let mut edge = col;
            edge.a = 0.0;
            vec![(0.0, col), (1.0, edge)]
        };
        let stops = [
            soft("#ff9fd2"),
            soft("#ffd6ec"),
            vec![(0.0, hexa("#fff2d0", 1.0)), (0.2, hexa("#ffc070", 0.7)), (0.55, hexa("#ff7fb8", 0.22)), (1.0, hexa("#ff7fb8", 0.0))],
        ];
        let sizes = [128.0, 128.0, 64.0];
        self.at.begin(16 * 130 + 8);
        for g in 0..3 {
            self.rows[g] = self.at.alloc_levels(sizes[g], sizes[g], NL);
        }
        self.at.create(c);
        for g in 0..3 {
            let d: f32 = sizes[g];
            for k in 0..NL {
                let a = AMAX[g] * (k + 1) as f32 / NL as f32;
                let st: Vec<(f32, Color)> = stops[g].iter().map(|&(o, mut col)| {
                    col.a *= a;
                    (o, col)
                }).collect();
                self.at.paint(c, self.rows[g].level(k), false, |c| {
                    let mut p = Path::new();
                    p.rect(0.0, 0.0, d, d);
                    c.fill_path(&p, &Paint::radial_gradient_stops(d / 2.0, d / 2.0, 0.0, d / 2.0, st));
                });
            }
        }
    }

    /// particle quad for group `g` at alpha `a` (None = invisible)
    fn pquad(&self, g: usize, x: f32, y: f32, r: f32, a: f32) -> Option<femtovg::Quad> {
        let k = level(a, AMAX[g], NL)?;
        Some(self.at.quad(self.rows[g].level(k), x - r, y - r, x + r, y + r))
    }
}

impl Part for Rocket {
    fn step(&mut self, env: &mut Env, dt: f32) {
        let (w, h, s) = (env.w, env.h, env.s);
        self.clock += dt;

        // --- particles: age, wind gravity on smoke, motion
        let gx = (0.1 + 0.45 * env.wind) * s;
        let mut i = 0;
        while i < self.parts.len() {
            let p = &mut self.parts[i];
            p.age += dt;
            if p.age >= p.life {
                self.parts.swap_remove(i);
                continue;
            }
            if p.g != Group::Fire {
                p.vx += gx * dt;
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            i += 1;
        }

        // --- launch state machine
        if self.ft < 0.0 {
            let due = FIRST_AT + self.launches as f32 * PERIOD;
            if self.clock >= due {
                self.ft = 0.0;
                self.launches += 1;
                self.staged = false;
                self.sep_k = 0.0;
            }
        }
        if self.ft < 0.0 {
            if self.pad_k > 0.0 {
                self.pad_k = (self.pad_k - dt * 0.2).max(0.0);
            }
            return;
        }
        self.ft += dt;
        let ct = self.ft - IGNITE_T;
        if ct > FLIGHT_T {
            self.ft = -1.0;
            self.sep_k = 0.0;
            return;
        }
        let gk = if self.ft < IGNITE_T { self.ft / IGNITE_T } else { (1.0 - ct / 14.0).max(0.0) };
        self.pad_k = (gk * (0.85 + 0.15 * self.rng.next())).min(1.0);
        let p = pos(self.ft);
        let q = pos(self.ft + 0.3);
        // (QML atan2(0,-0) gives 180 deg on the pad; keep it upright instead)
        let ang = if q.1 == p.1 { 0.0 } else { ((q.0 - p.0) * w).atan2(-(q.1 - p.1) * h).to_degrees() };
        self.ang = ang;
        let (nx, ny) = (p.0 * w, p.1 * h);
        self.rx = nx;
        self.ry = ny;
        self.flame_f = 0.7 + 0.6 * self.rng.next();

        // stage separation
        if ct >= SEP_T && !self.staged {
            self.staged = true;
            self.bx = nx;
            self.by = ny;
            self.bvx = (if ang < 0.0 { 5.0 } else { -5.0 }) * s;
            self.bvy = 4.0 * s;
            self.sep_k = 0.001;
            self.brot = ang;
            let (sx, sy) = (nx - 4.0 * s, ny - 34.0 * s);
            for _ in 0..14 {
                let (ex, ey) = (sx + self.rng.next() * 8.0 * s, sy + self.rng.next() * 8.0 * s);
                self.emit(Group::Fire, ex, ey, 0.0, 180.0, 35.0 * s, 15.0 * s, 0.7, 0.2, 30.0 * s, 0.0, 6.0 * s);
            }
            for _ in 0..10 {
                let (ex, ey) = (sx + self.rng.next() * 8.0 * s, sy + self.rng.next() * 8.0 * s);
                self.emit(Group::Hi, ex, ey, 0.0, 180.0, 8.0 * s, 4.0 * s, 7.0, 2.0, 14.0 * s, 0.0, 45.0 * s);
            }
        }
        if self.sep_k > 0.0 {
            self.sep_k += dt;
            self.bvy += 9.0 * s * dt;
            self.bx += self.bvx * dt;
            self.by += self.bvy * dt;
            self.brot += (if ang < 0.0 { -1.0 } else { 1.0 }) * 14.0 * dt;
            if self.sep_k > 40.0 || self.by > h * 1.2 {
                self.sep_k = 0.0;
            }
        }

        // trail: thick and billowing low, thin higher up, brighter once in the sun
        let alt = clamp((PAD_Y - p.1) / 0.8, 0.0, 1.0);
        self.smoke_group = if p.1 < 0.5 { Group::Hi } else { Group::Smoke };
        self.smoke_rate = if self.ft < IGNITE_T { 5.0 } else { 18.0 - 9.0 * alt };
        self.smoke_size = (16.0 - 6.0 * alt) * s;
        self.smoke_end = (45.0 - 20.0 * alt) * s;
        let dir = 90.0 + ang;

        // exhaust trail emitter (enabled ft >= ignite && < ignite + flight*0.93)
        if self.ft >= IGNITE_T && ct < FLIGHT_T * 0.93 {
            self.acc_smoke += self.smoke_rate * dt;
            while self.acc_smoke >= 1.0 {
                self.acc_smoke -= 1.0;
                let (ex, ey) = (nx - 2.0 * s + self.rng.next() * 4.0 * s, ny + self.rng.next() * 4.0 * s);
                let (g, sz, en) = (self.smoke_group, self.smoke_size, self.smoke_end);
                self.emit(g, ex, ey, dir, 30.0, 5.0 * s, 3.0 * s, 16.0, 4.0, sz, 6.0 * s, en);
            }
        }
        // billow at the pad
        if self.ft >= 1.5 && self.ft < IGNITE_T + 14.0 {
            self.acc_pad += 5.0 * dt;
            while self.acc_pad >= 1.0 {
                self.acc_pad -= 1.0;
                let ex = PAD_X * w - 25.0 * s + self.rng.next() * 50.0 * s;
                let ey = PAD_Y * h - 10.0 * s + self.rng.next() * 8.0 * s;
                self.emit(Group::Smoke, ex, ey, 270.0, 180.0, 14.0 * s, 6.0 * s, 12.0, 3.0, 30.0 * s, 10.0 * s, 80.0 * s);
            }
        }
        // flame particles
        self.acc_fire += (if self.staged { 35.0 } else { 60.0 }) * dt;
        while self.acc_fire >= 1.0 {
            self.acc_fire -= 1.0;
            let (ex, ey) = (nx - 1.5 * s + self.rng.next() * 3.0 * s, ny + self.rng.next() * 3.0 * s);
            self.emit(Group::Fire, ex, ey, dir, 10.0, 90.0 * s, 25.0 * s, 0.3, 0.1, 16.0 * s, 0.0, 3.0 * s);
        }
    }

    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (c.width() as f32, c.height() as f32, env.s);
        if self.ft < 0.0 && self.parts.is_empty() && self.pad_k <= 0.01 {
            if let Some((id, _, _)) = self.trail.take() {
                c.delete_image(id);
            }
            return;
        }
        let [_, _, img_glow] = *self.imgs.get_or_insert_with(|| {
            let soft = |c: &mut Cv, hex: &str| {
                let col = hexa(hex, 1.0);
                let mut edge = col;
                edge.a = 0.0;
                bake_radial(c, 128, &[(0.0, col), (1.0, edge)])
            };
            let a = soft(c, "#ff9fd2");
            let b = soft(c, "#ffd6ec");
            let g = bake_radial(
                c,
                128,
                &[(0.0, hexa("#fff2d0", 1.0)), (0.2, hexa("#ffc070", 0.7)), (0.55, hexa("#ff7fb8", 0.22)), (1.0, hexa("#ff7fb8", 0.0))],
            );
            [a, b, g]
        });
        if self.rows[0].w == 0.0 {
            self.bake_parts(c);
        }
        // smoke + hi trail: repaint the half-res layer every TRAIL_EVERY frames
        let any_smoke = self.parts.iter().any(|p| p.g != Group::Fire);
        if any_smoke {
            let (iw, ih) = (((w * TRAIL_SCALE) as usize).max(1), ((h * TRAIL_SCALE) as usize).max(1));
            if self.trail.map(|t| (t.1, t.2)) != Some((iw, ih)) {
                if let Some((id, _, _)) = self.trail.take() {
                    c.delete_image(id);
                }
                let id = c
                    .create_image_empty(iw, ih, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
                    .expect("trail image");
                self.trail = Some((id, iw, ih));
                self.trail_tick = 0;
            }
            let (id, _, _) = self.trail.unwrap();
            if self.trail_tick.is_multiple_of(TRAIL_EVERY) {
                c.save();
                c.reset_transform();
                c.set_render_target(RenderTarget::Image(id));
                c.clear_rect(0, 0, iw as u32, ih as u32, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
                c.scale(TRAIL_SCALE, TRAIL_SCALE);
                // all puffs in one textured-quad draw (alpha quantized to NL levels)
                let mut quads = Vec::with_capacity(self.parts.len());
                for p in &self.parts {
                    let u = p.age / p.life;
                    let f = fade(u);
                    let r = (p.size + (p.end - p.size) * u) * 0.5;
                    if r <= 0.0 || p.x + r < 0.0 || p.x - r > w || p.y + r < 0.0 || p.y - r > h {
                        continue;
                    }
                    let (g, a) = match p.g {
                        Group::Smoke => (0, 0.16 * f),
                        Group::Hi => (1, 0.18 * f),
                        Group::Fire => continue,
                    };
                    if a > 0.002 {
                        quads.extend(self.pquad(g, p.x, p.y, r, a));
                    }
                }
                self.at.draw(c, quads, true, Color::white());
                c.set_render_target(RenderTarget::Screen);
                c.restore();
            }
            self.trail_tick = self.trail_tick.wrapping_add(1);
            let mut rp = Path::new();
            rp.rect(0.0, 0.0, w, h);
            let mut paint = Paint::image(id, 0.0, 0.0, w, h, 0.0, 1.0);
            paint.set_anti_alias(false);
            c.fill_path(&rp, &paint);
        } else if let Some((id, _, _)) = self.trail.take() {
            // trail gone: free the layer until the next launch
            c.delete_image(id);
        }
        // flame particles stay live (fast, short-lived), one batched draw
        let mut quads = Vec::with_capacity(32);
        for p in &self.parts {
            if p.g != Group::Fire {
                continue;
            }
            let u = p.age / p.life;
            let r = (p.size + (p.end - p.size) * u) * 0.5;
            if r <= 0.0 || p.x + r < 0.0 || p.x - r > w || p.y + r < 0.0 || p.y - r > h {
                continue;
            }
            quads.extend(self.pquad(2, p.x, p.y, r, 0.7 * fade(u)));
        }
        self.at.draw(c, quads, true, Color::white());
        // pad glow
        if self.pad_k > 0.01 {
            glow(c, img_glow, PAD_X * w, PAD_Y * h - 14.0 * s, 0.11 * h, 0.06 * h, self.pad_k * 0.8);
        }
        // booster after separation
        if self.sep_k > 0.0 {
            c.save();
            c.translate(self.bx, self.by - 17.0 * s);
            c.rotate(self.brot.to_radians());
            grad_rect(c, -4.5 * s, -17.0 * s, 9.0 * s, 34.0 * s, 1.5 * s, true, body_stops("#aab0ee", "#f4f0ff", "#ffc6e6"));
            c.restore();
        }
        if self.ft < 0.0 {
            return;
        }
        // rocket: origin at bottom centre, rotated
        let (rw, rh) = (9.0 * s, 66.0 * s);
        c.save();
        c.translate(self.rx, self.ry);
        c.rotate(self.ang.to_radians());
        c.translate(-rw / 2.0, -rh);
        let f = self.flame_f;
        // flame halo
        let hr = 48.0 * s * f / 2.0;
        glow(c, img_glow, rw / 2.0, rh - 48.0 * s * f * 0.3 + hr, hr, hr, 0.9);
        // flame
        let fh = (if self.staged { 20.0 } else { 34.0 }) * s * f;
        let fw = rw * 0.75;
        let (c1, c2) = if self.staged { ("#d8f0ff", "#9fd0ff") } else { ("#ffe08a", "#ff9a50") };
        let mut fp = Path::new();
        fp.rounded_rect((rw - fw) / 2.0, rh - s, fw, fh, fw / 2.0);
        let fy = rh - s;
        c.fill_path(
            &fp,
            &Paint::linear_gradient_stops(
                0.0,
                fy,
                0.0,
                fy + fh,
                [(0.0, hexa("#ffffff", 1.0)), (0.3, hexa(c1, 1.0)), (0.7, hexa(c2, 1.0)), (1.0, hexa("#ff6a8a", 0.0))],
            ),
        );
        if !self.staged {
            grad_rect(c, 0.0, rh - 34.0 * s, rw, 34.0 * s, 1.5 * s, true, body_stops("#aab0ee", "#f4f0ff", "#ffc6e6"));
            let mut sp = Path::new();
            sp.rect(0.0, rh - 34.0 * s + 8.0 * s, rw, 3.0 * s);
            c.fill_path(&sp, &Paint::color(hexa("#ff7fc0", 1.0)));
        }
        let s2y = rh - (if self.staged { 0.0 } else { 34.0 * s }) - 26.0 * s;
        grad_rect(c, 0.0, s2y, rw, 26.0 * s, 1.5 * s, true, body_stops("#b8bef2", "#ffffff", "#ffcfe9"));
        let nh = rw * 1.6;
        let mut np = Path::new();
        np.rounded_rect(0.0, s2y - nh * 0.55, rw, nh, rw / 2.0);
        c.fill_path(&np, &Paint::color(hexa("#ffe3f2", 1.0)));
        c.restore();
    }
}
