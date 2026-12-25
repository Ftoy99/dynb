//! dynb-store: the DynB window (backgrounds, settings, performance) for the dynb wallpaper.
//! Separate process so the wallpaper's RAM is not affected. Reads the catalogue
//! (backgrounds/index.json) and the previews (backgrounds/<id>/preview.png) from
//! GitHub; nothing else is downloaded until Install (ctl.sh install: sparse
//! checkout of that one folder). Previews are cached in ~/.cache/dynb/previews.
//! Folders in the local repo that are not in the catalogue show as "Local".
//! Windows: every background is built into the zip, so nothing is fetched or installed,
//! and win.rs does what ctl.sh does.

// no console window behind the store
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::{
    collections::HashMap,
    process::Stdio,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
#[cfg(not(windows))]
use std::{
    path::{Path, PathBuf},
    process::Command,
};

#[path = "../../src/icon.rs"]
mod icon;
#[path = "../../src/log.rs"]
mod log;
#[path = "../../src/shared.rs"]
mod shared;
#[cfg(any(windows, test))]
mod win;

use eframe::egui::{self, Color32, RichText, Vec2};
use serde::Deserialize;
use shared::*;

#[cfg(not(windows))]
const RAW: &str = "https://raw.githubusercontent.com/Ftoy99/dynb/";
const LATEST: &str = "https://api.github.com/repos/Ftoy99/dynb/releases/latest";
const DEFAULT_PRESET: &str = "koi_pond";

// wallpaper theme: dark navy, pink + cyan accents
const BG: Color32 = Color32::from_rgb(0x0e, 0x12, 0x2b);
const CARD: Color32 = Color32::from_rgb(0x18, 0x1e, 0x42);
const CARD_HI: Color32 = Color32::from_rgb(0x22, 0x29, 0x5a);
const PINK: Color32 = Color32::from_rgb(0xff, 0x8f, 0xd1);
const CYAN: Color32 = Color32::from_rgb(0x6f, 0xe3, 0xf5);
const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe8, 0xf5);
const DIM: Color32 = Color32::from_rgb(0x9a, 0xa0, 0xc8);

#[derive(Deserialize, Clone, Debug)]
struct Preset {
    id: String,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    version: String,
    /// oldest DynB release that can run it
    #[serde(default)]
    min_dynb: String,
    #[serde(default)]
    default: bool,
    /// not in the catalogue: a folder only in the local repo
    #[serde(skip)]
    local: bool,
}

#[derive(Deserialize)]
struct Index {
    backgrounds: Vec<Preset>,
}

fn installed() -> Vec<String> {
    let mut v = vec![DEFAULT_PRESET.to_string()];
    v.extend(installed_setting());
    v.extend(get_setting("PRESET"));
    v
}

// ---- ctl.sh ----

#[cfg(not(windows))]
fn ctl() -> PathBuf {
    repo_dir().join("engine/hyprland/ctl.sh")
}

#[cfg(windows)]
fn ctl_detached(args: &[&str]) {
    win::ctl(args);
}

/// Run `ctl.sh args` detached (it may restart the wallpaper).
#[cfg(not(windows))]
fn ctl_detached(args: &[&str]) {
    spawn_reaped(Command::new("setsid").arg(ctl()).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()));
}

/// The new program, when an update replaced the one this window runs. Linux marks the old path.
#[cfg(not(windows))]
fn replaced(exe: &Path) -> Option<PathBuf> {
    let new = PathBuf::from(exe.to_str()?.strip_suffix(" (deleted)")?);
    new.is_file().then_some(new)
}

#[derive(Clone)]
enum Job {
    Idle,
    Running(Instant),
    Done(String),
}

