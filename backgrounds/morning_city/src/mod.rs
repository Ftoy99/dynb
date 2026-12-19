//! Background "morning_city" (default). Each visual part lives in its own
//! module and implements `Part`. Draw order = order in `world()`.

mod sky;
mod stars;
mod cosmos;
mod mesh;
mod plane;
mod clouds;
mod flocks;
mod rocket;
mod reactor;
mod city;
mod drones;
mod skyway;
mod promenade;
pub mod people;
pub mod tree;
pub mod pigeons;
mod wind_fx;
mod petals;

// engine API under the names the part files use (`super::util`, `super::{Env, Part}`)
pub use crate::api::{util, Env, Part};
use crate::api::{Config, World};

pub fn world(cfg: &Config, w: f32, h: f32) -> World {
    let parts: Vec<(&'static str, Box<dyn Part>)> = vec![
        ("sky", Box::new(sky::Sky::new())),
        ("stars", Box::new(stars::Stars::new(21, 260, 36, 0.55))),
        ("mesh", Box::new(mesh::Mesh::new(34))),
        ("plane", Box::new(plane::Plane::new())),
        ("clouds", Box::new(clouds::Clouds::new(7, 520.0, 0.3, 0.46, 3, 0.45, 1.0))),
        ("flocks", Box::new(flocks::Flock::new(51, 22, 0.18, 0.45, None, None, true))),
        ("flocks", Box::new(flocks::Flock::new(52, 12, 0.3, 0.58, Some(0.055), Some(7.0), false))),
        ("clouds", Box::new(clouds::Clouds::new(11, 300.0, 0.46, 0.6, 3, 0.45, 0.8))),
        ("flocks", Box::new(flocks::Flock::new(53, 8, 0.5, 0.66, Some(0.07), Some(11.0), false))),
        ("rocket", Box::new(rocket::Rocket::new())),
        ("reactor", Box::new(reactor::Reactor::new())),
        ("city", Box::new(city::City::new(11))),
        ("drones", Box::new(drones::Drones::new())),
        ("skyway", Box::new(skyway::Skyway::new())),
        ("prom", Box::new(promenade::Promenade::new(61))),
        ("wind", Box::new(wind_fx::WindFx::new())),
        ("petals", Box::new(petals::Petals::new())),
    ];
    World::new(cfg, w, h, parts)
}
