//! Textures made once on the CPU: tileable noise and a water tile whose caustics come
//! from sending light through a small wave field and counting where it lands.

use crate::api::util::Rng;

pub const NOISE: usize = 256;
pub const WATER: usize = 512;

/// tileable gradient-free value noise, `oct` octaves starting at `base` cells per tile
fn fbm(r: &mut Rng, base: usize, oct: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; NOISE * NOISE];
    let (mut n, mut amp) = (base, 1.0f32);
    for _ in 0..oct {
        let lat: Vec<f32> = (0..n * n).map(|_| r.next()).collect();
        // per axis: cell, next cell, smooth fraction
        let ax: Vec<(usize, usize, f32)> = (0..NOISE)
            .map(|i| {
                let x = i as f32 * n as f32 / NOISE as f32;
                let (c, f) = (x as usize, x.fract());
                (c % n, (c + 1) % n, f * f * f * (f * (f * 6.0 - 15.0) + 10.0))
            })
            .collect();
        for (y, row) in out.chunks_mut(NOISE).enumerate() {
            let (y0, y1, fy) = ax[y];
            for (v, &(x0, x1, fx)) in row.iter_mut().zip(&ax) {
                let a = lat[y0 * n + x0] + (lat[y0 * n + x1] - lat[y0 * n + x0]) * fx;
                let b = lat[y1 * n + x0] + (lat[y1 * n + x1] - lat[y1 * n + x0]) * fx;
                *v += (a + (b - a) * fy) * amp;
            }
        }
        n *= 2;
        amp *= 0.5;
    }
    out
}

/// spread values evenly over 0..1, so a threshold in a shader is an area fraction
fn equalize(v: &[f32]) -> Vec<u8> {
    let mut ix: Vec<u32> = (0..v.len() as u32).collect();
    ix.sort_unstable_by(|&a, &b| v[a as usize].total_cmp(&v[b as usize]));
    let mut out = vec![0u8; v.len()];
    for (k, &i) in ix.iter().enumerate() {
        out[i as usize] = (k * 256 / v.len()) as u8;
    }
    out
}

/// RGBA: two broad noises, a medium and a fine one
pub fn noise() -> Vec<u8> {
    let mut r = Rng::new(4021);
    let ch: Vec<Vec<u8>> = [(4, 5), (4, 5), (12, 4), (48, 2)].iter().map(|&(b, o)| equalize(&fbm(&mut r, b, o))).collect();
    (0..NOISE * NOISE).flat_map(|i| [ch[0][i], ch[1][i], ch[2][i], ch[3][i]]).collect()
}

/// RGBA: caustics in focus, caustics out of focus, surface slope x, slope y (0.5 = flat)
pub fn water() -> Vec<u8> {
    const G: usize = 128;
    let mut r = Rng::new(77);
    let mut slope = vec![(0.0f32, 0.0f32); G * G];
    for _ in 0..30 {
        let (a, k) = (r.range(0.0, std::f32::consts::TAU), r.range(3.0, 11.0));
        let (kx, ky) = ((k * a.cos()).round(), (k * a.sin()).round());
        let m = (kx * kx + ky * ky).sqrt().max(1.0);
        let (amp, ph) = (1.0 / m.powf(0.9), r.range(0.0, std::f32::consts::TAU));
        for j in 0..G {
            for i in 0..G {
                let p = std::f32::consts::TAU * (kx * i as f32 + ky * j as f32) / G as f32 + ph;
                let c = p.cos() * amp;
                let s = &mut slope[j * G + i];
                s.0 += c * kx / m;
                s.1 += c * ky / m;
            }
        }
    }
    let top = slope.iter().fold(0.01f32, |m, s| m.max(s.0.abs()).max(s.1.abs()));
    let at = |x: f32, y: f32| {
        let (x, y) = (x * G as f32, y * G as f32);
        let (x0, y0, fx, fy) = (x as usize % G, y as usize % G, x.fract(), y.fract());
        let (x1, y1) = ((x0 + 1) % G, (y0 + 1) % G);
        let (a, b, c, d) = (slope[y0 * G + x0], slope[y0 * G + x1], slope[y1 * G + x0], slope[y1 * G + x1]);
        let m = |a: f32, b: f32, c: f32, d: f32| (a + (b - a) * fx) * (1.0 - fy) + (c + (d - c) * fx) * fy;
        (m(a.0, b.0, c.0, d.0) / top, m(a.1, b.1, c.1, d.1) / top)
    };
    let mut lit = [vec![0.0f32; WATER * WATER], vec![0.0f32; WATER * WATER]];
    const RAYS: usize = 1024;
    let per = (WATER * WATER) as f32 / (RAYS * RAYS) as f32;
    for j in 0..RAYS {
        for i in 0..RAYS {
            let (u, v) = (i as f32 / RAYS as f32, j as f32 / RAYS as f32);
            let s = at(u, v);
            for (map, depth) in lit.iter_mut().zip([0.050, 0.026]) {
                let x = (u + s.0 * depth).rem_euclid(1.0) * WATER as f32;
                let y = (v + s.1 * depth).rem_euclid(1.0) * WATER as f32;
                let (x0, y0, fx, fy) = (x as usize % WATER, y as usize % WATER, x.fract(), y.fract());
                let (x1, y1) = ((x0 + 1) % WATER, (y0 + 1) % WATER);
                map[y0 * WATER + x0] += per * (1.0 - fx) * (1.0 - fy);
                map[y0 * WATER + x1] += per * fx * (1.0 - fy);
                map[y1 * WATER + x0] += per * (1.0 - fx) * fy;
                map[y1 * WATER + x1] += per * fx * fy;
            }
        }
    }
    let mut out = Vec::with_capacity(WATER * WATER * 4);
    for j in 0..WATER {
        for i in 0..WATER {
            let (l, rr) = ((i + WATER - 1) % WATER, (i + 1) % WATER);
            let (up, dn) = ((j + WATER - 1) % WATER * WATER, (j + 1) % WATER * WATER);
            let c = j * WATER;
            for m in &lit {
                let v = 0.28 * m[c + i] + 0.12 * (m[c + l] + m[c + rr] + m[up + i] + m[dn + i]) + 0.06 * (m[up + l] + m[up + rr] + m[dn + l] + m[dn + rr]);
                out.push(((v / 6.0).min(1.0).sqrt() * 255.0) as u8);
            }
            let s = at(i as f32 / WATER as f32, j as f32 / WATER as f32);
            out.push((s.0 * 127.0 + 128.0) as u8);
            out.push((s.1 * 127.0 + 128.0) as u8);
        }
    }
    out
}