/// Run `ctl.sh args` on a worker thread; output lands in `slot`.
fn ctl_job(args: Vec<String>, slot: Arc<Mutex<Job>>, ctx: egui::Context) {
    *slot.lock().unwrap() = Job::Running(Instant::now());
    std::thread::spawn(move || {
        #[cfg(windows)]
        let txt = win::ctl(&args.iter().map(String::as_str).collect::<Vec<_>>());
        #[cfg(not(windows))]
        let out = Command::new(ctl()).args(&args).stdin(Stdio::null()).output();
        #[cfg(not(windows))]
        let txt = match out {
            Ok(o) => {
                // progress goes to stdout, the reason of a failure to stderr
                let (a, b) = if o.status.success() { (o.stdout, o.stderr) } else { (o.stderr, o.stdout) };
                let s = String::from_utf8_lossy(&a).trim().to_string();
                if s.is_empty() { String::from_utf8_lossy(&b).trim().to_string() } else { s }
            }
            Err(e) => {
                log::error(&format!("cannot run ctl.sh: {e}"));
                format!("failed to run ctl.sh: {e}")
            }
        };
        *slot.lock().unwrap() = Job::Done(txt);
        ctx.request_repaint();
    });
}

// ---- catalogue fetch ----

const MAX_BYTES: usize = 4 << 20;

fn http_get(url: &str) -> Option<Vec<u8>> {
    #[cfg(not(windows))]
    let mut curl = Command::new("curl");
    #[cfg(windows)]
    let mut curl = win::curl();
    let out = curl
        .args(["-fsSL", "--proto", "=https", "--max-time", "8", "--max-filesize", &MAX_BYTES.to_string(), "--", url])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    (out.status.success() && out.stdout.len() <= MAX_BYTES).then_some(out.stdout)
}

struct Catalogue {
    /// catalogue entries, then local-only folders
    presets: Vec<Preset>,
    /// "GitHub" or "local copy (GitHub unreachable)"
    source: String,
    thumbs: HashMap<String, egui::ColorImage>,
}

fn decode_png(bytes: &[u8]) -> Option<egui::ColorImage> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw()))
}

