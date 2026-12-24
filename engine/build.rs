//! Background discovery: every `../backgrounds/<id>/manifest.json` with a
//! `src/mod.rs` next to it is compiled in. Generates `$OUT_DIR/registry.rs`
//! (included by `src/backgrounds.rs`): one module per background plus
//! `ALL`, `DEFAULT` and `make_world(id, ..)` (unknown id -> default).
//! Folders that are not checked out (sparse checkout) are simply not there.

use std::{fmt::Write as _, fs, path::PathBuf};

struct Bg {
    id: String,
    module: String,
    name: String,
    version: String,
    default: bool,
    mod_rs: PathBuf,
}

/// "1.10.2" -> [1, 10, 2], to compare versions.
fn ver(s: &str) -> Vec<u32> {
    s.split('.').map(|n| n.parse().unwrap_or(0)).collect()
}

/// Windows canonical paths start with `\\\\?\\`, which turns off `..` and `/`: `include_bytes!("../assets/..")` would fail.
fn plain(p: PathBuf) -> PathBuf {
    p.to_str().and_then(|s| s.strip_prefix(r"\\?\")).map(PathBuf::from).unwrap_or(p)
}

/// `id` -> a Rust identifier, or None when it cannot be one.
fn module_name(id: &str) -> Option<String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return None;
    }
    Some(format!("bg_{}", id.replace('-', "_")))
}

/// Windows 8+ has to be declared for the layered child window on the 24H2 desktop. MinGW
/// links such a manifest by itself; MSVC needs it given.
fn manifest() {
    let var = |k| std::env::var(k).unwrap_or_default();
    if var("CARGO_CFG_TARGET_OS") != "windows" || var("CARGO_CFG_TARGET_ENV") != "msvc" {
        return;
    }
    let path = PathBuf::from(var("OUT_DIR")).join("dynb.manifest");
    fs::write(
        &path,
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application>
  </compatibility>
</assembly>
"#,
    )
    .unwrap();
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", path.display());
}

fn main() {
    manifest();
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../backgrounds");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut bgs: Vec<Bg> = vec![];
    if let Ok(rd) = fs::read_dir(&root) {
        for e in rd.flatten() {
            let dir = e.path();
            let (man, mod_rs) = (dir.join("manifest.json"), dir.join("src/mod.rs"));
            if !man.is_file() || !mod_rs.is_file() {
                continue;
            }
            let folder = e.file_name().to_string_lossy().to_string();
            let j: serde_json::Value = match fs::read_to_string(&man).ok().and_then(|s| serde_json::from_str(&s).ok()) {
                Some(j) => j,
                None => {
                    println!("cargo:warning=backgrounds/{folder}/manifest.json is not valid JSON, skipped");
                    continue;
                }
            };
            let get = |k: &str| j.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let id = if get("id").is_empty() { folder.clone() } else { get("id") };
            if id != folder {
                println!("cargo:warning=backgrounds/{folder}: manifest id \"{id}\" != folder name, using the folder name");
            }
            let Some(module) = module_name(&folder) else {
                println!("cargo:warning=backgrounds/{folder}: id must be [A-Za-z0-9_-], skipped");
                continue;
            };
            let (need, have) = (get("min_dynb"), env!("CARGO_PKG_VERSION"));
            if ver(&need) > ver(have) {
                println!("cargo:warning=backgrounds/{folder} needs DynB {need} or newer (this is {have}), skipped");
                continue;
            }
            let name = if get("name").is_empty() { folder.clone() } else { get("name") };
            let default = j.get("default").and_then(|v| v.as_bool()).unwrap_or(false);
            bgs.push(Bg { id: folder, module, name, version: get("version"), default, mod_rs: plain(mod_rs.canonicalize().unwrap_or(mod_rs)) });
        }
    }
    bgs.sort_by(|a, b| b.default.cmp(&a.default).then(a.id.cmp(&b.id)));
    let mut out = String::new();
    if bgs.is_empty() {
        out += "compile_error!(\"no background found: need backgrounds/<id>/manifest.json + src/mod.rs\");\n";
    } else {
        let def = bgs.iter().find(|b| b.default).or_else(|| bgs.iter().find(|b| b.id == "koi_pond")).unwrap_or(&bgs[0]);
        for b in &bgs {
            writeln!(out, "#[path = {:?}]\npub mod {};", b.mod_rs.display().to_string(), b.module).unwrap();
        }
        writeln!(out, "pub const DEFAULT: &str = {:?};", def.id).unwrap();
        out += "/// (id, name, version) of every compiled-in background\npub const ALL: &[(&str, &str, &str)] = &[\n";
        for b in &bgs {
            writeln!(out, "    ({:?}, {:?}, {:?}),", b.id, b.name, b.version).unwrap();
        }
        out += "];\n";
        out += "pub fn make_world(id: &str, cfg: &crate::api::Config, w: f32, h: f32) -> crate::api::World {\n    match id {\n";
        for b in &bgs {
            writeln!(out, "        {:?} => {}::world(cfg, w, h),", b.id, b.module).unwrap();
        }
        writeln!(out, "        _ => {}::world(cfg, w, h),\n    }}\n}}", def.module).unwrap();
    }
    let dst = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("registry.rs");
    if fs::read_to_string(&dst).ok().as_deref() != Some(out.as_str()) {
        fs::write(dst, out).unwrap();
    }
}
