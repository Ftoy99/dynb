//! Sprite engine of this background: every picture sits in a few big sheets (day + night twin),
//! parts push quads with a depth, and one draw call paints them back to front.

use super::{layout::*, sprites::SHEETS, Env};
use crate::api::gl::{program, Context, HasContext};

/// A picture in the sheets. Sizes in design units, `ax, ay` = its origin point from the top left.
pub struct Spr {
    pub name: &'static str,
    pub layer: u8,
    /// x, y, w, h in sheet pixels
    pub px: [u16; 4],
    /// design units per pixel
    pub k: f32,
    pub ax: f32,
    pub ay: f32,
}

/// Depths, back to front. Within a band add the y of the foot point, so nearer things cover farther ones.
pub mod z {
    pub const SKY: f32 = -1e6;
    /// clouds, birds, fish far below the isles
    pub const BELOW: f32 = -4e5;
    /// isle pictures; water and falls of isle `i` use `plate(i)` + a little
    pub const PLATE: f32 = -2e5;
    /// houses, trees, bridge planks
    pub const STAND: f32 = 0.0;
    /// clouds, balloons, fish above everything
    pub const OVER: f32 = 2e5;
    pub const GLOW: f32 = 4e5;
    pub fn plate(i: usize) -> f32 {
        PLATE + super::ISLES[i].y
    }
}

/// What the fragment shader does with a quad.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// picture from the sheets, day and night mixed by the hour
    Sprite = 0,
    /// soft round light, added; uv -1..1
    Glow = 1,
    /// plain colour, soft edge at v = -1 and 1 (ropes, ribbons, trails)
    Band = 2,
    /// `river()` and `fall()` of water.glsl; u = design units along, v = -1..1 across
    River = 3,
    Fall = 4,
    /// the whole screen: `sky()` of sky.glsl
    Sky = 5,
    /// `orb()` of orb.glsl; uv free
    Orb = 6,
}

pub const FLOATS: usize = 10;
pub type Rgba = [f32; 4];
pub const WHITE: Rgba = [1.0; 4];

/// How to place a sprite: `x, y` = where its origin point goes.
#[derive(Clone, Copy)]
pub struct At {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// horizontal and vertical size (negative `sx` = mirrored)
    pub sx: f32,
    pub sy: f32,
    /// radians, around the origin point
    pub rot: f32,
    /// moves the top of the picture sideways (wind), design units
    pub lean: f32,
    pub col: Rgba,
}
pub fn at(x: f32, y: f32, z: f32) -> At {
    At { x, y, z, sx: 1.0, sy: 1.0, rot: 0.0, lean: 0.0, col: WHITE }
}