fn load_local_index() -> Vec<Preset> {
    std::fs::read_to_string(repo_dir().join("backgrounds/index.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Index>(&s).ok())
        .map(|i| i.backgrounds)
        .unwrap_or_default()
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Does it need a newer DynB than this one?
fn too_new(min_dynb: &str, have: &str) -> bool {
    let ver = |s: &str| s.split('.').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u32>>();
    ver(min_dynb) > ver(have)
}

/// Cache file name of a preview. The version is free text from the catalogue, so anything
/// that could leave the cache folder (slashes) or is odd in a file name becomes `_`.
#[cfg(any(not(windows), test))]
fn preview_file(id: &str, version: &str) -> String {
    let v: String = version.chars().take(32).map(|c| if c.is_ascii_alphanumeric() || ".-_".contains(c) { c } else { '_' }).collect();
    format!("{id}-{v}.png")
}

/// Background folders checked out in the local repo (manifest + src/mod.rs).
#[cfg(not(windows))]
fn local_folders() -> Vec<Preset> {
    let mut v = vec![];
    let Ok(rd) = std::fs::read_dir(repo_dir().join("backgrounds")) else { return v };
    for e in rd.flatten() {
        let d = e.path();
        if !d.join("src/mod.rs").is_file() {
            continue;
        }
        let id = e.file_name().to_string_lossy().to_string();
        let Some(mut p) = std::fs::read_to_string(d.join("manifest.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Preset>(&s).ok())
        else {
            continue;
        };
        p.id = id;
        v.push(p);
    }
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v
}

/// The backgrounds built into this zip: the index entries that came with a preview.
#[cfg(windows)]
fn fetch_catalogue() -> Catalogue {
    let mut presets = load_local_index();
    let mut thumbs = HashMap::new();
    presets.retain(|p| {
        let dir = repo_dir().join("backgrounds").join(&p.id);
        if !safe_id(&p.id) {
            return false;
        }
        let Ok(bytes) = std::fs::read(dir.join("preview.png")) else { return false };
        if let Some(img) = decode_png(&bytes) {
            thumbs.insert(p.id.clone(), img);
        }
        true
    });
    Catalogue { presets, source: "built in".into(), thumbs }
}

/// Git ref the catalogue is read at: the latest release tag, or main before the first release.
#[cfg(not(windows))]
fn catalogue_ref() -> String {
    http_get(LATEST)
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|j| j.get("tag_name").and_then(|t| t.as_str()).map(String::from))
        .filter(|t| t.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)))
        .unwrap_or_else(|| "main".into())
}

#[cfg(not(windows))]
fn fetch_catalogue() -> Catalogue {
    let rf = catalogue_ref();
    let remote = http_get(&format!("{RAW}{rf}/backgrounds/index.json")).and_then(|b| serde_json::from_slice::<Index>(&b).ok());
    let (mut presets, online, source) = match remote {
        Some(i) => (i.backgrounds, true, "GitHub".to_string()),
        None => {
            log::error("cannot reach GitHub, showing the local catalogue");
            (load_local_index(), false, "local copy (GitHub unreachable)".to_string())
        }
    };
    presets.retain(|p| safe_id(&p.id));
    for mut l in local_folders() {
        if !presets.iter().any(|p| p.id == l.id) {
            l.local = true;
            presets.push(l);
        }
    }
    let cache = cache_dir().join("previews");
    let _ = std::fs::create_dir_all(&cache);
    let mut thumbs = HashMap::new();
    for p in &presets {
        let local = repo_dir().join(format!("backgrounds/{}/preview.png", p.id));
        let bytes = if p.local {
            std::fs::read(&local).ok()
        } else {
            // cached per id + version; only the preview is fetched, never code or assets
            let cached = cache.join(preview_file(&p.id, &p.version));
            std::fs::read(&cached)
                .ok()
                .or_else(|| {
                    let b = if online { http_get(&format!("{RAW}{rf}/backgrounds/{}/preview.png", p.id)) } else { None }?;
                    let _ = std::fs::write(&cached, &b);
                    Some(b)
                })
                .or_else(|| std::fs::read(&local).ok())
        };
        if let Some(img) = bytes.as_deref().and_then(decode_png) {
            thumbs.insert(p.id.clone(), img);
        }
    }
    Catalogue { presets, source, thumbs }
}

// ---- usage / bench / update files ----

type Rows = Vec<(String, String, String)>;

fn read_usage() -> Rows {
    let s = std::fs::read_to_string(runtime_dir().join("usage")).unwrap_or_default();
    let (mut top, mut parts, mut bottom) = (vec![], vec![], vec![]);
    for l in s.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        match f.as_slice() {
            ["total", ms, ..] => top.push(("Total".into(), format!("{ms} ms"), String::new())),
            ["fps", v, ..] => top.push(("Drawn fps".into(), v.to_string(), String::new())),
            [k, ms] => bottom.push((cap(k), format!("{ms} ms"), String::new())),
            [k, ms, sh, ..] => parts.push((cap(k), format!("{ms} ms"), format!("{}%", sh.trim_end_matches('%')))),
            _ => {}
        }
    }
    top.into_iter().chain(parts).chain(bottom).collect()
}

fn read_bench() -> Rows {
    let s = std::fs::read_to_string(runtime_dir().join("bench.txt")).unwrap_or_default();
    s.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            match f.as_slice() {
                ["part", k, ms, sh, ..] => Some((cap(k), format!("{ms} ms"), format!("{sh}%"))),
                ["cpu", v, ..] => Some(("CPU".into(), format!("{v}% of a core"), String::new())),
                ["rss_avg", v, ..] => Some(("RAM avg".into(), format!("{v} MB"), String::new())),
                ["rss_peak", v, ..] => Some(("RAM peak".into(), format!("{v} MB"), String::new())),
                [k @ ("flush" | "step" | "swap" | "total"), ms] => Some((cap(k), format!("{ms} ms"), String::new())),
                [k @ ("date" | "mode" | "background" | "fps" | "outputs" | "gl_renderer" | "commit"), rest @ ..] => {
                    Some((cap(k), rest.join(" "), String::new()))
                }
                _ => None,
            }
        })
        .collect()
}

/// The last update check in words.
fn update_text(u: &Update) -> String {
    if u.checked == 0 {
        return "never checked".into();
    }
    let ago = unix_now().saturating_sub(u.checked);
    let ago = if ago < 120 {
        format!("{ago} s ago")
    } else if ago < 7200 {
        format!("{} min ago", ago / 60)
    } else {
        format!("{} h ago", ago / 3600)
    };
    format!("{} ({ago})", u.result)
}

// ---- app ----

