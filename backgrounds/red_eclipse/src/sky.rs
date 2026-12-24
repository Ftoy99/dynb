//! The painting: over a thousand brush strokes (ribbons with a bristle texture) that drift
//! along a flow field, painted into a texture over two steps of 1/30 s and then shown; the
//! eclipse, the cloud streaks and the embers go straight to the screen.

use super::SUN;
use super::land::lie;
use crate::api::gl::{Context, HasContext, Target, program};
use crate::api::util::{Cv, Rng};
use crate::api::{Env, Part};

/// painting size relative to the screen
const RES: f32 = 0.75;
/// floats per vertex: x y u v, rgba, drift x y, life, phase
const F: usize = 12;
const SEGS: usize = 24;
const EMBERS: i32 = 200;

#[derive(Default)]
pub struct Sky {
    gpu: Option<Gpu>,
    targets: Option<([Target; 2], i32, i32)>,
    /// last painting step, in 1/30 s (-1: nothing painted yet)
    held: i64,
    /// which target is on screen, and whether the other one is half painted
    shown: usize,
    half: bool,
}

struct Gpu {
    base: glow::Program,
    stroke: glow::Program,
    comp: glow::Program,
    ember: glow::Program,
    empty: glow::VertexArray,
    brush: glow::Texture,
    lattice: glow::Texture,
    vao: glow::VertexArray,
    buf: glow::Buffer,
    /// vertices: painting strokes (the big ones first), then clouds, then the whale
    big: i32,
    strokes: i32,
    clouds: i32,
    whale: i32,
    /// aspect the strokes were made for
    wide: f32,
}

fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x27d4_eb2d) ^ (y as u32).wrapping_mul(0x1656_67b1);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}
fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (fx, fy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (i, j) = (ix as i32, iy as i32);
    let a = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * fx;
    let b = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * fx;
    a + (b - a) * fy
}

