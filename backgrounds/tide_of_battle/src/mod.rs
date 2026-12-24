//! Tide of Battle: a host under great banners rows to a domed temple, painted in thick oil.
//!
//! Everything starts as an underpainting (shaders and pictures), then brush.rs paints it over
//! with thousands of strokes that follow the forms. What is still is painted once into
//! textures; a frame is that picture, the strokes that drift in sky and sea, the ships
//! and the waving banners.

mod brush;
mod fleet;
mod gfx;

use crate::api::gl::{Context, HasContext};
use crate::api::util::Cv;
use crate::api::{Config, Env, Part, Parts, World};
use brush::{Img, Layer, lay};
use gfx::{Prog, Tex};
use fleet::{BASE, Fit, WRECK};
use std::f32::consts::TAU;
use std::sync::Arc;
use std::thread::{JoinHandle, spawn};

const HOR: f32 = 0.60;
/// vertices sent at once while painting
const DESK: usize = 40_000;
/// the ship in front, in the fleet
const LEAD: usize = 10;
/// the fleet far to near: the two on the left overlap the other way round
const ORDER: [usize; 11] = [0, 1, 2, 3, 4, 5, 6, 7, 9, 8, 10];
/// ship pictures (paint, stroke direction) and where they go at 2560 x 1440 (x, y, w, h), which boat of the fleet, haze
type Ship = ([&'static [u8]; 2], [f32; 4], usize, f32);
const SHIPS: [Ship; 4] = [
    ([include_bytes!("../assets/right.png"), include_bytes!("../assets/right_flow.png")], [1071.0, 792.0, 563.0, 182.0], 7, 0.40),
    ([include_bytes!("../assets/left_far.png"), include_bytes!("../assets/left_far_flow.png")], [114.0, 736.0, 877.0, 255.0], 9, 0.30),
    ([include_bytes!("../assets/left_near.png"), include_bytes!("../assets/left_near_flow.png")], [-126.0, 801.0, 783.0, 274.0], 8, 0.12),
    ([include_bytes!("../assets/lead.png"), include_bytes!("../assets/lead_flow.png")], [512.0, 751.0, 1105.0, 412.0], LEAD, 0.0),
];

struct Gpu {
    stroke: Prog,
    cloth: Prog,
    sprite: Prog,
    screen: Prog,
    empty: glow::VertexArray,
    live: Strokes,
    /// where the drifting strokes end: sky, sea with glitter, then foam of each ship
    parts: Vec<i32>,
    noise: Tex,
    marks: Tex,
    back: Tex,
    shore: Tex,
    /// quads over the parts of `shore` that let nothing through (see `opaque`)
    hidden: Vec<f32>,
    flags: Tex,
    /// what the fire did to each banner, and where in the picture
    burnt: Tex,
    spots: Vec<(i32, i32)>,
    ships: Vec<Tex>,
    wreck: Tex,
}

struct Strokes {
    vao: glow::VertexArray,
    buf: glow::Buffer,
}
impl Strokes {
    fn new(g: &Context, v: &[f32]) -> Option<Strokes> {
        unsafe {
            let vao = g.create_vertex_array().ok()?;
            let buf = g.create_buffer().ok()?;
            g.bind_vertex_array(Some(vao));
            g.bind_buffer(glow::ARRAY_BUFFER, Some(buf));
            g.buffer_data_u8_slice(glow::ARRAY_BUFFER, v.align_to().1, glow::STATIC_DRAW);
            for i in 0..3 {
                g.enable_vertex_attrib_array(i);
                g.vertex_attrib_pointer_f32(i, 4, glow::FLOAT, false, brush::F as i32 * 4, i as i32 * 16);
            }
            Some(Strokes { vao, buf })
        }
    }
    fn delete(&self, g: &Context) {
        unsafe {
            g.delete_vertex_array(self.vao);
            g.delete_buffer(self.buf);
        }
    }
}

/// height across the cloud sweep: see under.frag
fn sweep(dx: f32, y: f32) -> f32 {
    (dx * 0.39).hypot(y - 0.78) + 0.050 * (dx * 3.6 + y * 1.6 + 0.6).sin()
}
/// the painter's hand in sky and sea
fn flow(x: f32, y: f32, sun: (f32, f32)) -> f32 {
    if y > HOR {
        // along the swell; the front waves as in crest() of under.frag
        let k = ((y - HOR) / 0.4).min(1.0);
        let i = (y - 0.888) / 0.044;
        let front = 0.029 * (x * 3.4 + i * 2.1).cos() + 0.036 * (x * 9.0 + i * 4.0).cos();
        return 0.30 * k * (x * 5.0 + y * 27.0).sin() * (1.0 - k) + front * 2.5 * k;
    }
    let at = |x: f32, y: f32| sweep(x - sun.0, y);
    let (gx, gy) = (at(x + 0.005, y) - at(x - 0.005, y), at(x, y + 0.005) - at(x, y - 0.005));
    gx.atan2(-gy) + (brush::noise(x * 3.0, y * 4.0) - 0.5) * 0.6
}

type Flow = Arc<dyn Fn(f32, f32) -> f32 + Send + Sync>;
/// how wet each layer is and its strokes, worked out on other threads
type Work = Vec<(f32, JoinHandle<Vec<f32>>)>;
fn work(img: impl Into<Arc<Img>>, layers: Vec<(f32, Layer)>, edges: bool, flow: Flow) -> Work {
    let img = img.into();
    let one = |(i, (wet, l)): (usize, (f32, Layer))| {
        let (img, flow) = (img.clone(), flow.clone());
        (wet, spawn(move || lay(&img, &l, 40 + i as u32, edges, &*flow)))
    };
    layers.into_iter().enumerate().map(one).collect()
}
/// the stroke directions stored in a picture
fn along(form: Img) -> Flow {
    Arc::new(move |x, y| {
        let c = form.at(x, y);
        (c[1] - 0.5).atan2(c[0] - 0.5)
    })
}
fn l(gap: f32, len: f32, width: f32, tone: f32, stop: f32, y: (f32, f32)) -> Layer {
    Layer { gap, len, width, tone, stop, fine: false, ink: false, part: |_, _| true, alpha: 1.0, drift: 0.0, lines: 0.0, y, lives: &[30.0, 36.0, 40.0, 48.0, 60.0] }
}
/// a picture's size in pixels and in units, and its strokes
type Painted = JoinHandle<((i32, i32), (f32, f32), Work)>;
fn paint_ship(k: usize) -> Painted {
    spawn(move || {
        let ([bytes, form], r, ..) = SHIPS[k];
        let mut img = Img::png(bytes, 1.0);
        img.unit = img.w as f32 * 0.325;
        let form = Img::png(form, img.unit);
        // a unit is the ship's height; strokes about the same size on every ship
        let k = (1105.0 / r[2]).sqrt();
        let size = (img.w as f32 / img.unit, img.h as f32 / img.unit);
        let all = (0.0, size.1);
        let layers = vec![
            (0.0, l(0.017 * k, 0.10 * k, 0.028 * k, 0.07, 0.20, all)),
            (0.0, l(0.0095 * k, 0.080 * k, 0.0130 * k, 0.12, 0.17, all)),
            (0.0, Layer { fine: true, ..l(0.0052 * k, 0.042 * k, 0.0068 * k, 0.07, 0.18, all) }),
            // loose dark brown contours, broken; men and spears need none
            (0.0, Layer { ink: true, alpha: 0.72, part: |x, y| y > 0.55 || !(0.25..2.10).contains(&x), ..l(0.0120 * k, 0.085, 0.0050, 0.0, 9.0, all) }),
        ];
        ((img.w, img.h), size, work(img, layers, false, along(form)))
    })
}
fn paint_temple() -> Painted {
    spawn(|| {
        // 1.5 pixels per pixel of a 1440 high screen
        let unit = 2160.0;
        let mut img = Img::png(include_bytes!("../assets/temple.png"), unit);
        grade(&mut img);
        let form = Img::png(include_bytes!("../assets/temple_flow.png"), unit);
        let all = (0.0, 0.595);
        let layers = vec![
            (0.0, l(0.0080, 0.050, 0.0125, 0.07, 0.20, all)),
            (0.0, l(0.0060, 0.044, 0.0100, 0.08, 0.14, all)),
            (0.0, Layer { fine: true, ..l(0.0032, 0.022, 0.0046, 0.05, 0.12, all) }),
            (0.0, Layer { ink: true, alpha: 0.42, ..l(0.0052, 0.034, 0.0022, 0.0, 9.0, all) }),
        ];
        ((img.w, img.h), (img.w as f32 / unit, img.h as f32 / unit), work(img, layers, true, along(form)))
    })
}
/// The strokes that drift: sky, sea with glitter, then the foam of each ship; and where each ends.
fn live(scene: Arc<Img>, wide: f32, fit: Fit, hand: Flow) -> (Vec<f32>, Vec<i32>) {
    let job = |img: &Arc<Img>, l: Layer, seed: u32, flow: &Flow| {
        let (img, flow) = (img.clone(), flow.clone());
        spawn(move || lay(&img, &l, seed, false, &*flow))
    };
    let mut groups = vec![vec![job(&scene, Layer { drift: 0.0030, alpha: 0.70, ..l(0.0350, 0.130, 0.0440, 0.07, 0.9, (-0.03, 0.60)) }, 7, &hand)]];
    let strokes = job(&scene, Layer { lines: 0.03, drift: 0.0024, alpha: 0.94, ..l(0.0180, 0.130, 0.0135, 0.20, 0.35, (HOR + 0.008, 1.02)) }, 8, &hand);
    // glitter on the light's path, then foam sliding back along each hull
    const SHORT: &[f32] = &[3.0, 4.0, 5.0, 6.0];
    let path = mask(wide, |x, y| {
        let k = (y - HOR) / 0.4;
        let d = (x - fit.temple * wide) / (0.05 + 0.11 * k);
        (k > 0.03 && (-d * d).exp() > 0.25 + 0.6 * brush::noise(x * 9.0, y * 40.0)).then_some([1.0, 0.93, 0.66])
    });
    groups.push(vec![strokes, job(&Arc::new(path), Layer { drift: 0.0015, lives: SHORT, ..l(0.0175, 0.048, 0.0085, 0.10, 9.0, (HOR, 1.0)) }, 9, &hand)]);
    let hull: Flow = Arc::new(|x, y| std::f32::consts::PI + 0.12 * (x * 31.0 + y * 50.0).sin());
    for (_, r, boat, _) in SHIPS {
        let (x, _, sw, _) = place(r, boat, fit, wide, 1.0);
        let line = (r[1] + r[3] * waterline(boat)) / 1440.0;
        let k = r[2] / 1105.0 * fit.ship_k;
        let foam = mask(wide, |px, y| {
            let u = (px - x) / sw; // 0 stern .. 1 bow
            let bow = (-((u - 0.905) / 0.035).powi(2)).exp();
            // piles up at the stem, then peels off and spreads back, a thin wake behind
            let up = 0.0025 + 0.016 * bow;
            let down = 0.004 + 0.020 * ((u - 0.95) / 0.11).min(0.0).exp();
            let broken = 0.50 - 0.22 * ((u - 0.55) / 0.35).clamp(0.0, 1.0);
            let d = (y - line) / k;
            let on = (0.05..0.95).contains(&u) && d > -up && d < down && brush::noise(px * 24.0 / k, y * 75.0 / k) > broken;
            // cream where the sun gets it, blue-green in the shade under it
            on.then_some(if d < 0.35 * down + 0.4 * (brush::noise(px * 40.0, y * 90.0) - 0.5) * down { [0.97, 0.92, 0.80] } else { [0.50, 0.74, 0.75] })
        });
        let strokes = job(&Arc::new(foam), Layer { drift: 0.011 * k, alpha: 0.9, lives: SHORT, ..l(0.0060, 0.040 * k, 0.0110 * k, 0.07, 9.0, (HOR, 1.0)) }, 11, &hull);
        let wake = mask(wide, |px, y| {
            let u = (x + sw * 0.06 - px) / sw; // 0 at the stern, along the wake
            let d = ((y - line) / k).abs() - 0.001 - u * 0.05;
            ((0.0..0.20).contains(&u) && d.abs() < 0.0022 && brush::noise(px * 30.0, y * 90.0) > 0.35 + u).then_some([0.72, 0.85, 0.82])
        });
        groups.push(vec![strokes, job(&Arc::new(wake), Layer { drift: 0.011 * k, alpha: 0.8, lives: SHORT, ..l(0.0050, 0.040 * k, 0.0048 * k, 0.07, 9.0, (HOR, 1.0)) }, 12, &hull)]);
    }
    let (mut v, mut parts) = (vec![], vec![]);
    for group in groups {
        for strokes in group {
            v.extend(strokes.join().expect("strokes"));
        }
        parts.push((v.len() / brush::F) as i32);
    }
    (v, parts)
}

fn build(g: &Context, w: i32, h: i32, fit: Fit, fleet: &[fleet::Boat]) -> Option<Gpu> {
    let (temple_job, ship_jobs) = (paint_temple(), [0, 1, 2, 3].map(paint_ship));
    let quad = include_str!("quad.vert");
    let noise_p = Prog::new(g, quad, include_str!("noise.frag"), &[])?;
    let under_p = Prog::new(g, quad, include_str!("under.frag"), &["size", "tx"])?;
    let shore_p = Prog::new(g, quad, include_str!("shore.frag"), &["size", "aspect", "tx"])?;
    let flag_p = Prog::new(g, quad, include_str!("flag.frag"), &[])?;
    let wreck_p = Prog::new(g, quad, include_str!("wreck.frag"), &[])?;
    let burnt_p = Prog::new(g, quad, include_str!("burnt.frag"), &["spot", "size", "phase", "design", "big"])?;
    let stroke = Prog::new(g, include_str!("stroke.vert"), include_str!("stroke.frag"), &["dim", "t", "flip", "wet"])?;
    let cloth = Prog::new(g, include_str!("cloth.vert"), include_str!("cloth.frag"), &["res", "t", "amp", "sunx", "b"])?;
    let sprite = Prog::new(g, include_str!("sprite.vert"), include_str!("sprite.frag"), &["res", "t", "q"])?;
    let screen = Prog::new(g, quad, include_str!("screen.frag"), &["res"])?;
    let wide = w as f32 / h as f32;
    let sun = (fit.temple * wide - 0.10, 0.20);
    let hand: Flow = Arc::new(move |x, y| flow(x, y, sun));
    unsafe {
        let empty = g.create_vertex_array().ok()?;
        g.disable(glow::BLEND);
        g.disable(glow::CULL_FACE);
        g.disable(glow::SCISSOR_TEST);
        let marks = Tex::blank(g, 512, 512, glow::CLAMP_TO_EDGE, true)?;
        let px = brush::marks();
        g.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, 512, 512, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&px)));
        marks.mip(g);
        g.active_texture(glow::TEXTURE2);
        g.bind_texture(glow::TEXTURE_2D, Some(marks.id));
        let noise = Tex::blank(g, 512, 512, glow::REPEAT, true)?;
        let fill = |p: &Prog| {
            g.bind_vertex_array(Some(empty));
            g.use_program(Some(p.p));
            g.draw_arrays(glow::TRIANGLES, 0, 3);
        };
        noise.paint(g, || fill(&noise_p))?;
        noise.mip(g);
        g.active_texture(glow::TEXTURE0);
        g.bind_texture(glow::TEXTURE_2D, Some(noise.id));

        // the burns, banner after banner in rows
        let banners: Vec<_> = ORDER.iter().flat_map(|&i| &fleet[i].banners).collect();
        let size = |n: &fleet::Banner| ((n.w * 1.04 * h as f32).ceil() as i32, (n.h * h as f32).ceil() as i32);
        let room = banners.iter().map(|n| size(n).0).max()? * 3 / 2;
        let (mut x, mut y, mut row, mut spots) = (0, 0, 0, vec![]);
        for n in &banners {
            let (sw, sh) = size(n);
            if x + sw > room {
                (x, y, row) = (0, y + row, 0);
            }
            spots.push((x, y));
            (x, row) = (x + sw, row.max(sh));
        }
        let burnt = Tex::blank(g, room, y + row, glow::CLAMP_TO_EDGE, false)?;
        burnt.paint(g, || {
            for (n, &(x, y)) in banners.iter().zip(&spots) {
                let (sw, sh) = size(n);
                g.viewport(x, y, sw, sh);
                g.use_program(Some(burnt_p.p));
                burnt_p.f(g, "spot", &[x as f32, y as f32]);
                burnt_p.f(g, "size", &[n.w * 1.04 * h as f32, n.h * h as f32]);
                burnt_p.f(g, "phase", &[n.phase]);
                burnt_p.f(g, "design", &[n.design]);
                burnt_p.f(g, "big", &[if n.h > 0.10 { 1.0 } else { 0.0 }]);
                fill(&burnt_p);
            }
        })?;

        // an underpainting made by a shader, read back
        let under = |p: &Prog, w: i32, h: i32, unit: f32| -> Option<Img> {
            let tex = Tex::blank(g, w, h, glow::CLAMP_TO_EDGE, false)?;
            let mut px = vec![0u8; (w * h * 4) as usize];
            tex.paint(g, || {
                g.use_program(Some(p.p));
                p.f(g, "size", &[w as f32, h as f32]);
                p.f(g, "aspect", &[wide]);
                p.f(g, "tx", &[fit.temple]);
                fill(p);
                g.read_pixels(0, 0, w, h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
            })?;
            g.delete_texture(tex.id);
            // the shaders write premultiplied colour
            for c in px.chunks_exact_mut(4).filter(|c| c[3] > 0) {
                for i in 0..3 {
                    c[i] = (c[i] as u32 * 255 / c[3] as u32).min(255) as u8;
                }
            }
            Some(Img { w, h, px, unit })
        };
        let desk = Strokes::new(g, &vec![0.0; DESK * brush::F])?;
        // paint strokes into `to`, `dim` units large, on a smooth `wash` if given
        let paint = |to: &Tex, dim: (f32, f32), wash: Option<&Prog>, work: Work| {
            to.paint(g, || {
                if let Some(p) = wash {
                    p.f(g, "size", &[to.w as f32, to.h as f32]);
                    fill(p);
                } else {
                    g.clear_color(0.0, 0.0, 0.0, 0.0);
                    g.clear(glow::COLOR_BUFFER_BIT);
                }
                g.enable(glow::BLEND);
                g.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                g.bind_vertex_array(Some(desk.vao));
                g.bind_buffer(glow::ARRAY_BUFFER, Some(desk.buf));
                g.use_program(Some(stroke.p));
                stroke.f(g, "dim", &[dim.0, dim.1]);
                stroke.f(g, "flip", &[1.0]);
                for (wet, strokes) in work {
                    stroke.f(g, "wet", &[wet]);
                    let v = strokes.join().expect("strokes");
                    let n = v.len() / brush::F;
                    // pieces share two vertices, so the strip goes on
                    for from in (0..n.saturating_sub(2)).step_by(DESK - 2) {
                        let part = &v[from * brush::F..(from + DESK).min(n) * brush::F];
                        g.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, part.align_to().1);
                        g.draw_arrays(glow::TRIANGLE_STRIP, 0, (part.len() / brush::F) as i32);
                        g.finish(); // else the driver keeps a copy of every piece
                    }
                }
                g.disable(glow::BLEND);
            })
        };
        // sky and sea; the strokes that drift over them
        let scene = under(&under_p, (900.0 * wide) as i32, 900, 900.0)?;
        let (sky, sea) = ((-0.03, 0.62), (HOR + 0.004, 1.02));
        let back_job = vec![
                (1.0, Layer { alpha: 0.75, ..l(0.030, 0.17, 0.070, 0.07, 0.9, sky) }),
                (1.0, Layer { alpha: 0.70, ..l(0.022, 0.10, 0.042, 0.09, 0.9, sky) }),
                // short dabs with a raised edge, in nearly the same tone
                (0.45, Layer { alpha: 0.85, ..l(0.0240, 0.125, 0.0390, 0.06, 0.9, sky) }),
                (0.0, l(0.030, 0.20, 0.060, 0.10, 0.6, (HOR, 1.02))),
                (0.0, Layer { lines: 0.03, ..l(0.0135, 0.150, 0.0145, 0.17, 0.4, sea) }),
        ];
        // hills and host
        let img = under(&shore_p, (900.0 * wide) as i32, 540, 900.0)?;
        let all = (0.0, 0.60);
        let shore_job = vec![
                (0.0, l(0.012, 0.06, 0.026, 0.05, 0.25, all)),
                (1.0, Layer { alpha: 0.9, ..l(0.011, 0.07, 0.030, 0.08, 0.30, all) }),
                (0.35, Layer { alpha: 0.9, ..l(0.0135, 0.080, 0.0210, 0.11, 0.22, all) }),
                (0.0, Layer { ink: true, alpha: 0.28, ..l(0.0100, 0.070, 0.0036, 0.0, 9.0, (0.0, 0.52)) }),
                (0.6, Layer { fine: true, ..l(0.0036, 0.020, 0.0050, 0.10, 0.14, (0.48, 0.60)) }),
        ];
        let shore_job = work(img, shore_job, true, Arc::new(|x, y| 0.55 * (x * 5.0 + y * 9.0).sin() + 0.2));
        // banners: 2 x 4 cells, a unit is the height of a cell
        let img = under(&flag_p, 1024, 1280, 320.0)?;
        let all = (0.0, 4.0);
        let flags_job = vec![
                (0.0, l(0.036, 0.34, 0.070, 0.07, 0.25, all)),
                (0.0, l(0.028, 0.28, 0.042, 0.10, 0.20, all)),
                (0.0, Layer { fine: true, ..l(0.012, 0.09, 0.016, 0.07, 0.16, all) }),
                (0.0, Layer { fine: true, ..l(0.0055, 0.045, 0.0080, 0.05, 0.12, all) }),
                (0.0, Layer { ink: true, alpha: 0.70, ..l(0.018, 0.10, 0.0080, 0.0, 9.0, all) }),
        ];
        let flags_job = work(img, flags_job, true, Arc::new(|x, y| 0.35 * (x * 3.7 + y * 2.0).sin() + 0.15));
        // wreckage: 2 x 3 cells
        let img = under(&wreck_p, 1280, 1200, 400.0)?;
        let all = (0.0, 3.0);
        let wreck_job = vec![
                (0.0, l(0.026, 0.16, 0.042, 0.08, 0.22, all)),
                (0.0, l(0.018, 0.15, 0.028, 0.10, 0.17, all)),
                (0.0, Layer { fine: true, ..l(0.0095, 0.07, 0.0120, 0.07, 0.16, all) }),
                (0.0, Layer { ink: true, alpha: 0.75, ..l(0.016, 0.12, 0.0085, 0.0, 9.0, all) }),
        ];
        let wreck_job = work(img, wreck_job, true, Arc::new(|x, y| 0.10 * (x * 7.0 + y * 5.0).sin() - 0.05));
        let scene = Arc::new(scene);
        let live_job = {
            let (scene, hand) = (scene.clone(), hand.clone());
            spawn(move || live(scene, wide, fit, hand))
        };

        let back = Tex::blank(g, w, h, glow::CLAMP_TO_EDGE, false)?;
        paint(&back, (wide, 1.0), Some(&under_p), work(scene, back_job, false, hand))?;
        // hills, host and temple: one still picture
        let shore = Tex::blank(g, w, (h as f32 * 0.62) as i32, glow::CLAMP_TO_EDGE, false)?;
        paint(&shore, (wide, 0.62), None, shore_job)?;
        let ((tw, th), size, job) = temple_job.join().ok()?;
        let temple = Tex::blank(g, tw, th, glow::CLAMP_TO_EDGE, true)?;
        paint(&temple, size, None, job)?;
        temple.mip(g);
        shore.paint(g, || {
            g.enable(glow::BLEND);
            g.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            g.active_texture(glow::TEXTURE1);
            g.bind_texture(glow::TEXTURE_2D, Some(temple.id));
            g.bind_vertex_array(Some(empty));
            g.use_program(Some(sprite.p));
            // in a texture row 0 is the top: draw upside down
            let (sw, sh) = (shore.w as f32, shore.h as f32);
            let y = |v: f32| sh - v / 0.62 * sh;
            let k = fit.temple_k;
            let (ox, oy) = (fit.temple * wide + (1692.0 - 2035.0) / 1440.0 * k, 21.0 / 1440.0 * k + BASE * (1.0 - k));
            sprite.f(g, "res", &[sw, sh]);
            let mut q = Quads::new();
            q.picture([ox / wide * sw, y(oy), (ox + size.0 * k) / wide * sw, y(oy + size.1 * k)], 0.0, 0.0);
            sprite.list(g, "q", &q.list);
            g.draw_arrays(glow::TRIANGLES, 0, 6);
            g.disable(glow::BLEND);
        })?;
        g.delete_texture(temple.id);
        let mut px = vec![0u8; (shore.w * shore.h * 4) as usize];
        shore.paint(g, || g.read_pixels(0, 0, shore.w, shore.h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px))))?;
        let mut hidden = Quads::new();
        for r in opaque(&px, shore.w as usize, shore.h as usize, h as f32 * 0.62) {
            hidden.picture(r, 0.0, 0.0);
        }
        let hidden = hidden.list;

        let flags = Tex::blank(g, 1536, 1920, glow::CLAMP_TO_EDGE, true)?;
        paint(&flags, (3.2, 4.0), None, flags_job)?;
        flags.mip(g);

        let wreck = Tex::blank(g, 1280, 1200, glow::CLAMP_TO_EDGE, true)?;
        paint(&wreck, (3.2, 3.0), None, wreck_job)?;
        wreck.mip(g);

        let mut ships = vec![];
        for job in ship_jobs {
            let ((w, h), size, job) = job.join().ok()?;
            let tex = Tex::blank(g, w, h, glow::CLAMP_TO_EDGE, true)?;
            paint(&tex, size, None, job)?;
            ships.push(tex.mip(g));
        }
        let (v, parts) = live_job.join().ok()?;
        let live = Strokes::new(g, &v)?;
        desk.delete(g);
        for p in [noise_p, under_p, shore_p, flag_p, wreck_p, burnt_p] {
            g.delete_program(p.p);
        }
        Some(Gpu { stroke, cloth, sprite, screen, empty, live, parts, noise, marks, back, shore, hidden, flags, burnt, spots, ships, wreck })
    }
}