struct Store {
    cat: Arc<Mutex<Option<Catalogue>>>,
    textures: HashMap<String, egui::TextureHandle>,
    installed: Vec<String>,
    current: String,
    auto_check: bool,
    auto_install: bool,
    same: bool,
    update: Update,
    usage: Rows,
    bench: Rows,
    check_job: Arc<Mutex<Job>>,
    /// fps, monitors, pause, restart
    wall_job: Arc<Mutex<Job>>,
    fps: String,
    paused: bool,
    bench_job: Arc<Mutex<Job>>,
    /// install/remove (ctl.sh: sparse checkout + rebuild, can take minutes)
    pkg_job: Arc<Mutex<Job>>,
    pkg_what: String,
    note: String,
    bench_msg: String,
    /// Performance tab shown instead of Backgrounds
    perf: bool,
    #[cfg(windows)]
    autostart: bool,
    last_poll: Instant,
}

impl Store {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // the palette is dark: never follow a light system theme (the Windows default)
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = BG;
        v.extreme_bg_color = Color32::from_rgb(0x09, 0x0c, 0x1e);
        v.selection.bg_fill = PINK.gamma_multiply(0.6);
        v.hyperlink_color = CYAN;
        v.widgets.inactive.weak_bg_fill = CARD_HI;
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x34, 0x3c, 0x7a);
        v.widgets.active.weak_bg_fill = PINK.gamma_multiply(0.5);
        v.override_text_color = Some(TEXT);
        cc.egui_ctx.set_visuals(v);

        let cat = Arc::new(Mutex::new(None));
        let (c, ctx) = (cat.clone(), cc.egui_ctx.clone());
        std::thread::spawn(move || {
            let r = fetch_catalogue();
            *c.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
        #[allow(unused_mut)]
        let mut store = Store {
            cat,
            textures: HashMap::new(),
            installed: installed(),
            current: get_setting("PRESET").unwrap_or_else(|| DEFAULT_PRESET.into()),
            auto_check: get_setting("UPDATE").as_deref() != Some("off"),
            auto_install: get_setting("UPDATE").as_deref() == Some("auto"),
            same: get_setting("MONITORS").as_deref() == Some("same"),
            wall_job: Arc::new(Mutex::new(Job::Idle)),
            fps: get_setting("FPS").unwrap_or_default(),
            paused: paused(),
            update: read_update(),
            usage: read_usage(),
            bench: read_bench(),
            check_job: Arc::new(Mutex::new(Job::Idle)),
            bench_job: Arc::new(Mutex::new(Job::Idle)),
            pkg_job: Arc::new(Mutex::new(Job::Idle)),
            pkg_what: String::new(),
            note: String::new(),
            bench_msg: String::new(),
            perf: false,
            #[cfg(windows)]
            autostart: win::autostart(),
            last_poll: Instant::now(),
        };
        // the Windows tray has no update check of its own: do it when the window opens
        #[cfg(windows)]
        if store.auto_check && unix_now().saturating_sub(store.update.checked) >= 6 * 3600 {
            ctl_job(vec!["check".into()], store.check_job.clone(), cc.egui_ctx.clone());
        }
        store
    }

    fn use_preset(&mut self, id: &str) {
        self.current = id.to_string();
        ctl_detached(&["use", id]);
        self.note = format!("using {id}, wallpaper restarting");
    }

    fn pkg(&mut self, ctx: &egui::Context, verb: &str, p: &Preset) {
        self.pkg_what = format!("{verb} {}", p.name);
        ctl_job(vec![verb.into(), p.id.clone()], self.pkg_job.clone(), ctx.clone());
    }

    fn card(&mut self, ui: &mut egui::Ui, p: &Preset, width: f32) {
        let is_inst = self.installed.contains(&p.id);
        let is_cur = self.current == p.id;
        let is_inst = is_inst || p.local || cfg!(windows);
        let is_default = p.default || p.id == DEFAULT_PRESET;
        let busy = matches!(*self.pkg_job.lock().unwrap(), Job::Running(_));
        egui::Frame::new()
            .fill(CARD)
            .corner_radius(10.0)
            .inner_margin(10.0)
            .stroke(egui::Stroke::new(1.0, if is_cur { PINK } else { CARD_HI }))
            .show(ui, |ui| {
                ui.set_width(width);
                let size = Vec2::new(width, width * 9.0 / 16.0);
                match self.textures.get(&p.id) {
                    Some(t) => {
                        ui.add(egui::Image::new(t).fit_to_exact_size(size).corner_radius(6.0));
                    }
                    None => {
                        let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                        ui.painter().rect_filled(r, 6.0, CARD_HI);
                        ui.painter().text(
                            r.center(),
                            egui::Align2::CENTER_CENTER,
                            "no preview",
                            egui::FontId::proportional(13.0),
                            DIM,
                        );
                    }
                }
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&p.name).size(17.0).strong().color(TEXT));
                    if is_default {
                        tag(ui, "Default", CYAN);
                    }
                    if p.local {
                        tag(ui, "Local", CYAN);
                    }
                    if is_cur {
                        tag(ui, "In use", PINK);
                    } else if is_inst {
                        tag(ui, "Installed", DIM);
                    }
                });
                let by = if p.author.is_empty() { String::new() } else { format!(" · {}", p.author) };
                let newer = too_new(&p.min_dynb, env!("CARGO_PKG_VERSION"));
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("v{}{by}", p.version)).size(11.0).color(DIM));
                    if !p.min_dynb.is_empty() {
                        ui.label(RichText::new(format!("needs DynB {}+", p.min_dynb)).size(11.0).color(if newer { PINK } else { DIM }));
                    }
                });
                ui.add_space(2.0);
                ui.label(RichText::new(&p.description).size(12.5).color(TEXT));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!busy, |ui| {
                        if !is_inst
                            && accent_button(ui, if newer { "Update DynB + install" } else { "Install" }, CYAN)
                                .on_hover_text("downloads this background and rebuilds; updates DynB first if needed")
                                .clicked()
                        {
                            self.pkg(ui.ctx(), "install", p);
                        }
                        if is_inst && !is_default && !p.local && !cfg!(windows) && ui.button("Remove").clicked() {
                            self.pkg(ui.ctx(), "remove", p);
                        }
                        if is_inst && !is_cur && accent_button(ui, "Use", PINK).clicked() {
                            self.use_preset(&p.id);
                        }
                    });
                });
            });
    }

    /// Every option, one row per subject.
    fn options(&mut self, ui: &mut egui::Ui) {
        let running = |j: &Arc<Mutex<Job>>| matches!(*j.lock().unwrap(), Job::Running(_));
        egui::Frame::new().fill(CARD).corner_radius(10.0).inner_margin(12.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            option_row(ui, "Wallpaper", |ui| {
                let mut run = None;
                ui.add_enabled_ui(!running(&self.wall_job), |ui| {
                    for f in ["30", "60", "120"] {
                        if ui.selectable_label(self.fps == f, format!("{f} fps")).clicked() && self.fps != f {
                            self.fps = f.into();
                            run = Some(vec!["fps", f]);
                        }
                    }
                    let mut each = !self.same;
                    if ui.checkbox(&mut each, "Different scene on each monitor").on_hover_text("off: one scene for all monitors, less CPU and memory").changed() {
                        self.same = !each;
                        run = Some(vec!["monitors", if each { "different" } else { "same" }]);
                    }
                    if ui.button(if self.paused { "Resume" } else { "Pause" }).clicked() {
                        run = Some(vec![if self.paused { "resume" } else { "pause" }]);
                        self.paused = !self.paused;
                    }
                    if ui.button("Restart").clicked() {
                        run = Some(vec!["restart"]);
                        self.paused = false;
                    }
                    if ui.button("Open log").on_hover_text("what DynB did, for bug reports").clicked() {
                        self.note = format!("log: {}", log::scrub(&log::path().display().to_string()));
                        open_log();
                    }
                });
                #[cfg(windows)]
                if ui.checkbox(&mut self.autostart, "Start with Windows").changed() {
                    win::set_autostart(self.autostart);
                    self.autostart = win::autostart();
                }
                if let Some(args) = run {
                    ctl_job(args.into_iter().map(String::from).collect(), self.wall_job.clone(), ui.ctx().clone());
                }
            });
            option_row(ui, "Updates", |ui| {
                if ui.checkbox(&mut self.auto_check, "Check automatically").changed() {
                    self.auto_install = false;
                    set_setting("UPDATE", if self.auto_check { "engine" } else { "off" });
                }
                let on = self.auto_check && self_updates();
                if !cfg!(windows) && ui.add_enabled(on, egui::Checkbox::new(&mut self.auto_install, "Install automatically")).changed() {
                    set_setting("UPDATE", if self.auto_install { "auto" } else { "engine" });
                }
                let job = self.check_job.lock().unwrap().clone();
                if ui.add_enabled(!matches!(job, Job::Running(_)), egui::Button::new("Check now")).clicked() {
                    ctl_job(vec!["check".into()], self.check_job.clone(), ui.ctx().clone());
                }
                if self.update.ahead > 0 {
                    let tag = self.update.latest.clone();
                    let free = !running(&self.pkg_job);
                    if ui.add_enabled_ui(free, |ui| accent_button(ui, &format!("Update available ({tag})"), PINK)).inner.clicked() {
                        // on the UI thread: ShellExecute wants the COM setup winit did there
                        #[cfg(windows)]
                        {
                            self.note = win::ctl(&["update"]);
                        }
                        #[cfg(not(windows))]
                        {
                            self.pkg_what = format!("update to {tag}");
                            ctl_job(vec!["update".into()], self.pkg_job.clone(), ui.ctx().clone());
                        }
                    }
                }
                let shown = match job {
                    Job::Running(_) => "checking…".to_string(),
                    Job::Done(r) => r,
                    Job::Idle => update_text(&self.update),
                };
                ui.label(RichText::new(shown).size(12.0).color(DIM));
            });
            #[cfg(not(windows))]
            option_row(ui, "Benchmark", |ui| {
                let job = self.bench_job.lock().unwrap().clone();
                let busy = matches!(job, Job::Running(_));
                if ui.add_enabled(!busy, egui::Button::new("Run benchmark")).on_hover_text("measures the running wallpaper for 20 s").clicked() {
                    self.bench_msg.clear();
                    ctl_job(vec!["bench".into(), "20".into()], self.bench_job.clone(), ui.ctx().clone());
                }
                if ui.add_enabled(!busy, egui::Button::new("Copy result")).on_hover_text("the last benchmark as a Markdown table").clicked() {
                    ctl_detached(&["bench-copy"]);
                }
                if let Job::Running(t) = job {
                    ui.label(RichText::new(format!("running… {} / 20 s", t.elapsed().as_secs())).size(12.0).color(DIM));
                } else if !self.bench_msg.is_empty() {
                    ui.label(RichText::new(&self.bench_msg).size(12.0).color(PINK));
                }
            });
        });
    }

    /// Performance tab: live cost per part and the last benchmark.
    fn performance(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new().fill(CARD).corner_radius(10.0).inner_margin(10.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            // no benchmark on Windows, so no column for its result
            let n = if ui.available_width() < 700.0 || cfg!(windows) { 1 } else { 2 };
            ui.columns(n, |cols| {
                table(&mut cols[0], "Live: what each part costs per frame", &self.usage, "no data yet");
                if !cfg!(windows) {
                    table(&mut cols[n - 1], "Last benchmark", &self.bench, "no benchmark yet");
                }
            });
        });
    }
}