/// Four brush marks in one 512 x 512 texture: rows of 512 x 128, head left, dry tail right.
fn brush_texture() -> Vec<u8> {
    const W: usize = 512;
    const H: usize = 128;
    let step = |a: f32, b: f32, x: f32| {
        let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    let mut out = vec![0u8; W * H * 4 * 4];
    for row in 0..4 {
        let off = row as f32 * 37.0;
        for y in 0..H {
            let v = (y as f32 + 0.5) / H as f32 * 2.0 - 1.0;
            for x in 0..W {
                let u = (x as f32 + 0.5) / W as f32;
                // bristles: fine across, slow along
                let wob = noise(u * 3.0 + off, v * 2.0) * 0.12;
                let hair = 0.65 * noise(u * 5.0 + off, (v + wob) * 17.0) + 0.35 * noise(u * 14.0, (v + wob) * 40.0 + off);
                // outline: round head, tapering ragged tail
                let half = (step(0.0, 0.16, u)).sqrt() * (1.0 - 0.55 * u * u) * (0.82 + 0.3 * noise(u * 7.0 + off, v.signum() * 3.0));
                let edge = 1.0 - step(half - 0.16, half + 0.02, v.abs());
                let dry = -0.02 + 0.74 * step(0.12, 1.0, u);
                let a = edge * step(dry - 0.07, dry + 0.10, hair) * (1.0 - step(0.90, 1.0, u + 0.12 * (hair - 0.5)));
                // tone: streaks, a lit upper lip, a shaded lower one
                let tone = 0.5 + (hair - 0.5) * 0.9 - v * 0.20 + step(0.35, 0.8, -v / half.max(0.05)) * 0.16;
                let i = ((row * H + y) * W + x) * 4;
                let t = (tone.clamp(0.0, 1.0) * 255.0) as u8;
                out[i..i + 4].copy_from_slice(&[t, t, t, (a.clamp(0.0, 1.0) * 255.0) as u8]);
            }
        }
    }
    out
}

/// the lake's noise values, 64 x 64 (`hash` of `comp.frag`; a GPU may round a few cells differently)
fn lattice() -> Vec<u8> {
    let fract = |x: f32| x - x.floor();
    let cell = |i: u32| {
        let (x, y) = ((i % 64) as f32, (i / 64) as f32);
        let mut q = [x, y, x].map(|v| fract(v * 0.1031));
        let d = q[2].mul_add(q[0] + 33.33, q[1].mul_add(q[2] + 33.33, q[0] * (q[1] + 33.33)));
        q = q.map(|v| v + d);
        fract((q[0] + q[1]) * q[2])
    };
    (0..64 * 64).flat_map(|i| cell(i).to_ne_bytes()).collect()
}

/// direction of the painter's hand at p: long wind arcs round the sun, gently disturbed
fn flow(p: (f32, f32), sun: (f32, f32)) -> f32 {
    let (dx, dy) = (p.0 - sun.0, p.1 - sun.1);
    // tangent of wide flat ellipses
    let a = (dx * 0.42).atan2(-dy);
    let n = 0.7 * noise(p.0 * 1.9, p.1 * 2.8) + 0.3 * noise(p.0 * 5.0 + 9.0, p.1 * 5.0);
    a + (n - 0.5) * 1.3
}

const RAMP: [[f32; 3]; 7] = [
    [0.09, 0.008, 0.045],
    [0.22, 0.015, 0.075],
    [0.40, 0.025, 0.10],
    [0.60, 0.045, 0.13],
    [0.80, 0.08, 0.17],
    [0.93, 0.16, 0.22],
    [1.00, 0.36, 0.33],
];
fn ramp(v: f32) -> [f32; 3] {
    let x = v.clamp(0.0, 0.999) * 6.0;
    let (i, k) = (x as usize, x.fract());
    std::array::from_fn(|c| RAMP[i][c] + (RAMP[i + 1][c] - RAMP[i][c]) * k)
}

struct Mark {
    at: (f32, f32),
    len: f32,
    width: f32,
    bend: f32,
    col: [f32; 4],
    /// drift x, y, life/start, phase
    mv: [f32; 4],
    row: f32,
}

/// a ribbon of triangles along `dir` (the direction at a point)
fn ribbon(v: &mut Vec<f32>, m: &Mark, dir: impl Fn((f32, f32)) -> f32) {
    let ds = m.len / SEGS as f32;
    // walk back from the middle to the head, then forward
    let mut p = m.at;
    for i in 0..SEGS / 2 {
        let k = -(i as f32 + 0.5) / SEGS as f32;
        let a = dir(p) + m.bend * k;
        p = (p.0 - a.cos() * ds, p.1 - a.sin() * ds);
    }
    // one long strip: the first and last corner are doubled to jump to the next stroke
    for i in 0..=SEGS {
        let u = i as f32 / SEGS as f32;
        let a = dir(p) + m.bend * (u - 0.5);
        // thin where the brush lands, thinner where it lifts
        let fat = (0.35 + 2.6 * u).min(1.0) * (1.0 - 0.7 * u * u) * 1.2;
        let (nx, ny) = (-a.sin() * m.width * 0.5 * fat, a.cos() * m.width * 0.5 * fat);
        let v0 = m.row * 0.25 + 0.002;
        let now = [[p.0 + nx, p.1 + ny, u, v0], [p.0 - nx, p.1 - ny, u, v0 + 0.246]];
        for (j, corner) in now.iter().enumerate() {
            let twice = (i == 0 && j == 0) || (i == SEGS && j == 1);
            for _ in 0..=twice as u8 {
                v.extend(corner);
                v.extend(m.col);
                v.extend(m.mv);
            }
        }
        p = (p.0 + a.cos() * ds, p.1 + a.sin() * ds);
    }
}

/// all strokes and cloud streaks for a screen `wide` screen-heights across
fn paint(wide: f32) -> (Vec<f32>, i32, i32, i32, i32) {
    let mut r = Rng::new(4111);
    let sun = (SUN.0 * wide, SUN.1);
    let shift = (r.next() * 40.0, r.next() * 40.0);
    let mut v = Vec::new();
    // (count at 16:9, length, width, value spread, drift per second)
    let layers = [
        (130, 0.50, 0.095, 0.10, 0.0034),
        (340, 0.29, 0.047, 0.18, 0.0046),
        (520, 0.14, 0.023, 0.24, 0.0056),
        (240, 0.055, 0.008, 0.30, 0.0068),
    ];
    let mut big = 0;
    for (layer, &(n, len, width, spread, speed)) in layers.iter().enumerate() {
        let n = (n as f32 * wide / 1.78) as usize;
        let (x0, x1, y0, y1) = (-0.1, wide + 0.1, -0.06, 0.73);
        let cols = ((n as f32 * (x1 - x0) / (y1 - y0)).sqrt().ceil() as usize).max(1);
        let rows = n.div_ceil(cols);
        let mut cells: Vec<usize> = (0..cols * rows).collect();
        for i in (1..cells.len()).rev() {
            cells.swap(i, (r.next() * (i + 1) as f32) as usize % (i + 1));
        }
        for c in cells {
            let at = (
                x0 + ((c % cols) as f32 + r.range(-0.2, 1.2)) / cols as f32 * (x1 - x0),
                y0 + ((c / cols) as f32 + r.range(-0.2, 1.2)) / rows as f32 * (y1 - y0),
            );
            let d = ((at.0 - sun.0) * 0.7).hypot(at.1 - sun.1);
            // light and dark run in bands round the sun
            let (dx, dy) = (at.0 - sun.0, (at.1 - sun.1) * 1.7);
            let (rad, ang) = (dx.hypot(dy), dy.atan2(dx));
            let clump = 0.65 * noise(rad * 9.0 + shift.0, ang * 2.3 + shift.1) + 0.35 * noise(at.0 * 8.0 + shift.1, at.1 * 8.0);
            let mut val = 0.12 + 0.54 * (-d * d / 0.55).exp() + (clump - 0.5) * 1.15 + r.range(-spread, spread);
            // heavier toward the upper corners
            val -= 0.20 * (((at.0 / wide - SUN.0).abs() * 2.0 - 0.45).max(0.0)) * (1.0 - at.1).max(0.0);
            if layer >= 2 && r.chance(0.06) {
                val += 0.35;
            }
            // the palest paint stays in the sun's glow
            let top = 0.66 + 0.30 * (1.0 - ((d - 0.2) / 0.3).clamp(0.0, 1.0));
            if val > top {
                val = top + (val - top) * 0.2 - r.range(0.0, 0.08);
            }
            let k = ramp(val);
            let mut len = len * r.range(0.5, 1.6);
            let mut width = width * r.range(0.7, 1.3);
            // dark paint goes on in long thin drags, not blots
            if val < 0.24 {
                len *= 1.5;
                width *= 0.55;
            }
            // flecks scatter freely, the rest follow the hand
            let turn = if layer == 3 { r.range(-0.35, 0.35) } else { r.range(-0.12, 0.12) };
            let back = if r.chance(0.3) { std::f32::consts::PI } else { 0.0 };
            if d < SUN.2 + 0.1 {
                len *= 0.8;
            }
            let a0 = flow(at, sun) + turn;
            let life = *r.pick(&[40.0, 48.0, 60.0, 72.0, 80.0]);
            let go = speed * r.range(0.6, 1.3);
            let m = Mark {
                at,
                len,
                width,
                bend: r.range(-0.35, 0.35),
                col: [k[0], k[1], k[2], if layer == 0 { 0.92 } else { r.range(0.75, 0.97) }],
                mv: [a0.cos() * go, a0.sin() * go, life, r.next()],
                row: (r.next() * 4.0).floor().min(3.0),
            };
            ribbon(&mut v, &m, |p| flow(p, sun) + turn + back);
        }
        // the first layer alone covers about as much as all the others
        if layer == 0 {
            big = (v.len() / F) as i32;
        }
    }
    let strokes = (v.len() / F) as i32;

    // soft cloud bars lying over the horizon, sliding
    let span = wide + 1.6;
    let groups = (7.0 * wide / 1.78) as usize + 2;
    for i in 0..groups {
        let gx = if i == 0 { sun.0 - 0.1 + 0.8 } else { (i as f32 + r.next()) / groups as f32 * span };
        let gy = if i == 0 { 0.565 } else { r.range(0.36, 0.63) };
        let speed = span / *r.pick(&[480.0, 600.0, 720.0]);
        let big = r.range(0.6, 1.25);
        for j in 0..5 {
            let len = r.range(0.22, 0.70) * big;
            let lit = j == 4;
            let y = gy + j as f32 * 0.013 * big + r.range(-0.006, 0.006);
            let col = if lit { [0.98, 0.27, 0.22, 0.60] } else { [0.19, 0.012, 0.085, r.range(0.40, 0.75)] };
            let m = Mark {
                at: (0.0, if lit { gy + 0.062 * big } else { y }),
                len: len * if lit { 0.7 } else { 1.0 },
                width: if lit { 0.010 } else { r.range(0.022, 0.044) * big },
                bend: r.range(-0.05, 0.05),
                col,
                mv: [speed, 0.0, gx + r.range(-0.14, 0.14), 0.0],
                row: (r.next() * 4.0).floor().min(3.0),
            };
            ribbon(&mut v, &m, |_| 0.0);
        }
    }
    let clouds = (v.len() / F) as i32 - strokes;
    whale(&mut v, &mut r);
    let all = (v.len() / F) as i32;
    (v, big, strokes, clouds, all - strokes - clouds)
}

/// The sky whale in its own space: length 1, head toward +x, y down. Each stroke also gets
/// where it comes from and how late it arrives.
fn whale(v: &mut Vec<f32>, r: &mut Rng) {
    // back and belly lines from tail stock to snout
    let line = |pts: &[(f32, f32)], x: f32| {
        let i = pts.iter().position(|p| p.0 >= x).unwrap_or(pts.len() - 1).max(1);
        let (a, b) = (pts[i - 1], pts[i]);
        a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
    };
    let back: &[(f32, f32)] = &[(-0.40, -0.012), (-0.22, -0.055), (0.0, -0.115), (0.22, -0.130), (0.38, -0.100), (0.50, -0.020)];
    let belly: &[(f32, f32)] = &[(-0.40, 0.018), (-0.22, 0.045), (0.0, 0.110), (0.22, 0.135), (0.38, 0.095), (0.50, 0.012)];
    let mut dab = |v: &mut Vec<f32>, at: (f32, f32), len: f32, width: f32, ang: f32, bend: f32, col: [f32; 4]| {
        let (dir, far) = (r.range(0.0, std::f32::consts::TAU), r.range(0.15, 0.55));
        let m = Mark {
            at,
            len,
            width,
            bend,
            col,
            mv: [dir.cos() * far * 1.6, dir.sin() * far * 0.6, r.next(), 0.0],
            row: (r.next() * 4.0).floor().min(3.0),
        };
        ribbon(v, &m, |_| ang);
    };
    let mut q = Rng::new(877);
    // body
    for i in 0..300 {
        let x = -0.39 + 0.87 * (i as f32 + q.next()) / 300.0;
        let k = q.next();
        let (top, low) = (line(back, x), line(belly, x));
        let y = top + (low - top) * k;
        let ang = (line(back, x + 0.04) + line(belly, x + 0.04) - line(back, x - 0.04) - line(belly, x - 0.04)) * 0.5;
        let ang = (ang / 0.08).atan() + (k - 0.5) * -((x - 0.1) * 0.9);
        let tone = q.range(-0.03, 0.03);
        let col = if k > 0.74 { [0.86 + tone, 0.27 + tone, 0.33, 0.72] } else if k > 0.55 { [0.42 + tone, 0.05, 0.19, 0.78] } else { [0.19 + tone, 0.015, 0.11 + tone, 0.82] };
        dab(v, (x, y), q.range(0.07, 0.17), q.range(0.020, 0.038), ang, q.range(-0.2, 0.2), col);
    }
    // lit edge of the back, throat grooves and mouth
    for i in 0..16 {
        let x = -0.36 + 0.82 * i as f32 / 16.0;
        let ang = ((line(back, x + 0.08) - line(back, x)) / 0.08).atan();
        dab(v, (x + 0.03, line(back, x + 0.03) - 0.002), 0.10, 0.010, ang, 0.0, [1.0, 0.45, 0.45, 0.24]);
    }
    for j in 0..5 {
        let y = 0.050 + j as f32 * 0.018;
        dab(v, (0.24 - j as f32 * 0.02, y), 0.34 - j as f32 * 0.03, 0.007, -0.10 - j as f32 * 0.012, 0.25, [0.30, 0.02, 0.14, 0.9]);
    }
    dab(v, (0.375, 0.030), 0.24, 0.011, -0.05, -0.55, [0.08, 0.0, 0.06, 0.95]);
    // long flipper
    for i in 0..34 {
        let u = i as f32 / 34.0;
        let at = (0.17 - 0.28 * u + q.range(-0.02, 0.02) * (1.0 - u), 0.085 + 0.20 * u - 0.05 * u * u + q.range(-0.02, 0.02) * (1.0 - u));
        let col = if u < 0.12 || i % 11 == 10 { [0.45, 0.06, 0.20, 0.85] } else { [0.22, 0.02, 0.13, 0.88] };
        dab(v, at, 0.09, 0.034 * (1.0 - u * 0.8), 2.45 + 0.35 * u, 0.2, col);
    }
    // flukes
    for i in 0..56 {
        let up = if i % 2 == 0 { -1.0 } else { 1.0 };
        let u = (i / 2) as f32 / 28.0;
        let at = (-0.40 - 0.17 * u + q.range(-0.015, 0.015), 0.003 + up * (0.115 * u.powf(0.8)) + q.range(-0.012, 0.012));
        let col = [0.18, 0.015, 0.11, 0.88];
        dab(v, at, 0.085, 0.040 * (1.0 - u * 0.75), std::f32::consts::PI - up * (0.45 + 0.35 * u), up * 0.3, col);
    }
    // loose flecks trailing behind
    for _ in 0..50 {
        let u = q.next();
        let at = (-0.45 - 0.45 * u, q.range(-0.11, 0.11) * (0.4 + u));
        dab(v, at, q.range(0.02, 0.07), 0.007, q.range(-0.2, 0.2), q.range(-0.5, 0.5), [0.95, 0.30, 0.30, 0.6 * (1.0 - u)]);
    }
}

/// where the whale is and how gathered: once every 6 minutes, 20 s to form, 24 s to dissolve
fn pass(t: f32, wide: f32) -> Option<(f32, f32, f32, f32)> {
    let lap = (t / 360.0) as u32; // 6 min, divides the 4 h wrap
    let ph = t - lap as f32 * 360.0 - 24.0;
    if !(0.0..80.0).contains(&ph) {
        return None;
    }
    let ease = |a: f32, b: f32| {
        let k = ((ph - a) / (b - a)).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    let gathered = ease(0.0, 20.0) * (1.0 - ease(56.0, 80.0));
    let dir = if lap % 2 == 0 { -1.0 } else { 1.0 };
    let x = wide * (0.40 - dir * 0.14) + dir * ph / 80.0 * wide * 0.28;
    let y = 0.25 - 0.05 * ph / 80.0 + 0.012 * (ph * 0.21).sin();
    Some((x, y, dir * 0.60, gathered * 0.92))
}

impl Gpu {
    fn new(g: &Context) -> Gpu {
        let full = include_str!("full.vert");
        unsafe {
            let brush = g.create_texture().expect("gl texture");
            g.bind_texture(glow::TEXTURE_2D, Some(brush));
            g.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                512,
                512,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&brush_texture())),
            );
            g.generate_mipmap(glow::TEXTURE_2D);
            g.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
            g.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            let noise = g.create_texture().expect("gl texture");
            g.bind_texture(glow::TEXTURE_2D, Some(noise));
            g.tex_image_2d(glow::TEXTURE_2D, 0, glow::R16F as i32, 64, 64, 0, glow::RED, glow::FLOAT, glow::PixelUnpackData::Slice(Some(&lattice())));
            g.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            let vao = g.create_vertex_array().expect("vao");
            let buf = g.create_buffer().expect("vbo");
            g.bind_vertex_array(Some(vao));
            g.bind_buffer(glow::ARRAY_BUFFER, Some(buf));
            for i in 0..3 {
                g.enable_vertex_attrib_array(i);
                g.vertex_attrib_pointer_f32(i, 4, glow::FLOAT, false, F as i32 * 4, i as i32 * 16);
            }
            g.bind_vertex_array(None);
            let comp = program(g, full, include_str!("comp.frag"));
            g.use_program(Some(comp));
            g.uniform_1_i32(g.get_uniform_location(comp, "sky").as_ref(), 0);
            g.uniform_1_i32(g.get_uniform_location(comp, "brush").as_ref(), 1);
            g.uniform_1_i32(g.get_uniform_location(comp, "lattice").as_ref(), 2);
            Gpu {
                base: program(g, full, include_str!("base.frag")),
                stroke: program(g, include_str!("stroke.vert"), include_str!("stroke.frag")),
                comp,
                ember: program(g, include_str!("ember.vert"), include_str!("ember.frag")),
                empty: g.create_vertex_array().expect("vao"),
                brush,
                lattice: noise,
                vao,
                buf,
                big: 0,
                strokes: 0,
                clouds: 0,
                whale: 0,
                wide: 0.0,
            }
        }
    }
}

