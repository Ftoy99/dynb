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

/// a log bigger than this becomes `dynb.log.old` (one old copy); its last lines stay
const MAX_BYTES: u64 = 1 << 20;
const KEPT_LINES: usize = 100;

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

/// `text` as it may be shared: the home folder is `~`, the user name in a path is `user`.
pub fn scrub(text: &str) -> String {
    static WHO: OnceLock<(Vec<String>, Vec<String>)> = OnceLock::new();
    let (homes, names) = WHO.get_or_init(|| {
        let home = shared::home();
        let mut names: Vec<String> = ["USER", "LOGNAME", "USERNAME"].iter().filter_map(|v| std::env::var(v).ok()).collect();
        names.extend(home.file_name().map(|n| n.to_string_lossy().into_owned()));
        names.retain(|n| n.chars().count() > 1 && n != "root");
        // a home that is a link: the paths the system hands out have it resolved
        let real = std::fs::canonicalize(&home).ok();
        let homes = [Some(home), real].into_iter().flatten().map(|h| h.to_string_lossy().trim_start_matches(r"\\?\").to_string()).collect();
        (homes, names)
    });
    let homes: Vec<&str> = homes.iter().map(String::as_str).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    clean(text, &homes, &names, cfg!(windows))
}

/// Bytes of `text` that `what` covers at its start; Windows ignores case and the slash's direction.
fn starts(text: &str, what: &str, windows: bool) -> Option<usize> {
    let fold = |c: char| match c {
        '/' if windows => '\\',
        c if windows => c.to_lowercase().next().unwrap_or(c),
        c => c,
    };
    let mut rest = text.chars();
    for w in what.chars() {
        if fold(rest.next()?) != fold(w) {
            return None;
        }
    }
    Some(text.len() - rest.as_str().len())
}

/// Does a folder or file name end where `rest` begins?
fn ends(rest: &str) -> bool {
    let mut c = rest.chars();
    match c.next() {
        None => true,
        Some('.') => c.next().is_none_or(char::is_whitespace),
        Some(c) => c.is_whitespace() || "/\\\"'`:),;!]".contains(c),
    }
}

/// The user name as one part of a path, also as Windows' short `NAMEOF~1`.
fn part(rest: &str, name: &str, windows: bool) -> Option<usize> {
    if let Some(n) = starts(rest, name, windows).filter(|n| ends(&rest[*n..])) {
        return Some(n);
    }
    let stem: String = name.chars().filter(|c| !" .".contains(*c)).take(6).collect();
    let n = starts(rest, &stem, windows).filter(|_| windows)?;
    let number = rest[n..].strip_prefix('~')?;
    let after = number.trim_start_matches(|c: char| c.is_ascii_digit());
    (after.len() < number.len() && ends(after)).then(|| rest.len() - after.len())
}

fn clean(text: &str, homes: &[&str], names: &[&str], windows: bool) -> String {
    let mut out = String::new();
    let mut rest = text;
    'next: while let Some(c) = rest.chars().next() {
        for home in homes.iter().filter(|h| h.len() > 1) {
            if let Some(n) = starts(rest, home, windows).filter(|n| ends(&rest[*n..])) {
                out.push('~');
                rest = &rest[n..];
                continue 'next;
            }
        }
        // only below a folder: `/test` itself, or the word in a sentence, is nobody's name
        let mut before = out.chars().rev();
        if matches!(before.next(), Some('/' | '\\')) && before.next().is_some_and(|c| !c.is_whitespace() && !"\"'(=".contains(c)) {
            for name in names {
                if let Some(n) = part(rest, name, windows) {
                    out.push_str("user");
                    rest = &rest[n..];
                    continue 'next;
                }
            }
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// One line of plain text: no colour codes or other control characters.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => {
                if chars.next() == Some('[') {
                    chars.find(|c| ('@'..='~').contains(c));
                }
            }
            '\n' | '\r' | '\t' => out.push(' '),
            c if !c.is_control() => out.push(c),
            _ => {}
        }
    }
    out
}

fn line(time: &str, part: &str, msg: &str) -> String {
    // short lines, each written in one call, so the three writers do not mix
    let msg: String = msg.chars().take(600).collect();
    format!("{time} {part}: {msg}\n")
}

fn append(file: &Path, line: &str) {
    rotate(file, MAX_BYTES);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = f.write_all(line.as_bytes());
    }
}

fn rotate(file: &Path, max: u64) {
    let old = file.with_extension("log.old");
    if !std::fs::metadata(file).is_ok_and(|m| m.len() > max) || std::fs::rename(file, &old).is_err() {
        return;
    }
    // the last lines go along, so the log never looks empty
    let text = std::fs::read(old).unwrap_or_default();
    let from = text.iter().enumerate().rev().filter(|(_, b)| **b == b'\n').nth(KEPT_LINES).map_or(0, |(i, _)| i + 1);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = f.write_all(&text[from..]);
    }
}

pub fn write(msg: &str) {
    if let Some(part) = PART.get() {
        append(&path(), &line(&now(), part, &scrub(&plain(msg))));
    }
}