/// Display name: "landmarks" -> "Landmarks", "hover_cars" -> "Hover cars".
fn cap(k: &str) -> String {
    let k = k.replace('_', " ");
    let mut c = k.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn open_log() {
    #[cfg(windows)]
    win::open(&log::path());
    #[cfg(not(windows))]
    spawn_reaped(Command::new("xdg-open").arg(log::path()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()));
}

fn set_setting(key: &str, val: &str) {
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
    if let Err(e) = std::fs::write(&p, out) {
        log::error(&format!("cannot save the settings: {e}"));
    }
}

/// Ids in the `PRESETS` setting (comma- or space-separated).
fn installed_setting() -> Vec<String> {
    let s = get_setting("PRESETS").unwrap_or_default();
    s.split([',', ' ']).filter(|p| !p.is_empty()).map(String::from).collect()
}

const GAP: f32 = 12.0;

/// Cards per row and the width inside each card (320 at most) for this much room.
fn card_grid(room: f32) -> (usize, f32) {
    const EDGE: f32 = 22.0; // card margin + border, both sides
    let cols = ((room + GAP) / (240.0 + EDGE + GAP)).floor().max(1.0);
    (cols as usize, ((room + GAP) / cols - GAP - EDGE).floor().min(320.0))
}

/// A label in its own column, then controls that wrap beside it.
fn option_row(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(76.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(76.0);
            ui.label(RichText::new(name).strong().color(CYAN));
        });
        ui.horizontal_wrapped(add);
    });
}

