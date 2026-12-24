//! Startup info for benchmarks (`$XDG_RUNTIME_DIR/dynb/info`), the live usage readout
//! and the `--shot` downscale used for store previews.

use crate::{api, backgrounds, shared, Config};

/// GL_RENDERER and GL_VERSION of the current context.
pub fn gl_strings(g: &glow::Context) -> (String, String) {
    use glow::HasContext;
    unsafe { (g.get_parameter_string(glow::RENDERER), g.get_parameter_string(glow::VERSION)) }
}

/// `$XDG_RUNTIME_DIR/dynb/info`: what is running, for `ctl.sh bench` (KEY value lines).
pub fn write_info(cfg: &Config, gpu: Option<&(String, String)>) {
    let d = crate::shared::runtime_dir();
    let _ = std::fs::create_dir_all(&d);
    let mut s = format!(
        "commit {}\nbackground {}\nbg_version {}\ntarget_fps {}\n",
        std::env::var("DYNB_COMMIT").unwrap_or_else(|_| "?".into()),
        cfg.preset,
        backgrounds::version(&cfg.preset),
        cfg.fps
    );
    if let Some((r, v)) = gpu {
        s += &format!("gl_renderer {r}\ngl_version {v}\n");
    }
    let _ = std::fs::write(d.join("info"), s);
}

#[derive(Default)]
pub struct Usage {
    /// seconds summed over outputs since the last write
    pub step: f64,
    pub flush: f64,
    pub swap: f64,
    /// render ticks that drew at least one output
    pub ticks: u32,
}

/// Live cost readout: `$XDG_RUNTIME_DIR/dynb/usage`, rewritten atomically every 3 s.
/// Lines `<part> <ms per frame> <share % of draw>` sorted by cost, then
/// `flush`, `step`, `swap`, `total` (ms per frame, summed over outputs) and `fps a/b`.
pub fn write_usage(worlds: &mut [api::World], u: &mut Usage, fps: &[f32], names: &[String]) {
    let n = u.ticks.max(1) as f64 / 1000.0;
    let mut parts: Vec<(&'static str, f64)> = vec![];
    for w in worlds.iter_mut() {
        for (name, v) in w.take_prof() {
            match parts.iter_mut().find(|(n2, _)| *n2 == name) {
                Some(e) => e.1 += v,
                None => parts.push((name, v)),
            }
        }
    }
    let draw: f64 = parts.iter().map(|p| p.1).sum();
    parts.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut out = String::new();
    for (name, v) in &parts {
        let share = if draw > 0.0 { v / draw * 100.0 } else { 0.0 };
        out += &format!("{name} {:.3} {:.1}\n", v / n, share);
    }
    let total = draw + u.flush + u.step + u.swap;
    out += &format!("flush {:.3}\nstep {:.3}\nswap {:.3}\ntotal {:.3}\n", u.flush / n, u.step / n, u.swap / n, total / n);
    let f: Vec<String> = fps.iter().map(|v| format!("{v:.1}")).collect();
    out += &format!("fps {}\n", f.join("/"));
    // output names in the same order as the fps values
    out += &format!("outputs {}\n", names.join("/"));
    let d = shared::runtime_dir();
    let _ = std::fs::create_dir_all(&d);
    let tmp = d.join("usage.tmp");
    if std::fs::write(&tmp, out).is_ok() {
        let _ = std::fs::rename(&tmp, d.join("usage"));
    }
    u.step = 0.0;
    u.flush = 0.0;
    u.swap = 0.0;
    u.ticks = 0;
}

/// Box-filter RGBA `bytes` (iw x ih) down to `save` as RGB (small preview files);
/// unchanged RGBA when the sizes match.
pub fn fit(bytes: Vec<u8>, iw: usize, ih: usize, save: (u32, u32)) -> (Vec<u8>, usize, usize, png::ColorType) {
    if save == (iw as u32, ih as u32) || save.0 == 0 || save.1 == 0 {
        return (bytes, iw, ih, png::ColorType::Rgba);
    }
    let (ow, oh) = (save.0 as usize, save.1 as usize);
    let mut out = Vec::with_capacity(ow * oh * 3);
    for oy in 0..oh {
        let (y0, y1) = (oy * ih / oh, ((oy + 1) * ih / oh).max(oy * ih / oh + 1));
        for ox in 0..ow {
            let (x0, x1) = (ox * iw / ow, ((ox + 1) * iw / ow).max(ox * iw / ow + 1));
            let mut acc = [0u32; 3];
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * iw + x) * 4;
                    for k in 0..3 {
                        acc[k] += bytes[i + k] as u32;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            out.extend(acc.iter().map(|v| (v / n) as u8));
        }
    }
    (out, ow, oh, png::ColorType::Rgb)
}
