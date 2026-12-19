//! The moving sky mirrored in the pond (see sky.glsl): stars and milky way turning around
//! a pole, thin clouds, and now and then a shooting star, a comet, a satellite, an aurora
//! or a flock of geese. By day clouds and birds.
//!
//! `step` + `paint` every frame, then `bind` for the water shader.
//! Units: 1 = screen height, y up.

use crate::api::gl::{program, Context, HasContext};
use crate::api::util::{clamp, lerp, Rng};
use std::f32::consts::{PI, TAU};
use std::f64::consts::TAU as TAU64;

type P = (f32, f32);
/// the water shader's part
pub const GLSL: &str = include_str!("sky.glsl");
const FULL: &str = "void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }";
/// radians per second of the star field: a hand's width in half a minute
const SPIN: f64 = 0.0045;
/// star places in the whole ring; only those near the screen are drawn
const STARS: i32 = 88_000;
const MAP: (i32, i32) = (3072, 512);
const PUFF: i32 = 256;
/// size of the picture against the screen
const SCALE: f32 = 0.6667;

struct Meteor {
    at: P,
    dir: f32,
    /// heights per second
    v: f32,
    age: f32,
    life: f32,
    len: f32,
}
/// something crossing on a straight line
struct Flight {
    at: P,
    dir: f32,
    v: f32,
    age: f32,
    life: f32,
    /// birds: places behind the first one, and their wing beats
    flock: Vec<(P, f32)>,
}
impl Flight {
    fn now(&self) -> P {
        (self.at.0 + self.dir.cos() * self.v * self.age, self.at.1 + self.dir.sin() * self.v * self.age)
    }
    /// soft at both ends
    fn shown(&self, soft: f32) -> f32 {
        smooth(self.age / soft) * smooth((self.life - self.age) / soft)
    }
}

struct Gpu {
    paint: glow::Program,
    stars: glow::Program,
    thing: glow::Program,
    empty: glow::VertexArray,
    vao: glow::VertexArray,
    buf: glow::Buffer,
    fbo: glow::Framebuffer,
    map: glow::Texture,
    puff: glow::Texture,
    out: Option<(glow::Texture, (i32, i32))>,
}

pub struct Sky {
    t: f64,
    wide: f32,
    night: f32,
    rng: Rng,
    meteors: Vec<Meteor>,
    /// seconds to the next shooting star, how many are left of a shower, where they come from
    meteor_t: f32,
    shower: u32,
    from: f32,
    comet: Option<Flight>,
    comet_t: f32,
    satellite: Option<Flight>,
    satellite_t: f32,
    birds: Option<Flight>,
    birds_t: f32,
    /// seconds into an aurora, or to the next one (< 0)
    aurora: f32,
    gpu: Option<Gpu>,
}

fn smooth(v: f32) -> f32 {
    let t = clamp(v, 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn texture(g: &Context, format: u32, w: i32, h: i32, wrap: (u32, u32)) -> glow::Texture {
    unsafe {
        let t = g.create_texture().expect("gl texture");
        g.bind_texture(glow::TEXTURE_2D, Some(t));
        g.tex_storage_2d(glow::TEXTURE_2D, 1, format, w, h);
        for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, wrap.0), (glow::TEXTURE_WRAP_T, wrap.1)] {
            g.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        t
    }
}

fn init(g: &Context) -> Gpu {
    const FBM: &str = include_str!("fbm.glsl");
    const CLOUD: &str = include_str!("cloud.glsl");
    unsafe {
        let (empty, vao) = (g.create_vertex_array().expect("vao"), g.create_vertex_array().expect("vao"));
        let (buf, fbo) = (g.create_buffer().expect("vbo"), g.create_framebuffer().expect("gl framebuffer"));
        g.bind_vertex_array(Some(vao));
        g.bind_buffer(glow::ARRAY_BUFFER, Some(buf));
        for i in 0..2 {
            g.enable_vertex_attrib_array(i);
            g.vertex_attrib_pointer_f32(i, 4, glow::FLOAT, false, 32, i as i32 * 16);
            g.vertex_attrib_divisor(i, 1);
        }
        g.bind_vertex_array(Some(empty));
        g.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        g.disable(glow::BLEND);
        let bake = |frag: &str, w: i32, h: i32, wrap_y: u32| {
            let t = texture(g, glow::RGBA8, w, h, (glow::REPEAT, wrap_y));
            let p = program(g, FULL, &format!("{FBM}{frag}"));
            g.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(t), 0);
            g.viewport(0, 0, w, h);
            g.use_program(Some(p));
            g.uniform_2_f32(g.get_uniform_location(p, "size").as_ref(), w as f32, h as f32);
            g.draw_arrays(glow::TRIANGLES, 0, 3);
            g.delete_program(p);
            t
        };
        Gpu {
            map: bake(include_str!("map.frag"), MAP.0, MAP.1, glow::CLAMP_TO_EDGE),
            puff: bake(include_str!("puff.frag"), PUFF, PUFF, glow::REPEAT),
            paint: program(g, FULL, &format!("{FBM}{CLOUD}{}", include_str!("paint.frag"))),
            stars: program(g, &format!("{FBM}{CLOUD}{}", include_str!("stars.vert")), include_str!("stars.frag")),
            thing: program(g, include_str!("thing.vert"), &format!("{FBM}{CLOUD}{}", include_str!("thing.frag"))),
            empty,
            vao,
            buf,
            fbo,
            out: None,
        }
    }
}