impl Part for Sky {
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, _c: &mut Cv, _env: &Env) {}
    fn backdrop(&mut self, g: &Context, env: &Env) -> bool {
        let gpu = self.gpu.get_or_insert_with(|| Gpu::new(g));
        let wide = env.w / env.h;
        let size = ((env.w * RES) as i32, (env.h * RES) as i32);
        if gpu.wide != wide {
            let (v, big, strokes, clouds, whales) = paint(wide);
            let bytes: Vec<u8> = v.iter().flat_map(|f| f.to_ne_bytes()).collect();
            unsafe {
                g.bind_buffer(glow::ARRAY_BUFFER, Some(gpu.buf));
                g.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
            }
            (gpu.big, gpu.strokes, gpu.clouds, gpu.whale, gpu.wide) = (big, strokes, clouds, whales, wide);
            self.held = -1;
        }
        if self.targets.is_none_or(|(_, w, h)| (w, h) != size) {
            if let Some((t, ..)) = self.targets.take() {
                t.into_iter().for_each(|t| t.delete(g));
            }
            self.targets = Some((std::array::from_fn(|_| Target::new(g, size.0, size.1)), size.0, size.1));
            self.held = -1;
        }
        let Some((targets, tw, th)) = self.targets else { return false };
        let sun = (SUN.0 * wide, SUN.1, SUN.2);
        let at = |p, name| unsafe { g.get_uniform_location(p, name) };
        unsafe {
            g.disable(glow::CULL_FACE);
            g.active_texture(glow::TEXTURE2);
            g.bind_texture(glow::TEXTURE_2D, Some(gpu.lattice));
            g.active_texture(glow::TEXTURE1);
            g.bind_texture(glow::TEXTURE_2D, Some(gpu.brush));
            g.active_texture(glow::TEXTURE0);
            g.bind_texture(glow::TEXTURE_2D, Some(gpu.brush));
            let strokes = |from: i32, n: i32, span: f32, soft: f32| {
                g.enable(glow::BLEND);
                g.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                g.use_program(Some(gpu.stroke));
                g.uniform_1_f32(at(gpu.stroke, "t").as_ref(), env.t);
                g.uniform_1_f32(at(gpu.stroke, "wide").as_ref(), wide);
                g.uniform_1_f32(at(gpu.stroke, "span").as_ref(), span);
                g.uniform_1_f32(at(gpu.stroke, "soft").as_ref(), soft);
                g.bind_vertex_array(Some(gpu.vao));
                g.draw_arrays(glow::TRIANGLE_STRIP, from, n);
            };
            let now = (env.t as f64 * 30.0) as i64;
            if now != self.held {
                // the paint only creeps, so half of it per step is enough; all of it at once
                // for the first picture and while the whale's strokes are flying
                let whale = pass(env.t, wide);
                let all = self.held < 0 || whale.is_some_and(|w| w.3 < 0.9);
                let (first, last) = (all || !self.half, all || self.half);
                self.held = now;
                self.half = !last;
                g.bind_framebuffer(glow::FRAMEBUFFER, Some(targets[1 - self.shown].fbo));
                g.viewport(0, 0, tw, th);
                // `comp.frag` reads the sky down to the shore only, mirrored in the lake included
                g.enable(glow::SCISSOR_TEST);
                g.scissor(0, (th as f32 * 0.29) as i32, tw, th);
                if first {
                    g.use_program(Some(gpu.base));
                    g.uniform_2_f32(at(gpu.base, "size").as_ref(), tw as f32, th as f32);
                    g.uniform_3_f32(at(gpu.base, "sun").as_ref(), sun.0, sun.1, sun.2);
                    g.bind_vertex_array(Some(gpu.empty));
                    g.draw_arrays(glow::TRIANGLES, 0, 3);
                    strokes(0, gpu.big, 0.0, 0.0);
                }
                if last {
                    strokes(gpu.big, gpu.strokes - gpu.big, 0.0, 0.0);
                    if let Some(w) = whale {
                        g.uniform_4_f32(at(gpu.stroke, "whale").as_ref(), w.0, w.1, w.2, w.3);
                        g.uniform_1_f32(at(gpu.stroke, "span").as_ref(), -1.0);
                        g.draw_arrays(glow::TRIANGLE_STRIP, gpu.strokes + gpu.clouds, gpu.whale);
                    }
                    self.shown = 1 - self.shown;
                }
                g.disable(glow::SCISSOR_TEST);
                g.disable(glow::BLEND);
                g.bind_framebuffer(glow::FRAMEBUFFER, None);
            }
            g.viewport(0, 0, env.w as i32, env.h as i32);
            g.bind_texture(glow::TEXTURE_2D, Some(targets[self.shown].tex));
            g.use_program(Some(gpu.comp));
            g.uniform_2_f32(at(gpu.comp, "size").as_ref(), env.w, env.h);
            g.uniform_3_f32(at(gpu.comp, "sun").as_ref(), sun.0, sun.1, sun.2);
            g.uniform_1_f32(at(gpu.comp, "t").as_ref(), env.t);
            g.uniform_1_f32(at(gpu.comp, "k").as_ref(), lie());
            g.bind_vertex_array(Some(gpu.empty));
            g.draw_arrays(glow::TRIANGLES, 0, 3);
            g.bind_texture(glow::TEXTURE_2D, Some(gpu.brush));
            strokes(gpu.strokes, gpu.clouds, wide + 1.6, 1.0);
            g.use_program(Some(gpu.ember));
            g.uniform_1_f32(at(gpu.ember, "t").as_ref(), env.t);
            g.uniform_1_f32(at(gpu.ember, "wide").as_ref(), wide);
            g.uniform_1_f32(at(gpu.ember, "px").as_ref(), env.h);
            g.uniform_3_f32(at(gpu.ember, "sun").as_ref(), sun.0, sun.1, sun.2);
            g.bind_vertex_array(Some(gpu.empty));
            g.draw_arrays(glow::POINTS, 0, EMBERS);
            g.bind_vertex_array(None);
        }
        true
    }
}
