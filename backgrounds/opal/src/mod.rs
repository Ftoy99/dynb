//! Opal: pastel liquid marble with floating specks, drawn by the GPU.
//!
//! The marble (layered noise, expensive) is never computed for a whole frame. It is
//! baked into textures `STEP` seconds of flow apart, a thin strip per frame, and the
//! screen blends the two newest ones through a slowly bending grid. A frame is two
//! texture reads per pixel plus one batch of points; the CPU only sends uniforms.

use crate::api::gl::{Context, HasContext, Target, program};
use crate::api::util::{Cv, Rng};
use crate::api::{Config, Env, Part, Parts, World};

/// seconds between two baked states of the marble
const STEP: f32 = 5.0;
/// marble texture size relative to the screen
const RES: f32 = 0.75;
const GRID: (i32, i32) = (48, 27);
const SPECKS: usize = 1100;

struct Gpu {
    bake: glow::Program,
    show: glow::Program,
    specks: glow::Program,
    empty: glow::VertexArray,
    points: glow::VertexArray,
}

struct Marble {
    gpu: Option<Gpu>,
    /// ring of baked states: state `n` lives in `tex[n % 3]`
    tex: Vec<Target>,
    size: (i32, i32),
    /// state held by each texture and how many of its rows are done
    held: [(i64, i32); 3],
}

impl Marble {
    fn init(g: &Context) -> Gpu {
        // x, y (0..1), size, phase
        let mut r = Rng::new(29);
        let mut v: Vec<f32> = Vec::with_capacity(SPECKS * 4);
        let hubs: Vec<(f32, f32)> = (0..9).map(|_| (r.next(), r.next())).collect();
        for _ in 0..SPECKS {
            let (mut x, mut y) = (r.next(), r.next());
            if r.chance(0.45) {
                // loose clusters
                let h = *r.pick(&hubs);
                x = h.0 + (r.next() + r.next() - 1.0) * 0.16;
                y = h.1 + (r.next() + r.next() - 1.0) * 0.24;
            }
            let big = r.next();
            v.extend([x, y, 3.0 + 8.0 * big * big * big, r.next()]);
        }
        unsafe {
            let empty = g.create_vertex_array().expect("vao");
            let points = g.create_vertex_array().expect("vao");
            let buf = g.create_buffer().expect("vbo");
            g.bind_vertex_array(Some(points));
            g.bind_buffer(glow::ARRAY_BUFFER, Some(buf));
            let bytes: Vec<u8> = v.iter().flat_map(|f| f.to_ne_bytes()).collect();
            g.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
            g.enable_vertex_attrib_array(0);
            g.vertex_attrib_pointer_f32(0, 4, glow::FLOAT, false, 16, 0);
            let warp = include_str!("warp.glsl");
            let show = program(g, &format!("{warp}{}", include_str!("show.vert")), include_str!("show.frag"));
            g.use_program(Some(show));
            g.uniform_1_i32(g.get_uniform_location(show, "a").as_ref(), 0);
            g.uniform_1_i32(g.get_uniform_location(show, "b").as_ref(), 1);
            g.uniform_2_i32(g.get_uniform_location(show, "grid").as_ref(), GRID.0, GRID.1);
            Gpu {
                bake: program(g, include_str!("bake.vert"), include_str!("bake.frag")),
                show,
                specks: program(g, &format!("{warp}{}", include_str!("specks.vert")), include_str!("specks.frag")),
                empty,
                points,
            }
        }
    }

    /// bake rows of state `n` until `rows` are done
    fn bake(&mut self, g: &Context, n: i64, rows: i32) {
        let i = n.rem_euclid(3) as usize;
        if self.held[i].0 != n {
            self.held[i] = (n, 0);
        }
        let (from, to) = (self.held[i].1, rows.min(self.size.1));
        if to <= from {
            return;
        }
        let (w, h) = self.size;
        let gpu = self.gpu.as_ref().unwrap();
        unsafe {
            g.bind_framebuffer(glow::FRAMEBUFFER, Some(self.tex[i].fbo));
            g.viewport(0, 0, w, h);
            g.enable(glow::SCISSOR_TEST);
            g.scissor(0, from, w, to - from);
            g.use_program(Some(gpu.bake));
            g.uniform_2_f32(g.get_uniform_location(gpu.bake, "size").as_ref(), w as f32, h as f32);
            g.uniform_1_f32(g.get_uniform_location(gpu.bake, "t").as_ref(), n as f32 * STEP);
            g.bind_vertex_array(Some(gpu.empty));
            g.draw_arrays(glow::TRIANGLES, 0, 3);
            g.disable(glow::SCISSOR_TEST);
            g.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        self.held[i].1 = to;
    }
}

impl Part for Marble {
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, _c: &mut Cv, _env: &Env) {}
    fn backdrop(&mut self, g: &Context, env: &Env) -> bool {
        if self.gpu.is_none() {
            self.gpu = Some(Self::init(g));
        }
        let size = ((env.w * RES) as i32, (env.h * RES) as i32);
        if size != self.size {
            self.tex.drain(..).for_each(|t| t.delete(g));
            self.tex = (0..3).map(|_| Target::new(g, size.0, size.1)).collect();
            self.size = size;
            self.held = [(-1, 0); 3];
        }
        let (n, f) = ((env.t / STEP) as i64, (env.t / STEP).fract());
        // shown now (already complete, except at start or after a pause) + a strip of the next
        self.bake(g, n, size.1);
        self.bake(g, n + 1, size.1);
        self.bake(g, n + 2, (size.1 as f32 * f * 1.05) as i32);

        let gpu = self.gpu.as_ref().unwrap();
        let at = |p, name| unsafe { g.get_uniform_location(p, name) };
        unsafe {
            g.viewport(0, 0, env.w as i32, env.h as i32);
            g.disable(glow::CULL_FACE);
            for (unit, k) in [(glow::TEXTURE0, n), (glow::TEXTURE1, n + 1)] {
                g.active_texture(unit);
                g.bind_texture(glow::TEXTURE_2D, Some(self.tex[k.rem_euclid(3) as usize].tex));
            }
            g.use_program(Some(gpu.show));
            g.uniform_1_f32(at(gpu.show, "t").as_ref(), env.t);
            g.uniform_1_f32(at(gpu.show, "mixf").as_ref(), f);
            g.bind_vertex_array(Some(gpu.empty));
            g.draw_arrays(glow::TRIANGLES, 0, GRID.0 * GRID.1 * 6);

            g.enable(glow::BLEND);
            g.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            g.use_program(Some(gpu.specks));
            g.uniform_1_f32(at(gpu.specks, "t").as_ref(), env.t);
            g.uniform_1_f32(at(gpu.specks, "s").as_ref(), env.s);
            g.bind_vertex_array(Some(gpu.points));
            g.draw_arrays(glow::POINTS, 0, SPECKS as i32);
            g.bind_vertex_array(None);
        }
        true
    }
}

pub fn world(cfg: &Config, w: f32, h: f32) -> World {
    let marble = Marble { gpu: None, tex: vec![], size: (0, 0), held: [(-1, 0); 3] };
    let parts: Parts = vec![("marble", Box::new(marble))];
    World::new(cfg, w, h, parts)
}