/// Collects the quads of one frame.
#[derive(Default)]
pub struct Out {
    pub v: Vec<f32>,
    /// depth, first quad, quads
    items: Vec<(f32, u32, u32)>,
    idx: Vec<u32>,
}
impl Out {
    fn vert(&mut self, p: [f32; 2], uv: [f32; 2], layer: f32, kind: Kind, c: Rgba) {
        self.v.extend_from_slice(&[p[0], p[1], uv[0], uv[1], layer, kind as u8 as f32, c[0], c[1], c[2], c[3]]);
    }
    fn quads(&self) -> u32 {
        (self.v.len() / FLOATS / 4) as u32
    }
    pub fn sprite(&mut self, s: &Spr, a: At) {
        let (w, h) = (s.px[2] as f32 * s.k, s.px[3] as f32 * s.k);
        let (sn, cs) = a.rot.sin_cos();
        let n = self.quads();
        for (cx, cy) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            let up = (s.ay - cy * h) / s.ay.max(1.0);
            let (x, y) = ((cx * w - s.ax) * a.sx + a.lean * up, (cy * h - s.ay) * a.sy);
            let uv = [s.px[0] as f32 + cx * s.px[2] as f32, s.px[1] as f32 + cy * s.px[3] as f32];
            self.vert([a.x + x * cs - y * sn, a.y + x * sn + y * cs], uv, s.layer as f32, Kind::Sprite, a.col);
        }
        self.items.push((a.z, n, 1));
    }
    /// sprite in `n` upright slices, each moved up or down by `dy(u)`, u = 0..1 from its left edge (`lean` unused)
    pub fn bent(&mut self, s: &Spr, a: At, n: u32, dy: impl Fn(f32) -> f32) {
        let (w, h) = (s.px[2] as f32 * s.k, s.px[3] as f32 * s.k);
        let (sn, cs) = a.rot.sin_cos();
        let first = self.quads();
        for i in 0..n {
            for (c, cy) in [(i, 0.0), (i + 1, 0.0), (i + 1, 1.0), (i, 1.0)] {
                let cx = c as f32 / n as f32;
                let (x, y) = ((cx * w - s.ax) * a.sx, (cy * h - s.ay) * a.sy + dy(cx));
                let uv = [s.px[0] as f32 + cx * s.px[2] as f32, s.px[1] as f32 + cy * s.px[3] as f32];
                self.vert([a.x + x * cs - y * sn, a.y + x * sn + y * cs], uv, s.layer as f32, Kind::Sprite, a.col);
            }
        }
        self.items.push((a.z, first, n));
    }
    /// free quad: corners in order around it, with their uv
    pub fn quad(&mut self, z: f32, kind: Kind, p: [[f32; 2]; 4], uv: [[f32; 2]; 4], col: Rgba) {
        let n = self.quads();
        (0..4).for_each(|i| self.vert(p[i], uv[i], 0.0, kind, col));
        self.items.push((z, n, 1));
    }
    /// soft light of radius `r`
    pub fn glow(&mut self, x: f32, y: f32, r: f32, col: Rgba) {
        let c = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        self.quad(z::GLOW, Kind::Glow, c.map(|c| [x + c[0] * r, y + c[1] * r]), c, col);
    }
    /// band along points (x, y, half width, colour); u = length so far, v = -1..1 across
    pub fn strip(&mut self, z: f32, kind: Kind, pts: &[(f32, f32, f32, Rgba)]) {
        let n = self.quads();
        let mut last: Option<([[f32; 2]; 2], f32, Rgba)> = None;
        for i in 0..pts.len() {
            let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(pts.len() - 1)]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = dx.hypot(dy).max(1e-4);
            let (x, y, w, c) = pts[i];
            let (nx, ny) = (-dy / l * w, dx / l * w);
            let e = [[x - nx, y - ny], [x + nx, y + ny]];
            let u = last.map_or(0.0, |(_, u, _)| u + (x - pts[i - 1].0).hypot(y - pts[i - 1].1));
            if let Some((p, pu, pc)) = last {
                self.vert(p[0], [pu, -1.0], 0.0, kind, pc);
                self.vert(e[0], [u, -1.0], 0.0, kind, c);
                self.vert(e[1], [u, 1.0], 0.0, kind, c);
                self.vert(p[1], [pu, 1.0], 0.0, kind, pc);
            }
            last = Some((e, u, c));
        }
        self.items.push((z, n, self.quads() - n));
    }
}

/// Sprite by name. A missing one is reported and drawn as nothing.
pub fn get(name: &str) -> &'static Spr {
    static NONE: Spr = Spr { name: "", layer: 0, px: [0; 4], k: 1.0, ax: 0.0, ay: 0.0 };
    super::sprites::SPRITES.iter().find(|s| s.name == name).unwrap_or_else(|| {
        eprintln!("sky_isles: no sprite {name}");
        &NONE
    })
}
/// Animation frames: all sprites called `prefix` + number, in order.
pub fn frames(prefix: &str) -> Vec<&'static Spr> {
    let is = |s: &&Spr| s.name.strip_prefix(prefix).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let v: Vec<_> = super::sprites::SPRITES.iter().filter(is).collect();
    if v.is_empty() {
        eprintln!("sky_isles: no frames {prefix}*");
        return vec![get(prefix)];
    }
    v
}

