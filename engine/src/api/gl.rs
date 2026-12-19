//! Raw GLES 3 for shader backgrounds: see [`Part::backdrop`](super::Part::backdrop).
//! The CPU only sends a few uniforms per frame, the GPU does the rest.

pub use glow::{Context, HasContext};

/// Compile + link a program (sources without the `#version` line). Panics with the GLSL log:
/// shaders are compiled in, so an error is a bug in the background.
pub fn program(g: &Context, vert: &str, frag: &str) -> glow::Program {
    unsafe {
        let p = g.create_program().expect("gl program");
        for (kind, src) in [(glow::VERTEX_SHADER, vert), (glow::FRAGMENT_SHADER, frag)] {
            let s = g.create_shader(kind).expect("gl shader");
            g.shader_source(s, &format!("#version 300 es\nprecision highp float;\n{src}"));
            g.compile_shader(s);
            assert!(g.get_shader_compile_status(s), "shader: {}", g.get_shader_info_log(s));
            g.attach_shader(p, s);
            g.delete_shader(s);
        }
        g.link_program(p);
        assert!(g.get_program_link_status(p), "program: {}", g.get_program_info_log(p));
        p
    }
}

/// An RGBA8 texture that can be rendered into (linear filter, mirrored at the edges).
#[derive(Clone, Copy)]
pub struct Target {
    pub tex: glow::Texture,
    pub fbo: glow::Framebuffer,
}
impl Target {
    pub fn new(g: &Context, w: i32, h: i32) -> Self {
        unsafe {
            let tex = g.create_texture().expect("gl texture");
            g.bind_texture(glow::TEXTURE_2D, Some(tex));
            g.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, w, h);
            for (k, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::MIRRORED_REPEAT),
                (glow::TEXTURE_WRAP_T, glow::MIRRORED_REPEAT),
            ] {
                g.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            let fbo = g.create_framebuffer().expect("gl framebuffer");
            g.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            g.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
            g.bind_framebuffer(glow::FRAMEBUFFER, None);
            Target { tex, fbo }
        }
    }
    pub fn delete(self, g: &Context) {
        unsafe {
            g.delete_framebuffer(self.fbo);
            g.delete_texture(self.tex);
        }
    }
}