/// `Some(true)`: allowed, and the last time for an hour.
fn allowed(seen: &mut Vec<(String, Instant, u32)>, msg: &str, max: u32, now: Instant) -> Option<bool> {
    seen.retain(|s| now.duration_since(s.1) < Duration::from_secs(3600));
    let i = seen.iter().position(|s| s.0 == msg).unwrap_or_else(|| {
        seen.push((msg.into(), now, 0));
        seen.len() - 1
    });
    seen[i].2 = seen[i].2.saturating_add(1);
    (seen[i].2 <= max).then(|| seen[i].2 == max)
}

fn limited(msg: &str, max: u32) {
    static SEEN: Mutex<Vec<(String, Instant, u32)>> = Mutex::new(Vec::new());
    let Ok(mut seen) = SEEN.lock() else { return };
    match allowed(&mut seen, msg, max, Instant::now()) {
        Some(true) if max > 1 => write(&format!("{msg} (repeats, not logged again for an hour)")),
        Some(_) => write(msg),
        None => {}
    }
}

/// `write` for a failure that can repeat: the same message at most once an hour.
pub fn error(msg: &str) {
    limited(msg, 1);
}

/// `write` for an event a loose cable or a sleeping screen can repeat all day.
#[allow(dead_code)] // the store has no such events
pub fn repeated(msg: &str) {
    limited(msg, 5);
}

/// Once per program: trim the log, log crashes, write the start line.
pub fn start(part: &'static str) {
    if PART.set(part).is_err() {
        return;
    }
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
    signals::watch(&path());
}

#[cfg(windows)]
unsafe extern "system" fn crashed(info: *const windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
    // SAFETY: Windows passes a valid record
    let code = unsafe { (*(*info).ExceptionRecord).ExceptionCode };
    write(&format!("crashed: Windows exception {code:#010x}"));
    0 // EXCEPTION_CONTINUE_SEARCH: Windows goes on as without us
}

/// One line when a signal ends the wallpaper or the store window: logout, `kill`, a crash in the graphics driver.
/// The handler only makes async-signal-safe calls, then lets the signal do what it did before.
#[cfg(not(windows))]
mod signals {
    use std::{
        ffi::CString,
        io::Write,
        os::unix::ffi::OsStrExt,
        path::Path,
        sync::{
            OnceLock,
            atomic::{AtomicBool, AtomicI64, Ordering::Relaxed},
        },
    };

    const ALL: [libc::c_int; 8] = [libc::SIGTERM, libc::SIGHUP, libc::SIGINT, libc::SIGSEGV, libc::SIGBUS, libc::SIGABRT, libc::SIGILL, libc::SIGFPE];
    /// the log's path, made before anything can go wrong; opened only then, as it may be trimmed
    static LOG: OnceLock<CString> = OnceLock::new();
    /// a crash is on its way: a request to quit that arrives now must not take its place
    static CRASHING: AtomicBool = AtomicBool::new(false);
    /// local time minus UTC in seconds, read at start
    // shortcut: a clock change while running shifts this one line by an hour
    static OFFSET: AtomicI64 = AtomicI64::new(0);
    /// the reason is in the log already
    pub static SAID: AtomicBool = AtomicBool::new(false);
    static BEFORE: OnceLock<[libc::sigaction; 8]> = OnceLock::new();