impl Sky {
    pub fn new() -> Self {
        Sky {
            t: 0.0,
            wide: 16.0 / 9.0,
            night: 0.0,
            rng: Rng::new(1066),
            meteors: vec![],
            meteor_t: 9.0,
            shower: 0,
            from: 0.0,
            comet: None,
            comet_t: 45.0,
            satellite: None,
            satellite_t: 22.0,
            birds: None,
            birds_t: 14.0,
            aurora: -6.0,
            gpu: None,
        }
    }

    /// a line across the screen through `mid`, starting and ending out of sight
    fn crossing(&mut self, mid: P, v: f32) -> Flight {
        let a = self.rng.range(-0.45, 0.45);
        let dir = if self.rng.chance(0.5) { a } else { PI - a };
        let back = self.wide * 0.5 + (mid.0 - self.wide * 0.5).abs() + 0.35;
        Flight { at: (mid.0 - dir.cos() * back, mid.1 - dir.sin() * back), dir, v, age: 0.0, life: 2.0 * back / v, flock: vec![] }
    }

    /// `night` 0..1, `winter` 0..1 (aurora); all slow things go on while the hour is held
    pub fn step(&mut self, dt: f32, night: f32, winter: f32) {
        self.t += dt as f64;
        self.night = night;
        let dark = night > 0.7;
        for f in [&mut self.comet, &mut self.satellite, &mut self.birds] {
            if let Some(x) = f {
                x.age += dt;
                if x.age >= x.life {
                    *f = None;
                }
            }
        }
        self.meteors.iter_mut().for_each(|m| m.age += dt);
        self.meteors.retain(|m| m.age < m.life);
        // calm: never more than two things going on
        let busy = [self.comet.is_some(), self.satellite.is_some(), self.birds.is_some(), self.aurora > 0.0, self.shower > 0].into_iter().filter(|b| *b).count();
        let free = busy < 2;

        if self.aurora > 0.0 {
            self.aurora += dt;
            if self.aurora > 60.0 {
                self.aurora = -self.rng.range(25.0, 70.0);
            }
        } else if winter > 0.5 && dark {
            self.aurora += dt;
            if self.aurora > 0.0 && !free {
                self.aurora = -5.0;
            }
        }
        for t in [&mut self.comet_t, &mut self.satellite_t, &mut self.meteor_t] {
            *t -= if dark { dt } else { 0.0 };
        }
        self.birds_t -= dt;
        if self.meteor_t <= 0.0 && dark {
            if self.shower > 0 {
                self.shower -= 1;
            } else {
                self.from = self.rng.range(0.0, TAU);
                if free && self.rng.chance(0.22) {
                    self.shower = 4 + (self.rng.next() * 4.0) as u32;
                }
            }
            self.meteor_t = if self.shower > 0 { self.rng.range(0.7, 2.6) } else { self.rng.range(15.0, 40.0) };
            let r = &mut self.rng;
            let (v, life) = (r.range(0.40, 0.62), r.range(0.8, 1.2));
            let dir = self.from + r.range(-0.12, 0.12);
            let mid = (self.wide * r.range(0.15, 0.85), r.range(0.2, 0.85));
            let half = v * life * 0.5;
            self.meteors.push(Meteor { at: (mid.0 - dir.cos() * half, mid.1 - dir.sin() * half), dir, v, age: 0.0, life, len: r.range(0.07, 0.12) });
        }
        if self.comet_t <= 0.0 && free && dark {
            let r = &mut self.rng;
            self.comet_t = r.range(170.0, 420.0);
            let (at, dir) = ((self.wide * r.range(0.2, 0.6), r.range(0.45, 0.8)), r.range(-0.9, 0.3));
            self.comet = Some(Flight { at, dir, v: 0.003, age: 0.0, life: 75.0, flock: vec![] });
        } else if self.satellite_t <= 0.0 && free && dark {
            self.satellite_t = self.rng.range(70.0, 150.0);
            let mid = (self.wide * self.rng.range(0.3, 0.7), self.rng.range(0.3, 0.7));
            self.satellite = Some(self.crossing(mid, 0.045));
        } else if self.birds_t <= 0.0 && free {
            self.birds_t = self.rng.range(40.0, 85.0);
            let mid = (self.wide * self.rng.range(0.25, 0.75), self.rng.range(0.3, 0.7));
            let mut f = self.crossing(mid, 0.075);
            let r = &mut self.rng;
            let n = 5 + (r.next() * 6.0) as i32;
            f.flock = (0..n)
                .map(|i| {
                    // a V with one long side, never quite even
                    let (row, side) = ((i + 1) / 2, if i % 2 == 0 { 1.0 } else { -0.85 });
                    let d = row as f32 * 0.021;
                    ((-d + r.range(-0.003, 0.003), d * 0.75 * side + r.range(-0.003, 0.003)), row as f32 * 0.9 + r.range(0.0, 0.7))
                })
                .collect();
            self.birds = Some(f);
        }
    }

