//! Small GL helpers: programs with cached uniform slots, textures baked by a shader.

use crate::api::gl::{Context, HasContext};

pub struct Prog {
    pub p: glow::Program,
    u: Vec<(&'static str, Option<glow::UniformLocation>)>,
}
impl Prog {
    /// None (and the GLSL log on stderr) if a shader does not build
    pub fn new(g: &Context, vert: &str, frag: &str, names: &[&'static str]) -> Option<Self> {
        let common = include_str!("common.glsl");
        unsafe {
            let p = g.create_program().ok()?;
            for (kind, src) in [(glow::VERTEX_SHADER, vert), (glow::FRAGMENT_SHADER, frag)] {
                let s = g.create_shader(kind).ok()?;
                g.shader_source(s, &format!("#version 300 es\nprecision highp float;\n{common}{src}"));
                g.compile_shader(s);
                if !g.get_shader_compile_status(s) {
                    eprintln!("tide_of_battle shader: {}", g.get_shader_info_log(s));
                    return None;
                }
                g.attach_shader(p, s);
                g.delete_shader(s);
            }
            g.link_program(p);
            if !g.get_program_link_status(p) {
                eprintln!("tide_of_battle program: {}", g.get_program_info_log(p));
                return None;
            }
            let u = names.iter().map(|&n| (n, g.get_uniform_location(p, n))).collect();
            // fixed texture units: noise 0, everything else is set by the caller
            g.use_program(Some(p));
            for (name, unit) in [("noise", 0), ("pic", 1), ("brush", 2), ("flags", 3), ("burnt", 4)] {
                g.uniform_1_i32(g.get_uniform_location(p, name).as_ref(), unit);
            }
            Some(Prog { p, u })
        }
    }
    fn loc(&self, name: &str) -> Option<&glow::UniformLocation> {
        self.u.iter().find(|(n, _)| *n == name).and_then(|(_, l)| l.as_ref())
    }
    pub fn f(&self, g: &Context, name: &str, v: &[f32]) {
        let l = self.loc(name);
        unsafe {
            match *v {
                [a] => g.uniform_1_f32(l, a),
                [a, b] => g.uniform_2_f32(l, a, b),
                _ => {}
            }
        }
    }
    /// an array of vec4
    pub fn list(&self, g: &Context, name: &str, v: &[f32]) {
        unsafe { g.uniform_4_f32_slice(self.loc(name), v) }
    }
}

/// An RGBA8 texture. `mips` for things drawn smaller (call `mip` once it is painted).
#[derive(Clone, Copy)]
pub struct Tex {
    pub id: glow::Texture,
    pub w: i32,
    pub h: i32,
}
impl Tex {
    pub fn blank(g: &Context, w: i32, h: i32, wrap: u32, mips: bool) -> Option<Tex> {
        unsafe {
            let id = g.create_texture().ok()?;
            g.active_texture(glow::TEXTURE7);
            g.bind_texture(glow::TEXTURE_2D, Some(id));
            let levels = if mips { (w.max(h) as f32).log2() as i32 + 1 } else { 1 };
            g.tex_storage_2d(glow::TEXTURE_2D, levels, glow::RGBA8, w, h);
            let min = if mips { glow::LINEAR_MIPMAP_LINEAR } else { glow::LINEAR };
            for (k, v) in [(glow::TEXTURE_MIN_FILTER, min), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, wrap), (glow::TEXTURE_WRAP_T, wrap)] {
                g.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            Some(Tex { id, w, h })
        }
    }
    pub fn mip(self, g: &Context) -> Tex {
        unsafe {
            g.active_texture(glow::TEXTURE7);
            g.bind_texture(glow::TEXTURE_2D, Some(self.id));
            g.generate_mipmap(glow::TEXTURE_2D);
        }
        self
    }
    /// run `draw` with the texture as the render target
    pub fn paint(&self, g: &Context, draw: impl FnOnce()) -> Option<()> {
        unsafe {
            let fbo = g.create_framebuffer().ok()?;
            g.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            g.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.id), 0);
            g.viewport(0, 0, self.w, self.h);
            draw();
            g.bind_framebuffer(glow::FRAMEBUFFER, None);
            g.delete_framebuffer(fbo);
        }
        Some(())
    }
}
