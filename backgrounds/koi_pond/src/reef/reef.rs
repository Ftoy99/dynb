//! Colourful reef for a bed seen from straight above, reusable in any scene with raw GL.
//!
//! `new(view_w)` lays it out, `bake` paints it ONCE over the given ground picture (rgb =
//! bed with reef, a = how far the current moves it), `bind` sets the uniforms of
//! `reef.glsl`, `step` + `fish` are the small fish. Units: 1440 per screen height, y down.

use crate::api::gl::{program, Context, HasContext, Target};
use crate::api::util::Rng;
use std::f32::consts::{PI, TAU};

/// the runtime lookup, to put in front of a fragment shader
pub const GLSL: &str = include_str!("reef.glsl");
const H: f32 = 1440.0;
/// middle (fractions of the view) and radius of each cluster
pub const CLUSTERS: [(f32, f32, f32); 4] =
    [(0.115, 0.83, 300.0), (0.885, 0.17, 270.0), (0.70, 0.86, 185.0), (0.27, 0.15, 170.0)];

type C3 = [f32; 3];
const PINK: C3 = [0.96, 0.40, 0.56];
const ROSE: C3 = [0.98, 0.74, 0.76];
const ORANGE: C3 = [0.98, 0.47, 0.24];
const PEACH: C3 = [1.00, 0.72, 0.54];
const VIOLET: C3 = [0.55, 0.38, 0.76];
const LILAC: C3 = [0.80, 0.68, 0.94];
const TEAL: C3 = [0.20, 0.60, 0.60];
const MINT: C3 = [0.58, 0.88, 0.78];
const YELLOW: C3 = [0.98, 0.70, 0.26];
const CREAM: C3 = [1.00, 0.88, 0.62];
const WINE: C3 = [0.62, 0.20, 0.36];
/// body and tip colours that go together
const PAIRS: [(C3, C3); 6] = [(PINK, ROSE), (ORANGE, PEACH), (VIOLET, LILAC), (TEAL, MINT), (YELLOW, CREAM), (PINK, PEACH)];

#[derive(Clone, Copy)]
enum Kind {
    Shadow,
    Branch,
    Tentacle,
    Brain,
    Tube,
    Plate,
    Rock,
    Polyp,
    Lace,
    SwayRound,
    SwayFan,
}

type P = (f32, f32);
fn polar(p: P, a: f32, l: f32) -> P {
    (p.0 + a.cos() * l, p.1 + a.sin() * l)
}

/// painter's list of pieces, 16 floats each (see reef.vert)
#[derive(Default)]
struct Pieces {
    colour: Vec<f32>,
    sway: Vec<f32>,
}
impl Pieces {
    fn shadow(&mut self, a: P, b: P, r: (f32, f32), high: f32, dark: f32) {
        // falls away from the light, longer and softer the higher it starts
        let (dx, dy) = (high * 0.75, high * 0.9);
        let soft = 3.0 + high * 0.75;
        self.colour.extend([a.0 + dx, a.1 + dy, b.0 + dx, b.1 + dy, r.0, r.1, Kind::Shadow as i32 as f32, 0.0, 0.0, 0.0, 0.0, dark, soft, 0.0, 0.0, 0.0]);
    }
    /// `rot`: direction of its own x axis
    fn disc(&mut self, kind: Kind, p: P, r: f32, rot: f32, seed: f32, c: (C3, C3), up: f32) {
        let e = polar(p, rot, 1.0);
        self.colour.extend([p.0, p.1, e.0, e.1, r, 0.0, kind as i32 as f32, seed, c.0[0], c.0[1], c.0[2], up, c.1[0], c.1[1], c.1[2], 0.0]);
    }
    #[allow(clippy::too_many_arguments)]
    fn limb(&mut self, kind: Kind, a: P, b: P, r: (f32, f32), along: (f32, f32), seed: f32, c: (C3, C3), up: f32) {
        let pack = (along.0 * 64.0).floor() + along.1.min(0.99);
        self.colour.extend([a.0, a.1, b.0, b.1, r.0, r.1, kind as i32 as f32, seed, c.0[0], c.0[1], c.0[2], up, c.1[0], c.1[1], c.1[2], pack]);
    }
    fn sways(&mut self, kind: Kind, p: P, r: f32, rot: f32, much: f32) {
        let e = polar(p, rot, 1.0);
        self.sway.extend([p.0, p.1, e.0, e.1, r, 0.0, kind as i32 as f32, 0.0, 0.0, 0.0, 0.0, much, 0.0, 0.0, 0.0, 0.0]);
    }

