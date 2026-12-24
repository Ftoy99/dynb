//! What both system trays share: the state they read and the tooltip line.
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
