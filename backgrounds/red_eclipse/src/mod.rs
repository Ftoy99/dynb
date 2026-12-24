//! Red Eclipse: a sun in eclipse setting behind hills, its painted crimson sky mirrored in a
//! still lake. Now and then the brush strokes gather into a sky whale and let go again.
//! Painting, sun, water and whale are drawn by the GPU (`sky`), the land and life on top.

mod land;
mod life;
mod sky;

use crate::api::{Config, Parts, World};

/// sun centre (fraction of width, of height) and disc radius (of height)
const SUN: (f32, f32, f32) = (0.60, 0.592, 0.19);
/// the rise in the foreground with the leaning pine (fraction of width)
const KNOLL_X: f32 = 0.17;
/// far shore and headland shore (fractions of height)
const SHORE: f32 = 0.70;
const HEAD: f32 = 0.775;

pub fn world(cfg: &Config, w: f32, h: f32) -> World {
    let parts: Parts = vec![
        ("sky", Box::new(sky::Sky::default())),
        ("land", Box::new(land::Land::default())),
        ("birds", Box::new(life::Birds::default())),
        ("grass", Box::new(life::Grass::default())),
    ];
    World::new(cfg, w, h, parts)
}
