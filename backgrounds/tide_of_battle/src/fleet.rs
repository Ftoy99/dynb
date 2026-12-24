//! Where the boats and banners are. x = fraction of the width, y = fraction of the
//! height (waterline / pole top), sizes in screen heights.

use crate::api::util::Rng;

#[derive(Clone)]
pub struct Banner {
    /// pole, relative to the boat's middle, in screen heights
    pub dx: f32,
    pub top: f32,
    pub w: f32,
    pub h: f32,
    pub design: f32,
    pub phase: f32,
    /// wave cycles per 4 h, even: a slower sway runs at half of it
    pub rate: f32,
}
#[derive(Clone)]
pub struct Boat {
    pub x: f32,
    pub y: f32,
    pub len: f32,
    pub haze: f32,
    pub phase: f32,
    pub rate: f32,
    pub banners: Vec<Banner>,
}

/// How the picture is arranged. Narrower than 1.4 : 1 everything shrinks and moves so that the
/// temple stays free; from there on up `narrow` is 0 and all is where the tables say.
#[derive(Clone, Copy)]
pub struct Fit {
    narrow: f32,
    /// middle of the temple, fraction of the width
    pub temple: f32,
    pub temple_k: f32,
    pub ship_k: f32,
    /// the great banner
    pub flag_k: f32,
}
/// where the temple stands, fraction of the height
pub const BASE: f32 = 0.597;
impl Fit {
    pub fn new(wide: f32) -> Fit {
        let n = ((1.4 - wide) / (1.4 - 0.5625)).clamp(0.0, 1.0);
        Fit { narrow: n, temple: 0.795 - 0.065 * n, temple_k: 1.0 - 0.38 * n, ship_k: 1.0 - 0.38 * n, flag_k: 1.0 - 0.60 * n }
    }
    /// the ship in front moves to the middle
    pub fn lead_x(&self, x: f32) -> f32 {
        x + 0.08 * self.narrow
    }
    pub fn fleet(&self, fleet: &[Boat], wide: f32) -> Vec<Boat> {
        let mut fleet = fleet.to_vec();
        if self.narrow == 0.0 {
            return fleet;
        }
        let last = fleet.len() - 1;
        for (i, b) in fleet.iter_mut().enumerate() {
            b.len *= self.ship_k;
            if i == last {
                b.x = self.lead_x(b.x);
            }
            for n in &mut b.banners {
                let great = n.w > 0.4;
                let k = if great { self.flag_k } else { self.ship_k };
                // the great one goes back to the stern, clear of the temple
                n.dx = if great { n.dx + (-0.276 * self.ship_k - n.dx) * (self.narrow * 6.0).min(1.0) } else { n.dx * k };
                (n.w, n.h) = (n.w * k, n.h * k);
                n.top = b.y - (b.y - n.top) * self.ship_k;
                if great {
                    n.top -= 0.14 * self.narrow; // over the temple's small towers
                }
            }
            // no small banner in front of the temple
            let (x, y, left) = (b.x * wide, b.y, self.temple * wide - 0.233 * self.temple_k);
            b.banners.retain(|n| i == last && n.design == 0.0 || x + n.dx + n.w < left || y - n.h < n.top);
        }
        fleet
    }
    pub fn wreck(&self, i: usize) -> (f32, f32, f32, f32, f32) {
        let ((x, y, size, cell, haze), to) = (WRECK[i], NARROW[i]);
        (x + (to.0 - x) * self.narrow, y + (to.1 - y) * self.narrow, size * self.ship_k, cell, haze)
    }
}

/// What floats in the water: x (of the width), waterline, height of its picture (screen
/// heights), cell of wreck.frag, haze. Far to near.
pub const WRECK: [(f32, f32, f32, f32, f32); 7] = [
    (0.665, 0.688, 0.055, 2.0, 0.40),
    (0.835, 0.745, 0.070, 2.0, 0.12),
    (0.690, 0.790, 0.070, 4.0, 0.10),
    (0.610, 0.850, 0.100, 5.0, 0.04),
    (0.110, 0.895, 0.290, 0.0, 0.0),
    (0.480, 0.925, 0.230, 1.0, 0.0),
    (0.290, 0.978, 0.140, 3.0, 0.0),
];
/// the same pieces at 9 : 16 (x, waterline)
const NARROW: [(f32, f32); 7] = [(0.88, 0.835), (0.50, 0.960), (0.93, 0.880), (0.42, 0.845), (0.17, 0.925), (0.72, 0.915), (0.62, 0.985)];

/// back to front
pub fn fleet() -> Vec<Boat> {
    let mut r = Rng::new(41);
    let mut order: [u32; 7] = [1, 2, 3, 4, 5, 6, 7];
    for i in (1..order.len()).rev() {
        order.swap(i, (r.next() * (i + 1) as f32) as usize);
    }
    let mut next = 0;
    // (x, waterline, length, haze, banners as (dx, top, width))
    type Row = (f32, f32, f32, f32, &'static [(f32, f32, f32)]);
    const ROWS: &[Row] = &[
        (0.04, 0.622, 0.24, 0.68, &[(-0.04, 0.485, 0.075), (0.05, 0.515, 0.060)]),
        (0.19, 0.628, 0.26, 0.66, &[(0.01, 0.455, 0.090)]),
        (0.34, 0.622, 0.22, 0.70, &[(-0.02, 0.500, 0.066)]),
        (0.46, 0.630, 0.25, 0.64, &[(-0.05, 0.470, 0.080), (0.06, 0.520, 0.055)]),
        (0.57, 0.624, 0.20, 0.68, &[(0.0, 0.505, 0.062)]),
        (0.10, 0.662, 0.40, 0.42, &[(-0.09, 0.385, 0.150), (0.08, 0.455, 0.110)]),
        (0.30, 0.672, 0.42, 0.38, &[(0.02, 0.350, 0.130)]),
        (0.52, 0.668, 0.40, 0.40, &[(-0.08, 0.420, 0.125), (0.09, 0.375, 0.135)]),
        (0.02, 0.730, 0.56, 0.16, &[(0.06, 0.245, 0.250)]),
        (0.22, 0.748, 0.60, 0.10, &[(-0.14, 0.375, 0.190), (0.12, 0.300, 0.215)]),
        (0.43, 0.792, 0.82, 0.0, &[(-0.20, 0.425, 0.205), (0.015, 0.095, 0.540)]),
    ];
    ROWS.iter()
        .map(|&(x, y, len, haze, bs)| {
            let banners = bs
                .iter()
                .map(|&(dx, top, w)| {
                    let big = w > 0.4;
                    let design = if big {
                        0.0
                    } else {
                        next += 1;
                        order[next % order.len()] as f32
                    };
                    // small cloth flaps faster than large
                    let rate = ((2.1 - w * 1.7) * r.range(0.85, 1.15) * 7200.0 / std::f32::consts::TAU).round() * 2.0;
                    Banner { dx, top: top + r.range(-0.012, 0.012), w, h: w * if big { 0.62 } else { 0.66 }, design, phase: r.range(0.0, 6.3), rate }
                })
                .collect();
            Boat {
                x: x + r.range(-0.012, 0.012),
                y,
                len,
                haze,
                phase: r.range(0.0, 6.3),
                rate: (r.range(0.7, 1.0) * 14400.0 / std::f32::consts::TAU).round(),
                banners,
            }
        })
        .collect()
}
