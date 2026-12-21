//! Background "sky_isles": floating islands over a sea of clouds, seen from above.
//! Where things are: `layout.rs`. How they get on screen: `gfx.rs`. Pictures: `assets/`,
//! made in Blender, listed in `sprites.rs`.

mod air;
mod country;
mod gfx;
mod isles;
mod layout;
mod lights;
mod links;
mod orb;
mod sky;
mod sprites;
mod steam;
mod village;

pub use crate::api::{gl, util, Env, Part};
use crate::api::{Config, Parts, World};

/// One group of things in the scene. Order does not matter: depth is in what they push.
pub trait Layer {
    fn step(&mut self, _env: &Env, _dt: f32) {}
    fn push(&self, env: &Env, out: &mut gfx::Out);
}

struct Scene {
    gpu: Option<gfx::Gpu>,
    out: gfx::Out,
    layers: Vec<Box<dyn Layer>>,
}
impl Part for Scene {
    fn step(&mut self, env: &mut Env, dt: f32) {
        self.layers.iter_mut().for_each(|l| l.step(env, dt));
    }
    fn draw(&mut self, _c: &mut util::Cv, _env: &Env) {}
    fn backdrop(&mut self, g: &gl::Context, env: &Env) -> bool {
        let (x0, y0, x1, y1) = layout::view(env);
        let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        self.out.quad(gfx::z::SKY, gfx::Kind::Sky, [[x0, y0], [x1, y0], [x1, y1], [x0, y1]], uv, gfx::WHITE);
        self.layers.iter().for_each(|l| l.push(env, &mut self.out));
        self.gpu.get_or_insert_with(|| gfx::Gpu::new(g)).draw(g, env, &mut self.out);
        true
    }
}

fn layers() -> Vec<Box<dyn Layer>> {
    vec![
        Box::new(isles::Isles::default()),
        Box::new(links::Links::default()),
        Box::new(orb::Orb::default()),
        Box::new(village::Village::default()),
        Box::new(country::Country::default()),
        Box::new(steam::Steam::default()),
        Box::new(sky::Clouds::default()),
        Box::new(air::Air::default()),
        Box::new(lights::Lights::default()),
    ]
}

pub fn world(cfg: &Config, w: f32, h: f32) -> World {
    let parts: Parts = vec![("scene", Box::new(Scene { gpu: None, out: gfx::Out::default(), layers: layers() }))];
    World::new(cfg, w, h, parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `env.t` starts over after 4 h: what is on screen just before is there just after too.
    #[test]
    fn nothing_jumps_when_the_clock_wraps() {
        let shown = |layer: &dyn Layer, t: f32| {
            let env = Env { w: 2560.0, h: 1440.0, s: 1.0, t, wind: 0.25, gust: false, hour: 23.0, year: 0.0, roofs: vec![] };
            let (l, _, r, _) = layout::view(&env);
            let mut out = gfx::Out::default();
            layer.push(&env, &mut out);
            let quads = out.v.chunks(gfx::FLOATS * 4).map(|q| {
                let mid = |k: usize| q.chunks(gfx::FLOATS).map(|v| v[k]).sum::<f32>() / 4.0;
                [mid(0), mid(1), mid(5), mid(6).max(mid(7)).max(mid(8)) * mid(9)]
            });
            quads.filter(|q| (l..r).contains(&q[0])).collect::<Vec<_>>()
        };
        for (i, l) in layers().iter().enumerate() {
            // the koi's next swim picture has its middle a few units off
            let near = if i == 7 { 8.0 } else { 1.5 };
            let (a, b) = (shown(&**l, layout::WRAP - 0.002), shown(&**l, 0.0));
            for (from, to) in [(&a, &b), (&b, &a)] {
                for p in from.iter().filter(|p| p[3] > 0.03) {
                    let same = |q: &[f32; 4]| (q[0] - p[0]).abs() < near && (q[1] - p[1]).abs() < near && q[2] == p[2] && (q[3] - p[3]).abs() < 0.05;
                    assert!(to.iter().any(same), "layer {i} jumps at {p:?}");
                }
            }
        }
    }
}