pub struct Gpu {
    prog: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    tex: [glow::Texture; 2],
    /// u_t, u_night, u_size
    uni: [Option<glow::UniformLocation>; 3],
}
impl Gpu {
    pub fn new(g: &Context) -> Self {
        let frag = [include_str!("sky.glsl"), include_str!("water.glsl"), include_str!("orb.glsl"), include_str!("scene.frag")].concat();
        let prog = program(g, include_str!("scene.vert"), &format!("precision highp sampler2DArray;\nuniform float u_t, u_night;\nuniform vec2 u_size;\n{frag}"));
        unsafe {
            let vao = g.create_vertex_array().expect("gl vao");
            let (vbo, ibo) = (g.create_buffer().expect("gl buffer"), g.create_buffer().expect("gl buffer"));
            g.bind_vertex_array(Some(vao));
            g.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            g.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo));
            for (i, (n, off)) in [(2, 0), (4, 2), (4, 6)].into_iter().enumerate() {
                g.enable_vertex_attrib_array(i as u32);
                g.vertex_attrib_pointer_f32(i as u32, n, glow::FLOAT, false, FLOATS as i32 * 4, off * 4);
            }
            g.bind_vertex_array(None);
            g.use_program(Some(prog));
            g.uniform_1_i32(g.get_uniform_location(prog, "u_day").as_ref(), 0);
            g.uniform_1_i32(g.get_uniform_location(prog, "u_dark").as_ref(), 1);
            // asking for a name waits for the driver, so only once
            let uni = ["u_t", "u_night", "u_size"].map(|n| g.get_uniform_location(prog, n));
            // most of the start time is PNG decoding: day and night side by side
            let night = std::thread::spawn(|| pixels(1));
            let decoded = [pixels(0), night.join().expect("sheets")];
            Gpu { prog, vao, vbo, tex: decoded.map(|p| sheets(g, p)), uni }
        }
    }
    pub fn draw(&self, g: &Context, env: &Env, out: &mut Out) {
        out.items.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.idx.clear();
        for &(_, first, n) in &out.items {
            for q in first..first + n {
                out.idx.extend([0, 1, 2, 0, 2, 3].map(|k| q * 4 + k));
            }
        }
        let [u_t, u_night, u_size] = &self.uni;
        unsafe {
            g.disable(glow::CULL_FACE);
            g.disable(glow::STENCIL_TEST);
            g.color_mask(true, true, true, true);
            g.enable(glow::BLEND);
            g.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            g.use_program(Some(self.prog));
            for (n, t) in [(0, self.tex[0]), (1, self.tex[1])] {
                g.active_texture(glow::TEXTURE0 + n);
                g.bind_texture(glow::TEXTURE_2D_ARRAY, Some(t));
            }
            g.uniform_1_f32(u_t.as_ref(), env.t);
            g.uniform_1_f32(u_night.as_ref(), night(env.hour));
            g.uniform_2_f32(u_size.as_ref(), env.w / env.s / ZOOM, env.h / env.s / ZOOM);
            g.bind_vertex_array(Some(self.vao));
            g.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            g.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&out.v), glow::STREAM_DRAW);
            g.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytes(&out.idx), glow::STREAM_DRAW);
            g.draw_elements(glow::TRIANGLES, out.idx.len() as i32, glow::UNSIGNED_INT, 0);
            g.bind_vertex_array(None);
            g.bind_texture(glow::TEXTURE_2D_ARRAY, None);
            g.active_texture(glow::TEXTURE0);
            g.bind_texture(glow::TEXTURE_2D_ARRAY, None);
        }
        out.v.clear();
        out.items.clear();
    }
}

/// plain numbers as raw bytes for the GPU
fn bytes<T: Copy>(v: &[T]) -> &[u8] {
    // SAFETY: only called with f32 and u32, which have no padding; the length is the slice's size
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}

/// The day (0) or night (1) sheets as pixels, alpha premultiplied.
fn pixels(mode: usize) -> Vec<Vec<u8>> {
    let one = |s: &[&[u8]; 2]| {
        let mut r = png::Decoder::new(std::io::Cursor::new(s[mode])).read_info().expect("sheet");
        let mut px = vec![0u8; r.output_buffer_size().expect("sheet size")];
        let info = r.next_frame(&mut px).expect("sheet data");
        assert!(info.color_type == png::ColorType::Rgba && (info.width as i32, info.height as i32) == super::sprites::SIZE, "sheet format");
        for p in px.as_chunks_mut::<4>().0 {
            let a = p[3] as u32;
            (0..3).for_each(|i| p[i] = ((p[i] as u32 * a + 127) / 255) as u8);
        }
        px
    };
    SHEETS.iter().map(one).collect()
}

/// Decoded sheets of one kind as one texture array.
unsafe fn sheets(g: &Context, pixels: Vec<Vec<u8>>) -> glow::Texture {
    const W: i32 = super::sprites::SIZE.0;
    const H: i32 = super::sprites::SIZE.1;
    unsafe {
        let t = g.create_texture().expect("gl texture");
        g.bind_texture(glow::TEXTURE_2D_ARRAY, Some(t));
        g.tex_storage_3d(glow::TEXTURE_2D_ARRAY, 3, glow::RGBA8, W, H, SHEETS.len() as i32);
        g.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        for (n, px) in pixels.iter().enumerate() {
            g.tex_sub_image_3d(glow::TEXTURE_2D_ARRAY, 0, 0, 0, n as i32, W, H, 1, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(px)));
        }
        g.generate_mipmap(glow::TEXTURE_2D_ARRAY);
        for (k, v) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            g.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, k, v as i32);
        }
        g.bind_texture(glow::TEXTURE_2D_ARRAY, None);
        t
    }
}