    fn branching(&mut self, rng: &mut Rng, p: P, r: f32, c: (C3, C3)) {
        self.shadow(p, p, (r * 0.72, r * 0.72), 22.0, 0.60);
        let thick = r * rng.range(0.085, 0.115);
        // (from, angle, length, radius, depth, height)
        let mut todo: Vec<(P, f32, f32, f32, usize, f32)> = vec![];
        for (n, len, at, high) in [(9, 0.40, 0.0, 0.0), (7, 0.27, 0.4, 0.28), (4, 0.15, 0.9, 0.5)] {
            for i in 0..n {
                let a = at + (i as f32 + rng.range(-0.25, 0.25)) * TAU / n as f32;
                todo.push((polar(p, a, r * 0.05), a, r * len * rng.range(0.85, 1.1), thick, 0, high));
            }
        }
        let mut limbs = vec![];
        while let Some((a, dir, len, rad, depth, high)) = todo.pop() {
            let b = polar(a, dir, len);
            let along = (depth as f32 / 3.0, (depth + 1) as f32 / 3.0);
            limbs.push((high + 0.14 * depth as f32, a, b, (rad, rad * 0.80), along, rng.next()));
            if depth < 2 {
                let spread = rng.range(0.34, 0.52);
                for side in [-1.0, 1.0] {
                    todo.push((b, dir + side * spread + rng.range(-0.15, 0.15), len * rng.range(0.62, 0.86), rad * 0.80, depth + 1, high));
                }
                if rng.chance(0.4) {
                    let m = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
                    todo.push((m, dir + rng.range(-1.1, 1.1), len * 0.45, rad * 0.75, 2, high + 0.1));
                }
            }
        }
        limbs.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (high, a, b, rad, along, seed) in limbs {
            self.shadow(a, b, rad, 5.0 + 5.0 * high, 0.34);
            self.limb(Kind::Branch, a, b, rad, along, seed, c, (0.35 + 0.65 * high).min(1.0));
        }
    }

    fn anemone(&mut self, rng: &mut Rng, p: P, r: f32, c: (C3, C3)) {
        self.shadow(p, p, (r * 0.8, r * 0.8), 14.0, 0.55);
        self.disc(Kind::Polyp, p, r * 0.62, 0.0, 0.4, (c.0.map(|v| v * 0.6), c.1), 0.3);
        let lean = rng.range(0.0, TAU);
        for (n, len, from, up) in [(30, 0.74, 0.28, 0.35), (25, 0.60, 0.22, 0.55), (18, 0.42, 0.16, 0.75), (9, 0.22, 0.07, 0.95)] {
            for i in 0..n {
                let mut a = (i as f32 + rng.range(-0.35, 0.35)) * TAU / n as f32;
                let (mut q, l) = (polar(p, a, r * from), r * len * rng.range(0.82, 1.12) / 4.0);
                let curl = rng.range(-0.22, 0.22) + 0.16 * (lean - a).sin();
                let w = r * 0.047;
                self.shadow(q, polar(q, a, l * 3.5), (w, w), 5.0, 0.26);
                for k in 0..4 {
                    let e = polar(q, a, l);
                    let k = k as f32 / 4.0;
                    let rad = if k > 0.7 { (w * 0.80, w * 1.12) } else { (w * (1.0 - k * 0.2), w * (0.95 - k * 0.2)) };
                    self.limb(Kind::Tentacle, q, e, rad, (k, k + 0.25), 0.0, c, up);
                    q = e;
                    a += curl;
                }
            }
        }
        self.sways(Kind::SwayRound, p, r * 1.05, 0.0, 1.0);
    }

