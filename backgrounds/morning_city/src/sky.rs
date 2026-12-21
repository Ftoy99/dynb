//! Port of common/Sky.qml: dawn gradient + breathing sun glow.
//! Alien-world variant (user 12-19): deeper violet zenith, magenta/rose horizon,
//! a violet sun; blue + pink kept recognisable.
//! Drawn as the frame's backdrop: one full-screen shader pass, no cached textures.

use super::{util::Cv, Env, Part};
use crate::api::gl::{program, Context, HasContext};

const VERT: &str = "void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}";

// gradient stops as femtovg painted them (sRGB, straight lerp); glow = radial gradient
// over it with the breathing alpha `a`
const FRAG: &str = "uniform vec2 size;
uniform float a;
out vec4 o;
const float P[7] = float[](0.0, 0.26, 0.5, 0.66, 0.79, 0.9, 1.0);
const vec3 C[7] = vec3[](vec3(42, 42, 150), vec3(74, 90, 214), vec3(138, 128, 230), vec3(192, 142, 226),
    vec3(238, 154, 208), vec3(255, 188, 208), vec3(255, 198, 210));
void main() {
    vec2 q = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y);
    float y = q.y / size.y;
    vec3 c = C[6];
    for (int i = 1; i < 7; i++) {
        if (y <= P[i]) { c = mix(C[i - 1], C[i], (y - P[i - 1]) / (P[i] - P[i - 1])); break; }
    }
    float t = clamp(length(q - size * vec2(0.72, 0.88)) / (size.y * 0.75), 0.0, 1.0);
    vec4 g = t < 0.25 ? mix(vec4(246, 222, 255, 0.85 * 255.0), vec4(214, 150, 255, 0.45 * 255.0), t / 0.25)
                      : mix(vec4(214, 150, 255, 0.45 * 255.0), vec4(200, 130, 240, 0.0), (t - 0.25) / 0.75);
    float ga = g.a / 255.0 * a;
    o = vec4(mix(c, g.rgb, ga) / 255.0, 1.0);
}";

struct Gpu {
    prog: glow::Program,
    empty: glow::VertexArray,
    size: Option<glow::UniformLocation>,
    a: Option<glow::UniformLocation>,
}

pub struct Sky {
    gpu: Option<Gpu>,
}

impl Sky {
    pub fn new() -> Self {
        Sky { gpu: None }
    }
}

impl Part for Sky {
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, _c: &mut Cv, _env: &Env) {}
    fn backdrop(&mut self, g: &Context, env: &Env) -> bool {
        let gpu = self.gpu.get_or_insert_with(|| unsafe {
            let prog = program(g, VERT, FRAG);
            Gpu {
                empty: g.create_vertex_array().expect("vao"),
                size: g.get_uniform_location(prog, "size"),
                a: g.get_uniform_location(prog, "a"),
                prog,
            }
        });
        // opacity 1.0 -> 0.8 -> 1.0, InOutSine, 11 s each (22 s cycle)
        let a = 0.9 + 0.1 * (std::f32::consts::TAU * env.t / 22.0).cos();
        unsafe {
            g.disable(glow::CULL_FACE);
            g.use_program(Some(gpu.prog));
            g.uniform_2_f32(gpu.size.as_ref(), env.w, env.h);
            g.uniform_1_f32(gpu.a.as_ref(), a);
            g.bind_vertex_array(Some(gpu.empty));
            g.draw_arrays(glow::TRIANGLES, 0, 3);
            g.bind_vertex_array(None);
        }
        true
    }
}
