//! Koi Pond: a pond from above, drawn by the GPU from a small CPU simulation.
//!
//! Each frame: (1) slope of the water at a third of the size (breeze + one quad per
//! ring), (2) everything under water into `scene` (baked floor, shadows, koi as bent
//! strips, sinking pads), (3) the surface: `scene` seen through the slope, light and
//! sky, (4) pads and flowers on top. The CPU sends uniforms and four small buffers.

mod sim;
mod sky;
#[path = "reef/reef.rs"]
mod reef;
mod tex;

use crate::api::gl::{program, Context, HasContext, Target};
use crate::api::util::{clamp, lerp, Cv, Rng};
use crate::api::{Config, Env, Part, Parts, World};
use sim::{flower_at, BitKind, Pond, H, KOI, SPINE};

/// half width of a koi's strip, in body lengths (fins included)
const REACH: f32 = 0.24;
/// the under water picture is 1:1 up to this height
const SCENE_MAX: f32 = 1440.0;

/// a vertex buffer refilled every frame; `sizes` = floats per attribute
struct Stream {
    vao: glow::VertexArray,
    buf: glow::Buffer,
    data: Vec<f32>,
}
impl Stream {
    fn new(g: &Context, sizes: &[i32], each: bool) -> Self {
        unsafe {
            let vao = g.create_vertex_array().expect("vao");
            let buf = g.create_buffer().expect("vbo");
            g.bind_vertex_array(Some(vao));
            g.bind_buffer(glow::ARRAY_BUFFER, Some(buf));
            let (stride, mut at) = (sizes.iter().sum::<i32>() * 4, 0);
            for (i, &n) in (0..).zip(sizes) {
                g.enable_vertex_attrib_array(i);
                g.vertex_attrib_pointer_f32(i, n, glow::FLOAT, false, stride, at);
                g.vertex_attrib_divisor(i, each as u32);
                at += n * 4;
            }
            Stream { vao, buf, data: vec![] }
        }
    }
    fn send(&self, g: &Context) {
        unsafe {
            // SAFETY: plain floats seen as bytes
            let bytes = std::slice::from_raw_parts(self.data.as_ptr() as *const u8, self.data.len() * 4);
            g.bind_buffer(glow::ARRAY_BUFFER, Some(self.buf));
            g.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
        }
    }
    /// one quad for each of `n` things
    fn quads(&self, g: &Context, n: usize) {
        if n > 0 {
            unsafe {
                g.bind_vertex_array(Some(self.vao));
                g.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, n as i32);
            }
        }
    }
}

const NAMES: [&str; 20] =
    ["noise", "water", "waves", "scene", "reef_tex", "stars", "winter", "view", "sun", "tint", "drift", "drift2", "breeze", "shade", "pixel", "fish", "life", "swell", "clock", "gold"];
/// a program and the places of `NAMES`; the first seven are the texture units 0..7
struct Prog(glow::Program, [Option<glow::UniformLocation>; NAMES.len()]);
impl Prog {
    fn new(g: &Context, vert: &str, frag: &str) -> Self {
        let id = program(g, vert, frag);
        unsafe {
            let p = Prog(id, NAMES.map(|n| g.get_uniform_location(id, n)));
            g.use_program(Some(id));
            (0..7).for_each(|i| g.uniform_1_i32(p.1[i].as_ref(), i as i32));
            p
        }
    }
    fn at(&self, name: &str) -> Option<&glow::UniformLocation> {
        self.1[NAMES.iter().position(|n| *n == name).unwrap()].as_ref()
    }
}

struct Gpu {
    floor: Prog,
    bed: Prog,
    wave: Prog,
    ring: Prog,
    wake: Prog,
    koi: Prog,
    koi_shade: Prog,
    show: Prog,
    ice: Prog,
    blob: Prog,
    pad: Prog,
    flower: Prog,
    noise: glow::Texture,
    water: glow::Texture,
    empty: glow::VertexArray,
    rings: Stream,
    wakes: Stream,
    spines: Stream,
    sunk: Stream,
    pads: Stream,
    flowers: Stream,
    foam: Stream,
}

/// the textures that depend on the screen size
struct Sized {
    size: (i32, i32),
    scene: Target,
    scene_wh: (i32, i32),
    waves: Target,
    waves_wh: (i32, i32),
    /// the ice (only while there is snow), and the snow and sunlight it was drawn for
    winter: Option<Target>,
    iced: (f32, f32),
}

