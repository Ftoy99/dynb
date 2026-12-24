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
        // the abort that follows is this crash, not a second one
        #[cfg(all(not(windows), panic = "abort"))]
        signals::SAID.store(true, std::sync::atomic::Ordering::Relaxed);
        print(p);
    }));
    // a crash in native code, such as the graphics driver
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter(Some(crashed));
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let commit = std::env::var("DYNB_COMMIT").map(|c| format!(" (commit {c})")).unwrap_or_default();
    write(&format!(
        "started v{}{commit}, process {}, {}, arguments: {}",
        env!("CARGO_PKG_VERSION"),
        std::process::id(),
        system(),
        if args.is_empty() { "none".into() } else { args.join(" ") }
    ));
    // after the start line: it made the folder
    #[cfg(not(windows))]
    if part == "wallpaper" {
        signals::watch(&path());
    }
}

#[cfg(windows)]
unsafe extern "system" fn crashed(info: *const windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
    // SAFETY: Windows passes a valid record
    let code = unsafe { (*(*info).ExceptionRecord).ExceptionCode };
    write(&format!("crashed: Windows exception {code:#010x}"));
    0 // EXCEPTION_CONTINUE_SEARCH: Windows goes on as without us
}

/// One line when a signal ends the wallpaper: logout, `kill`, a crash in the graphics driver.
/// The handler only makes async-signal-safe calls, then lets the signal do what it did before.
#[cfg(not(windows))]
mod signals {
    use std::{
        io::Write,
        os::fd::IntoRawFd,
        path::Path,
        sync::{
            OnceLock,
            atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering::Relaxed},
        },
    };

    const ALL: [libc::c_int; 8] = [libc::SIGTERM, libc::SIGHUP, libc::SIGINT, libc::SIGSEGV, libc::SIGBUS, libc::SIGABRT, libc::SIGILL, libc::SIGFPE];
    /// the log, open before anything can go wrong
    static FILE: AtomicI32 = AtomicI32::new(-1);
    /// local time minus UTC in seconds, read at start
    // shortcut: a clock change while running shifts this one line by an hour
    static OFFSET: AtomicI64 = AtomicI64::new(0);
    /// the reason is in the log already
    pub static SAID: AtomicBool = AtomicBool::new(false);
    static BEFORE: OnceLock<[libc::sigaction; 8]> = OnceLock::new();

    pub fn watch(log: &Path) {
        let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(log) else { return };
        FILE.store(f.into_raw_fd(), Relaxed);
        // SAFETY: all zero is a valid `tm` and `sigaction`; the handler is async-signal-safe
        unsafe {
            let mut t: libc::tm = std::mem::zeroed();
            libc::localtime_r(&libc::time(std::ptr::null_mut()), &mut t);
            OFFSET.store(t.tm_gmtoff as i64, Relaxed);
            let before = BEFORE.get_or_init(|| {
                ALL.map(|s| {
                    let mut old: libc::sigaction = std::mem::zeroed();
                    libc::sigaction(s, std::ptr::null(), &mut old);
                    old
                })
            });
            let mut new: libc::sigaction = std::mem::zeroed();
            new.sa_sigaction = ended as extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut libc::c_void) as libc::sighandler_t;
            // on the alternate stack Rust sets up, so a stack overflow gets here too
            new.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
            for (s, old) in ALL.iter().zip(before) {
                // ignored (nohup, a background job of a shell) stays ignored
                if old.sa_sigaction != libc::SIG_IGN {
                    libc::sigaction(*s, &new, std::ptr::null_mut());
                }
            }
        }
    }

    /// year, month, day of a day counted from 1970-01-01 (Howard Hinnant's civil_from_days)
    pub fn date(days: i64) -> (i64, i64, i64) {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        (yoe + era * 400 + (month <= 2) as i64, month, doy - (153 * mp + 2) / 5 + 1)
    }

    extern "C" fn ended(sig: libc::c_int, info: *mut libc::siginfo_t, _: *mut libc::c_void) {
        let fault = matches!(sig, libc::SIGSEGV | libc::SIGBUS | libc::SIGILL | libc::SIGFPE);
        // SAFETY: only async-signal-safe calls, on buffers of this frame
        unsafe {
            if !SAID.swap(true, Relaxed) {
                let mut now: libc::timespec = std::mem::zeroed();
                libc::clock_gettime(libc::CLOCK_REALTIME, &mut now);
                let secs = now.tv_sec as i64 + OFFSET.load(Relaxed);
                let ((y, m, d), s) = (date(secs.div_euclid(86_400)), secs.rem_euclid(86_400));
                let why = if fault || sig == libc::SIGABRT { "crash" } else { "asked to quit" };
                let mut buf = [0u8; 96];
                let mut rest = &mut buf[..];
                let _ = writeln!(rest, "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} wallpaper: ended by signal {sig} ({why})", s / 3600, s / 60 % 60, s % 60);
                let len = 96 - rest.len();
                libc::write(FILE.load(Relaxed), buf.as_ptr().cast(), len);
            }
            // a real fault happens again on return, and then goes to whoever had it before
            // (Rust reports a stack overflow that way); a sent signal is sent again
            if fault
                && (*info).si_code > 0
                && let Some(before) = BEFORE.get()
            {
                for (s, old) in ALL.iter().zip(before) {
                    // abort too: Rust calls it on its small signal stack, no room for this handler
                    if *s == sig || *s == libc::SIGABRT {
                        libc::sigaction(*s, old, std::ptr::null_mut());
                    }
                }
                return;
            }
            libc::signal(sig, libc::SIG_DFL);
            libc::raise(sig);
        }
    }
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

    #[cfg(not(windows))]
    #[test]
    fn the_date_without_libc() {
        assert_eq!(signals::date(0), (1970, 1, 1));
        assert_eq!(signals::date(11_016), (2000, 2, 29));
        assert_eq!(signals::date(20_819), (2027, 1, 1));
    }

    /// the other half of the test below, in a process of its own
    #[cfg(not(windows))]
    #[test]
    #[ignore]
    fn die() {
        #[allow(unconditional_recursion)]
        fn deeper(n: u64) -> u64 {
            std::hint::black_box(deeper(std::hint::black_box(n) + 1)) + n
        }
        let Ok(how) = std::env::var("DYNB_DIE") else { return };
        // SAFETY: no core dump for a crash made on purpose
        unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0) };
        start("wallpaper");
        match how.as_str() {
            "overflow" => {
                deeper(0);
            }
            sig => unsafe {
                libc::raise(sig.parse().unwrap());
            },
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn a_signal_leaves_one_line_and_still_ends_the_program() {
        use std::os::unix::process::ExitStatusExt;
        let dir = std::env::temp_dir().join(format!("dynb-signal-{}", std::process::id()));
        let cases = [
            ("15", libc::SIGTERM, "signal 15 (asked to quit)"),
            ("11", libc::SIGSEGV, "signal 11 (crash)"),
            ("overflow", libc::SIGABRT, "signal 11 (crash)"),
        ];
        for (how, died, said) in cases {
            let _ = std::fs::remove_dir_all(&dir);
            let r = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["die", "--ignored", "--nocapture"])
                .env("DYNB_DIE", how)
                .env("DYNB_SANDBOX", &dir)
                .output()
                .unwrap();
            let log = std::fs::read_to_string(dir.join("dynb.log")).unwrap_or_default();
            assert_eq!(r.status.signal(), Some(died), "{how}: {log}{}", String::from_utf8_lossy(&r.stderr));
            assert_eq!(log.matches("ended by").count(), 1, "{how}: {log}");
            let last = log.lines().last().unwrap();
            assert!(last.ends_with(said) && last[..10] == now()[..10], "{how}: {log}");
            if how == "overflow" {
                assert!(String::from_utf8_lossy(&r.stderr).contains("overflowed its stack"), "Rust's own message is gone");
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
