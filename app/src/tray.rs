//! System tray (StatusNotifierItem via ksni) for dynb.
//! Runs on its own thread; talks to the render loop through `Shared` atomics.

use std::{
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::Duration,
};

use ksni::{
    blocking::TrayMethods,
    menu::{RadioGroup, RadioItem, StandardItem, SubMenu},
    Icon, MenuItem, ToolTip,
};

pub const FPS_CHOICES: [u32; 6] = [60, 30, 20, 12, 10, 5];
pub const PRESETS: [&str; 1] = ["morning_city"];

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

/// Where the dynb repo lives (app/target/release/dynb -> repo root).
fn repo_dir() -> std::path::PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(r) = exe.ancestors().nth(4) {
            if r.join("hyprland/ctl.sh").exists() {
                return r.to_path_buf();
            }
        }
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
                if (0.36..0.46).contains(&fx) || (0.54..0.64).contains(&fx) {
                    if (0.28..0.72).contains(&fy) {
                        c = [1.0, 1.0, 1.0];
                    }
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
    stats: String,
}

impl DynbTray {
    fn toggle(&mut self) {
        let p = self.sh.paused.load(Relaxed);
        self.sh.paused.store(!p, Relaxed);
    }
}

impl ksni::Tray for DynbTray {
    fn id(&self) -> String {
        "dynb".into()
    }
    fn title(&self) -> String {
        "dynb wallpaper".into()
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
            title: if p { "dynb (paused)".into() } else { "dynb".into() },
            description: format!("{}\nclick: pause/resume, right-click: menu", self.stats),
            ..Default::default()
        }
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        self.toggle();
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let paused = self.sh.paused.load(Relaxed);
        let fps = self.sh.fps.load(Relaxed);
        let cur_preset = self.sh.preset.lock().map(|p| p.clone()).unwrap_or_default();
        let sel_fps = FPS_CHOICES.iter().position(|&f| f == fps).unwrap_or(usize::MAX);
        let sel_preset = PRESETS.iter().position(|&p| p == cur_preset).unwrap_or(usize::MAX);
        vec![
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
                label: "Preset".into(),
                submenu: vec![RadioGroup {
                    selected: sel_preset,
                    select: Box::new(|t: &mut Self, i| {
                        if let Some(p) = PRESETS.get(i) {
                            if t.sh.preset.lock().map(|c| *c != *p).unwrap_or(false) {
                                set_setting("PRESET", p);
                                restart_script("");
                            }
                        }
                    }),
                    options: PRESETS.iter().map(|p| RadioItem { label: p.to_string(), ..Default::default() }).collect(),
                }
                .into()],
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
            StandardItem {
                label: "Update from GitHub".into(),
                activate: Box::new(|_: &mut Self| {
                    let r = repo_dir();
                    restart_script(&format!(
                        "git -C '{}' pull --ff-only -q && notify-send dynb 'Updated from GitHub'; ",
                        r.display()
                    ))
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(|t: &mut Self| t.sh.quit.store(true, Relaxed)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// Optional prefix command, then ctl.sh restart, detached.
fn restart_script(prefix: &str) {
    let ctl = repo_dir().join("hyprland/ctl.sh");
    detached(&format!("sleep 0.2; {prefix}'{}' restart", ctl.display()));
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
pub fn spawn(sh: Arc<Shared>) {
    std::thread::spawn(move || {
        let tray = DynbTray { sh: sh.clone(), stats: "dynb: starting...".into() };
        let handle = match tray.spawn() {
            Ok(h) => h,
            Err(e) => {
                eprintln!("dynb: tray unavailable: {e}");
                return;
            }
        };
        let tck = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
        let mut prev_t = read_cpu_ticks().unwrap_or(0);
        let mut prev = std::time::Instant::now();
        let mut was_paused = sh.paused.load(Relaxed);
        let mut since_stats = 0u32;
        loop {
            std::thread::sleep(Duration::from_millis(250));
            if handle.is_closed() {
                return;
            }
            let p = sh.paused.load(Relaxed);
            since_stats += 1;
            let changed = p != was_paused;
            was_paused = p;
            if !changed && since_stats < 12 {
                continue; // stats every ~3 s, immediately on pause toggle
            }
            since_stats = 0;
            let now = std::time::Instant::now();
            let t = read_cpu_ticks().unwrap_or(prev_t);
            let secs = now.duration_since(prev).as_secs_f64().max(0.001);
            let cpu = (t.saturating_sub(prev_t)) as f64 / tck / secs * 100.0;
            prev_t = t;
            prev = now;
            let fps = if p {
                "paused".to_string()
            } else {
                let v = sh.screen_fps.lock().map(|v| v.clone()).unwrap_or_default();
                if v.is_empty() { "?".into() } else { v.iter().map(|f| format!("{f:.0}")).collect::<Vec<_>>().join("/") }
            };
            let stats = format!("CPU {cpu:.1}% of a core · RAM {} MB · drawn fps {fps}", read_rss_mb().unwrap_or(0));
            handle.update(|t: &mut DynbTray| t.stats = stats);
        }
    });
}