fn paused() -> bool {
    std::fs::read_to_string(runtime_dir().join("state")).is_ok_and(|s| s.trim() == "paused")
}

fn tag(ui: &mut egui::Ui, text: &str, c: Color32) {
    egui::Frame::new()
        .fill(c.gamma_multiply(0.18))
        .stroke(egui::Stroke::new(1.0, c))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(6, 1))
        .show(ui, |ui| ui.label(RichText::new(text).size(11.0).color(c)));
}

fn accent_button(ui: &mut egui::Ui, text: &str, c: Color32) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(BG).strong()).fill(c))
}

fn table(ui: &mut egui::Ui, title: &str, rows: &Rows, empty: &str) {
    ui.label(RichText::new(title).size(12.0).color(DIM));
    if rows.is_empty() {
        ui.label(RichText::new(empty).size(12.0).color(DIM));
        return;
    }
    // long values wrap: room left beside the name and the share column
    let value = (ui.available_width() - 190.0).max(80.0);
    egui::Grid::new(title).num_columns(3).max_col_width(value).spacing([14.0, 2.0]).striped(true).show(ui, |ui| {
        for (a, b, c) in rows {
            ui.label(RichText::new(a).size(12.0).monospace());
            ui.label(RichText::new(b).size(12.0).monospace().color(CYAN));
            ui.label(RichText::new(c).size(12.0).monospace().color(PINK));
            ui.end_row();
        }
    });
}