    fn fan(&mut self, rng: &mut Rng, p: P, r: f32, dir: f32, c: (C3, C3)) {
        let m = polar(p, dir, r * 0.5);
        self.shadow(m, m, (r * 0.42, r * 0.42), 26.0, 0.50);
        self.disc(Kind::Lace, p, r, dir, rng.next(), c, 0.8);
        let mut todo: Vec<(P, f32, f32, usize)> = (0..5).map(|i| (p, dir + (i as f32 - 2.0) * 0.36, r * 0.026, 0)).collect();
        while let Some((a, d, w, depth)) = todo.pop() {
            let e = polar(a, d, r * [0.36, 0.26, 0.20][depth] * rng.range(0.85, 1.05));
            let k = depth as f32 * 0.3;
            self.limb(Kind::Tentacle, a, e, (w, w * 0.65), (k, k + 0.3), 0.0, (c.0.map(|v| v * 0.8), c.1), 0.85);
            if depth < 2 {
                todo.push((e, d + rng.range(0.07, 0.2), w * 0.65, depth + 1));
                todo.push((e, d - rng.range(0.07, 0.2), w * 0.65, depth + 1));
            }
        }
        self.sways(Kind::SwayFan, p, r, dir, 0.9);
    }

    fn sponge(&mut self, rng: &mut Rng, p: P, r: f32, c: (C3, C3)) {
        let n = 5 + (rng.next() * 4.0) as usize;
        for i in 0..n {
            // the tall ones in the middle come last
            let k = 1.0 - i as f32 / n as f32;
            let (q, w) = (polar(p, i as f32 * 2.4 + rng.next() * 0.5, r * 0.80 * k), r * rng.range(0.25, 0.36) * (1.2 - 0.3 * k));
            self.shadow(q, q, (w, w), 16.0 - 6.0 * k, 0.55);
            self.disc(Kind::Tube, q, w, 0.0, rng.next(), c, 1.0 - 0.5 * k);
        }
    }

    fn plates(&mut self, rng: &mut Rng, p: P, r: f32, c: (C3, C3)) {
        for i in 0..3 {
            let k = i as f32 / 3.0;
            let (q, w) = (polar(p, rng.range(0.0, TAU), r * 0.28 * k), r * (1.0 - 0.75 * k));
            self.shadow(q, q, (w * 0.9, w * 0.9), 12.0, 0.6);
            self.disc(Kind::Plate, q, w, rng.range(0.0, TAU), rng.next(), c, 0.4 + 0.5 * k);
        }
    }

    fn polyps(&mut self, rng: &mut Rng, p: P, r: f32, c: (C3, C3)) {
        let n = (r * r / 170.0) as usize;
        for i in 0..n {
            let q = polar(p, i as f32 * 2.39996, r * ((i as f32 + 0.5) / n as f32).sqrt() * rng.range(0.92, 1.06));
            let w = rng.range(7.0, 10.5);
            self.shadow(q, q, (w * 0.8, w * 0.8), 4.0, 0.5);
            self.disc(Kind::Polyp, q, w, rng.next() * TAU, rng.next(), c, 0.45);
        }
    }
}

struct School {
    home: P,
    /// how far from home it goes
    reach: f32,
    goal: P,
    wait: f32,
    dart: f32,
}
struct Fish {
    school: usize,
    kind: f32,
    len: f32,
    p: P,
    v: P,
    dir: f32,
    phase: f32,
    place: P,
}

struct Gpu {
    fish: glow::Program,
    vao: glow::VertexArray,
    buf: glow::Buffer,
}

pub struct Reef {
    view_w: f32,
    pieces: Pieces,
    schools: Vec<School>,
    fish: Vec<Fish>,
    rng: Rng,
    clock: [f32; 3],
    gpu: Option<Gpu>,
    baked: Option<Target>,
}

/// vertex array of one-per-instance vec4s
fn instances(g: &Context, vecs: u32) -> (glow::VertexArray, glow::Buffer) {
    unsafe {
        let (vao, buf) = (g.create_vertex_array().expect("vao"), g.create_buffer().expect("vbo"));
        g.bind_vertex_array(Some(vao));
        g.bind_buffer(glow::ARRAY_BUFFER, Some(buf));
        for i in 0..vecs {
            g.enable_vertex_attrib_array(i);
            g.vertex_attrib_pointer_f32(i, 4, glow::FLOAT, false, vecs as i32 * 16, i as i32 * 16);
            g.vertex_attrib_divisor(i, 1);
        }
        (vao, buf)
    }
}
fn send(g: &Context, buf: glow::Buffer, v: &[f32]) {
    unsafe {
        // SAFETY: plain floats seen as bytes
        let bytes = std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v));
        g.bind_buffer(glow::ARRAY_BUFFER, Some(buf));
        g.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
    }
}

