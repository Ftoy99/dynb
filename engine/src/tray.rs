//! What both system trays share: the state they read, the icon and the tooltip line.
//! `linux/tray.rs` (ksni), `win/tray.rs` (Shell_NotifyIcon).

use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        Mutex,
    },
    time::Duration,
};

/// Tray stats refresh while drawing. Paused: none (the menu refreshes when it opens).
pub const REFRESH: Duration = Duration::from_secs(5);

/// State shared between the render loop and the tray thread.
pub struct Shared {
    pub paused: AtomicBool,
    pub fps: AtomicU32,
    /// (Windows quits by a window message)
    #[cfg(target_os = "linux")]
    pub quit: AtomicBool,
    /// drawn fps per screen, published by the render loop
    pub screen_fps: Mutex<Vec<f32>>,
}

/// The tooltip's stats line.
pub fn stats(sh: &Shared, cpu_pct: f32, ram_mb: u64) -> String {
    let fps = if sh.paused.load(Relaxed) {
        "paused".to_string()
    } else {
        let v = sh.screen_fps.lock().map(|v| v.clone()).unwrap_or_default();
        if v.is_empty() { "?".into() } else { v.iter().map(|f| format!("{f:.0}")).collect::<Vec<_>>().join("/") }
    };
    format!("DynB v{} · CPU {cpu_pct:.1}% of a core · RAM {ram_mb} MB · drawn fps {fps}", env!("CARGO_PKG_VERSION"))
}

/// The tray icon: size x size pixels, bytes A, R, G, B.
pub fn pixmap(size: i32, paused: bool) -> Vec<u8> {
    // palette: sunrise (pink/orange) or paused (blue)
    let (top, bot, sun, bld): ([f32; 3], [f32; 3], [f32; 3], [f32; 3]) = if paused {
        ([0.25, 0.45, 0.75], [0.50, 0.78, 0.95], [0.75, 0.90, 1.0], [0.10, 0.15, 0.30])
    } else {
        ([1.0, 0.56, 0.82], [1.0, 0.72, 0.45], [1.0, 0.95, 0.70], [0.20, 0.10, 0.28])
    };
    let s = size as f32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    // building silhouettes: (x0, x1, height) in 0..1 units
    let blds = [(0.12, 0.28, 0.38), (0.28, 0.42, 0.55), (0.42, 0.58, 0.30), (0.58, 0.72, 0.62), (0.72, 0.88, 0.42)];
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
            let (dx, dy) = (fx - 0.5, fy - 0.5);
            let d = (dx * dx + dy * dy).sqrt();
            let edge = ((0.48 - d) * s).clamp(0.0, 1.0); // disc antialias
            let mut c = [0.0f32; 3];
            for i in 0..3 {
                c[i] = top[i] + (bot[i] - top[i]) * fy;
            }
            // sun: circle sitting on the horizon
            let (sx, sy) = (fx - 0.5, fy - 0.66);
            if (sx * sx + sy * sy).sqrt() < 0.2 {
                c = sun;
            }
            // skyline
            let h = 1.0 - fy;
            if blds.iter().any(|&(a, b, bh)| fx >= a && fx < b && h <= bh * 0.62 + 0.06) {
                c = bld;
            }
            if paused {
                // two pause bars
                if ((0.36..0.46).contains(&fx) || (0.54..0.64).contains(&fx))
                    && (0.28..0.72).contains(&fy) {
                        c = [1.0, 1.0, 1.0];
                    }
            }
            let a = (edge * if paused { 0.85 } else { 1.0 } * 255.0) as u8;
            data.extend_from_slice(&[a, (c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8]);
        }
    }
    data
}
