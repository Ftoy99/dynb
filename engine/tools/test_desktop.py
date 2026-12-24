"""Start DynB in a real desktop without a screen or graphics card, and look at the result.

    DYNB_DESKTOP_TEST=kwin python3 -m unittest discover -v -s engine/tools -p test_desktop.py

DYNB_DESKTOP_TEST is `kwin` (KDE Plasma; needs python3-gobject), `hyprland` (needs grim and
kwin: it cannot start without a screen, so it runs inside an invisible KDE), or the command
that starts any desktop made with wlroots, such as `labwc` (needs grim).
test_systems.py runs it on every system in systems.json. DYNB_BIN picks the program, default engine/target/release/dynb. A starting DynB stops
every other one it can see, so outside a container all of this runs in its own process
namespace with its own HOME and XDG_RUNTIME_DIR: it never touches the running wallpaper.
"""
import json, os, pathlib, shlex, shutil, signal, subprocess, sys, tempfile, time, unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
DESKTOP = os.environ.get("DYNB_DESKTOP_TEST", "")
BIN = pathlib.Path(os.environ.get("DYNB_BIN", ROOT / "engine/target/release/dynb")).resolve()
KWIN = ["kwin_wayland", "--virtual", "--width", "1280", "--height", "720", "--no-lockscreen", "--socket", "wl-test"]
PICTURE = 500  # colours: an empty desktop has a few, every background more than 1000
STORE = 25  # percent of the screen its window has to cover
PLAIN = "hl.config({ misc = { disable_hyprland_logo = true, disable_splash_rendering = true } })\n"


def wait(what, check, secs=30):
    end = time.monotonic() + secs
    while time.monotonic() < end:
        if got := check():
            return got
        time.sleep(0.3)
    raise SystemExit(f"waited {secs} s for {what}")


def picture():
    """the whole screen as (bytes per pixel, pixel bytes)"""
    if DESKTOP != "kwin":
        ppm = subprocess.run(["grim", "-t", "ppm", "-"], capture_output=True, check=True).stdout
        return 3, ppm.split(b"\n", 3)[3]
    from gi.repository import Gio, GLib
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    r, w = os.pipe()
    bus.call_with_unix_fd_list_sync(
        "org.kde.KWin", "/org/kde/KWin/ScreenShot2", "org.kde.KWin.ScreenShot2", "CaptureActiveScreen",
        GLib.Variant("(a{sv}h)", ({}, 0)), None, 0, 10000, Gio.UnixFDList.new_from_array([w]))
    with os.fdopen(r, "rb") as f:  # the list owns and closes w
        return 4, f.read()


def colours():
    n, data = picture()
    return len({data[i:i + n] for i in range(0, len(data) - n, n * 97)})


def inside(tmp):
    """runs in the sealed-off session, prints what it saw as JSON"""
    run_dir = pathlib.Path(os.environ["XDG_RUNTIME_DIR"])
    log = open(tmp / "desktop.log", "w")
    socket = lambda pattern: wait("the desktop", lambda: next((p for p in run_dir.glob(pattern) if p.is_socket()), None)).name
    inner = DESKTOP in ("kwin", "hyprland")
    subprocess.Popen(KWIN if inner else shlex.split(DESKTOP), stdout=log, stderr=log)
    os.environ["WAYLAND_DISPLAY"] = socket("wl-test" if inner else "wayland-*")
    if DESKTOP == "hyprland":
        (tmp / "hyprland.lua").write_text(PLAIN)
        time.sleep(1)
        subprocess.Popen(["Hyprland", "-c", tmp / "hyprland.lua"], stdout=log, stderr=log)
        os.environ["WAYLAND_DISPLAY"] = socket("wayland-*")
        time.sleep(8)  # its start-up message goes away
    time.sleep(2)
    seen, old, usage = {"empty": colours()}, None, run_dir / "dynb/usage"
    out = open(tmp / "dynb.log", "w")
    for name in sorted(d.parent.name for d in (ROOT / "backgrounds").glob("*/manifest.json")):
        usage.unlink(missing_ok=True)
        dynb = subprocess.Popen([BIN, "--preset", name, "--fps", "30"], stdout=out, stderr=out)
        wait(f"{name} to draw", lambda: dynb.poll() is not None or (usage.exists() and "\nfps " in usage.read_text()))
        if old and dynb.poll() is None:
            old.wait(10)  # the new one takes over and stops it
        for _ in range(8):  # a slow computer needs a moment longer
            time.sleep(1)
            seen[name] = colours() if dynb.poll() is None else 0
            if seen[name] >= PICTURE or dynb.poll() is not None:
                break
        old = dynb
    if dynb.poll() is None:
        dynb.send_signal(signal.SIGTERM)
        dynb.wait(10)
        time.sleep(1)
    empty = picture()[1]
    store = subprocess.Popen([BIN.with_name("dynb-store")], stdout=open(tmp / "store.log", "w"), stderr=subprocess.STDOUT)
    for _ in range(15):  # how much of the empty desktop its window covers, in percent
        time.sleep(1)
        n, now = picture()
        changed = sum(empty[i:i + n] != now[i:i + n] for i in range(0, len(now) - n, n * 97))
        seen["store"] = round(100 * changed * n * 97 / len(now)) if store.poll() is None else 0
        if seen["store"] >= STORE or store.poll() is not None:
            break
    print("SEEN " + json.dumps(seen), flush=True)


@unittest.skipUnless(DESKTOP, "set DYNB_DESKTOP_TEST, see the top of this file")
class Desktop(unittest.TestCase):
    def test_wallpaper_shows(self):
        tmp = pathlib.Path(tempfile.mkdtemp(prefix="dynb-desktop-"))
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        (tmp / "run").mkdir(mode=0o700)
        env = {
            "PATH": os.environ["PATH"], "LANG": "C.UTF-8", "HOME": str(tmp), "XDG_RUNTIME_DIR": str(tmp / "run"),
            "DYNB_DESKTOP_TEST": DESKTOP, "DYNB_BIN": str(BIN), "LIBGL_ALWAYS_SOFTWARE": "1",
            "WLR_BACKENDS": "headless", "WLR_LIBINPUT_NO_DEVICES": "1", "WLR_RENDERER": "pixman",
            "KWIN_SCREENSHOT_NO_PERMISSION_CHECKS": "1", "HYPRLAND_NO_SD_NOTIFY": "1",
        }
        # test_systems.py says when its container already does this (unshare is not allowed there)
        seal = [] if os.environ.get("DYNB_TEST_SEALED") else ["unshare", "-U", "--map-current-user", "-pf", "--mount-proc", "--kill-child"]
        r = subprocess.run([*seal, "dbus-run-session", sys.executable, __file__, str(tmp)],
                           env=env, capture_output=True, text=True, timeout=240)
        logs = "".join(f"\n--- {p.name}\n{p.read_text()[-3000:]}" for p in tmp.glob("*.log"))
        line = next((l for l in r.stdout.splitlines() if l.startswith("SEEN ")), None)
        self.assertNotIn("is not built in", logs)
        self.assertTrue(line, f"{r.stdout}{r.stderr}{logs}")
        seen = json.loads(line[5:])
        print(seen, file=sys.stderr)
        store = seen.pop("store")
        self.assertLess(seen.pop("empty"), 100, "the empty desktop should be plain, or this test proves nothing")
        self.assertGreaterEqual(store, STORE, f"the store does not show{logs}")
        self.assertEqual([n for n, c in seen.items() if c < PICTURE], [], f"backgrounds that do not show{logs}\ncolours: {seen}")


if __name__ == "__main__":
    inside(pathlib.Path(sys.argv[1]))
