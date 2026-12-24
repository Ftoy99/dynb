//! Event Horizon: a black hole and its bent accretion disk, drawn by the GPU.
//!
//! Light bending never changes, so it is ray traced ONCE per resize into a lookup
//! texture (where each pixel's ray meets the disk, and where it goes after). A frame
//! only fetches that and samples a noise texture that flows along the orbits.

use crate::api::gl::{Context, HasContext, program};
use crate::api::util::{Cv, Rng};
use crate::api::{Config, Env, Part, Parts, World};

const NOISE: usize = 512;
/// dust grains in the planet's wreckage (plus 90 chunks and the one that falls)
const DUST: i32 = 2600;

/// Tileable value noise, 4 independent channels, a few octaves.
fn noise_pixels() -> Vec<u8> {
    let mut r = Rng::new(17);
    let mut out = vec![0u8; NOISE * NOISE * 4];
    for ch in 0..4 {
        let mut acc = vec![0.0f32; NOISE * NOISE];
        let (mut amp, mut total) = (1.0, 0.0);
        for cells in [8usize, 16, 32, 64, 128] {
            let lat: Vec<f32> = (0..cells * cells).map(|_| r.next()).collect();
            let step = cells as f32 / NOISE as f32;
            for y in 0..NOISE {
                let fy = y as f32 * step;
                let (y0, ty) = (fy as usize, fy.fract());
                let ty = ty * ty * (3.0 - 2.0 * ty);
                for x in 0..NOISE {
                    let fx = x as f32 * step;
                    let (x0, tx) = (fx as usize, fx.fract());
                    let tx = tx * tx * (3.0 - 2.0 * tx);
                    let at = |i: usize, j: usize| lat[(j % cells) * cells + i % cells];
                    let top = at(x0, y0) + (at(x0 + 1, y0) - at(x0, y0)) * tx;
                    let bot = at(x0, y0 + 1) + (at(x0 + 1, y0 + 1) - at(x0, y0 + 1)) * tx;
                    acc[y * NOISE + x] += amp * (top + (bot - top) * ty);
                }
            }
            total += amp;
            amp *= 0.62;
        }
        for (i, v) in acc.iter().enumerate() {
            // stretch the contrast lost by summing octaves
            out[i * 4 + ch] = (((v / total - 0.5) * 1.9 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    out
}

/// A PNG as a premultiplied, mipmapped texture. None (and nothing drawn) if it cannot be read.
fn picture(g: &Context, bytes: &[u8]) -> Option<glow::Texture> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().ok()?;
    let mut px = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut px).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    for p in px.chunks_exact_mut(4) {
        for c in 0..3 {
            p[c] = (p[c] as u16 * p[3] as u16 / 255) as u8;
        }
    }
    unsafe {
        let t = g.create_texture().ok()?;
        g.bind_texture(glow::TEXTURE_2D, Some(t));
        let (w, h) = (info.width as i32, info.height as i32);
        g.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&px)));
        g.generate_mipmap(glow::TEXTURE_2D);
        for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_NEAREST), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
            g.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        Some(t)
    }
}

struct Gpu {
    bake: glow::Program,
    show: glow::Program,
    /// the torn planet's chunks and dust, one point each
    rocks: glow::Program,
    empty: glow::VertexArray,
    noise: glow::Texture,
    /// rendered in Blender: body and two plate layers; rock tumble sheet
    planet: Option<glow::Texture>,
    rock_sheet: Option<glow::Texture>,
    /// the soft parts, at half size each frame, and where the river runs, once per size
    soft: glow::Program,
    river: glow::Program,
    lut: Option<Lut>,
    size: (i32, i32),
}

/// Everything that depends on the screen size.
struct Lut {
    /// full size (RGBA16F)
    hits: glow::Texture,
    /// half size from here on: lens (RG16F), river (RG16F)
    lens: glow::Texture,
    river: glow::Texture,
    /// drawn into `soft` every frame: the halo's rays (RGB10_A2), the sky (R11F_G11F_B10F)
    rays: glow::Texture,
    sky: glow::Texture,
    soft: glow::Framebuffer,
    half: (i32, i32),
}

impl Lut {
    fn delete(self, g: &Context) {
        unsafe {
            for t in [self.hits, self.lens, self.river, self.rays, self.sky] {
                g.delete_texture(t);
            }
            g.delete_framebuffer(self.soft);
        }
    }
}

struct Hole {
    gpu: Option<Gpu>,
    roll: f32,
    elev: f32,
}

