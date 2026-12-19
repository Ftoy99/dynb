//! System tray (StatusNotifierItem via ksni) for dynb.
//! Runs on its own thread; talks to the render loop through `Shared` atomics.

use std::{
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

use ksni::{
    blocking::TrayMethods,
    menu::StandardItem,
    Icon, MenuItem, ToolTip,
};

use crate::shared::*;

/// Engine update check interval (git fetch only).
const CHECK_EVERY_SECS: u64 = 6 * 3600;
/// Tray stats refresh while drawing. Paused: none (the menu refreshes when it opens).
const REFRESH: Duration = Duration::from_secs(5);

/// Write end of the render loop's wake pipe (-1 = none). The render loop sleeps
/// in poll() with no timer while paused; `poke` wakes it.
pub static WAKE_FD: AtomicI32 = AtomicI32::new(-1);

/// Wake the render loop (pause, fps or quit changed). Async-signal-safe.
pub fn poke() {
    let fd = WAKE_FD.load(Relaxed);
    if fd >= 0 {
        let b = 1u8;
        unsafe { libc::write(fd, &b as *const u8 as *const libc::c_void, 1) };
    }
}

/// State shared between the render loop and the tray thread.
pub struct Shared {
    pub paused: AtomicBool,
    pub fps: AtomicU32,
    pub quit: AtomicBool,
    /// drawn fps per screen, published by the render loop
    pub screen_fps: Mutex<Vec<f32>>,
}

/// Run a shell snippet fully detached (survives this process being killed).
fn detached(script: &str) {
    let _ = Command::new("setsid")
        .args(["sh", "-c", script])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn pixmap(size: i32, paused: bool) -> Icon {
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
    Icon { width: size, height: size, data }
}

struct DynbTray {
    sh: Arc<Shared>,
    /// CPU sample for the tooltip: (process ticks, when)
    cpu_prev: (u64, Instant),
    cpu_pct: f32,
    stats: String,
    update: Update,
}

impl DynbTray {
    fn toggle(&mut self) {
        let p = self.sh.paused.load(Relaxed);
        self.sh.paused.store(!p, Relaxed);
        poke();
    }
    /// Re-read stats and update state (a few small files).
    fn refresh(&mut self) {
        let p = self.sh.paused.load(Relaxed);
        let now = Instant::now();
        let secs = now.duration_since(self.cpu_prev.1).as_secs_f64();
        // a menu opened right after a refresh keeps the last figure (too short a window)
        if secs >= 1.0 {
            let t = read_cpu_ticks().unwrap_or(self.cpu_prev.0);
            let tck = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
            self.cpu_pct = (t.saturating_sub(self.cpu_prev.0) as f64 / tck / secs * 100.0) as f32;
            self.cpu_prev = (t, now);
        }
        let fps = if p {
            "paused".to_string()
        } else {
            let v = self.sh.screen_fps.lock().map(|v| v.clone()).unwrap_or_default();
            if v.is_empty() { "?".into() } else { v.iter().map(|f| format!("{f:.0}")).collect::<Vec<_>>().join("/") }
        };
        self.stats = format!(
            "DynB v{} · CPU {:.1}% of a core · RAM {} MB · drawn fps {fps}",
            env!("CARGO_PKG_VERSION"),
            self.cpu_pct,
            read_rss_mb().unwrap_or(0)
        );
        self.update = read_update();
    }
}

impl ksni::Tray for DynbTray {
    fn id(&self) -> String {
        "dynb".into()
    }
    fn title(&self) -> String {
        "DynB wallpaper".into()
    }
    fn icon_name(&self) -> String {
        String::new()
    }
    fn icon_pixmap(&self) -> Vec<Icon> {
        let p = self.sh.paused.load(Relaxed);
        vec![pixmap(22, p), pixmap(32, p), pixmap(48, p)]
    }
    fn tool_tip(&self) -> ToolTip {
        let p = self.sh.paused.load(Relaxed);
        ToolTip {
            title: if p { "DynB (paused)".into() } else { "DynB".into() },
            description: format!("{}\nclick: pause/resume, right-click: menu", self.stats),
            ..Default::default()
        }
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        self.toggle();
    }
    /// fresh stats when the menu opens (no polling needed while paused)
    fn menu_about_to_show(&mut self) {
        self.refresh();
    }
    /// Only the essentials: every option is in the DynB window.
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let item = |label: &str, activate: fn(&mut Self)| -> MenuItem<Self> {
            StandardItem { label: label.into(), activate: Box::new(activate), ..Default::default() }.into()
        };
        let mut items = vec![
            item("Open DynB…", |_| launch_store()),
            item(if self.sh.paused.load(Relaxed) { "Resume" } else { "Pause" }, |t| t.toggle()),
        ];
        if self.update.ahead > 0 {
            items.push(item(&format!("Update available ({})", self.update.latest), |_| ctl_detached("update")));
        }
        items.push(item("Quit", |t| {
            t.sh.quit.store(true, Relaxed);
            poke();
        }));
        items
    }
}

/// `ctl.sh <args>`, detached (survives a restart of this process).
fn ctl_detached(args: &str) {
    let ctl = repo_dir().join("engine/hyprland/ctl.sh");
    detached(&format!("'{}' {args}", ctl.display()));
}

/// Open the DynB window: backgrounds, settings, performance (separate process, own RAM).
fn launch_store() {
    let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("dynb-store")));
    match exe {
        Some(p) if p.exists() => detached(&format!("'{}'", p.display())),
        _ => detached("notify-send dynb 'dynb-store not built: run cargo build --release in engine/'"),
    }
}