impl Reef {
    /// `view_w`: width of the scene in units (1440 * aspect)
    pub fn new(view_w: f32) -> Self {
        let mut r = Reef {
            view_w: 0.0,
            pieces: Pieces::default(),
            schools: vec![],
            fish: vec![],
            rng: Rng::new(90210),
            clock: [0.0, 2.0, 4.0],
            gpu: None,
            baked: None,
        };
        r.set_width(view_w);
        r
    }

    /// lay everything out again for another aspect ratio; `bake` after it
    pub fn set_width(&mut self, view_w: f32) {
        if (view_w - self.view_w).abs() < 0.5 {
            return;
        }
        self.view_w = view_w;
        self.pieces = Pieces::default();
        self.schools.clear();
        self.fish.clear();
        let (mut rng, mut all) = (Rng::new(5), std::mem::take(&mut self.pieces));
        for (ci, &(fx, fy, size)) in CLUSTERS.iter().enumerate() {
            let mid = (fx * view_w, fy * H);
            // not a round heap
            let shape = |a: f32| 0.86 + 0.20 * (a * 2.0 + ci as f32 * 1.7).sin() + 0.12 * (a * 3.0 + ci as f32).cos();
            // the rock it all grows on
            for i in 0..(size / 14.0) as usize {
                let d = size * 0.92 * (i as f32 / (size / 14.0)).sqrt();
                let (q, r) = (polar(mid, i as f32 * 2.4, d * shape(i as f32 * 2.4)), size * rng.range(0.17, 0.34));
                let c = (*rng.pick(&[PINK, VIOLET, WINE]), *rng.pick(&[TEAL, ORANGE, LILAC]));
                all.shadow(q, q, (r * 0.75, r * 0.75), 12.0, 0.45);
                all.disc(Kind::Rock, q, r, rng.range(0.0, TAU), rng.next(), c, 0.12);
            }
            // corals: as many as fit, big ones near the middle
            let mut spots: Vec<(P, f32)> = vec![];
            for i in 0..700 {
                let d = rng.next().sqrt();
                let r = (if i < 60 { rng.range(62.0, 98.0) } else if i < 300 { rng.range(36.0, 58.0) } else { rng.range(18.0, 34.0) }) * (1.12 - 0.35 * d);
                let a = rng.range(0.0, TAU);
                let q = polar(mid, a, d * size * shape(a));
                if spots.iter().all(|s| (s.0 .0 - q.0).hypot(s.0 .1 - q.1) > (s.1 + r) * 0.86) {
                    spots.push((q, r));
                }
            }
            spots.sort_by(|a, b| a.1.total_cmp(&b.1));
            let n = spots.len();
            let mut host = mid;
            for (i, &(q, r)) in spots.iter().enumerate() {
                let c = PAIRS[(i * 5 + ci * 2 + (rng.next() * 2.0) as usize) % PAIRS.len()];
                // small ones: crusts and buttons; the big ones cycle through everything
                match if r < 40.0 { i % 3 } else { 3 + (n - i + ci) % 6 } {
                    0 => all.polyps(&mut rng, q, r * 0.9, (c.0, YELLOW)),
                    1 | 4 => {
                        let seed = rng.next();
                        let w = (r * 0.85).min(66.0);
                        all.shadow(q, q, (w, w), 14.0, 0.6);
                        all.disc(Kind::Brain, q, (r * 0.95).min(74.0), 0.0, seed, (c.0, c.0.map(|v| v * 0.5)), 0.55);
                    }
                    2 | 7 => all.sponge(&mut rng, q, r, c),
                    3 | 8 => all.branching(&mut rng, q, r * 1.08, c),
                    5 => {
                        host = q;
                        all.anemone(&mut rng, q, r * 1.05, *[(PINK, CREAM), (TEAL, LILAC), (VIOLET, ROSE)].get(ci % 3).unwrap());
                    }
                    _ if ci % 2 == 0 => all.plates(&mut rng, q, r, c),
                    _ => all.branching(&mut rng, q, r, c),
                }
            }
            // sea fans stand around the rim, leaning out
            for i in 0..(size / 60.0) as usize {
                let a = (i as f32 + rng.range(0.1, 0.5)) * TAU / (size / 60.0).floor() + ci as f32;
                let c = [(VIOLET, PINK), (ORANGE, YELLOW), (WINE, PINK)][(i + ci) % 3];
                let r = rng.range(90.0, 135.0) * (size / 300.0).max(0.65);
                let lean = a + rng.range(-0.4, 0.4);
                all.fan(&mut rng, polar(mid, a, size * 0.80 * shape(a)), r, lean, c);
            }
            // fish: a pair at the anemone, a school over the corals
            let schools = [(host, 34.0, 2, 0.0, 30.0), (mid, size * 1.05, if size > 200.0 { 8 } else { 4 }, 1.0 + (ci % 3) as f32, 25.0)];
            for (home, reach, n, kind, len) in schools {
                for _ in 0..n {
                    let (p, dir) = (polar(home, rng.range(0.0, TAU), reach * 0.6), rng.range(-PI, PI));
                    let place = (rng.range(-1.0, 1.0) * 55.0, rng.range(-1.0, 1.0) * 55.0);
                    let place = if kind == 0.0 { (place.0 * 0.3, place.1 * 0.3) } else { place };
                    self.fish.push(Fish { school: self.schools.len(), kind, len: len * rng.range(0.85, 1.2), p, v: polar((0.0, 0.0), dir, 10.0), dir, phase: rng.next() * TAU, place });
                }
                self.schools.push(School { home, reach, goal: home, wait: rng.range(0.0, 6.0), dart: 0.0 });
            }
        }
        self.pieces = all;
    }