/// side of the blocks of `opaque`, px
const BLOCK: usize = 16;
/// The parts of a `w` x `th` picture, drawn over the top `sh` px of a `w` px wide screen, that
/// are fully opaque: rows of whole blocks as rects in px, y down. Two texels of margin, as
/// the picture is stretched by up to a pixel.
fn opaque(px: &[u8], w: usize, th: usize, sh: f32) -> Vec<[f32; 4]> {
    let texel = |y: usize| (y as f32 * th as f32 / sh) as usize;
    let full = |x: usize, y: usize| {
        let (x1, y1) = ((x + BLOCK + 2).min(w), texel(y + BLOCK) + 3);
        y1 <= th && (texel(y).saturating_sub(2)..y1).all(|j| (x.saturating_sub(2)..x1).all(|i| px[(j * w + i) * 4 + 3] == 255))
    };
    let mut out: Vec<[f32; 4]> = vec![];
    for y in (0..).step_by(BLOCK).take_while(|&y| (y + BLOCK) as f32 <= sh) {
        for x in (0..w / BLOCK).map(|i| i * BLOCK).filter(|&x| full(x, y)) {
            let (x0, y0, x1, y1) = (x as f32, y as f32, (x + BLOCK) as f32, (y + BLOCK) as f32);
            match out.last_mut() {
                Some(r) if r[1] == y0 && r[2] == x0 => r[2] = x1,
                _ => out.push([x0, y0, x1, y1]),
            }
        }
    }
    out
}

