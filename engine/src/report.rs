//! Startup info for benchmarks (`$XDG_RUNTIME_DIR/dynb/info`) and the
//! `--shot` downscale used for store previews.

use std::ffi::c_void;

use crate::{backgrounds, Config, Egl};

/// GL_RENDERER and GL_VERSION of the current context.
pub fn gl_strings(egl: &Egl) -> (String, String) {
    use glow::HasContext;
    let g = unsafe { glow::Context::from_loader_function(|n| egl.get_proc_address(n).map_or(std::ptr::null(), |p| p as *const c_void)) };
    unsafe { (g.get_parameter_string(glow::RENDERER), g.get_parameter_string(glow::VERSION)) }
}

/// `$XDG_RUNTIME_DIR/dynb/info`: what is running, for `ctl.sh bench` (KEY value lines).
pub fn write_info(cfg: &Config, gpu: Option<&(String, String)>) {
    let d = format!("{}/dynb", std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into()));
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
    let _ = std::fs::write(format!("{d}/info"), s);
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