/// Update check (ctl.sh) when auto-check is on and the last one is >= 6 h old. With
/// `UPDATE=auto` a new release is then installed, unless paused (the restart would resume).
/// Only releases: main is not signed.
fn maybe_check_updates(checking: &Arc<AtomicBool>, sh: &Arc<Shared>) {
    if get_setting("UPDATE").as_deref() == Some("off") || checking.load(Relaxed) {
        return;
    }
    if unix_now().saturating_sub(read_update().checked) < CHECK_EVERY_SECS {
        return;
    }
    checking.store(true, Relaxed);
    let (c, sh) = (checking.clone(), sh.clone());
    std::thread::spawn(move || {
        let ctl = repo_dir().join("engine/hyprland/ctl.sh");
        let _ = Command::new(ctl).arg("check").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        let u = read_update();
        if get_setting("UPDATE").as_deref() == Some("auto") && u.ahead > 0 && u.latest != "main" && self_updates() && !sh.paused.load(Relaxed) {
            ctl_detached("update");
        }
        c.store(false, Relaxed);
    });
}

fn read_cpu_ticks() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/stat").ok()?;
    // fields after the ")" of comm: state is index 0, utime 11, stime 12
    let rest = &s[s.rfind(')')? + 2..];
    let f: Vec<&str> = rest.split_whitespace().collect();
    Some(f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?)
}

fn read_rss_mb() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let l = s.lines().find(|l| l.starts_with("VmRSS:"))?;
    Some(l.split_whitespace().nth(1)?.parse::<u64>().ok()? / 1024)
}

/// Start the tray thread. Never fails the app: no watcher/dbus just means no tray.
/// It sleeps until the next refresh (every `REFRESH` while drawing, none while
/// paused) or until the render loop unparks it (pause toggled).
pub fn spawn(sh: Arc<Shared>) -> std::thread::Thread {
    std::thread::spawn(move || {
        let tray = DynbTray {
            sh: sh.clone(),
            cpu_prev: (read_cpu_ticks().unwrap_or(0), Instant::now()),
            cpu_pct: 0.0,
            stats: "DynB: starting...".into(),
            update: read_update(),
        };
        let checking = Arc::new(AtomicBool::new(false));
        let handle = match tray.spawn() {
            Ok(h) => h,
            Err(e) => {
                eprintln!("dynb: tray unavailable: {e}");
                return;
            }
        };
        loop {
            // paused: sleep until unparked (resume) or the update check is due
            let wait = if sh.paused.load(Relaxed) { Duration::from_secs(3600) } else { REFRESH };
            std::thread::park_timeout(wait);
            if handle.is_closed() {
                return;
            }
            maybe_check_updates(&checking, &sh);
            handle.update(|t: &mut DynbTray| t.refresh());
        }
    })
    .thread()
    .clone()
}