impl eframe::App for Store {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // poll local files every ~3 s (usage file cadence)
        if self.last_poll.elapsed() >= Duration::from_secs(3) {
            self.last_poll = Instant::now();
            self.usage = read_usage();
            self.fps = get_setting("FPS").unwrap_or_default();
            self.paused = paused();
            self.update = read_update();
            self.installed = installed();
            self.current = get_setting("PRESET").unwrap_or_else(|| DEFAULT_PRESET.into());
            // after an update this is still the old window, with the old version on top
            #[cfg(not(windows))]
            if ![&self.pkg_job, &self.wall_job, &self.bench_job].iter().any(|j| matches!(*j.lock().unwrap(), Job::Running(_)))
                && let Some(new) = std::env::current_exe().ok().and_then(|e| replaced(&e))
                && Command::new(new).stdin(Stdio::null()).spawn().is_ok()
            {
                log::write("DynB was updated: opening the new window");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        // a finished benchmark: show its table right away
        let finished = {
            let mut j = self.bench_job.lock().unwrap();
            match std::mem::replace(&mut *j, Job::Idle) {
                Job::Done(t) => Some(t),
                other => {
                    *j = other;
                    None
                }
            }
        };
        if let Some(t) = finished {
            self.bench = read_bench();
            self.bench_msg = if t.contains("not running") || t.contains("exited") { t } else { String::new() };
            self.perf = true;
        }
        // a finished install/remove: show its output, re-read installed + local folders
        let pkg_done = {
            let mut j = self.pkg_job.lock().unwrap();
            match std::mem::replace(&mut *j, Job::Idle) {
                Job::Done(t) => Some(t),
                other => {
                    *j = other;
                    None
                }
            }
        };
        if let Some(t) = pkg_done {
            self.note = format!("{}: {}", self.pkg_what, t.lines().last().unwrap_or(""));
            self.installed = installed();
            self.update = read_update();
            let (c, ctx2) = (self.cat.clone(), ctx.clone());
            std::thread::spawn(move || {
                let r = fetch_catalogue();
                *c.lock().unwrap() = Some(r);
                ctx2.request_repaint();
            });
        }
        if let Job::Running(t) = &*self.pkg_job.lock().unwrap() {
            self.note = format!("{}… {} s (may download or rebuild)", self.pkg_what, t.elapsed().as_secs());
        }
        let running = matches!(*self.bench_job.lock().unwrap(), Job::Running(_))
            || matches!(*self.pkg_job.lock().unwrap(), Job::Running(_));
        ctx.request_repaint_after(Duration::from_secs(if running { 1 } else { 3 }));

        let mut source = String::new();
        let mut presets = vec![];
        if let Some(c) = self.cat.lock().unwrap().as_mut() {
            source = c.source.clone();
            presets = c.presets.clone();
            for (id, img) in c.thumbs.drain() {
                let t = ctx.load_texture(format!("thumb-{id}"), img, egui::TextureOptions::LINEAR);
                self.textures.insert(id, t);
            }
        }

        egui::Frame::new().fill(BG).inner_margin(16.0).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("DynB").size(26.0).strong().color(PINK));
                    ui.label(RichText::new(concat!("v", env!("CARGO_PKG_VERSION"))).size(13.0).color(DIM));
                    for (perf, name) in [(false, "Backgrounds"), (true, "Performance")] {
                        let on = self.perf == perf;
                        if ui.selectable_label(on, RichText::new(name).size(18.0).color(if on { TEXT } else { DIM })).clicked() {
                            self.perf = perf;
                        }
                    }
                });
                ui.add_space(8.0);
                self.options(ui);
                ui.add_space(10.0);
                if !self.note.is_empty() {
                    ui.label(RichText::new(&self.note).size(12.0).color(CYAN));
                    ui.add_space(8.0);
                }
                if self.perf {
                    self.performance(ui);
                    return;
                }
                let s = if source.is_empty() {
                    "loading catalogue…".to_string()
                } else if cfg!(windows) {
                    "Every background is built into this version.".to_string()
                } else {
                    format!("Catalogue: {source}. New backgrounds are never added on their own.")
                };
                ui.label(RichText::new(s).size(12.0).color(DIM));
                ui.add_space(4.0);
                let (cols, width) = card_grid(ui.available_width());
                for row in presets.chunks(cols) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        for p in row {
                            // vertical so the card stacks image / title / text / buttons
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                self.card(ui, p, width)
                            });
                        }
                    });
                    ui.add_space(GAP);
                }
            });
        });
    }
}