fn init(g: &Context) -> Gpu {
    let vert = include_str!("full.vert");
    let bake = program(g, vert, include_str!("bake.frag"));
    let world = include_str!("world.glsl");
    let show = program(g, vert, &format!("{world}{}", include_str!("show.frag")));
    let soft = program(g, vert, &format!("{world}{}", include_str!("soft.frag")));
    let river = program(g, vert, &format!("{world}{}", include_str!("river.frag")));
    let rocks_vert = format!("{world}#define DUST {DUST}\n{}", include_str!("rocks.vert"));
    let rocks = program(g, &rocks_vert, &format!("{world}{}", include_str!("rocks.frag")));
    unsafe {
        g.use_program(Some(rocks));
        g.uniform_1_i32(g.get_uniform_location(rocks, "rockTex").as_ref(), 4);
        g.use_program(Some(show));
        // texture units; 4 is the rock sheet
        for (name, unit) in [("hitTex", 0), ("lensTex", 1), ("noise", 2), ("planetTex", 3), ("raysTex", 5), ("skyTex", 6), ("riverTex", 7)] {
            g.uniform_1_i32(g.get_uniform_location(show, name).as_ref(), unit);
        }
        g.use_program(Some(soft));
        for (name, unit) in [("lensTex", 1), ("noise", 2)] {
            g.uniform_1_i32(g.get_uniform_location(soft, name).as_ref(), unit);
        }
        let noise = g.create_texture().expect("gl texture");
        g.bind_texture(glow::TEXTURE_2D, Some(noise));
        let px = noise_pixels();
        let n = NOISE as i32;
        g.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, n, n, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&px)));
        g.generate_mipmap(glow::TEXTURE_2D);
        g.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
        g.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        let planet = picture(g, include_bytes!("../assets/sheet0_night.png"));
        let rock_sheet = picture(g, include_bytes!("../assets/sheet1_night.png"));
        Gpu { bake, show, soft, river, rocks, planet, rock_sheet, empty: g.create_vertex_array().expect("vao"), noise, lut: None, size: (0, 0) }
    }
}

