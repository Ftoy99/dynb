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
    menu::{CheckmarkItem, RadioGroup, RadioItem, StandardItem, SubMenu},
    Icon, MenuItem, ToolTip,
};

pub const FPS_CHOICES: [u32; 3] = [120, 60, 30];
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
    pub preset: Mutex<String>,
}

pub fn settings_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    std::path::PathBuf::from(home).join(".config/dynb/settings")
}

pub fn get_setting(key: &str) -> Option<String> {
    let s = std::fs::read_to_string(settings_path()).ok()?;
    s.lines().rev().find_map(|l| l.strip_prefix(&format!("{key}=")).map(|v| v.trim().to_string()))
}

/// Backgrounds for the Preset menu: (id, label). Compiled-in ones that are the
/// default, installed (settings `PRESETS=a,b`) or local-only (not in the
/// catalogue `backgrounds/index.json`). Default first.
pub fn installed_presets() -> Vec<(String, String)> {
    let installed = get_setting("PRESETS").unwrap_or_default();
    let cur = get_setting("PRESET").unwrap_or_default();
    let cur = cur.trim_matches(|c| c == '"' || c == '\'');
    // tolerate quotes and space- or comma-separated lists
    let mut installed: Vec<&str> =
        installed.trim_matches(|c| c == '"' || c == '\'').split(|c: char| c == ',' || c.is_whitespace()).filter(|p| !p.is_empty()).collect();
    installed.push(cur);
    let index = std::fs::read_to_string(repo_dir().join("backgrounds/index.json")).unwrap_or_default();
    let mut v = vec![];
    for &(id, name, _) in crate::backgrounds::ALL {
        let local = !index.contains(&format!("\"{id}\""));
        // package install (.system): every built-in background is installed
        let sys = repo_dir().join(".system").exists();
        if sys || id == crate::backgrounds::DEFAULT || installed.contains(&id) || local {
            let label = if local { format!("{name} (local)") } else { name.to_string() };
            v.push((id.to_string(), label));
        }
    }
    v
}

fn home() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

fn runtime_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("dynb")
}

/// Last update check written by `ctl.sh check`: (checked epoch, newer available
/// (release: 1, main channel: commits), latest tag or "main").
fn read_update_cache() -> (u64, u32, String) {
    let s = std::fs::read_to_string(home().join(".cache/dynb/update")).unwrap_or_default();
    let get = |k: &str| s.lines().find_map(|l| l.strip_prefix(&format!("{k}="))).unwrap_or("").to_string();
    (get("checked").parse().unwrap_or(0), get("ahead").parse().unwrap_or(0), get("latest"))
}

/// Display name: "landmarks" -> "Landmarks", "hover_cars" -> "Hover cars".
fn cap(k: &str) -> String {
    let k = k.replace('_', " ");
    let mut c = k.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Usage submenu lines from the render loop's `usage` file (total first, flush/step last).
fn read_usage() -> Vec<String> {
    let Ok(s) = std::fs::read_to_string(runtime_dir().join("usage")) else {
        return vec!["no data yet".into()];
    };
    let (mut top, mut parts, mut bottom) = (vec![], vec![], vec![]);
    for l in s.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        match f.as_slice() {
            ["total", ms, ..] => top.push(format!("Total   {ms} ms / frame")),
            ["fps", v, ..] => top.push(format!("Drawn fps   {v}")),
            ["outputs", v, ..] => top.push(format!("Outputs   {v}")),
            [k, ms] => bottom.push(format!("{}   {ms} ms", cap(k))),
            [k, ms, sh, ..] => parts.push(format!("{}   {ms} ms  {}%", cap(k), sh.trim_end_matches('%'))),
            _ => {}
        }
    }
    if top.is_empty() && parts.is_empty() && bottom.is_empty() {
        return vec!["no data yet".into()];
    }
    top.into_iter().chain(parts).chain(bottom).collect()
}