    /// Draws the sky for a screen of `screen` pixels; `gold` = sunrise and sunset 0..1.
    /// Changes framebuffer, viewport, program, vertex array, blending, texture units 0 and 1.
    pub fn paint(&mut self, g: &Context, screen: (i32, i32), gold: f32) {
        self.wide = screen.0 as f32 / screen.1 as f32;
        let (wide, night, t) = (self.wide, self.night, self.t);
        let run = |per_s: f64| (t * per_s).rem_euclid(1.0) as f32;
        let wave = |per_s: f64| (t * per_s % TAU64) as f32;
        let turn = wave(SPIN);
        let pole = (wide * 0.5 + 0.25, 1.85);

        // all single things: middle, half size, heading, kind, two numbers, strength
        let (mut things, mut flock): (Vec<f32>, Vec<f32>) = (vec![], vec![]);
        if night > 0.0 {
            for m in &self.meteors {
                let d = m.v * m.age - m.len;
                let k = (m.age / m.life * PI).sin().max(0.0).powf(0.8) * night;
                things.extend([m.at.0 + m.dir.cos() * d, m.at.1 + m.dir.sin() * d, m.len, m.dir, 1.0, 0.0011 / m.len, 0.0, k]);
            }
            if let Some(c) = &self.comet {
                let (x, y) = c.now();
                things.extend([x, y, 0.085, c.dir, 2.0, 0.0, 0.0, c.shown(12.0) * night]);
            }
            if let Some(s) = &self.satellite {
                let (x, y) = s.now();
                things.extend([x, y, 0.0042, 0.0, 0.0, 0.0, 0.0, 0.75 * s.shown(3.0) * night]);
            }
        }
        if let Some(b) = &self.birds {
            let ((x, y), (c, s)) = (b.now(), (b.dir.cos(), b.dir.sin()));
            for &((dx, dy), beat) in &b.flock {
                // they glide now and then
                let flap = (b.age * 7.0 - beat * 1.4).sin() * smooth(0.6 + 1.4 * (b.age * 0.7 - beat * 0.3).sin());
                flock.extend([x + dx * c - dy * s, y + dx * s + dy * c, 0.0115, b.dir, 3.0, flap, night, 0.85 * b.shown(2.0)]);
            }
        }
        let n = (things.len() as i32 / 8, flock.len() as i32 / 8);
        things.extend(flock);

        let aurora = smooth(self.aurora / 10.0) * smooth((60.0 - self.aurora) / 10.0) * 0.7;
        let gpu = self.gpu.get_or_insert_with(|| init(g));
        let size = ((screen.0 as f32 * SCALE) as i32, (screen.1 as f32 * SCALE) as i32);
        unsafe {
            g.active_texture(glow::TEXTURE0);
            if gpu.out.is_none_or(|o| o.1 != size) {
                if let Some((t, _)) = gpu.out.take() {
                    g.delete_texture(t);
                }
                gpu.out = Some((texture(g, glow::RGBA16F, size.0, size.1, (glow::MIRRORED_REPEAT, glow::MIRRORED_REPEAT)), size));
            }
            g.bind_framebuffer(glow::FRAMEBUFFER, Some(gpu.fbo));
            g.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, gpu.out.map(|o| o.0), 0);
            g.viewport(0, 0, size.0, size.1);
            g.bind_texture(glow::TEXTURE_2D, Some(gpu.map));
            g.active_texture(glow::TEXTURE1);
            g.bind_texture(glow::TEXTURE_2D, Some(gpu.puff));
            let start = |p: glow::Program| {
                g.use_program(Some(p));
                let at = |n: &str| g.get_uniform_location(p, n);
                g.uniform_1_i32(at("map").as_ref(), 0);
                g.uniform_1_i32(at("puff").as_ref(), 1);
                g.uniform_2_f32(at("size").as_ref(), size.0 as f32, size.1 as f32);
                g.uniform_2_f32(at("pole").as_ref(), pole.0, pole.1);
                g.uniform_1_f32(at("turn").as_ref(), turn);
                g.uniform_1_f32(at("night").as_ref(), night);
                g.uniform_2_f32(at("light").as_ref(), night, gold);
                g.uniform_4_f32(at("wind").as_ref(), run(-0.0062), run(0.0011), run(-0.0093), run(0.0017));
                g.uniform_1_f32(at("cloudy").as_ref(), lerp(0.75, 0.30 + 0.45 * wave(0.021).sin(), night));
                g.uniform_4_f32(at("ribbon").as_ref(), wave(0.16), wave(0.23), wave(0.11), aurora);
            };
            // 1. glow, aurora, clouds
            g.disable(glow::BLEND);
            start(gpu.paint);
            g.bind_vertex_array(Some(gpu.empty));
            g.draw_arrays(glow::TRIANGLES, 0, 3);
            // 2. the stars between the two sides of the screen, seen from the pole
            g.enable(glow::BLEND);
            g.blend_equation(glow::FUNC_ADD);
            if night > 0.0 {
                let sides = [(0.0, 0.0), (wide, 0.0), (0.0, 1.0), (wide, 1.0)].map(|(x, y): P| (y - pole.1).atan2(x - pole.0));
                let (a, b) = sides.iter().fold((9.0f32, -9.0f32), |m, &v| (m.0.min(v), m.1.max(v)));
                start(gpu.stars);
                g.uniform_1_i32(g.get_uniform_location(gpu.stars, "all").as_ref(), STARS);
                g.uniform_1_i32(g.get_uniform_location(gpu.stars, "first").as_ref(), (((a - 0.01 - turn) / TAU).rem_euclid(1.0) * STARS as f32) as i32);
                g.blend_func(glow::ONE, glow::ONE);
                g.draw_arrays(glow::POINTS, 0, ((b - a + 0.02) / TAU * STARS as f32) as i32);
            }
            // 3. the rest; only birds leave their mark in alpha
            if n.0 + n.1 > 0 {
                // SAFETY: plain floats seen as bytes
                let bytes = std::slice::from_raw_parts(things.as_ptr() as *const u8, std::mem::size_of_val(&things[..]));
                start(gpu.thing);
                g.bind_vertex_array(Some(gpu.vao));
                g.bind_buffer(glow::ARRAY_BUFFER, Some(gpu.buf));
                g.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
                let part = |from: i32, n: i32| {
                    g.vertex_attrib_pointer_f32(0, 4, glow::FLOAT, false, 32, from * 32);
                    g.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, 32, from * 32 + 16);
                    g.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, n);
                };
                g.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ZERO, glow::ONE);
                part(0, n.0);
                g.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                part(n.0, n.1);
            }
            g.disable(glow::BLEND);
            g.bind_vertex_array(None);
            g.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
    }

    pub fn bind(&self, g: &Context, unit: u32) {
        unsafe {
            g.active_texture(glow::TEXTURE0 + unit);
            g.bind_texture(glow::TEXTURE_2D, self.gpu.as_ref().and_then(|p| p.out).map(|o| o.0));
        }
    }
}