impl Hole {
    /// Trace the rays for a `w` x `h` screen. None if float render targets are missing.
    fn bake(&self, g: &Context, gpu: &Gpu, w: i32, h: i32) -> Option<Lut> {
        let half = ((w + 1) / 2, (h + 1) / 2);
        unsafe {
            let tex = |format: u32, (w, h): (i32, i32), filter: u32| {
                let t = g.create_texture().ok()?;
                g.bind_texture(glow::TEXTURE_2D, Some(t));
                g.tex_storage_2d(glow::TEXTURE_2D, 1, format, w, h);
                for (k, v) in [
                    (glow::TEXTURE_MIN_FILTER, filter),
                    (glow::TEXTURE_MAG_FILTER, filter),
                    (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                    (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                ] {
                    g.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
                }
                Some(t)
            };
            let hits = tex(glow::RGBA16F, (w, h), glow::NEAREST)?;
            let lens = tex(glow::RG16F, half, glow::LINEAR)?;
            let river = tex(glow::RG16F, half, glow::LINEAR)?;
            let rays = tex(glow::RGB10_A2, half, glow::LINEAR)?;
            let sky = tex(glow::R11F_G11F_B10F, half, glow::LINEAR)?;
            let fbo = g.create_framebuffer().ok()?;
            let soft = g.create_framebuffer().ok()?;
            let target = |f: glow::Framebuffer, t: [Option<glow::Texture>; 2]| {
                g.bind_framebuffer(glow::FRAMEBUFFER, Some(f));
                let mut used = [glow::NONE; 2];
                for (i, t) in t.into_iter().enumerate() {
                    let slot = glow::COLOR_ATTACHMENT0 + i as u32;
                    g.framebuffer_texture_2d(glow::FRAMEBUFFER, slot, glow::TEXTURE_2D, t, 0);
                    if t.is_some() {
                        used[i] = slot;
                    }
                }
                g.draw_buffers(&used);
                g.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE
            };
            let draw = |p: glow::Program, (w, h): (i32, i32), (sw, sh): (f32, f32)| {
                g.viewport(0, 0, w, h);
                g.use_program(Some(p));
                g.uniform_2_f32(g.get_uniform_location(p, "size").as_ref(), sw, sh);
                g.uniform_1_f32(g.get_uniform_location(p, "roll").as_ref(), self.roll);
                g.uniform_1_f32(g.get_uniform_location(p, "elev").as_ref(), self.elev);
                g.bind_vertex_array(Some(gpu.empty));
                g.draw_arrays(glow::TRIANGLES, 0, 3);
            };
            // the same trace twice: hits at full size, the smooth lens at half
            let mut ok = target(fbo, [Some(hits), None]);
            if ok {
                draw(gpu.bake, (w, h), (w as f32, h as f32));
                ok = target(fbo, [None, Some(lens)]);
            }
            if ok {
                draw(gpu.bake, half, (w as f32 * 0.5, h as f32 * 0.5));
                ok = target(fbo, [Some(river), None]);
            }
            if ok {
                draw(gpu.river, half, (w as f32, h as f32));
                ok = target(soft, [Some(rays), Some(sky)]);
            }
            g.bind_framebuffer(glow::FRAMEBUFFER, None);
            g.delete_framebuffer(fbo);
            let lut = Lut { hits, lens, river, rays, sky, soft, half };
            if ok {
                Some(lut)
            } else {
                lut.delete(g);
                None
            }
        }
    }
}

impl Part for Hole {
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, _c: &mut Cv, _env: &Env) {}
    fn backdrop(&mut self, g: &Context, env: &Env) -> bool {
        let mut gpu = self.gpu.take().unwrap_or_else(|| init(g));
        let size = (env.w as i32, env.h as i32);
        unsafe {
            g.disable(glow::CULL_FACE);
            if size != gpu.size {
                if let Some(lut) = gpu.lut.take() {
                    lut.delete(g);
                }
                g.active_texture(glow::TEXTURE0);
                gpu.lut = self.bake(g, &gpu, size.0, size.1);
                gpu.size = size;
            }
            if let Some(lut) = &gpu.lut {
                for (unit, t) in [
                    (glow::TEXTURE7, Some(lut.river)),
                    (glow::TEXTURE6, Some(lut.sky)),
                    (glow::TEXTURE5, Some(lut.rays)),
                    (glow::TEXTURE4, gpu.rock_sheet),
                    (glow::TEXTURE3, gpu.planet),
                    (glow::TEXTURE2, Some(gpu.noise)),
                    (glow::TEXTURE1, Some(lut.lens)),
                    (glow::TEXTURE0, Some(lut.hits)),
                ] {
                    g.active_texture(unit);
                    g.bind_texture(glow::TEXTURE_2D, t);
                }
                g.bind_vertex_array(Some(gpu.empty));
                let full = |p: glow::Program| {
                    g.use_program(Some(p));
                    g.uniform_2_f32(g.get_uniform_location(p, "size").as_ref(), env.w, env.h);
                    g.uniform_1_f32(g.get_uniform_location(p, "t").as_ref(), env.t);
                    g.uniform_1_f32(g.get_uniform_location(p, "roll").as_ref(), self.roll);
                    g.draw_arrays(glow::TRIANGLES, 0, 3);
                };
                // the soft parts first, into their half size textures
                g.bind_framebuffer(glow::FRAMEBUFFER, Some(lut.soft));
                g.viewport(0, 0, lut.half.0, lut.half.1);
                full(gpu.soft);
                g.bind_framebuffer(glow::FRAMEBUFFER, None);
                g.viewport(0, 0, size.0, size.1);
                full(gpu.show);
                g.enable(glow::BLEND);
                g.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                g.use_program(Some(gpu.rocks));
                g.uniform_2_f32(g.get_uniform_location(gpu.rocks, "size").as_ref(), env.w, env.h);
                g.uniform_1_f32(g.get_uniform_location(gpu.rocks, "t").as_ref(), env.t);
                g.draw_arrays(glow::POINTS, 0, 90 + DUST + 1);
                g.bind_vertex_array(None);
            } else {
                // no float render targets: a plain black sky
                g.viewport(0, 0, size.0, size.1);
                g.clear_color(0.004, 0.006, 0.014, 1.0);
                g.clear(glow::COLOR_BUFFER_BIT);
            }
        }
        self.gpu = Some(gpu);
        true
    }
}

pub fn world(cfg: &Config, w: f32, h: f32) -> World {
    // each monitor gets its own slight tilt
    let mut r = Rng::new(5);
    let hole = Hole { gpu: None, roll: r.range(-0.37, -0.33), elev: r.range(0.070, 0.085) };
    let parts: Parts = vec![("hole", Box::new(hole))];
    World::new(cfg, w, h, parts)
}