/// Last line of the benchmark log written by `ctl.sh bench`.
fn read_last_bench() -> String {
    std::fs::read_to_string(home().join(".local/state/dynb/bench.log"))
        .ok()
        .and_then(|s| s.lines().last().map(|l| l.to_string()))
        .unwrap_or_else(|| "no benchmark yet".into())
}

/// Same KEY=value format ctl.sh/run.sh use.
pub fn set_setting(key: &str, val: &str) {
    let p = settings_path();
    let old = std::fs::read_to_string(&p).unwrap_or_default();
    let mut out = String::new();
    let mut found = false;
    for l in old.lines() {
        if l.starts_with(&format!("{key}=")) {
            out.push_str(&format!("{key}={val}\n"));
            found = true;
        } else {
            out.push_str(l);
            out.push('\n');
        }
    }
    if !found {
        out.push_str(&format!("{key}={val}\n"));
    }
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(&p, out);
}

/// Where the dynb repo lives: `$DYNB_REPO` (set by run.sh), else
/// engine/target/release/dynb -> repo root, else ~/dynb.
fn repo_dir() -> std::path::PathBuf {
    if let Some(r) = std::env::var_os("DYNB_REPO") {
        return r.into();
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(r) = exe.ancestors().nth(4)
            && r.join("engine/hyprland/ctl.sh").exists() {
                return r.to_path_buf();
            }
    std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("dynb")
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
    /// CPU sample for the stats line: (process ticks, when)
    cpu_prev: (u64, Instant),
    cpu_pct: f32,
    stats: String,
    /// (id, label) shown in the Preset menu
    installed: Vec<(String, String)>,
    usage: Vec<String>,
    last_bench: String,
    /// newer release found by the last check: (ahead, latest tag or "main")
    update_ahead: (u32, String),
    auto_check: bool,
}

impl DynbTray {
    fn toggle(&mut self) {
        let p = self.sh.paused.load(Relaxed);
        self.sh.paused.store(!p, Relaxed);
        poke();
    }
    /// Re-read stats, usage, presets, bench and update state (a few small files).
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
        self.installed = installed_presets();
        self.usage = read_usage();
        self.last_bench = read_last_bench();
        let u = read_update_cache();
        self.update_ahead = (u.1, u.2);
        self.auto_check = get_setting("UPDATE").as_deref() != Some("off");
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
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let paused = self.sh.paused.load(Relaxed);
        let fps = self.sh.fps.load(Relaxed);
        let cur_preset = self.sh.preset.lock().map(|p| p.clone()).unwrap_or_default();
        let sel_fps = FPS_CHOICES.iter().position(|&f| f == fps).unwrap_or(usize::MAX);
        let sel_preset = self.installed.iter().position(|p| p.0 == cur_preset).unwrap_or(usize::MAX);
        let mut usage: Vec<MenuItem<Self>> = self
            .usage
            .iter()
            .map(|l| StandardItem { label: l.clone(), enabled: false, ..Default::default() }.into())
            .collect();
        usage.push(MenuItem::Separator);
        usage.push(
            StandardItem {
                label: "Run benchmark (20 s)".into(),
                activate: Box::new(|_: &mut Self| ctl_detached("bench 20")),
                ..Default::default()
            }
            .into(),
        );
        usage.push(StandardItem { label: format!("last: {}", self.last_bench), enabled: false, ..Default::default() }.into());
        usage.push(
            StandardItem {
                label: "Copy result (for Claude)".into(),
                activate: Box::new(|_: &mut Self| ctl_detached("bench-copy")),
                ..Default::default()
            }
            .into(),
        );
        let mut items: Vec<MenuItem<Self>> = vec![
            StandardItem { label: self.stats.clone(), enabled: false, ..Default::default() }.into(),
            MenuItem::Separator,
            StandardItem {
                label: if paused { "Resume".into() } else { "Pause".into() },
                activate: Box::new(|t: &mut Self| t.toggle()),
                ..Default::default()
            }
            .into(),
            SubMenu {
                label: format!("FPS ({fps})"),
                submenu: vec![RadioGroup {
                    selected: sel_fps,
                    select: Box::new(|t: &mut Self, i| {
                        if let Some(&f) = FPS_CHOICES.get(i) {
                            t.sh.fps.store(f, Relaxed);
                            set_setting("FPS", &f.to_string());
                            poke();
                        }
                    }),
                    options: FPS_CHOICES
                        .iter()
                        .map(|f| RadioItem { label: format!("{f} fps"), ..Default::default() })
                        .collect(),
                }
                .into()],
                ..Default::default()
            }
            .into(),
            SubMenu {
                label: "Background".into(),
                submenu: vec![RadioGroup {
                    selected: sel_preset,
                    select: Box::new(|t: &mut Self, i| {
                        if let Some((p, _)) = t.installed.get(i).cloned()
                            && t.sh.preset.lock().map(|c| *c != p).unwrap_or(false) {
                                set_setting("PRESET", &p);
                                restart_script("");
                            }
                    }),
                    options: self.installed.iter().map(|p| RadioItem { label: p.1.clone(), ..Default::default() }).collect(),
                }
                .into()],
                ..Default::default()
            }
            .into(),
            SubMenu { label: "Usage".into(), submenu: usage, ..Default::default() }.into(),
            StandardItem {
                label: "Store…".into(),
                activate: Box::new(|_: &mut Self| launch_store()),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Restart".into(),
                activate: Box::new(|_: &mut Self| restart_script("")),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Auto-check for updates".into(),
                checked: self.auto_check,
                activate: Box::new(|t: &mut Self| {
                    t.auto_check = !t.auto_check;
                    set_setting("UPDATE", if t.auto_check { "engine" } else { "off" });
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(|t: &mut Self| {
                    t.sh.quit.store(true, Relaxed);
                    poke();
                }),
                ..Default::default()
            }
            .into(),
        ];
        if self.update_ahead.0 > 0 {
            let at = items.len() - 2;
            items.insert(
                at,
                StandardItem {
                    label: if self.update_ahead.1 == "main" {
                        format!("Update ({} new commits on main)", self.update_ahead.0)
                    } else {
                        format!("Update available ({})", self.update_ahead.1)
                    },
                    activate: Box::new(|_: &mut Self| ctl_detached("update")),
                    ..Default::default()
                }
                .into(),
            );
        }
        items
    }
}

/// Optional prefix command, then ctl.sh restart, detached.
fn restart_script(prefix: &str) {
    let ctl = repo_dir().join("engine/hyprland/ctl.sh");
    detached(&format!("sleep 0.2; {prefix}'{}' restart", ctl.display()));
}

/// `ctl.sh <args>`, detached (survives a restart of this process).
fn ctl_detached(args: &str) {
    let ctl = repo_dir().join("engine/hyprland/ctl.sh");
    detached(&format!("'{}' {args}", ctl.display()));
}

/// Open the preset store window (separate process, own RAM).
fn launch_store() {
    let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("dynb-store")));
    match exe {
        Some(p) if p.exists() => detached(&format!("'{}'", p.display())),
        _ => detached("notify-send dynb 'dynb-store not built: run cargo build --release in engine/'"),
    }
}

/// Engine update check (git fetch via ctl.sh) when auto-check is on and the last one is >= 6 h old.
fn maybe_check_updates(checking: &Arc<AtomicBool>) {
    if get_setting("UPDATE").as_deref() == Some("off") || checking.load(Relaxed) {
        return;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if now.saturating_sub(read_update_cache().0) < CHECK_EVERY_SECS {
        return;
    }
    checking.store(true, Relaxed);
    let c = checking.clone();
    std::thread::spawn(move || {
        let ctl = repo_dir().join("engine/hyprland/ctl.sh");
        let _ = Command::new(ctl).arg("check").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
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
            installed: installed_presets(),
            usage: read_usage(),
            last_bench: read_last_bench(),
            update_ahead: { let u = read_update_cache(); (u.1, u.2) },
            auto_check: get_setting("UPDATE").as_deref() != Some("off"),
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
            maybe_check_updates(&checking);
            handle.update(|t: &mut DynbTray| t.refresh());
        }
    })
    .thread()
    .clone()
}