type Textures = std::thread::JoinHandle<(Vec<u8>, Vec<u8>)>;

struct Koi {
    pond: Pond,
    reef: reef::Reef,
    stars: sky::Sky,
    /// noise and water textures, being made on another thread until the first frame
    textures: Option<Textures>,
    gpu: Option<Gpu>,
    sized: Option<Sized>,
}

fn bind(g: &Context, unit: u32, t: glow::Texture) {
    unsafe {
        g.active_texture(glow::TEXTURE0 + unit);
        g.bind_texture(glow::TEXTURE_2D, Some(t));
    }
}

fn tiled(g: &Context, n: usize, data: &[u8]) -> glow::Texture {
    unsafe {
        let (t, n) = (g.create_texture().expect("gl texture"), n as i32);
        g.bind_texture(glow::TEXTURE_2D, Some(t));
        g.tex_storage_2d(glow::TEXTURE_2D, n.ilog2() as i32 + 1, glow::RGBA8, n, n);
        g.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, n, n, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(data)));
        g.generate_mipmap(glow::TEXTURE_2D);
        t
    }
}

/// like `Target::new` but signed half floats, for slopes
fn slopes(g: &Context, w: i32, h: i32) -> Target {
    let t = Target::new(g, 1, 1);
    unsafe {
        g.delete_texture(t.tex);
        let tex = g.create_texture().expect("gl texture");
        g.bind_texture(glow::TEXTURE_2D, Some(tex));
        g.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA16F, w, h);
        g.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        g.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        g.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        g.bind_framebuffer(glow::FRAMEBUFFER, Some(t.fbo));
        g.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
        Target { tex, fbo: t.fbo }
    }
}

fn init(g: &Context, textures: Textures) -> Gpu {
    let (noise, water) = textures.join().expect("textures");
    // alpha: what still shows at night, here the corals' faint glow
    const BED: &str = "uniform vec4 life; in vec2 uv, p; out vec4 o; void main() {
        vec3 c = reef(uv, p) * 0.88, n = reef_glow(c, life.x) * 0.45;
        o = vec4(c + n, min(max(n.r, n.b) * 0.8, 0.3)); }";
    let (full, koi, quad) = (include_str!("glsl/full.vert"), include_str!("glsl/koi.vert"), include_str!("glsl/quad.vert"));
    Gpu {
        floor: Prog::new(g, full, include_str!("glsl/floor.frag")),
        bed: Prog::new(g, full, &format!("{}{BED}", reef::GLSL)),
        wave: Prog::new(g, full, include_str!("glsl/wave.frag")),
        ring: Prog::new(g, include_str!("glsl/ring.vert"), include_str!("glsl/ring.frag")),
        wake: Prog::new(g, include_str!("glsl/wake.vert"), include_str!("glsl/wake.frag")),
        koi: Prog::new(g, koi, include_str!("glsl/koi.frag")),
        koi_shade: Prog::new(g, koi, include_str!("glsl/koishade.frag")),
        show: Prog::new(g, full, &format!("{}{}", sky::GLSL, include_str!("glsl/show.frag"))),
        ice: Prog::new(g, full, include_str!("glsl/ice.frag")),
        blob: Prog::new(g, quad, include_str!("glsl/blob.frag")),
        pad: Prog::new(g, quad, include_str!("glsl/pad.frag")),
        flower: Prog::new(g, quad, include_str!("glsl/flower.frag")),
        noise: tiled(g, tex::NOISE, &noise),
        water: tiled(g, tex::WATER, &water),
        empty: unsafe { g.create_vertex_array().expect("vao") },
        rings: Stream::new(g, &[4], true),
        wakes: Stream::new(g, &[4, 4], true),
        spines: Stream::new(g, &[4, 3], false),
        sunk: Stream::new(g, &[4, 4], true),
        pads: Stream::new(g, &[4, 4], true),
        flowers: Stream::new(g, &[4, 4], true),
        foam: Stream::new(g, &[4, 4], true),
    }
}

