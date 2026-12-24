//! System tray (StatusNotifierItem via ksni) for dynb.
//! Runs on its own thread; talks to the render loop through `Shared` atomics.

use std::{
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicI32, Ordering::Relaxed},
        Arc,
    },
    time::{Duration, Instant},
};

use ksni::{
    blocking::TrayMethods,
    menu::StandardItem,
    Icon, MenuItem, ToolTip,
};

use crate::{
    log,
    shared::*,
    icon::pixmap,
    tray::{self, Shared, REFRESH},
};

/// How often to look for a new release, and how soon to try again after a failed look.
const CHECK_EVERY_SECS: u64 = 6 * 3600;
const RETRY_SECS: u64 = 15 * 60;

fn check_failed(u: &Update) -> bool {
    u.result.starts_with("check failed")
}

fn check_due(u: &Update, now: u64) -> bool {
    now.saturating_sub(u.checked) >= if check_failed(u) { RETRY_SECS } else { CHECK_EVERY_SECS }
}

/// May `UPDATE=auto` install what the last check found? Only releases (main is not signed),
/// and not the one ctl.sh refused.
fn auto_installs(u: &Update, refused: &str) -> bool {
    u.ahead > 0 && u.latest != "main" && u.latest != refused.lines().next().unwrap_or_default().trim() && !check_failed(u)
}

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

/// Run a shell snippet fully detached (survives this process being killed).
fn detached(script: &str) {
    spawn_reaped(
        Command::new("setsid")
            .args(["sh", "-c", script])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null()),
    );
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
        let now = Instant::now();
        let secs = now.duration_since(self.cpu_prev.1).as_secs_f64();
        // a menu opened right after a refresh keeps the last figure (too short a window)
        if secs >= 1.0 {
            let t = read_cpu_ticks().unwrap_or(self.cpu_prev.0);
            let tck = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
            self.cpu_pct = (t.saturating_sub(self.cpu_prev.0) as f64 / tck / secs * 100.0) as f32;
            self.cpu_prev = (t, now);
        }
        self.stats = tray::stats(&self.sh, self.cpu_pct, read_rss_mb().unwrap_or(0));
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
        [22, 32, 48].map(|s| Icon { width: s, height: s, data: pixmap(s, p) }).into()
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
        _ => {
            log::error("the DynB window (dynb-store) is not built");
            detached("notify-send dynb 'dynb-store not built: run cargo build --release in engine/'")
        }
    }
}

/// Update check (ctl.sh) when auto-check is on and one is due. With
/// `UPDATE=auto` a new release is then installed, unless paused (the restart would resume).
fn maybe_check_updates(checking: &Arc<AtomicBool>, sh: &Arc<Shared>) {
    if get_setting("UPDATE").as_deref() == Some("off") || checking.load(Relaxed) {
        return;
    }
    if !check_due(&read_update(), unix_now()) {
        return;
    }
    checking.store(true, Relaxed);
    let (c, sh) = (checking.clone(), sh.clone());
    std::thread::spawn(move || {
        let ctl = repo_dir().join("engine/hyprland/ctl.sh");
        let _ = Command::new(ctl).arg("check").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        let refused = std::fs::read_to_string(cache_dir().join("refused")).unwrap_or_default();
        if get_setting("UPDATE").as_deref() == Some("auto") && auto_installs(&read_update(), &refused) && self_updates() && !sh.paused.load(Relaxed) {
            ctl_detached("update auto");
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
        let icon = DynbTray {
            sh: sh.clone(),
            cpu_prev: (read_cpu_ticks().unwrap_or(0), Instant::now()),
            cpu_pct: 0.0,
            stats: "DynB: starting...".into(),
            update: read_update(),
        };
        let checking = Arc::new(AtomicBool::new(false));
        let handle = match icon.spawn() {
            Ok(h) => h,
            Err(e) => {
                eprintln!("dynb: tray unavailable: {e}");
                log::write(&format!("tray unavailable: {e}"));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_check_is_retried_sooner() {
        let mut u = Update { checked: 1000, result: "up to date (v1.0.0)".into(), ..Default::default() };
        assert!(!check_due(&u, 1000 + RETRY_SECS) && check_due(&u, 1000 + CHECK_EVERY_SECS));
        u.result = "check failed (offline?)".into();
        assert!(!check_due(&u, 999 + RETRY_SECS) && check_due(&u, 1000 + RETRY_SECS));
    }

    #[test]
    fn auto_update_skips_refused_and_unchecked_releases() {
        let mut u = Update { ahead: 1, latest: "v2.0.0".into(), result: "update available".into(), ..Default::default() };
        assert!(auto_installs(&u, "") && auto_installs(&u, "v1.9.0\n"));
        assert!(!auto_installs(&u, "v2.0.0\n") && !auto_installs(&u, "v2.0.0\nits build failed\n"));
        u.result = "check failed (offline?)".into();
        assert!(!auto_installs(&u, ""));
    }

    #[test]
    fn finished_children_are_collected() {
        let file = std::env::temp_dir().join(format!("dynb-reap-{}", std::process::id()));
        detached(&format!("echo $$ > '{}'", file.display()));
        let gone = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            let pid = std::fs::read_to_string(&file).unwrap_or_default();
            // a zombie keeps its /proc entry
            pid.ends_with('\n') && !std::path::Path::new("/proc").join(pid.trim()).exists()
        });
        let _ = std::fs::remove_file(file);
        assert!(gone);
    }
}
