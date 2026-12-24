//! `dynb.log`, the file users attach to bug reports. One line per event, appended by the
//! wallpaper, the store window (`#[path]`, like shared.rs) and ctl.sh (its `log` writes the
//! same format). Nothing private goes in, and a log that cannot be written is ignored.

use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use crate::shared;

/// at start, a log bigger than this becomes `dynb.log.old` (one old copy)
const MAX_BYTES: u64 = 1 << 20;

/// which program writes; unset (benchmarks, screenshots, tests) = nothing is written
static PART: OnceLock<&str> = OnceLock::new();

#[cfg(windows)]
pub fn path() -> PathBuf {
    shared::cache_dir().with_file_name("dynb.log")
}

#[cfg(not(windows))]
pub fn path() -> PathBuf {
    let var = |v| std::env::var_os(v).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("DYNB_SANDBOX")
        .unwrap_or_else(|| var("XDG_STATE_HOME").unwrap_or_else(|| shared::home().join(".local/state")).join("dynb"))
        .join("dynb.log")
}

/// `text` as it may be shared: the home folder is `~`.
#[allow(dead_code)] // only the store shows the path
pub fn scrub(text: &str) -> String {
    tilde(text, &shared::home().to_string_lossy())
}

fn tilde(text: &str, home: &str) -> String {
    if home.len() > 1 { text.replace(home, "~") } else { text.into() }
}

fn line(time: &str, part: &str, msg: &str, home: &str) -> String {
    let msg = tilde(msg, home).replace(['\n', '\r'], " ");
    // short lines, each written in one call, so the three writers do not mix
    let msg: String = msg.chars().take(600).collect();
    format!("{time} {part}: {msg}\n")
}

fn append(file: &Path, line: &str) {
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = f.write_all(line.as_bytes());
    }
}

fn rotate(file: &Path, max: u64) {
    if std::fs::metadata(file).is_ok_and(|m| m.len() > max) {
        let _ = std::fs::rename(file, file.with_extension("log.old"));
    }
}

pub fn write(msg: &str) {
    if let Some(part) = PART.get() {
        append(&path(), &line(&now(), part, msg, &shared::home().to_string_lossy()));
    }
}

/// `write` for a failure that can repeat: the same message at most once an hour.
pub fn error(msg: &str) {
    static SEEN: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
    let Ok(mut seen) = SEEN.lock() else { return };
    seen.retain(|s| s.1.elapsed() < Duration::from_secs(3600));
    if !seen.iter().any(|s| s.0 == msg) {
        seen.push((msg.into(), Instant::now()));
        write(msg);
    }
}

/// Once per program: trim the log, log crashes, write the start line.
pub fn start(part: &'static str) {
    if PART.set(part).is_err() {
        return;
    }
    rotate(&path(), MAX_BYTES);
    // runs before the abort of a release build; the usual message still goes to stderr
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        write(&format!("crashed: {p}"));
        print(p);
    }));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let commit = std::env::var("DYNB_COMMIT").map(|c| format!(" (commit {c})")).unwrap_or_default();
    write(&format!(
        "started v{}{commit}, process {}, {}, arguments: {}",
        env!("CARGO_PKG_VERSION"),
        std::process::id(),
        system(),
        if args.is_empty() { "none".into() } else { args.join(" ") }
    ));
}

#[cfg(not(windows))]
fn system() -> String {
    let read = |f| std::fs::read_to_string(f).unwrap_or_default();
    let os = read("/etc/os-release");
    let os = os.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).unwrap_or("Linux").trim_matches('"');
    let var = |v| std::env::var(v).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "unknown".into());
    format!("{os}, kernel {}, desktop {} ({})", read("/proc/sys/kernel/osrelease").trim(), var("XDG_CURRENT_DESKTOP"), var("XDG_SESSION_TYPE"))
}

#[cfg(windows)]
fn system() -> String {
    // RtlGetVersion: the real build number, with or without a manifest
    let mut v: windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW = unsafe { std::mem::zeroed() };
    v.dwOSVersionInfoSize = size_of_val(&v) as u32;
    unsafe { windows_sys::Wdk::System::SystemServices::RtlGetVersion(&mut v) };
    let name = if v.dwBuildNumber >= 22000 { "11" } else { "10" };
    format!("Windows {name} (build {})", v.dwBuildNumber)
}

/// local date and time, `2026-01-31 13:05:09`
#[cfg(not(windows))]
fn now() -> String {
    // SAFETY: localtime_r only fills `t`; all zero is a valid `tm`
    let t = unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&libc::time(std::ptr::null_mut()), &mut t);
        t
    };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec)
}

#[cfg(windows)]
fn now() -> String {
    // SAFETY: GetLocalTime only fills `t`
    let t = unsafe {
        let mut t = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        t
    };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_one_line_without_the_home_folder() {
        let l = line("2026-01-02 03:04:05", "store", "cannot write\n/h/ann/dynb/x", "/h/ann");
        assert_eq!(l, "2026-01-02 03:04:05 store: cannot write ~/dynb/x\n");
        assert!(line("t", "p", &"é".repeat(5000), "").len() < 1300);
        assert_eq!(now().len(), 19);
    }

    #[test]
    fn a_big_log_is_kept_once_and_a_broken_one_is_ignored() {
        let dir = std::env::temp_dir().join(format!("dynb-log-{}", std::process::id()));
        let file = dir.join("dynb.log");
        append(&file, "one\n");
        append(&file, "two\n");
        rotate(&file, 8);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\ntwo\n");
        rotate(&file, 7);
        assert!(!file.exists());
        assert_eq!(std::fs::read_to_string(dir.join("dynb.log.old")).unwrap(), "one\ntwo\n");
        // a folder that cannot be made, as in a read-only home
        append(&dir.join("dynb.log.old/sub/dynb.log"), "lost\n");
        append(&dir, "lost\n");
        let _ = std::fs::remove_dir_all(dir);
    }
}