fn resized(g: &Context, gpu: &Gpu, reef: &mut reef::Reef, env: &Env, size: (i32, i32)) -> Sized {
    let k = (SCENE_MAX / env.h).min(1.0);
    let scene_wh = ((env.w * k) as i32, (env.h * k) as i32);
    let waves_wh = (size.0 / 3 + 1, size.1 / 3 + 1);
    let target = || Target::new(g, scene_wh.0, scene_wh.1);
    let ground = target();
    let s = Sized { size, scene: target(), scene_wh, waves: slopes(g, waves_wh.0, waves_wh.1), waves_wh, winter: None, iced: (0.0, 0.0) };
    bind(g, 0, gpu.noise);
    unsafe {
        g.bind_framebuffer(glow::FRAMEBUFFER, Some(ground.fbo));
        g.viewport(0, 0, scene_wh.0, scene_wh.1);
        g.use_program(Some(gpu.floor.0));
        g.uniform_2_f32(gpu.floor.at("view"), env.w / env.s, H);
        g.bind_vertex_array(Some(gpu.empty));
        g.draw_arrays(glow::TRIANGLES, 0, 3);
    }
    reef.bake(g, ground.tex, scene_wh.0, scene_wh.1);
    ground.delete(g);
    s
}

fn smooth01(v: f32) -> f32 {
    let t = clamp(v, 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// fill the vertex streams; returns two vec4 per koi for the shader
fn collect(pond: &Pond, gpu: &mut Gpu) -> [[f32; 4]; KOI * 2] {
    let k = pond.mix();
    let mut uni = [[0.0; 4]; KOI * 2];
    let mut order: [usize; KOI] = std::array::from_fn(|i| i);
    // deepest first
    order.sort_unstable_by(|&a, &b| pond.koi[b].now.z.total_cmp(&pond.koi[a].now.z));
    let out = &mut gpu.spines.data;
    out.clear();
    for (slot, &i) in order.iter().enumerate() {
        let f = &pond.koi[i];
        let (a, b) = (&f.old, &f.now);
        let phase = lerp(a.phase, b.phase, k);
        // a leaping koi comes closer to the eye
        let z = lerp(a.z, b.z, k);
        let near = 1.0 + 0.38 * (-z).max(0.0);
        let len = f.len * near;
        let amp = lerp(a.amp, b.amp, k) * len;
        let mut pts: [(f32, f32); SPINE] =
            std::array::from_fn(|j| (lerp(a.spine[j].0, b.spine[j].0, k), lerp(a.spine[j].1, b.spine[j].1, k)));
        let mid = pts[SPINE / 2];
        pts.iter_mut().for_each(|p| *p = (mid.0 + (p.0 - mid.0) * near, mid.1 + (p.1 - mid.1) * near));
        // unit vector towards the head
        let dir = |p: &[(f32, f32); SPINE], j: usize| {
            let (q, r) = (p[j.saturating_sub(1)], p[(j + 1).min(SPINE - 1)]);
            let (dx, dy) = (q.0 - r.0, q.1 - r.1);
            let l = dx.hypot(dy).max(1e-3);
            (dx / l, dy / l)
        };
        // the swimming wave runs down the back, growing to the tail
        let bent = std::array::from_fn(|j| {
            let (u, d) = (j as f32 / (SPINE - 1) as f32, dir(&pts, j));
            let s = (phase - u * 5.2).sin() * amp * (0.008 + 0.062 * u * u);
            (pts[j].0 - d.1 * s, pts[j].1 + d.0 * s)
        });
        for j in 0..SPINE {
            let (u, d, p) = (j as f32 / (SPINE - 1) as f32, dir(&bent, j), bent[j]);
            for side in [-REACH, REACH] {
                let v = [p.0 - d.1 * side * len, p.1 + d.0 * side * len, u, side, d.0, d.1, slot as f32];
                out.extend(v);
                // double both ends: invisible joints between koi in one strip
                if (j == 0 && side < 0.0) || (j == SPINE - 1 && side > 0.0) {
                    out.extend(v);
                }
            }
        }
        uni[slot * 2] = [f.kind as f32, f.seed.0, f.seed.1, len];
        uni[slot * 2 + 1] = [z, lerp(a.fins.0, b.fins.0, k), lerp(a.fins.1, b.fins.1, k), phase - 5.2];
    }
    gpu.foam.data.clear();
    for s in &pond.foam {
        gpu.foam.data.extend([s.x, s.y, s.size, s.seed * std::f32::consts::TAU, s.age + k * sim::TICK / 0.9, 0.0, 0.0, 5.0]);
    }
    gpu.rings.data.clear();
    for r in &pond.rings {
        gpu.rings.data.extend([r.x, r.y, r.age + k * sim::TICK, r.height()]);
    }
    [&mut gpu.sunk.data, &mut gpu.pads.data, &mut gpu.flowers.data, &mut gpu.wakes.data].into_iter().for_each(|d| d.clear());
    for b in &pond.bits {
        let fade = clamp(b.age * 3.0, 0.0, 1.0) * clamp((b.life - b.age) / 8.0, 0.0, 1.0);
        let kind = match b.kind {
            BitKind::Seed => 2.0,
            BitKind::Petal => 1.0,
            BitKind::Leaf => 9.0,
        };
        gpu.flowers.data.extend([lerp(b.old.0, b.x, k), lerp(b.old.1, b.y, k), b.size, b.rot, fade, b.age / b.life, b.hue, kind]);
    }
    for p in &pond.pads {
        let (x, y, rot) = (lerp(p.old.0, p.x, k), lerp(p.old.1, p.y, k), lerp(p.old.2, p.rot, k));
        let (r, sunk) = (p.r(), p.sunk());
        let old = clamp((p.age / p.life - 0.68) / 0.32, 0.0, 1.0);
        let to = if sunk > 0.0 { &mut gpu.sunk.data } else { &mut gpu.pads.data };
        let r = r * (1.0 - 0.07 * (p.dip.0 + (k - 1.0) * sim::TICK * p.dip.1));
        to.extend([x, y, r * (1.0 - 0.08 * sunk), rot, p.seed, old, sunk, p.grown()]);
        if sunk == 0.0 {
            gpu.wakes.data.extend([x, y, r * 0.95, p.grown().min(0.5) * 2.0, p.vx, p.vy, 0.0, 0.0]);
        }
        let Some(f) = &p.flower else { continue };
        let (fx, fy) = flower_at(x, y, rot, r, f);
        let u = f.age / f.life;
        let part = |from: f32, len: f32| clamp((u - from) / len, 0.0, 1.0);
        let size = f.size * part(0.0, 0.06) * (1.0 - 0.7 * part(0.95, 0.05)) + 0.5;
        gpu.flowers.data.extend([fx, fy, size, rot + f.seed * std::f32::consts::TAU, part(0.05, 0.28), part(0.74, 0.2), f.hue, 0.0]);
    }
    let (night, snow) = (pond.sky.night, pond.sky.snow);
    if night > 0.0 {
        for l in &pond.lanterns {
            let (x, y, rot) = (lerp(l.old.0, l.now.0, k), lerp(l.old.1, l.now.1, k), l.now.2);
            // the candle breathes a little
            let glow = night * (0.92 + 0.08 * (pond.t * 1.7 + l.seed as f64 * 9.0).sin() as f32);
            gpu.foam.data.extend([x, y, 330.0, 0.0, glow, l.seed, 0.0, 12.0]);
            gpu.flowers.data.extend([x, y, 40.0, rot, night, l.seed, glow, 11.0]);
        }
        for i in 0..(26.0 * (1.0 - snow)) as usize {
            let (a, t) = (i as f64 * 2.399, pond.t + k as f64 * sim::TICK as f64);
            let at = |f: f64, g: f64| (0.5 + 0.31 * (t * f + a).sin() + 0.19 * (t * g + a * 1.7).sin()) as f32;
            let on = ((t * (0.7 + 0.3 * a.sin()) + a * 3.0).sin() as f32 * 0.5 + 0.5).powi(2);
            gpu.flowers.data.extend([pond.w * at(0.031, 0.083), sim::H * at(0.043, 0.067), 20.0, 0.0, on * night, 0.0, 1.0, 12.0]);
        }
    }
    // snow comes down in front of everything, smaller and smaller until it lands
    for i in 0..(420.0 * snow) as u32 {
        // near flakes are big, quick and faint
        let near = (i % 12) as f32 / 11.0;
        let t = (pond.t + k as f64 * sim::TICK as f64) / lerp(8.0, 5.0, near) as f64 + i as f64 * 0.618;
        let mut r = Rng::new((t as u32).wrapping_mul(7919) ^ (i * 104_729 + 17));
        let u = t.fract() as f32;
        let (x, y) = (pond.w * r.range(-0.1, 1.0) + u * 190.0 + 16.0 * (u * 8.0 + i as f32).sin(), sim::H * r.range(-0.1, 1.0) + u * 120.0);
        let fade = smooth01(u * 5.0) * smooth01((1.0 - u) * 5.0) * lerp(0.95, 0.55, near);
        gpu.flowers.data.extend([x, y, lerp(1.0, 0.5, u) * lerp(9.0, 24.0, near * near), 0.0, fade, 0.0, 0.0, 10.0]);
    }
    let f = &pond.frog;
    let [x, y, head, up, leg, gone]: [f32; 6] = std::array::from_fn(|i| lerp(f.old[i], f.now[i], k));
    if gone < 1.0 {
        let (size, off) = (54.0 * (1.0 + 0.35 * up), 5.0 + 62.0 * up);
        // in the water it is below the leaves
        let to = if gone > 0.0 { &mut gpu.foam.data } else { &mut gpu.flowers.data };
        to.extend([x + off * 0.7, y + off, size, head, leg, gone, up, 6.0]);
        if let Some(((tx, ty), t)) = f.tongue {
            // out and back; the quad spans from the mouth to the tip
            let out = (clamp((t + k * sim::TICK) / sim::TONGUE, 0.0, 1.0) * std::f32::consts::PI).sin();
            let (mx, my) = (x + head.cos() * 26.0, y + head.sin() * 26.0);
            let (dx, dy) = ((tx - mx) * out, (ty - my) * out);
            let half = dx.hypot(dy) * 0.5;
            if half > 4.0 {
                to.extend([mx + dx * 0.5, my + dy * 0.5, half, dy.atan2(dx), 0.0, 0.0, 4.5 / half, 8.0]);
            }
        }
        to.extend([x, y, size, head, leg, gone, up, 7.0]);
    }
    if let Some(f) = &pond.fly {
        let (x, y) = (lerp(f.old.0, f.x, k), lerp(f.old.1, f.y, k));
        // its shadow, further away the higher it is, then itself
        let off = 8.0 + 44.0 * f.up;
        gpu.flowers.data.extend([x + off * 0.7, y + off, 46.0, f.head, f.up, 0.0, 0.0, 4.0]);
        gpu.flowers.data.extend([x, y, 46.0 + 5.0 * f.up, f.head, f.up, 0.0, 0.0, 3.0]);
    }
    uni
}

impl Part for Koi {
    fn resize(&mut self, env: &Env) {
        self.pond.set_width(env.w / env.s);
        self.reef.set_width(env.w / env.s);
    }
    fn step(&mut self, env: &mut Env, dt: f32) {
        self.pond.sky = sim::Sky::at(HOUR, env.year);
        self.pond.step(dt, env.wind);
        self.reef.step(dt);
        self.stars.step(dt, self.pond.sky.night, self.pond.sky.snow);
    }
    fn draw(&mut self, _c: &mut Cv, _env: &Env) {}

    fn backdrop(&mut self, g: &Context, env: &Env) -> bool {
        let size = (env.w as i32, env.h as i32);
        let gpu = self.gpu.get_or_insert_with(|| init(g, self.textures.take().expect("textures")));
        self.stars.paint(g, size, self.pond.sky.gold);
        if self.sized.as_ref().is_none_or(|s| s.size != size) {
            if let Some(s) = self.sized.take() {
                [Some(s.scene), Some(s.waves), s.winter].into_iter().flatten().for_each(|t| t.delete(g));
            }
            self.sized = Some(resized(g, gpu, &mut self.reef, env, size));
        }
        let s = self.sized.as_mut().unwrap();
        let koi = collect(&self.pond, gpu);

        // slow light, from a clock that never loses precision
        let t = self.pond.t + (self.pond.mix() * sim::TICK) as f64;
        let swing = |period: f64, at: f64| ((t / period + at).fract() * std::f64::consts::TAU).sin() as f32;
        let run = |per_s: f64| (t * per_s).rem_euclid(1.0) as f32;
        let a = -2.25 + 0.30 * swing(900.0, 0.1);
        let (sx, sy) = (a.cos() * 0.58, a.sin() * 0.58);
        let warm = swing(1260.0, 0.3);
        let sc = H / s.scene_wh.1 as f32;
        let sky = self.pond.sky;
        let mix3 = |a: [f32; 3], b: [f32; 3], k: f32| -> [f32; 3] { std::array::from_fn(|i| lerp(a[i], b[i], k)) };
        let day = mix3([1.03 + 0.05 * warm, 1.02 + 0.01 * warm, 1.0 - 0.05 * warm], [0.92, 0.99, 1.08], sky.snow * 0.8);
        let light = mix3(mix3(day, [0.33, 0.43, 0.66], sky.night), [1.02, 0.70, 0.52], sky.gold * 0.75);
        let swell = self.pond.swell();
        // things under water get their light once, at the surface
        let dry = std::cell::Cell::new(false);

        unsafe {
            let start = |p: &Prog, pixel: f32, shade: (f32, f32, f32)| {
                g.use_program(Some(p.0));
                // only what this program has: a call for a missing uniform is wasted
                let c = if dry.get() { light } else { [1.0; 3] };
                let breeze = (0.20 + 0.45 * (env.wind - 0.16) + 0.12 * self.pond.gust()) * (1.0 - 0.55 * sky.night);
                let clock = (t % (std::f64::consts::TAU * 200.0)) as f32;
                let set = |n: &str, v: &[f32]| {
                    if let Some(l) = p.at(n) {
                        match v.len() {
                            1 => g.uniform_1_f32_slice(Some(l), v),
                            2 => g.uniform_2_f32_slice(Some(l), v),
                            3 => g.uniform_3_f32_slice(Some(l), v),
                            _ => g.uniform_4_f32_slice(Some(l), v),
                        }
                    }
                };
                set("view", &[env.w / env.s, H]);
                set("sun", &[sx, sy, 0.815]);
                set("tint", &c);
                set("life", &[sky.night, sky.snow, sky.autumn, sky.spring]);
                set("swell", &swell);
                set("gold", &[sky.gold]);
                set("clock", &[clock]);
                set("drift", &[run(0.0062), run(-0.0038), run(0.0054), run(0.0070)]);
                set("drift2", &[run(0.00105), run(0.0006), run(-0.0008), run(0.0005)]);
                set("breeze", &[breeze]);
                set("pixel", &[pixel * 0.75]);
                set("shade", &[shade.0, shade.1, shade.2]);
            };
            let cover = |p: &Prog| {
                start(p, 1.0, (0.0, 0.0, 0.0));
                g.bind_vertex_array(Some(gpu.empty));
                g.draw_arrays(glow::TRIANGLES, 0, 3);
            };
            let onto = |fbo, wh: (i32, i32)| {
                g.bind_framebuffer(glow::FRAMEBUFFER, fbo);
                g.viewport(0, 0, wh.0, wh.1);
                g.disable(glow::BLEND);
            };
            // sorted deepest first, so whoever is in the air is at the end
            let all = gpu.spines.data.len() as i32 / 7;
            let each = all / KOI as i32;
            let up = (0..KOI).filter(|s| koi[s * 2 + 1][0] < 0.0).count() as i32;
            let under = all - up * each;
            let (n_sunk, n_pads) = (gpu.sunk.data.len() / 8, gpu.pads.data.len() / 8);
            for b in [&gpu.rings, &gpu.wakes, &gpu.spines, &gpu.sunk, &gpu.pads, &gpu.flowers, &gpu.foam] {
                b.send(g);
            }
            g.disable(glow::CULL_FACE);
            g.blend_equation(glow::FUNC_ADD);
            bind(g, 0, gpu.noise);
            bind(g, 1, gpu.water);

            // 1. slope of the water (unit 2 must not be its own target)
            g.active_texture(glow::TEXTURE2);
            g.bind_texture(glow::TEXTURE_2D, None);
            onto(Some(s.waves.fbo), s.waves_wh);
            cover(&gpu.wave);
            g.enable(glow::BLEND);
            g.blend_func(glow::ONE, glow::ONE);
            start(&gpu.ring, 1.0, (0.0, 0.0, 0.0));
            gpu.rings.quads(g, self.pond.rings.len());
            start(&gpu.wake, 1.0, (0.0, 0.0, 0.0));
            gpu.wakes.quads(g, n_pads);

            // the ice changes slowly or not at all
            if sky.snow == 0.0 {
                if let Some(w) = s.winter.take() {
                    w.delete(g);
                }
            } else if s.winter.is_none() {
                s.winter = Some(slopes(g, s.scene_wh.0 / 2, s.scene_wh.1 / 2));
                s.iced = (0.0, 0.0);
                bind(g, 1, gpu.water);
            }
            let moved = (sky.snow - s.iced.0).abs();
            if let Some(w) = s.winter.filter(|_| moved > 0.0008 || (moved > 0.0 && sky.snow == 1.0) || (sx - s.iced.1).abs() > 0.01) {
                s.iced = (sky.snow, sx);
                onto(Some(w.fbo), (s.scene_wh.0 / 2, s.scene_wh.1 / 2));
                start(&gpu.ice, 2.0 * sc, (0.0, 0.0, 0.0));
                g.bind_vertex_array(Some(gpu.empty));
                g.draw_arrays(glow::TRIANGLES, 0, 3);
            }

            // 2. under water
            bind(g, 2, s.waves.tex);
            g.active_texture(glow::TEXTURE3);
            g.bind_texture(glow::TEXTURE_2D, None);
            onto(Some(s.scene.fbo), s.scene_wh);
            g.use_program(Some(gpu.bed.0));
            self.reef.bind(g, gpu.bed.0, 4);
            cover(&gpu.bed);
            // from here alpha = where the koi are
            g.color_mask(true, true, true, false);
            self.reef.fish(g, sc);
            g.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            for (p, on) in [(&gpu.koi_shade, 1.0), (&gpu.koi, 0.0)] {
                g.color_mask(true, true, true, on == 0.0);
                start(p, sc, (-sx, -sy, on));
                g.uniform_4_f32_slice(p.at("fish"), koi.as_flattened());
                g.bind_vertex_array(Some(gpu.spines.vao));
                // shadows of all, but a leaping koi itself comes later
                g.draw_arrays(glow::TRIANGLE_STRIP, 0, if on > 0.0 { all } else { under });
            }
            g.color_mask(true, true, true, false);
            start(&gpu.pad, sc, (0.0, 0.0, 0.0));
            gpu.sunk.quads(g, n_sunk);
            start(&gpu.blob, sc, (-sx * 105.0, -sy * 105.0, 0.0));
            gpu.sunk.quads(g, n_sunk);
            gpu.pads.quads(g, n_pads);

            // 3. the surface
            g.color_mask(true, true, true, true);
            dry.set(true);
            onto(None, size);
            bind(g, 3, s.scene.tex);
            self.stars.bind(g, 5);
            g.active_texture(glow::TEXTURE6);
            g.bind_texture(glow::TEXTURE_2D, s.winter.map(|w| w.tex));
            cover(&gpu.show);

            // 4. on the water
            g.enable(glow::BLEND);
            // foam lies below the leaves, so it never lights them up
            start(&gpu.flower, H / env.h, (0.0, 0.0, 1.0));
            gpu.foam.quads(g, gpu.foam.data.len() / 8);
            start(&gpu.pad, H / env.h, (0.0, 0.0, 1.0));
            gpu.pads.quads(g, n_pads);
            start(&gpu.flower, H / env.h, (0.0, 0.0, 1.0));
            gpu.flowers.quads(g, gpu.flowers.data.len() / 8);
            if up > 0 {
                let high = -koi[KOI * 2 - 1][0];
                for (p, on) in [(&gpu.koi_shade, 0.9 * high), (&gpu.koi, 0.0)] {
                    start(p, H / env.h, (-sx, -sy, on));
                    g.uniform_4_f32_slice(p.at("fish"), koi.as_flattened());
                    g.bind_vertex_array(Some(gpu.spines.vao));
                    g.draw_arrays(glow::TRIANGLE_STRIP, under, up * each);
                }
            }
            g.bind_vertex_array(None);
            g.active_texture(glow::TEXTURE0);
        }
        true
    }
}

/// always night here; `env.hour` instead gives days with sunrise and sunset
const HOUR: f32 = 23.0;

pub fn world(cfg: &Config, w: f32, h: f32) -> World {
    // made while the pond warms up, which takes longer. The random numbers are picked here:
    // which monitor they are for is known on this thread only.
    let (noise, water) = (Rng::new(4021), Rng::new(77));
    let textures = Some(std::thread::spawn(move || (tex::noise(noise), tex::water(water))));
    let koi = Koi { pond: Pond::new(w * H / h), reef: reef::Reef::new(w * H / h), stars: sky::Sky::new(), textures, gpu: None, sized: None };
    let parts: Parts = vec![("pond", Box::new(koi))];
    World::new(cfg, w, h, parts)
}
