//! dynb: animated wallpaper for wlroots/Hyprland and Windows.
//! One process, one window per output (`linux`: layer-shell surface on EGL/GLES3,
//! `win`: behind the desktop icons on WGL), drawn with femtovg.
//! Draws at the configured fps (not vsync) and skips outputs that are not visible.
//! Idle costs nothing: paused, or no output visible, the loop sleeps
//! until the system, the tray or a signal wakes it.
// no console window in release builds (`win` attaches to one for --version, --bench, --shot)
#![cfg_attr(all(windows, not(debug_assertions), not(test)), windows_subsystem = "windows")]

mod api;
mod backgrounds;
mod bench;
mod icon;
#[cfg(target_os = "linux")]
mod linux;
mod log;
mod report;
#[cfg_attr(windows, allow(dead_code))] // the repo and update helpers are only used on Linux
mod shared;
mod tray;
#[cfg(windows)]
mod win;

#[cfg(target_os = "linux")]
use linux as os;
#[cfg(windows)]
use win as os;

use std::time::Instant;

use femtovg::{renderer::OpenGl, Canvas};

fn write_state(paused: bool) {
    let d = shared::runtime_dir();
    let _ = std::fs::create_dir_all(&d);
    let _ = std::fs::write(d.join("state"), if paused { "paused" } else { "running" });
}

/// Is `area` (left, top, right, bottom) fully inside one of `windows`?
#[cfg(any(windows, test))]
fn covered(area: [i32; 4], windows: &[[i32; 4]]) -> bool {
    windows.iter().any(|w| w[0] <= area[0] && w[1] <= area[1] && w[2] >= area[2] && w[3] >= area[3])
}

/// Copy the current read surface's back buffer to the current draw surface
/// (`eglMakeCurrent(draw = other monitor, read = drawn monitor)`).
unsafe fn blit_screen(g: &glow::Context, (w, h): (u32, u32)) {
    use glow::HasContext;
    let (w, h) = (w as i32, h as i32);
    unsafe {
        // femtovg may leave a scissor on; it clips blits too
        g.disable(glow::SCISSOR_TEST);
        g.bind_framebuffer(glow::FRAMEBUFFER, None);
        g.blit_framebuffer(0, 0, w, h, 0, 0, w, h, glow::COLOR_BUFFER_BIT, glow::NEAREST);
    }
}

#[derive(Clone)]
pub struct Config {
    pub preset: String,
    pub fps: f32,
    pub speed: f32,
    /// hold the scene at this time of day (checks, screenshots)
    pub hour: Option<f32>,
    pub off: Vec<String>,
    /// the same scene on every monitor
    pub same: bool,
    /// show in a normal window instead of on the desktop (no tray, no state files)
    pub window: bool,
    /// offscreen render: (png path, seconds, width, height, saved size)
    pub shot: Option<(String, f32, u32, u32, (u32, u32))>,
    /// measure one background offscreen, print JSON
    pub bench: Option<bench::Opts>,
}