    /// Paint the reef once over `ground` (same orientation) into a new w x h texture. Call
    /// after `set_width` or a resize; `ground` is not needed afterwards. Leaves its own
    /// framebuffer bound and blending off.
    pub fn bake(&mut self, g: &Context, ground: glow::Texture, w: i32, h: i32) {
        const FULL: &str = "out vec2 uv; void main() { uv = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0; gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0); }";
        const COPY: &str = "uniform sampler2D t; in vec2 uv; out vec4 o; void main() { o = vec4(texture(t, uv).rgb, 0.0); }";
        if let Some(t) = self.baked.take() {
            t.delete(g);
        }
        unsafe {
            let t = Target::new(g, w, h);
            let (copy, coral) = (program(g, FULL, COPY), program(g, include_str!("reef.vert"), include_str!("reef.frag")));
            let (vao, buf) = instances(g, 4);
            g.bind_framebuffer(glow::FRAMEBUFFER, Some(t.fbo));
            g.viewport(0, 0, w, h);
            g.disable(glow::BLEND);
            g.disable(glow::CULL_FACE);
            g.active_texture(glow::TEXTURE0);
            g.bind_texture(glow::TEXTURE_2D, Some(ground));
            g.use_program(Some(copy));
            g.uniform_1_i32(g.get_uniform_location(copy, "t").as_ref(), 0);
            let empty = g.create_vertex_array().expect("vao");
            g.bind_vertex_array(Some(empty));
            g.draw_arrays(glow::TRIANGLES, 0, 3);

            g.use_program(Some(coral));
            g.uniform_2_f32(g.get_uniform_location(coral, "view").as_ref(), self.view_w, H);
            g.uniform_1_f32(g.get_uniform_location(coral, "pixel").as_ref(), H / h as f32);
            g.bind_vertex_array(Some(vao));
            g.enable(glow::BLEND);
            g.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            g.color_mask(true, true, true, false);
            send(g, buf, &self.pieces.colour);
            g.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, (self.pieces.colour.len() / 16) as i32);
            g.color_mask(false, false, false, true);
            g.blend_equation(glow::MAX);
            send(g, buf, &self.pieces.sway);
            g.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, (self.pieces.sway.len() / 16) as i32);
            g.blend_equation(glow::FUNC_ADD);
            g.color_mask(true, true, true, true);
            g.disable(glow::BLEND);
            g.bind_vertex_array(None);
            [copy, coral].into_iter().for_each(|p| g.delete_program(p));
            [vao, empty].into_iter().for_each(|v| g.delete_vertex_array(v));
            g.delete_buffer(buf);
            self.baked = Some(t);
        }
    }

    /// Set the uniforms of `reef.glsl` in `prog` (must be in use) and bind the texture to `unit`.
    pub fn bind(&self, g: &Context, prog: glow::Program, unit: u32) {
        let Some(t) = self.baked else { return };
        unsafe {
            g.active_texture(glow::TEXTURE0 + unit);
            g.bind_texture(glow::TEXTURE_2D, Some(t.tex));
            g.uniform_1_i32(g.get_uniform_location(prog, "reef_tex").as_ref(), unit as i32);
            g.uniform_2_f32(g.get_uniform_location(prog, "reef_view").as_ref(), self.view_w, H);
            let c = self.clock;
            g.uniform_3_f32(g.get_uniform_location(prog, "reef_phase").as_ref(), c[0], c[1], c[2]);
        }
    }

    pub fn step(&mut self, dt: f32) {
        for (c, speed) in self.clock.iter_mut().zip([0.85, 1.45, 0.63]) {
            *c = (*c + dt * speed) % TAU;
        }
        let rng = &mut self.rng;
        for s in &mut self.schools {
            s.wait -= dt;
            s.dart = (s.dart - dt).max(0.0);
            if s.wait <= 0.0 {
                s.goal = polar(s.home, rng.range(0.0, TAU), s.reach * rng.range(0.2, 1.0));
                s.wait = rng.range(4.0, 11.0);
                s.dart = if rng.chance(0.3) { 1.1 } else { 0.0 };
            }
        }
        let at: Vec<(usize, P)> = self.fish.iter().map(|f| (f.school, f.p)).collect();
        for (i, f) in self.fish.iter_mut().enumerate() {
            let s = &self.schools[f.school];
            let (dx, dy) = (s.goal.0 + f.place.0 - f.p.0, s.goal.1 + f.place.1 - f.p.1);
            let far = dx.hypot(dy).max(1.0);
            let top = if s.dart > 0.0 { 120.0 } else { 12.0 + (far * 0.35).min(34.0) };
            let (mut ax, mut ay) = (dx / far * top, dy / far * top);
            for (j, &(o, p)) in at.iter().enumerate() {
                let (x, y) = (f.p.0 - p.0, f.p.1 - p.1);
                let d = x.hypot(y);
                if o == f.school && j != i && d < 34.0 {
                    let push = (34.0 - d) * 1.1 / d.max(1.0);
                    ax += x * push;
                    ay += y * push;
                }
            }
            let k = (dt * 2.2).min(1.0);
            f.v = (f.v.0 + (ax - f.v.0) * k, f.v.1 + (ay - f.v.1) * k);
            let speed = f.v.0.hypot(f.v.1);
            // turn towards where it wants to go, swim where the nose points
            let turn = (f.v.1.atan2(f.v.0) - f.dir + PI).rem_euclid(TAU) - PI;
            f.dir = (f.dir + turn.clamp(-3.5 * dt, 3.5 * dt)) % TAU;
            f.p = polar(f.p, f.dir, speed * dt * turn.cos().max(0.15));
            f.phase = (f.phase + dt * (5.0 + speed * 0.16)) % TAU;
        }
    }

    /// Draw the fish and their shadows into the bound framebuffer (`pixel` = its pixel in
    /// units). Turns blending on (premultiplied) and leaves it on.
    pub fn fish(&mut self, g: &Context, pixel: f32) {
        let gpu = self.gpu.get_or_insert_with(|| {
            let (vao, buf) = instances(g, 2);
            Gpu { fish: program(g, include_str!("fish.vert"), include_str!("fish.frag")), vao, buf }
        });
        let mut v = Vec::with_capacity(self.fish.len() * 16);
        for (off, shade) in [(13.0, 1.0), (0.0, 0.0)] {
            for f in &self.fish {
                v.extend([f.p.0 + off * 0.75, f.p.1 + off, f.len, f.dir, f.kind, f.phase, shade, 0.0]);
            }
        }
        send(g, gpu.buf, &v);
        unsafe {
            g.enable(glow::BLEND);
            g.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            g.use_program(Some(gpu.fish));
            g.uniform_2_f32(g.get_uniform_location(gpu.fish, "view").as_ref(), self.view_w, H);
            g.uniform_1_f32(g.get_uniform_location(gpu.fish, "pixel").as_ref(), pixel);
            g.bind_vertex_array(Some(gpu.vao));
            g.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, (v.len() / 8) as i32);
            g.bind_vertex_array(None);
        }
    }
}