/// of a ship's picture, fraction of its height
fn waterline(boat: usize) -> f32 {
    if boat == LEAD { 0.913 } else { 0.90 }
}
/// a ship's x, y, width and height on a screen of w x h
fn place(r: [f32; 4], boat: usize, fit: Fit, w: f32, h: f32) -> (f32, f32, f32, f32) {
    let k = fit.ship_k;
    let (sw, sh) = (r[2] / 1440.0 * h * k, r[3] / 1440.0 * h * k);
    let x = (r[0] + r[2] * 0.5) / 2560.0;
    let x = if boat == LEAD { fit.lead_x(x) } else { x };
    // smaller ships keep their waterline
    (x * w - sw * 0.5, r[1] / 1440.0 * h + r[3] / 1440.0 * h * waterline(boat) * (1.0 - k), sw, sh)
}

/// a picture of loose colour, empty where `on` gives none, for strokes that lie only there
fn mask(wide: f32, on: impl Fn(f32, f32) -> Option<[f32; 3]>) -> Img {
    let unit = 720.0;
    let (w, h) = ((wide * unit) as i32, unit as i32);
    let px = (0..w * h)
        .flat_map(|i| match on((i % w) as f32 / unit, (i / w) as f32 / unit) {
            Some([r, g, b]) => [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, 255],
            None => [0; 4],
        })
        .collect();
    Img { w, h, px, unit }
}