    pub fn watch(log: &Path) {
        let Ok(path) = CString::new(log.as_os_str().as_bytes()) else { return };
        let _ = LOG.set(path);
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
            // one at a time: no second signal on top, nor on the small alternate stack
            libc::sigfillset(&mut new.sa_mask);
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
            if fault || sig == libc::SIGABRT {
                CRASHING.store(true, Relaxed);
            } else if CRASHING.load(Relaxed) {
                return;
            }
            if !SAID.swap(true, Relaxed)
                && let Some(log) = LOG.get()
            {
                let mut now: libc::timespec = std::mem::zeroed();
                libc::clock_gettime(libc::CLOCK_REALTIME, &mut now);
                let secs = now.tv_sec as i64 + OFFSET.load(Relaxed);
                let ((y, m, d), s) = (date(secs.div_euclid(86_400)), secs.rem_euclid(86_400));
                let why = if fault || sig == libc::SIGABRT { "crash" } else { "asked to quit" };
                let mut buf = [0u8; 96];
                let mut rest = &mut buf[..];
                let part = super::PART.get().copied().unwrap_or("dynb");
                let _ = writeln!(rest, "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} {part}: ended by signal {sig} ({why})", s / 3600, s / 60 % 60, s % 60);
                let len = 96 - rest.len();
                let file = libc::open(log.as_ptr(), libc::O_WRONLY | libc::O_APPEND | libc::O_CREAT | libc::O_CLOEXEC, 0o666 as libc::c_uint);
                libc::write(file, buf.as_ptr().cast(), len);
                libc::close(file);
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
        let said = clean(&plain("cannot write\n/h/ann/dynb/x"), &["/h/ann"], &[], false);
        let l = line("2026-01-02 03:04:05", "store", &said);
        assert_eq!(l, "2026-01-02 03:04:05 store: cannot write ~/dynb/x\n");
        assert!(line("t", "p", &"é".repeat(5000)).len() < 1300);
        assert_eq!(now().len(), 19);
    }

    #[test]
    fn the_user_name_is_not_in_a_path() {
        let c = |t: &str| clean(t, &["/h/test", "/data/people/test"], &["test"], false);
        assert_eq!(c("x /h/test/a /data/people/test/b"), "x ~/a ~/b");
        assert_eq!(c("cannot read /run/media/test/disk/dynb"), "cannot read /run/media/user/disk/dynb");
        assert_eq!(c("'/srv/test' and /mnt/x/test: gone"), "'/srv/user' and /mnt/x/user: gone");
        assert_eq!(c("(`/mnt/test`)"), "(`/mnt/user`)"); // as cargo quotes
        // a common word as a name: only a whole folder in a path, never in the text or at the top
        assert_eq!(c("the test failed in /test/testing/a.test/test.log"), "the test failed in /test/testing/a.test/test.log");
        let w = |t: &str| clean(t, &[r"C:\Users\John Smith"], &["John Smith"], true);
        assert_eq!(w(r"c:\users\john smith\a C:/Users/John Smith/b"), r"~\a ~/b");
        assert_eq!(w(r"D:\Backup\JOHN SMITH\c C:\Users\JOHNSM~1\d"), r"D:\Backup\user\c C:\Users\user\d");
    }

    #[test]
    fn colour_codes_and_control_characters_are_dropped() {
        let l = line("t", "p", &plain("\x1b[1m\x1b[31merror\x1b[0m:\tbad\x07\x00 thing\r\n"));
        assert_eq!(l, "t p: error: bad thing  \n");
    }

    #[test]
    fn a_repeating_line_stops_and_comes_back_after_an_hour() {
        let (mut seen, t) = (Vec::new(), Instant::now());
        let got: Vec<_> = (0..5).map(|_| allowed(&mut seen, "screen DP-1 removed", 3, t)).collect();
        assert_eq!(got, [Some(false), Some(false), Some(true), None, None]);
        assert_eq!(allowed(&mut seen, "screen DP-2 removed", 3, t), Some(false));
        assert_eq!(allowed(&mut seen, "screen DP-1 removed", 3, t + Duration::from_secs(3601)), Some(false));
    }

    #[test]
    fn a_log_that_grows_while_running_is_trimmed_with_its_last_lines_kept() {
        let dir = std::env::temp_dir().join(format!("dynb-grow-{}", std::process::id()));
        let file = dir.join("dynb.log");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, (0..200_000).map(|i| format!("{i}\n")).collect::<String>()).unwrap();
        append(&file, "new\n");
        let now = std::fs::read_to_string(&file).unwrap();
        let lines: Vec<&str> = now.lines().collect();
        assert_eq!((lines.len(), lines[0], lines[99], lines[100]), (101, "199900", "199999", "new"));
        assert!(std::fs::metadata(dir.join("dynb.log.old")).unwrap().len() > MAX_BYTES);
        let _ = std::fs::remove_dir_all(dir);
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
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\ntwo\n");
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
        start(if how == "store" { "store" } else { "wallpaper" });
        match how.as_str() {
            // another program trimmed the log while this one runs
            "rotated" => {
                std::fs::rename(path(), path().with_extension("log.old")).unwrap();
                unsafe { libc::raise(libc::SIGTERM) };
            }
            "store" => unsafe {
                libc::raise(libc::SIGSEGV);
            },
            // a request to quit that arrives together with a crash
            "both" => unsafe {
                let mut set: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&mut set);
                libc::sigaddset(&mut set, libc::SIGSEGV);
                libc::sigaddset(&mut set, libc::SIGTERM);
                libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
                libc::raise(libc::SIGSEGV);
                libc::raise(libc::SIGTERM);
                libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
            },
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
            ("rotated", libc::SIGTERM, "wallpaper: ended by signal 15 (asked to quit)"),
            ("store", libc::SIGSEGV, "store: ended by signal 11 (crash)"),
            ("both", libc::SIGSEGV, "signal 11 (crash)"),
        ];
        let mut wrong = vec![];
        for (how, died, said) in cases {
            let _ = std::fs::remove_dir_all(&dir);
            let r = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["die", "--ignored", "--nocapture"])
                .env("DYNB_DIE", how)
                .env("DYNB_SANDBOX", &dir)
                .output()
                .unwrap();
            let log = std::fs::read_to_string(dir.join("dynb.log")).unwrap_or_default();
            let last = log.lines().last().unwrap_or_default();
            let lines = log.matches("ended by").count();
            if r.status.signal() != Some(died) || lines != 1 || !last.ends_with(said) || !last.starts_with(&now()[..10]) {
                wrong.push(format!("{how}: signal {:?}, {lines} end line(s), last: {last}", r.status.signal()));
            }
            if how == "overflow" {
                assert!(String::from_utf8_lossy(&r.stderr).contains("overflowed its stack"), "Rust's own message is gone");
            }
        }
        let _ = std::fs::remove_dir_all(dir);
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