fn main() -> eframe::Result {
    log::start("store");
    // the icon comes as A, R, G, B
    let mut rgba = icon::pixmap(64, false);
    rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.rotate_left(1));
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DynB")
            .with_app_id("dynb-store")
            .with_icon(egui::IconData { rgba, width: 64, height: 64 })
            .with_inner_size([760.0, 720.0])
            .with_min_inner_size([420.0, 400.0]),
        ..Default::default()
    };
    let r = eframe::run_native("dynb-store", opts, Box::new(|cc| Ok(Box::new(Store::new(cc)))));
    match &r {
        Ok(()) => log::write("stopped: window closed"),
        Err(e) => log::write(&format!("stopped: cannot open the window: {e}")),
    }
    r
}

#[cfg(test)]
mod tests {
    use super::preview_file;

    #[test]
    #[cfg(not(windows))]
    fn an_update_replaces_the_program() {
        let exe = std::env::current_exe().unwrap();
        let old = std::path::PathBuf::from(format!("{} (deleted)", exe.display()));
        assert_eq!(super::replaced(&old), Some(exe.clone()));
        assert_eq!(super::replaced(&exe), None);
        assert_eq!(super::replaced("/gone/dynb-store (deleted)".as_ref()), None); // not there yet
    }

    #[test]
    fn cards_fit_the_window() {
        for room in 300..4000 {
            let (n, w) = super::card_grid(room as f32);
            assert!(n as f32 * (w + 22.0 + super::GAP) - super::GAP <= room as f32 && w >= 240.0, "{room}: {n} x {w}");
        }
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(super::too_new("1.10.0", "1.9.0"));
        assert!(!super::too_new("1.1.0", "1.1.0") && !super::too_new("", "1.0.0"));
    }

    #[test]
    fn preview_file_stays_in_cache() {
        assert_eq!(preview_file("space", "1.0.0-rc.1"), "space-1.0.0-rc.1.png");
        assert_eq!(preview_file("x", "/../../../.bashrc"), "x-_.._.._.._.bashrc.png");
        assert_eq!(preview_file("x", "a\\b\0"), "x-a_b_.png");
    }
}
