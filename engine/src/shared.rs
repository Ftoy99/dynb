//! Files and settings shared with ctl.sh and run.sh. Compiled into both programs: the
//! wallpaper and the store (`#[path]` in `engine/store/src/main.rs`).

use std::path::PathBuf;

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

pub fn runtime_dir() -> PathBuf {
    PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("dynb")
}

/// Where the dynb repo lives: `$DYNB_REPO` (set by run.sh), else
/// engine/target/release/dynb -> repo root, else ~/dynb.
pub fn repo_dir() -> PathBuf {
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

// ---- settings: ~/.config/dynb/settings, KEY=value ----

fn settings_path() -> PathBuf {
    home().join(".config/dynb/settings")
}

/// Last value of `key` in KEY=value text, without quotes.
fn value(text: &str, key: &str) -> Option<String> {
    let v = text.lines().rev().find_map(|l| l.strip_prefix(key)?.strip_prefix('='))?;
    Some(v.trim().trim_matches(['"', '\'']).to_string())
}

pub fn get_setting(key: &str) -> Option<String> {
    value(&std::fs::read_to_string(settings_path()).ok()?, key)
}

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

/// Ids in the `PRESETS` setting (comma- or space-separated).
pub fn installed_setting() -> Vec<String> {
    let s = get_setting("PRESETS").unwrap_or_default();
    s.split([',', ' ']).filter(|p| !p.is_empty()).map(String::from).collect()
}

/// Package install: every built-in background counts as installed.
pub fn is_system() -> bool {
    repo_dir().join(".system").exists()
}

/// Can `ctl.sh update` update this copy? Sources and the release tarball (has VERSION), not a package.
pub fn self_updates() -> bool {
    !is_system() || repo_dir().join("VERSION").exists()
}

/// Last update check, written by `ctl.sh check` and `update`.
#[derive(Default)]
pub struct Update {
    /// when, unix seconds (0 = never)
    pub checked: u64,
    /// newer version available (release: 1, main channel: number of commits)
    pub ahead: u32,
    /// latest tag, or "main"
    pub latest: String,
    /// the same in words (shown by the store)
    #[allow(dead_code)]
    pub result: String,
}

pub fn read_update() -> Update {
    let s = std::fs::read_to_string(home().join(".cache/dynb/update")).unwrap_or_default();
    let get = |k| value(&s, k).unwrap_or_default();
    Update { checked: get("checked").parse().unwrap_or(0), ahead: get("ahead").parse().unwrap_or(0), latest: get("latest"), result: get("result") }
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Display name: "landmarks" -> "Landmarks", "hover_cars" -> "Hover cars".
pub fn cap(k: &str) -> String {
    let k = k.replace('_', " ");
    let mut c = k.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn value_takes_the_last_line_and_drops_quotes() {
        let s = "FPS=30\nPRESETS=\"a,b\"\nFPS=60\nFPSX=1\n";
        assert_eq!(super::value(s, "FPS").as_deref(), Some("60"));
        assert_eq!(super::value(s, "PRESETS").as_deref(), Some("a,b"));
        assert_eq!(super::value(s, "PRESET"), None);
    }
}