fn parse_args() -> Config {
    let mut c = Config { preset: backgrounds::DEFAULT.into(), fps: 30.0, speed: 1.0, hour: None, off: vec![], same: false, window: false, shot: None, bench: None };
    let args: Vec<String> = std::env::args().skip(1).collect();
    // no run.sh on Windows: the settings file gives the defaults of the wallpaper
    #[cfg(windows)]
    if !args.iter().any(|a| a == "--shot" || a == "--bench") {
        win::settings_defaults(&mut c);
    }
    let mut it = args.into_iter();
    let wh = |s: Option<String>| -> Option<(u32, u32)> {
        let s = s?;
        let (a, b) = s.split_once('x')?;
        Some((a.parse().ok()?, b.parse().ok()?))
    };
    while let Some(a) = it.next() {
        match a.as_str() {
            "--version" => {
                println!("dynb {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--preset" => c.preset = it.next().unwrap_or(c.preset),
            "--fps" => c.fps = it.next().and_then(|v| v.parse().ok()).unwrap_or(c.fps),
            "--speed" => c.speed = it.next().and_then(|v| v.parse().ok()).unwrap_or(c.speed),
            "--hour" => c.hour = it.next().and_then(|v| v.parse::<f32>().ok()).filter(|h| (0.0..24.0).contains(h)),
            // look like monitor N (0 = the first)
            "--screen" => api::util::set_screen(it.next().and_then(|v| v.parse().ok()).unwrap_or(0)),
            "--same" => c.same = true,
            "--window" => c.window = true,
            "--off" => {
                c.off = it.next().unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect()
            }
            "--shot" => {
                // --shot out.png SECS WxH [SAVE_WxH]: render at WxH, save (box-downscaled) at SAVE_WxH
                let path = it.next().unwrap_or("shot.png".into());
                let secs = it.next().and_then(|v| v.parse().ok()).unwrap_or(10.0);
                let (w, h) = wh(it.next()).unwrap_or((1920, 1080));
                let mut save = (w, h);
                let mut peek = it.clone();
                if let Some(sz) = wh(peek.next()) {
                    save = sz;
                    it = peek;
                }
                c.shot = Some((path, secs, w, h, save));
            }
            // --bench ID|@engine|list [--size WxH] [--secs S] [--frames N] [--detail] [--paced]
            "--bench" => c.bench.get_or_insert_default().id = it.next().unwrap_or("list".into()),
            "--size" => c.bench.get_or_insert_default().size = wh(it.next()).unwrap_or((2560, 1440)),
            "--secs" => c.bench.get_or_insert_default().secs = it.next().and_then(|v| v.parse().ok()).unwrap_or(30.0),
            "--frames" => c.bench.get_or_insert_default().frames = it.next().and_then(|v| v.parse().ok()).unwrap_or(300).max(1),
            "--detail" => c.bench.get_or_insert_default().detail = true,
            "--paced" => c.bench.get_or_insert_default().paced = true,
            _ => {
                eprintln!("dynb: unknown arg {a}");
                log::start("wallpaper");
                log::write(&format!("stopped: unknown argument {a}"));
                std::process::exit(2);
            }
        }
    }
    if c.bench.as_ref().is_some_and(|b| b.id.is_empty()) {
        eprintln!("dynb: --size, --secs, --frames, --detail and --paced need --bench ID");
        std::process::exit(2);
    }
    c.fps = c.fps.clamp(30.0, 240.0);
    let id = backgrounds::resolve(&c.preset);
    if id != c.preset {
        eprintln!("dynb: background \"{}\" is not built in, using {id}", c.preset);
        c.preset = id.to_string();
    }
    c
}

/// Write what the canvas shows as a PNG of size `save`.
fn save_png(canvas: &mut Canvas<OpenGl>, save: (u32, u32), path: &str) {
    let img = canvas.screenshot().expect("screenshot");
    let (buf, iw, ih) = img.into_contiguous_buf();
    let mut bytes = Vec::with_capacity(iw * ih * 4);
    for p in buf.iter() {
        bytes.extend_from_slice(&[p.r, p.g, p.b, 255]);
    }
    let (bytes, iw, ih, color) = report::fit(bytes, iw, ih, save);
    let f = std::fs::File::create(path).expect("png file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), iw as u32, ih as u32);
    enc.set_color(color);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&bytes).unwrap();
}

/// Offscreen render for checks: step SECS at 30 Hz, draw, save PNG, print timing.
fn shot(cfg: &Config) {
    let (path, secs, w, h, save) = cfg.shot.clone().unwrap();
    let prof = std::env::var("DYNB_PROF").ok();
    let breakdown = prof.as_deref() == Some("2");
    let mut off = os::Offscreen::new(w, h, breakdown);
    let (canvas, glc) = (&mut off.canvas, &off.glc);
    let mut world = backgrounds::make_world(&cfg.preset, cfg, w as f32, h as f32);
    let dt = 1.0 / 30.0;
    let steps = (secs / dt) as usize;
    let t0 = Instant::now();
    for _ in 0..steps {
        world.step(dt * cfg.speed);
    }
    let sim_ms = t0.elapsed().as_secs_f64() * 1000.0 / steps.max(1) as f64;
    if prof.is_some() {
        bench::print_prof(&mut world, canvas, glc, dt * cfg.speed, breakdown);
        let g = report::gl_strings(glc);
        eprintln!("GPU {} | {}", g.0, g.1);
    }
    let t1 = Instant::now();
    let n = 30;
    for _ in 0..n {
        world.draw(canvas, glc);
        canvas.flush();
    }
    let mut px = [0u8; 4];
    unsafe {
        use glow::HasContext;
        glc.finish();
        glc.read_pixels(0, 0, 1, 1, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
    }
    let draw_ms = t1.elapsed().as_secs_f64() * 1000.0 / n as f64;
    save_png(canvas, save, &path);
    println!("SHOT {path} simMs={sim_ms:.3} drawMs={draw_ms:.2}");
    // DYNB_SEQ=FRAMES,STEPS: then save FRAMES more frames, STEPS sim ticks apart,
    // as <path>.000.png ... (for README GIFs via ffmpeg)
    if let Some((nf, every)) = std::env::var("DYNB_SEQ").ok().and_then(|v| {
        let (a, b) = v.split_once(',')?;
        Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?))
    }) {
        for i in 0..nf {
            for _ in 0..every.max(1) {
                world.step(dt * cfg.speed);
            }
            world.draw(canvas, glc);
            canvas.flush();
            save_png(canvas, save, &format!("{path}.{i:03}.png"));
        }
        println!("SEQ {nf} frames");
    }
}

fn main() {
    #[cfg(windows)]
    win::init();
    // Mesa's glthread moves GL calls to a second thread: for our few thousand
    // small calls per frame the hand-off costs more CPU than it saves (about 10%
    // of the process). Off unless the user set it.
    #[cfg(target_os = "linux")]
    if std::env::var_os("mesa_glthread").is_none() {
        // SAFETY: first thing in main, no other threads yet
        unsafe { std::env::set_var("mesa_glthread", "false") };
    }
    let start = Instant::now();
    let cfg = parse_args();
    if let Some(o) = &cfg.bench {
        bench::run(&cfg, o, start);
        return;
    }
    if cfg.shot.is_some() {
        shot(&cfg);
        return;
    }
    log::start("wallpaper");
    log::write(&format!("background {}, {} fps, speed {}", cfg.preset, cfg.fps, cfg.speed));
    os::run(cfg, start);
}

#[cfg(test)]
mod tests {
    #[test]
    fn covered_needs_one_window_over_the_whole_area() {
        let area = [-1920, 0, 0, 1040];
        assert!(super::covered(area, &[[0, 0, 10, 10], [-1928, -8, 8, 1048]]));
        assert!(super::covered(area, &[area]));
        // two halves side by side do not count, nor a window one pixel short
        assert!(!super::covered(area, &[[-1920, 0, -960, 1040], [-960, 0, 0, 1040]]));
        assert!(!super::covered(area, &[[-1920, 0, 0, 1039]]));
        assert!(!super::covered(area, &[]));
    }
}
