//! What ctl.sh does for the store window on Linux, on Windows: write the setting and start
//! dynb.exe (it replaces the running one), or message the running one.

/// The update file after a check; `tag` is the latest release, None when GitHub did not answer.
/// Same lines and words as `ctl.sh check`.
fn update_file(tag: Option<&str>, have: &str, now: u64) -> (String, String) {
    let (ahead, result) = match tag {
        Some(t) if crate::shared::newer(t, have) => (1, format!("update available: {t} (you have v{have})")),
        Some(_) => (0, format!("up to date (v{have})")),
        None => (0, "check failed (offline?)".into()),
    };
    let latest = tag.unwrap_or_default();
    (format!("checked={now}\nahead={ahead}\nlatest={latest}\nresult={result}\n"), result)
}

/// `tag_name` of the GitHub "latest release" answer, if it looks like a tag.
fn release_tag(json: &[u8]) -> Option<String> {
    let j: serde_json::Value = serde_json::from_slice(json).ok()?;
    let t = j.get("tag_name")?.as_str()?;
    // it goes into a KEY=value file
    (!t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))).then(|| t.into())
}

#[cfg(windows)]
pub use sys::*;

#[cfg(windows)]
mod sys {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        ptr::{null, null_mut},
    };

    use windows_sys::Win32::{
        System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW},
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{FindWindowW, PostMessageW, SW_SHOWNORMAL, WM_APP},
        },
    };

    use crate::shared::*;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const RELEASES: &str = "https://github.com/Ftoy99/dynb/releases/latest";
    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    /// A program of Windows by full path: a bare name is looked up next to our own exe first.
    fn system32(exe: &str) -> std::path::PathBuf {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        std::path::Path::new(&root).join("System32").join(exe)
    }

    /// The curl that ships with Windows, by full path: never one found next to the exe.
    pub fn curl() -> Command {
        let mut c = Command::new(system32("curl.exe"));
        c.creation_flags(CREATE_NO_WINDOW);
        c
    }

    /// The `ctl.sh` commands the Windows window uses. Returns the line to show.
    pub fn ctl(args: &[&str]) -> String {
        let line = match args {
            ["use", id] => set_and_start("PRESET", id),
            ["fps", f] => {
                crate::set_setting("FPS", f);
                // the running one takes it over, the scene goes on
                if post(3, 0).is_empty() { String::new() } else { start() }
            }
            ["monitors", m] => set_and_start("MONITORS", m),
            ["restart"] => start(),
            ["pause"] => post(1, 1),
            ["resume"] => post(1, 0),
            ["check"] => check(),
            ["update"] => open_releases(),
            _ => format!("not on Windows: {}", args.join(" ")),
        };
        if !line.is_empty() {
            crate::log::write(&line);
        }
        line
    }

    fn set_and_start(key: &str, val: &str) -> String {
        crate::set_setting(key, val);
        crate::log::write(&format!("setting {key}={val}, restarting the wallpaper"));
        start()
    }

    fn start() -> String {
        let r = Command::new(repo_dir().join("dynb.exe"))
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        r.map_or_else(|e| format!("cannot start dynb.exe: {e}"), |_| String::new())
    }

    /// `CTL_PAUSE` (1; 0 = resume, 1 = pause) or `CTL_FPS` (3) to the wallpaper's hidden window
    fn post(message: u32, what: usize) -> String {
        let class = wide("dynb_ctl");
        // SAFETY: `class` is NUL-terminated; a window that is gone only makes PostMessageW fail
        let sent = unsafe {
            let w = FindWindowW(class.as_ptr(), null());
            !w.is_null() && PostMessageW(w, WM_APP + message, what, 0) != 0
        };
        if sent { String::new() } else { "DynB is not running".into() }
    }

    fn check() -> String {
        let tag = crate::http_get(crate::LATEST).and_then(|b| super::release_tag(&b));
        let (file, result) = super::update_file(tag.as_deref(), env!("CARGO_PKG_VERSION"), unix_now());
        // offline: keep what the last check found, and check again next time
        if tag.is_none() {
            return result;
        }
        let _ = std::fs::create_dir_all(cache_dir());
        match std::fs::write(cache_dir().join("update"), file) {
            Ok(()) => result,
            Err(e) => format!("cannot save the check: {e}"),
        }
    }

    fn open_releases() -> String {
        let (verb, url) = (wide("open"), wide(RELEASES));
        // SAFETY: both strings are NUL-terminated and outlive the call; the URL is fixed
        let r = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), url.as_ptr(), null(), null(), SW_SHOWNORMAL) };
        if r as isize > 32 { "opened the download page".into() } else { format!("open {RELEASES}") }
    }

    /// Open a file with its program; .log may have none, so Notepad then.
    pub fn open(file: &std::path::Path) {
        let (verb, path) = (wide("open"), wide(&file.to_string_lossy()));
        // SAFETY: both strings are NUL-terminated and outlive the call
        let r = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), path.as_ptr(), null(), null(), SW_SHOWNORMAL) };
        if r as isize <= 32
            && let Err(e) = Command::new(system32("notepad.exe")).arg(file).spawn()
        {
            crate::log::error(&format!("cannot open the log: {e}"));
        }
    }

    /// What the Run value holds for this copy.
    fn run_command() -> String {
        format!("\"{}\"", repo_dir().join("dynb.exe").display())
    }

    /// Does this copy start with Windows? (false for a value left by a copy in another folder)
    pub fn autostart() -> bool {
        let (key, name) = (wide(RUN_KEY), wide("DynB"));
        let mut buf = [0u16; 1024];
        let mut bytes = size_of_val(&buf) as u32;
        // SAFETY: `bytes` is the size of `buf`; RRF_RT_REG_SZ guarantees a terminated string
        let e = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut bytes)
        };
        let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
        e == 0 && String::from_utf16_lossy(&buf[..len]).eq_ignore_ascii_case(&run_command())
    }

    pub fn set_autostart(on: bool) {
        let (key, name, cmd) = (wide(RUN_KEY), wide("DynB"), wide(&run_command()));
        // SAFETY: all strings are NUL-terminated; the size is that of `cmd` in bytes
        unsafe {
            if on {
                RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, cmd.as_ptr().cast(), (cmd.len() * 2) as u32);
            } else {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_writes_the_update_file() {
        let (file, result) = update_file(Some("v1.3.0"), "1.2.1", 7);
        assert_eq!(file, "checked=7\nahead=1\nlatest=v1.3.0\nresult=update available: v1.3.0 (you have v1.2.1)\n");
        assert_eq!(result, "update available: v1.3.0 (you have v1.2.1)");
        assert!(update_file(Some("v1.2.1"), "1.2.1", 7).0.contains("ahead=0\n"));
        assert!(update_file(None, "1.2.1", 7).0.contains("ahead=0\nlatest=\nresult=check failed"));
    }

    #[test]
    fn only_a_plain_tag_is_taken() {
        assert_eq!(release_tag(br#"{"tag_name":"v1.3.0"}"#).as_deref(), Some("v1.3.0"));
        assert_eq!(release_tag(br#"{"tag_name":"v1\nahead=9"}"#), None);
        assert_eq!(release_tag(br#"{"message":"Not Found"}"#), None);
    }
}
