//! dynb-store: background store + engine update settings for the dynb wallpaper.
//! Separate process so the wallpaper's RAM is not affected. Reads the catalogue
//! (backgrounds/index.json) and the previews (backgrounds/<id>/preview.png) from
//! GitHub; nothing else is downloaded until Install (ctl.sh install: sparse
//! checkout of that one folder). Previews are cached in ~/.cache/dynb/previews.
//! Folders in the local repo that are not in the catalogue show as "Local".

use std::{
    collections::HashMap,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use eframe::egui::{self, Color32, RichText, Vec2};
use serde::Deserialize;

const RAW: &str = "https://raw.githubusercontent.com/Ftoy99/dynb/";
const LATEST: &str = "https://api.github.com/repos/Ftoy99/dynb/releases/latest";
const DEFAULT_PRESET: &str = "morning_city";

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
    #[serde(default)]
    default: bool,
    /// not in the catalogue: a folder only in the local repo
    #[serde(skip)]
    local: bool,
}

#[derive(Deserialize)]
struct Index {
    #[serde(alias = "presets")]
    backgrounds: Vec<Preset>,
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

fn runtime_dir() -> PathBuf {
    PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("dynb")
}

/// `$DYNB_REPO`, else engine/target/release/dynb-store -> repo root, else ~/dynb.
fn repo_dir() -> PathBuf {
    if let Some(r) = std::env::var_os("DYNB_REPO") {
        return r.into();
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(r) = exe.ancestors().nth(4)
            && r.join("engine/hyprland/ctl.sh").exists() {
                return r.to_path_buf();
            }
    home().join("dynb")
}

// ---- settings (~/.config/dynb/settings, KEY=value, shared with ctl.sh/run.sh/tray) ----

fn settings_path() -> PathBuf {
    home().join(".config/dynb/settings")
}

fn get_setting(key: &str) -> Option<String> {
    let s = std::fs::read_to_string(settings_path()).ok()?;
    s.lines().rev().find_map(|l| l.strip_prefix(&format!("{key}=")).map(|v| v.trim().to_string()))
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
    let _ = std::fs::write(&p, out);
}

fn installed() -> Vec<String> {
    let mut v = vec![DEFAULT_PRESET.to_string()];
    // package install (.system): every shipped background is installed
    if repo_dir().join(".system").exists() {
        if let Ok(rd) = std::fs::read_dir(repo_dir().join("backgrounds")) {
            for e in rd.flatten() {
                let id = e.file_name().to_string_lossy().to_string();
                if e.path().join("manifest.json").is_file() && !v.contains(&id) {
                    v.push(id);
                }
            }
        }
        return v;
    }
    for p in get_setting("PRESETS").unwrap_or_default().trim_matches(|c| c == '"' || c == '\'').split(|c: char| c == ',' || c.is_whitespace()).filter(|p| !p.is_empty()) {
        let p = p.trim();
        if !p.is_empty() && !v.iter().any(|x| x == p) {
            v.push(p.to_string());
        }
    }
    v
}

// ---- ctl.sh ----

fn ctl() -> PathBuf {
    repo_dir().join("engine/hyprland/ctl.sh")
}

/// Run `ctl.sh args` detached (it may restart the wallpaper).
fn ctl_detached(args: &[&str]) {
    let _ = Command::new("setsid")
        .arg(ctl())
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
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
        let out = Command::new(ctl()).args(&args).stdin(Stdio::null()).output();
        let txt = match out {
            Ok(o) => {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if s.is_empty() { String::from_utf8_lossy(&o.stderr).trim().to_string() } else { s }
            }
            Err(e) => format!("failed to run ctl.sh: {e}"),
        };
        *slot.lock().unwrap() = Job::Done(txt);
        ctx.request_repaint();
    });
}

// ---- catalogue fetch ----

fn http_get(url: &str) -> Option<Vec<u8>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .into();
    let mut r = agent.get(url).call().ok()?;
    r.body_mut().with_config().limit(4 << 20).read_to_vec().ok()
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

/// Cache file name of a preview. The version is free text from the catalogue, so anything
/// that could leave the cache folder (slashes) or is odd in a file name becomes `_`.
fn preview_file(id: &str, version: &str) -> String {
    let v: String = version.chars().take(32).map(|c| if c.is_ascii_alphanumeric() || ".-_".contains(c) { c } else { '_' }).collect();
    format!("{id}-{v}.png")
}

/// Background folders checked out in the local repo (manifest + src/mod.rs).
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

/// Git ref the catalogue is read at: the latest release tag, or main before the first release.
fn catalogue_ref() -> String {
    http_get(LATEST)
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|j| j.get("tag_name").and_then(|t| t.as_str()).map(String::from))
        .filter(|t| t.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)))
        .unwrap_or_else(|| "main".into())
}