/// stronger light and shadow, warm and blue-violet
fn grade(img: &mut Img) {
    for c in img.px.chunks_exact_mut(4) {
        let v: [f32; 3] = std::array::from_fn(|i| c[i] as f32 / 255.0);
        let l = v[0] * 0.3 + v[1] * 0.6 + v[2] * 0.1;
        let (dark, light) = ((1.0 - l * 2.6).clamp(0.0, 1.0), ((l - 0.35) * 1.6).clamp(0.0, 1.0));
        let tint = [0.07 * dark + 0.12 * light, 0.05 * dark + 0.07 * light, 0.21 * dark - 0.02 * light];
        for i in 0..3 {
            c[i] = ((l + (v[i] - l) * 1.2 + (l - 0.62) * 0.30 + tint[i]).clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
}

/// as many as cloth.vert has room for, and vertices of one: pole and grid
const BANNERS: usize = 22;
const CLOTH: i32 = 6 + 48 * 10 * 6;
/// one draw call: strokes (from, to, wetness), quads of the frame's list with a picture, banners
enum Run {
    Strokes(i32, i32, f32),
    Quads(Tex, i32, i32),
    Cloth(i32, i32),
}
/// the quads of a frame, as sprite.vert reads them (room for 64)
struct Quads {
    list: Vec<f32>,
    drawn: i32,
}
impl Quads {
    fn new() -> Quads {
        Quads { list: Vec::with_capacity(64 * 12), drawn: 0 }
    }
    fn add(&mut self, rect: [f32; 4], look: [f32; 4], cell: [f32; 4]) {
        self.list.extend(rect.into_iter().chain(look).chain(cell));
    }
    fn picture(&mut self, rect: [f32; 4], tilt: f32, haze: f32) {
        self.add(rect, [0.0, tilt, haze, 0.0], [0.0, 0.0, 0.0, 1.0]);
    }
    fn light(&mut self, rect: [f32; 4], power: f32) {
        self.add(rect, [2.0, 0.0, 0.0, power], [0.0, 0.0, 0.0, 1.0]);
    }
    /// what was added since the last run
    fn run(&mut self, tex: Tex) -> Run {
        let (from, to) = (self.drawn, (self.list.len() / 12) as i32);
        self.drawn = to;
        Run::Quads(tex, from, to)
    }
}

struct Sea {
    gpu: Option<Gpu>,
    failed: bool,
    size: (i32, i32),
    /// as listed, and as arranged for this screen
    all: Vec<fleet::Boat>,
    fleet: Vec<fleet::Boat>,
}

impl Sea {
    fn draw_gl(&self, g: &Context, env: &Env) {
        let Some(gpu) = self.gpu.as_ref() else { return };
        let (w, h, t) = (env.w, env.h, env.t);
        let wide = w / h;
        let fit = Fit::new(wide);
        // env.wind only changes how far the cloth swings: its speed stays steady
        let amp = 0.055 + env.wind * 0.12;
        // first the lists of all quads and banners of the frame, `runs` says in which order
        let (mut quads, mut cloth, mut runs) = (Quads::new(), Vec::with_capacity(BANNERS * 12), Vec::with_capacity(24));
        let breath = |k: f32, p: f32| 0.5 + 0.5 * (t * TAU * k / 14400.0 + p).sin();
        // fire: two uneven beats
        let fire = |p: f32| 0.55 * breath(7300.0, p) + 0.45 * breath(17100.0, p * 2.3);
        let glow = |q: &mut Quads, x: f32, y: f32, rx: f32, ry: f32, power: f32| q.light([x * w - rx * h, (y - ry) * h, x * w + rx * h, (y + ry) * h], power);

        runs.push(Run::Strokes(0, gpu.parts[0], 0.45));
        quads.picture([0.0, 0.0, w, h * 0.62], 0.0, 0.0);
        // the light in the temple and on the water breathes
        let k = fit.temple_k;
        let up = |y: f32| y * k + BASE * (1.0 - k);
        glow(&mut quads, fit.temple, up(0.34), 0.24 * k, 0.30 * k, 0.10 + 0.13 * breath(2100.0, 0.0));
        glow(&mut quads, fit.temple, up(0.45), 0.055 * k, 0.12 * k, 0.05 + 0.20 * fire(0.0));
        let bowls = [(-57.0, 711.0, 0.030), (57.0, 711.0, 0.030), (-232.0, 826.0, 0.018), (233.0, 826.0, 0.018), (-133.0, 699.0, 0.016), (134.0, 699.0, 0.016)];
        for (i, (dx, y, r)) in bowls.into_iter().enumerate() {
            let r = r * k;
            glow(&mut quads, fit.temple + dx / 1440.0 / wide * k, up(y / 1440.0), r, r * 1.3, 0.25 + 0.75 * fire(i as f32 * 1.7 + 0.8));
        }
        runs.push(quads.run(gpu.shore));
        runs.push(Run::Strokes(gpu.parts[0], gpu.parts[1], 0.0));
        glow(&mut quads, fit.temple, 0.74, 0.13, 0.20, 0.05 + 0.10 * breath(2100.0, -0.8));
        runs.push(quads.run(gpu.shore));

        let mut hung = 0;
        for i in ORDER {
            let boat = &self.fleet[i];
            let swell = (t * TAU * boat.rate / 14400.0 + boat.phase).sin();
            let len = boat.len * h;
            let bob = swell * len * 0.006;
            let tilt = (t * TAU * boat.rate / 14400.0 + boat.phase + 1.3).sin() * len * 0.010;
            let (cx, wl) = (boat.x * w, boat.y * h + bob);
            let ship = SHIPS.iter().position(|s| s.2 == i);
            let mut foot = wl - len * 0.03;
            if let (Some(k), true) = (ship, fit.ship_k < 1.0) {
                // a smaller ship no longer hides poles that go down to the boat's own line
                let (_, y, _, sh) = place(SHIPS[k].1, i, fit, w, h);
                foot = foot.min(y + sh * (waterline(i) - 0.10) + bob);
            }
            for n in &boat.banners {
                let (x, top) = (cx + n.dx * h + swell * len * 0.002, n.top * h + bob);
                let pole = (n.w * h * 0.030).max(3.0);
                let (sx, sy) = gpu.spots[cloth.len() / 12];
                cloth.extend([x, top, n.w * 1.04 * h, n.h * h, n.phase, n.rate, n.design, boat.haze, pole, foot, sx as f32, sy as f32]);
            }
            let Some(k) = ship else { continue };
            let all = (cloth.len() / 12) as i32;
            runs.push(Run::Cloth(hung, all));
            hung = all;
            let (_, r, _, haze) = SHIPS[k];
            let (x, y, sw, sh) = place(r, i, fit, w, h);
            quads.add([x, y + sh * 0.88, x + sw, y + sh * 1.35], [3.0, 0.0, haze, 0.0], [waterline(i), 0.0, 0.0, 1.0]);
            quads.picture([x, y + bob, x + sw, y + sh + bob], tilt, haze);
            if i == LEAD {
                // thirteen oars pull, lift and swing forward, a little one after the other
                let h = h * fit.ship_k;
                for j in 0..13 {
                    let a = t * TAU * 3600.0 / 14400.0 - j as f32 * 0.10;
                    let (ox, top) = (x + sw * (0.207 + 0.0443 * j as f32), y + sh * 0.862 + bob);
                    let reach = 0.072 - 0.020 * a.sin().max(0.0);
                    quads.add([ox - 0.0042 * h, top, ox + 0.0042 * h, top + reach * h], [4.0, 0.0, 0.0, 0.0], [-(0.042 + 0.034 * a.cos()) * h, 0.0, 0.0, 1.0]);
                }
            }
            runs.push(quads.run(gpu.ships[k]));
            runs.push(Run::Strokes(gpu.parts[k + 1], gpu.parts[k + 2], 0.15));
        }

        // embers off the great banner's burnt edge
        let lead = &self.fleet[LEAD];
        let great = &lead.banners[lead.banners.len() - 1];
        let end = (lead.x * w + (great.dx + great.w) * h, great.top * h);
        let sparks = |q: &mut Quads, x: f32, y: f32, h: f32, n: i32, seed: f32| {
            for i in 0..n {
                let k = i as f32 * 1.618 + seed;
                let life = [5.0, 6.0, 8.0, 9.0][i as usize % 4];
                let age = (t / life + k).fract();
                let (dx, dy) = (0.045 * age + 0.006 * (age * 9.0 + k * 5.0).sin(), -0.05 * age * (0.5 + (k * 3.7).fract()));
                let (sx, sy) = (x + dx * h, y + (dy + 0.16 * ((k * 7.3).fract() - 0.5)) * h);
                let r = (0.0034 + 0.0024 * (k * 5.1).fract()) * h;
                q.add([sx - r, sy - r, sx + r, sy + r], [2.0, 0.0, 1.0, 2.6 * (age * 8.0).min(1.0) * (1.0 - age)], [k, 0.0, 0.0, 1.0]);
            }
        };
        let f = h * fit.flag_k;
        sparks(&mut quads, end.0 - 0.035 * f, end.1 + 0.17 * f, f, 6, 0.0);

        // the wreckage rides the swell and strays a little
        for i in 0..WRECK.len() {
            let (x, y, size, cell, haze) = fit.wreck(i);
            let p = i as f32 * 2.4;
            let wave = |cycles: f32, p: f32| (t * TAU * cycles / 14400.0 + p).sin();
            let x = x * w + 0.02 * wave(90.0 + i as f32 * 7.0, p) * h;
            let y = (y + (0.0015 + 0.010 * size) * wave(1900.0 + i as f32 * 130.0, p)) * h;
            let tilt = 0.075 * size * h * wave(1500.0 + i as f32 * 90.0, p + 1.0);
            let (sw, sh) = (size * 1.6 * h, size * h);
            let part = [0.72, cell % 2.0 * 0.5, (cell * 0.5).floor() / 3.0, 0.0];
            quads.add([x - sw * 0.5, y - sh * 0.01, x + sw * 0.5, y + sh * 0.55], [3.0, tilt, haze, 0.0], part);
            quads.add([x - sw * 0.5, y - sh * 0.72, x + sw * 0.5, y + sh * 0.28], [0.0, tilt, haze, 0.0], part);
            if cell == 0.0 {
                for (j, (dx, dy)) in [(0.02, -0.17), (0.06, -0.09), (0.16, -0.20)].into_iter().enumerate() {
                    let (ex, ey, r) = (x + dx * sw, y + dy * sh, 0.016 * h);
                    quads.light([ex - r, ey - r, ex + r, ey + r], 0.10 + 0.25 * fire(j as f32 * 2.1));
                }
                let k = h * fit.ship_k;
                quads.add([x - sw * 0.05, y - 0.30 * k, x + 0.24 * k, y - sh * 0.15], [5.0, 0.0, 0.42, 0.7], [0.0, 0.0, 0.0, 1.0]);
                sparks(&mut quads, x + sw * 0.1, y - sh * 0.3, k, 4, 0.37);
            }
        }
        runs.push(quads.run(gpu.wreck));

        unsafe {
            g.viewport(0, 0, w as i32, h as i32);
            g.disable(glow::CULL_FACE);
            g.disable(glow::BLEND);
            for (i, tex) in [gpu.noise, gpu.back, gpu.marks, gpu.flags, gpu.burnt].iter().enumerate() {
                g.active_texture(glow::TEXTURE0 + i as u32);
                g.bind_texture(glow::TEXTURE_2D, Some(tex.id));
            }
            g.active_texture(glow::TEXTURE1);
            g.bind_vertex_array(Some(gpu.empty));
            let (s, b, c) = (&gpu.stroke, &gpu.sprite, &gpu.cloth);
            // the still shore hides the lower sky: mark those pixels in the stencil, so that
            // neither the sea picture nor the sky strokes are worked out there
            g.stencil_mask(0xff);
            g.clear_stencil(0);
            g.clear(glow::STENCIL_BUFFER_BIT);
            g.enable(glow::STENCIL_TEST);
            g.stencil_func(glow::ALWAYS, 1, 0xff);
            g.stencil_op(glow::KEEP, glow::KEEP, glow::REPLACE);
            g.color_mask(false, false, false, false);
            g.use_program(Some(b.p));
            b.f(g, "res", &[w, h]);
            for part in gpu.hidden.chunks(64 * 12) {
                b.list(g, "q", part);
                g.draw_arrays(glow::TRIANGLES, 0, part.len() as i32 / 2);
            }
            g.color_mask(true, true, true, true);
            g.stencil_func(glow::EQUAL, 0, 0xff);
            g.stencil_op(glow::KEEP, glow::KEEP, glow::KEEP);
            g.use_program(Some(gpu.screen.p));
            gpu.screen.f(g, "res", &[w, h]);
            g.draw_arrays(glow::TRIANGLES, 0, 3);

            g.enable(glow::BLEND);
            g.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            g.use_program(Some(b.p));
            b.f(g, "t", &[t]);
            b.list(g, "q", &quads.list);
            g.use_program(Some(c.p));
            c.f(g, "res", &[w, h]);
            c.f(g, "t", &[t]);
            c.f(g, "amp", &[amp]);
            c.f(g, "sunx", &[fit.temple * w]);
            c.list(g, "b", &cloth);
            g.use_program(Some(s.p));
            s.f(g, "dim", &[wide, 1.0]);
            s.f(g, "flip", &[-1.0]);
            s.f(g, "t", &[t]);
            for run in runs {
                match run {
                    Run::Strokes(from, to, wet) => {
                        g.use_program(Some(s.p));
                        s.f(g, "wet", &[wet]);
                        g.bind_vertex_array(Some(gpu.live.vao));
                        g.draw_arrays(glow::TRIANGLE_STRIP, from, to - from);
                        g.bind_vertex_array(Some(gpu.empty));
                        // the sky strokes come first; all later things may cover the shore.
                        // The stencil goes back to zero, as the engine's own drawing expects it
                        g.disable(glow::STENCIL_TEST);
                        if from == 0 {
                            g.clear(glow::STENCIL_BUFFER_BIT);
                        }
                    }
                    Run::Quads(tex, from, to) => {
                        g.use_program(Some(b.p));
                        g.bind_texture(glow::TEXTURE_2D, Some(tex.id));
                        g.draw_arrays(glow::TRIANGLES, from * 6, (to - from) * 6);
                    }
                    Run::Cloth(from, to) => {
                        g.use_program(Some(c.p));
                        g.draw_arrays(glow::TRIANGLES, from * CLOTH, (to - from) * CLOTH);
                    }
                }
            }
            g.disable(glow::BLEND);
            g.active_texture(glow::TEXTURE0);
            g.bind_vertex_array(None);
        }
    }
}

impl Part for Sea {
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, _c: &mut Cv, _env: &Env) {}
    fn backdrop(&mut self, g: &Context, env: &Env) -> bool {
        let size = (env.w as i32, env.h as i32);
        if size != self.size && !self.failed {
            if let Some(old) = self.gpu.take() {
                unsafe {
                    [old.noise, old.marks, old.back, old.shore, old.flags, old.burnt].iter().chain(&old.ships).chain([&old.wreck]).for_each(|t| g.delete_texture(t.id));
                    [old.stroke, old.cloth, old.sprite, old.screen].iter().for_each(|p| g.delete_program(p.p));
                    old.live.delete(g);
                    g.delete_vertex_array(old.empty);
                }
            }
            let fit = Fit::new(env.w / env.h);
            self.fleet = fit.fleet(&self.all, env.w / env.h);
            self.gpu = build(g, size.0, size.1, fit, &self.fleet);
            self.failed = self.gpu.is_none();
            self.size = size;
        }
        self.draw_gl(g, env);
        self.gpu.is_some()
    }
}

pub fn world(cfg: &Config, w: f32, h: f32) -> World {
    let sea = Sea { gpu: None, failed: false, size: (0, 0), all: fleet::fleet(), fleet: vec![] };
    let parts: Parts = vec![("sea", Box::new(sea))];
    World::new(cfg, w, h, parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a picture of 64 x 64, opaque below row 20 but for one hole
    #[test]
    fn only_blocks_without_a_gap_count() {
        let mut px = vec![0u8; 64 * 64 * 4];
        px.chunks_mut(4).skip(20 * 64).for_each(|p| p[3] = 255);
        px[(40 * 64 + 20) * 4 + 3] = 254;
        assert_eq!(opaque(&px, 64, 64, 64.0), [[0.0, 32.0, 16.0, 48.0], [32.0, 32.0, 64.0, 48.0]]);
    }
}
