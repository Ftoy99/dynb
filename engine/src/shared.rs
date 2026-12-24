//! Files and settings shared with ctl.sh and run.sh. Compiled into both programs: the
//! wallpaper and the store (`#[path]` in `engine/store/src/main.rs`).
//! Windows has no scripts: the two programs share these places directly.

use std::path::PathBuf;

#[cfg(not(windows))]
pub fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(windows)]
#[allow(dead_code)]
pub fn home() -> PathBuf {
    env_dir("USERPROFILE")
}

#[cfg(windows)]
fn env_dir(var: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default())
}

/// Start `cmd` and let it run on; collected when it ends, so no zombie stays behind.
#[cfg(not(windows))]
pub fn spawn_reaped(cmd: &mut std::process::Command) {
    match cmd.spawn() {
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(e) => crate::log::error(&format!("cannot start {}: {e}", cmd.get_program().to_string_lossy())),
    }
}

/// Update check result and store previews.
pub fn cache_dir() -> PathBuf {
    #[cfg(windows)]
    return env_dir("LOCALAPPDATA").join(r"dynb\cache");
    #[cfg(not(windows))]
    home().join(".cache/dynb")
}

#[cfg(windows)]
pub fn runtime_dir() -> PathBuf {
    env_dir("LOCALAPPDATA").join(r"dynb\run")
}

#[cfg(not(windows))]
pub fn runtime_dir() -> PathBuf {
    PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("dynb")
}

/// The unzipped folder: where the programs and `backgrounds/` are.
#[cfg(windows)]
pub fn repo_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from)).unwrap_or_default()
}

/// Where the dynb repo lives: `$DYNB_REPO` (set by run.sh), else
/// engine/target/release/dynb -> repo root, else ~/dynb.
#[cfg(not(windows))]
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

// ---- settings: ~/.config/dynb/settings (Windows: %APPDATA%\dynb\settings), KEY=value ----

#[cfg(windows)]
pub fn settings_path() -> PathBuf {
    env_dir("APPDATA").join(r"dynb\settings")
}

#[cfg(not(windows))]
pub fn settings_path() -> PathBuf {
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

/// Release tarball, distro package or Windows zip: no sources here.
pub fn is_system() -> bool {
    cfg!(windows) || repo_dir().join(".system").exists()
}

/// Can `ctl.sh update` update this copy? Sources and the release tarball (has VERSION), not a package
/// and not the Windows zip.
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
    let s = std::fs::read_to_string(cache_dir().join("update")).unwrap_or_default();
    let get = |k| value(&s, k).unwrap_or_default();
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut u = Update { checked: get("checked").parse().unwrap_or(0), ahead: get("ahead").parse().unwrap_or(0), latest: get("latest"), result: get("result") };
    // the zip is replaced by hand: a check made by the older copy no longer counts
    #[cfg(windows)]
    if !newer(&u.latest, env!("CARGO_PKG_VERSION")) {
        u.ahead = 0;
    }
    u
}

/// Is release `tag` (vX.Y.Z) newer than version `have`?
#[cfg(any(windows, test))]
pub fn newer(tag: &str, have: &str) -> bool {
    let ver = |s: &str| s.trim_start_matches('v').split('.').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u32>>();
    ver(tag) > ver(have)
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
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

    #[test]
    fn newer_compares_versions_as_numbers() {
        assert!(super::newer("v1.10.0", "1.9.0"));
        assert!(!super::newer("v1.2.1", "1.2.1") && !super::newer("v1.2.0", "1.2.1") && !super::newer("", "1.0.0"));
    }
}