fn fetch_catalogue() -> Catalogue {
    let rf = catalogue_ref();
    let remote = http_get(&format!("{RAW}{rf}/backgrounds/index.json")).and_then(|b| serde_json::from_slice::<Index>(&b).ok());
    let (mut presets, online, source) = match remote {
        Some(i) => (i.backgrounds, true, format!("GitHub ({rf})")),
        None => (load_local_index(), false, "local copy (GitHub unreachable)".to_string()),
    };
    presets.retain(|p| safe_id(&p.id));
    for mut l in local_folders() {
        if !presets.iter().any(|p| p.id == l.id) {
            l.local = true;
            presets.push(l);
        }
    }
    let cache = home().join(".cache/dynb/previews");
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

/// Display name: "landmarks" -> "Landmarks", "hover_cars" -> "Hover cars".
fn cap(k: &str) -> String {
    let k = k.replace('_', " ");
    let mut c = k.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}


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

/// Newer release from the last check ("main" on the main channel), if any.
fn update_available() -> Option<String> {
    let s = std::fs::read_to_string(home().join(".cache/dynb/update")).ok()?;
    let get = |k: &str| s.lines().find_map(|l| l.strip_prefix(&format!("{k}="))).unwrap_or("").to_string();
    (get("ahead").parse::<u32>().unwrap_or(0) > 0 && !get("latest").is_empty()).then(|| get("latest"))
}

fn read_update_result() -> String {
    let s = std::fs::read_to_string(home().join(".cache/dynb/update")).unwrap_or_default();
    let get = |k: &str| s.lines().find_map(|l| l.strip_prefix(&format!("{k}="))).unwrap_or("").to_string();
    let checked: u64 = get("checked").parse().unwrap_or(0);
    if checked == 0 {
        return "never checked".into();
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let ago = now.saturating_sub(checked);
    let ago = if ago < 120 {
        format!("{ago} s ago")
    } else if ago < 7200 {
        format!("{} min ago", ago / 60)
    } else {
        format!("{} h ago", ago / 3600)
    };
    format!("{} ({ago})", get("result"))
}

// ---- app ----

struct Store {
    cat: Arc<Mutex<Option<Catalogue>>>,
    textures: HashMap<String, egui::TextureHandle>,
    installed: Vec<String>,
    current: String,
    auto_check: bool,
    update_result: String,
    usage: Rows,
    bench: Rows,
    check_job: Arc<Mutex<Job>>,
    bench_job: Arc<Mutex<Job>>,
    /// install/remove (ctl.sh: sparse checkout + rebuild, can take minutes)
    pkg_job: Arc<Mutex<Job>>,
    pkg_what: String,
    note: String,
    bench_msg: String,
    open_usage: bool,
    last_poll: Instant,
}

impl Store {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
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
        Store {
            cat,
            textures: HashMap::new(),
            installed: installed(),
            current: get_setting("PRESET").unwrap_or_else(|| DEFAULT_PRESET.into()),
            auto_check: get_setting("UPDATE").as_deref() != Some("off"),
            update_result: read_update_result(),
            usage: read_usage(),
            bench: read_bench(),
            check_job: Arc::new(Mutex::new(Job::Idle)),
            bench_job: Arc::new(Mutex::new(Job::Idle)),
            pkg_job: Arc::new(Mutex::new(Job::Idle)),
            pkg_what: String::new(),
            note: String::new(),
            bench_msg: String::new(),
            open_usage: false,
            last_poll: Instant::now(),
        }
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

    fn card(&mut self, ui: &mut egui::Ui, p: &Preset) {
        let is_inst = self.installed.contains(&p.id);
        let is_cur = self.current == p.id;
        let is_inst = is_inst || p.local;
        let is_default = p.default || p.id == DEFAULT_PRESET;
        let busy = matches!(*self.pkg_job.lock().unwrap(), Job::Running(_));
        egui::Frame::new()
            .fill(CARD)
            .corner_radius(10.0)
            .inner_margin(10.0)
            .stroke(egui::Stroke::new(1.0, if is_cur { PINK } else { CARD_HI }))
            .show(ui, |ui| {
                ui.set_width(320.0);
                ui.set_max_width(320.0);
                let size = Vec2::new(320.0, 180.0);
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
                ui.horizontal(|ui| {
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
                ui.label(RichText::new(format!("v{}{by}", p.version)).size(11.0).color(DIM));
                ui.add_space(2.0);
                ui.label(RichText::new(&p.description).size(12.5).color(TEXT));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!busy, |ui| {
                        if !is_inst
                            && accent_button(ui, "Install", CYAN)
                                .on_hover_text("downloads this background's folder and rebuilds")
                                .clicked()
                        {
                            self.pkg(ui.ctx(), "install", p);
                        }
                        if is_inst && !is_default && !p.local && ui.button("Remove").clicked() {
                            self.pkg(ui.ctx(), "remove", p);
                        }
                        if is_inst && !is_cur && accent_button(ui, "Use", PINK).clicked() {
                            self.use_preset(&p.id);
                        }
                    });
                });
            });
    }

    fn settings_strip(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new().fill(CARD).corner_radius(10.0).inner_margin(10.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Engine").strong().color(CYAN));
                if ui.checkbox(&mut self.auto_check, "Auto-check for new releases").changed() {
                    set_setting("UPDATE", if self.auto_check { "engine" } else { "off" });
                }
                let job = self.check_job.lock().unwrap().clone();
                let busy = matches!(job, Job::Running(_));
                if ui.add_enabled(!busy, egui::Button::new("Check now")).clicked() {
                    ctl_job(vec!["check".into()], self.check_job.clone(), ui.ctx().clone());
                }
                if let Some(tag) = update_available()
                    && accent_button(ui, &format!("Update available ({tag})"), PINK).clicked() {
                        ctl_detached(&["update"]);
                        self.note = format!("updating to {tag}: download, rebuild, restart (installed backgrounds unchanged)");
                    }
                let shown = match job {
                    Job::Running(_) => "checking…".to_string(),
                    Job::Done(r) => r,
                    Job::Idle => self.update_result.clone(),
                };
                ui.label(RichText::new(format!("last check: {shown}")).size(12.0).color(DIM));
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Usage").strong().color(CYAN));
                let job = self.bench_job.lock().unwrap().clone();
                match job {
                    Job::Running(t) => {
                        ui.add_enabled(false, egui::Button::new("Benchmark"));
                        ui.label(
                            RichText::new(format!("running… {} / 20 s", t.elapsed().as_secs())).size(12.0).color(DIM),
                        );
                    }
                    Job::Idle | Job::Done(_) => {
                        if ui
                            .button("Benchmark")
                            .on_hover_text("measures the running wallpaper for 20 s (read-only)")
                            .clicked()
                        {
                            ctl_job(vec!["bench".into(), "20".into()], self.bench_job.clone(), ui.ctx().clone());
                        }
                        if ui
                            .button("Copy result (for Claude)")
                            .on_hover_text("copies the last benchmark as markdown, ready to paste")
                            .clicked()
                        {
                            let _ = std::process::Command::new(ctl()).arg("bench-copy").spawn();
                        }
                        if !self.bench_msg.is_empty() {
                            ui.label(RichText::new(&self.bench_msg).size(12.0).color(PINK));
                        }
                    }
                }
            });
            let open = std::mem::take(&mut self.open_usage);
            egui::CollapsingHeader::new(RichText::new("What each part costs").size(12.0).color(DIM))
                .default_open(false)
                .open(if open { Some(true) } else { None })
                .show(ui, |ui| {
                    ui.columns(2, |cols| {
                        table(&mut cols[0], "Live (every 3 s)", &self.usage, "no data yet");
                        table(&mut cols[1], "Last benchmark", &self.bench, "no benchmark yet");
                    });
                });
        });
    }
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
    egui::Grid::new(title).num_columns(3).spacing([14.0, 2.0]).striped(true).show(ui, |ui| {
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
            self.update_result = read_update_result();
            self.installed = installed();
            self.current = get_setting("PRESET").unwrap_or_else(|| DEFAULT_PRESET.into());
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
            self.open_usage = true;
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
            let (c, ctx2) = (self.cat.clone(), ctx.clone());
            std::thread::spawn(move || {
                let r = fetch_catalogue();
                *c.lock().unwrap() = Some(r);
                ctx2.request_repaint();
            });
        }
        if let Job::Running(t) = &*self.pkg_job.lock().unwrap() {
            self.note = format!("{}… {} s (download + rebuild)", self.pkg_what, t.elapsed().as_secs());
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
            ui.horizontal(|ui| {
                ui.label(RichText::new("DynB").size(26.0).strong().color(PINK));
                ui.label(RichText::new("background store").size(26.0).color(CYAN));
                ui.label(RichText::new(concat!("v", env!("CARGO_PKG_VERSION"))).size(13.0).color(DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let s = if source.is_empty() { "loading catalogue…".to_string() } else { format!("catalogue: {source}") };
                    ui.label(RichText::new(s).size(12.0).color(DIM));
                });
            });
            ui.label(
                RichText::new(
                    "Morning City ships with the app. Only previews come from GitHub; Install downloads that one background and rebuilds. Engine updates never add backgrounds on their own.",
                )
                .size(12.0)
                .color(DIM),
            );
            ui.add_space(8.0);
            self.settings_strip(ui);
            ui.add_space(10.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(12.0, 12.0);
                    for p in &presets {
                        // vertical so the card stacks image / title / text / buttons
                        ui.vertical(|ui| self.card(ui, p));
                    }
                });
                if !self.note.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new(&self.note).size(12.0).color(CYAN));
                }
            });
        });
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DynB Store")
            .with_app_id("dynb-store")
            .with_inner_size([760.0, 720.0])
            .with_min_inner_size([420.0, 400.0]),
        ..Default::default()
    };
    eframe::run_native("dynb-store", opts, Box::new(|cc| Ok(Box::new(Store::new(cc)))))
}

#[cfg(test)]
mod tests {
    use super::preview_file;

    #[test]
    fn preview_file_stays_in_cache() {
        assert_eq!(preview_file("space", "1.0.0-rc.1"), "space-1.0.0-rc.1.png");
        assert_eq!(preview_file("x", "/../../../.bashrc"), "x-_.._.._.._.bashrc.png");
        assert_eq!(preview_file("x", "a\\b\0"), "x-a_b_.png");
    }
}
