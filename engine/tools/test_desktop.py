"""Start DynB in a real desktop without a screen or graphics card, and look at the result.

    DYNB_DESKTOP_TEST=kwin python3 -m unittest discover -v -s engine/tools -p test_desktop.py

DYNB_DESKTOP_TEST is `kwin` (KDE Plasma; needs python3-gobject), `hyprland`, `niri` or `cosmic-comp` (need grim and
kwin: they cannot start without a screen, so they run inside an invisible KDE), or the command
`gnome` (needs python3-gobject,
python3-dbusmock and GTK 3), `xfce` or `cinnamon` (on the X server Xvfb; need ImageMagick, xdotool, xprop, xrandr,
python3-gobject and GTK 3), or the command that starts any desktop made with wlroots, such as `labwc` (needs grim).
On Sway it also plugs in, turns, resizes and unplugs screens (screens() below).
The desktops without layer-shell (gnome, xfce, cinnamon) also get a maximized window, a pause and, on Xvfb, a
second monitor (x11() below).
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
# these cannot start without a screen, so they run inside an invisible KDE: (command, config file, settings that keep them plain)
NESTED = {
    "hyprland": (["Hyprland", "-c"], "hyprland.lua", "hl.config({ misc = { disable_hyprland_logo = true, disable_splash_rendering = true } })\n"),
    "niri": (["niri", "-c"], "niri.kdl", "hotkey-overlay { skip-at-startup; }\n"),
    "cosmic-comp": (["cosmic-comp"], None, None),
}
XVFB = {"xfce": ["xfwm4", "xfdesktop"], "cinnamon": ["cinnamon", "nemo-desktop"]}
# a window of another program, maximized, until it is killed
MAXIMIZED = """import gi; gi.require_version("Gtk", "3.0"); from gi.repository import Gtk
w = Gtk.Window(); w.maximize(); w.show_all(); Gtk.main()"""


def wait(what, check, secs=90):
    end = time.monotonic() + secs
    while time.monotonic() < end:
        if got := check():
            return got
        time.sleep(0.3)
    raise SystemExit(f"waited {secs} s for {what}")


def picture():
    """the whole screen as (bytes per pixel, pixel bytes)"""
    if DESKTOP in XVFB:
        ppm = subprocess.run(["import", "-window", "root", "-depth", "8", "ppm:-"], capture_output=True, check=True).stdout
        return 3, ppm.split(b"\n", 3)[3]
    if DESKTOP == "gnome":
        import gi
        gi.require_version("GdkPixbuf", "2.0")
        from gi.repository import GdkPixbuf, Gio, GLib
        path = os.environ["XDG_RUNTIME_DIR"] + "/screen.png"
        Gio.bus_get_sync(Gio.BusType.SESSION).call_sync(
            "org.gnome.Shell.Screenshot", "/org/gnome/Shell/Screenshot", "org.gnome.Shell.Screenshot", "Screenshot",
            GLib.Variant("(bbs)", (False, False, path)), None, 0, 10000, None)
        image = GdkPixbuf.Pixbuf.new_from_file(path)
        return image.get_n_channels(), image.get_pixels()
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


def colours(n=0, data=b""):
    if not n:
        n, data = picture()
    return len({data[i:i + n] for i in range(0, len(data) - n, n * 97)})


def screens(out):
    """Sway only: screens come, go and change while DynB runs. Returns what went wrong, or None."""
    def swaymsg(*args):
        subprocess.run(["swaymsg", "-q", *args], check=True)

    def names():
        r = subprocess.run(["swaymsg", "-rt", "get_outputs"], capture_output=True, check=True)
        return [o["name"] for o in json.loads(r.stdout) if o["active"]]

    def grab(name):
        ppm = subprocess.run(["grim", "-o", name, "-t", "ppm", "-"], capture_output=True, check=True).stdout
        _, size, _, data = ppm.split(b"\n", 3)
        return tuple(map(int, size.split())), data

    def start():
        usage.unlink(missing_ok=True)
        p = subprocess.Popen([BIN, "--preset", "koi_pond", "--fps", "30"], stdout=out, stderr=out)
        wait("DynB to draw", lambda: p.poll() is not None or (usage.exists() and "\nfps " in usage.read_text()))
        return p

    def filled(when, name, size=None):
        end = time.monotonic() + 40  # a busy computer needs long for a picture
        while True:
            (w, h), data = grab(name)
            if dynb.poll() is not None:
                return f"DynB ended {when}"
            if size and (w, h) != size:
                wrong = f"the screen is {w}x{h}, not {size[0]}x{size[1]}"
            elif colours(3, data) < PICTURE:
                wrong = "no background"
            else:  # a row or column that is all the colour of the empty desktop
                rows = sum(data[y * w * 3:(y + 1) * w * 3] == bare * w for y in range(h))
                cols = sum(all(data[x * 3 + c::w * 3] == bare[c:c + 1] * h for c in range(3)) for x in range(w))
                if not rows and not cols:
                    return None
                wrong = f"{rows} empty rows and {cols} empty columns of {w}x{h}"
            if time.monotonic() > end:
                return f"screen {name} {when}: {wrong}"
            time.sleep(0.5)

    run_dir = pathlib.Path(os.environ["XDG_RUNTIME_DIR"])
    os.environ["SWAYSOCK"] = str(next(run_dir.glob("sway-ipc.*.sock")))
    usage = run_dir / "dynb/usage"
    first, = names()
    bare = grab(first)[1][:3]
    dynb = start()
    swaymsg("create_output")
    second = next(n for n in names() if n != first)
    if bad := filled("after a second screen was plugged in", second) or filled("after a second screen was plugged in", first):
        return bad
    old, dynb = dynb, start()
    old.wait(90)
    if bad := filled("when DynB starts with two screens", first) or filled("when DynB starts with two screens", second):
        return bad
    # bigger than the 1920x1080 a new screen starts with, so a program that keeps its size leaves a strip
    for change, value, size in (("resolution", "2560x1440", (2560, 1440)), ("transform", "90", (1440, 2560))):
        swaymsg("output", second, change, value)
        if bad := filled(f"after {change} {value}", second, size):
            return bad
    swaymsg("output", second, "unplug")
    for gone, back in (("disable", "enable"), ("unplug", None)):
        swaymsg("output", first, gone)
        time.sleep(2)
        if dynb.poll() is not None:
            return f"DynB ended when the only screen went away ({gone})"
        if back:
            swaymsg("output", first, back)
        else:
            swaymsg("create_output")
        if bad := filled(f"when the only screen came back after {gone}", names()[0]):
            return bad
    dynb.send_signal(signal.SIGTERM)
    dynb.wait(10)
    return None


def x11(out, server):
    """Without layer-shell only: a maximized window, pause, monitors, quit. Returns what went wrong, or None."""
    usage = pathlib.Path(os.environ["XDG_RUNTIME_DIR"]) / "dynb/usage"

    def fps():
        lines = dict(l.split(" ", 1) for l in usage.read_text().splitlines()) if usage.exists() else {}
        return [float(f) for f in lines.get("fps", "").split("/") if f]

    def shows(what, check):
        end = time.monotonic() + 30  # the figures are written every 3 s, more on a busy computer
        while time.monotonic() < end:
            if dynb.poll() is not None:
                return f"DynB ended, {what}"
            if check(fps()):
                return None
            time.sleep(0.5)
        return f"{what}: fps {fps()}"

    usage.unlink(missing_ok=True)
    dynb = subprocess.Popen([BIN, "--preset", "koi_pond", "--fps", "30"], stdout=out, stderr=out)
    if bad := shows("does not draw", lambda f: len(f) == 1 and f[0] > 0):
        return bad
    window = subprocess.Popen([sys.executable, "-c", MAXIMIZED], env={**os.environ, "GDK_BACKEND": "x11"}, stdout=out, stderr=out)
    bad = shows("still draws under a maximized window", lambda f: f == [0])
    window.kill()
    window.wait()
    if bad := bad or shows("does not go on after the window closed", lambda f: len(f) == 1 and f[0] > 0):
        return bad
    if DESKTOP in XVFB:  # clicks go through to the desktop and its menu
        run = lambda *args: subprocess.run(args, capture_output=True, text=True, check=True).stdout
        run("xdotool", "mousemove", "640", "300")
        under = dict(l.split("=") for l in run("xdotool", "getmouselocation", "--shell").split())["WINDOW"]
        if "dynb" in (who := run("xprop", "-id", under, "WM_CLASS")):
            return f"the wallpaper catches clicks: {who}"
    state = usage.parent / "state"  # paused, it stops writing the figures
    for want in ("paused", "running"):
        dynb.send_signal(signal.SIGUSR1)
        wait(f"DynB to be {want}", lambda: state.read_text() == want, 10)
    if DESKTOP in XVFB:
        for args in (["a", "640/170x720/190+0+0", "screen"], ["b", "640/170x720/190+640+0", "none"]):
            subprocess.run(["xrandr", "--setmonitor", *args], check=True)
        if bad := shows("not on both monitors", lambda f: len(f) == 2 and min(f) > 0):
            return bad
        if colours() < PICTURE:
            return "two monitors: no background"
        subprocess.run(["xrandr", "--delmonitor", "b"], check=True)
        if bad := shows("a monitor was unplugged", lambda f: len(f) == 1 and f[0] > 0):
            return bad
    dynb.send_signal(signal.SIGTERM)
    dynb.wait(10)
    said = ["drawing through X11", "added:", "paused (ctl.sh", "resumed (ctl.sh"]
    if server:  # the X server goes away under a running DynB: the log says so
        said += ["screen b added: 640x720", "screen b removed", "stopped: lost the connection"]
        usage.unlink(missing_ok=True)
        dynb = subprocess.Popen([BIN, "--preset", "koi_pond"], stdout=out, stderr=out)
        if bad := shows("does not draw", lambda f: f and f[0] > 0):
            return bad
        server.kill()
        dynb.wait(10)
    text = (pathlib.Path(os.environ["HOME"]) / ".local/state/dynb/dynb.log").read_text()
    if missing := [line for line in said if line not in text]:
        return f"dynb.log lacks {missing}:\n{text[-3000:]}"
    return None


def inside(tmp):
    """runs in the sealed-off session, prints what it saw as JSON"""
    run_dir = pathlib.Path(os.environ["XDG_RUNTIME_DIR"])
    log = open(tmp / "desktop.log", "w")
    socket = lambda pattern: wait("the desktop", lambda: next((p for p in run_dir.glob(pattern) if p.is_socket()), None)).name
    inner = DESKTOP == "kwin" or DESKTOP in NESTED
    start = lambda *args: subprocess.Popen(args, stdout=log, stderr=log)
    server = None
    if DESKTOP in XVFB:
        server = start("Xvfb", ":99", "-screen", "0", "1280x720x24")
        os.environ.update(DISPLAY=":99", XDG_SESSION_TYPE="x11")  # Cinnamon asks
        wait("the X server", lambda: pathlib.Path("/tmp/.X11-unix/X99").is_socket())
        for program in XVFB[DESKTOP]:  # the window manager, then the desktop with its icons
            start(program)
            prop = "_NET_SUPPORTING_WM_CHECK" if program == XVFB[DESKTOP][0] else "_NET_CLIENT_LIST"
            wait(program, lambda: b"0x" in subprocess.run(["xprop", "-root", prop], capture_output=True).stdout)
            time.sleep(3)
    elif DESKTOP == "gnome":  # it needs a system bus with a login manager: pretend ones
        bus = f"unix:path={run_dir}/system-bus"
        start("dbus-daemon", "--session", f"--address={bus}", "--nofork")
        os.environ["DBUS_SYSTEM_BUS_ADDRESS"] = bus
        wait("the system bus", lambda: (run_dir / "system-bus").is_socket())
        start(sys.executable, "-m", "dbusmock", "--system", "--template", "logind")
        time.sleep(2)
        start("gnome-shell", "--headless", "--virtual-monitor", "1280x720", "--unsafe-mode")
        os.environ["WAYLAND_DISPLAY"] = socket("wayland-*")
        auth = wait("Xwayland", lambda: next(run_dir.glob(".mutter-Xwaylandauth.*"), None))
        os.environ.update(DISPLAY=":0", XAUTHORITY=str(auth))
        time.sleep(8)
        subprocess.run(["gdbus", "call", "--session", "-d", "org.gnome.Shell", "-o", "/org/gnome/Shell",  # it starts in the overview
                        "-m", "org.freedesktop.DBus.Properties.Set", "org.gnome.Shell", "OverviewActive", "<false>"], check=True, capture_output=True)
        time.sleep(5)  # its notifications go away
    else:
        start(*(KWIN if inner else shlex.split(DESKTOP)))
        os.environ["WAYLAND_DISPLAY"] = socket("wl-test" if inner else "wayland-*")
    if DESKTOP in NESTED:
        command, config, plain = NESTED[DESKTOP]
        if config:
            (tmp / config).write_text(plain)
            command = [*command, tmp / config]
        time.sleep(1)
        subprocess.Popen(command, stdout=log, stderr=log)
        os.environ["WAYLAND_DISPLAY"] = socket("wayland-*")
        time.sleep(8)  # its start-up message goes away
    time.sleep(2)
    seen, old, usage = {"empty": colours()}, None, run_dir / "dynb/usage"
    out = open(tmp / "dynb.log", "w")
    for name in sorted(d.parent.name for d in (ROOT / "backgrounds").glob("*/manifest.json")):
        dynb = subprocess.Popen([BIN, "--preset", name, "--fps", "30"], stdout=out, stderr=out)
        if old:  # the new one stops it with its first picture, which takes long on a busy computer
            wait(f"{name} to take over", lambda: old.poll() is not None or dynb.poll() is not None)
        usage.unlink(missing_ok=True)  # the old one wrote it too
        wait(f"{name} to draw", lambda: dynb.poll() is not None or (usage.exists() and "\nfps " in usage.read_text()))
        for _ in range(30):  # a slow computer needs a moment longer
            time.sleep(1)
            seen[name] = colours() if dynb.poll() is None else 0
            if seen[name] >= PICTURE or dynb.poll() is not None:
                break
        old = dynb
    diary = pathlib.Path(os.environ["HOME"]) / ".local/state/dynb/dynb.log"
    if dynb.poll() is None:  # `ctl.sh fps`: the same process goes on
        conf = pathlib.Path(os.environ["HOME"]) / ".config/dynb/settings"
        conf.parent.mkdir(parents=True, exist_ok=True)
        conf.write_text("FPS=60\n")
        dynb.send_signal(signal.SIGUSR2)
        wait("the new frame rate", lambda: "frame rate changed to 60" in diary.read_text(), 10)
        wait("the new frame rate in info", lambda: "target_fps 60\n" in (run_dir / "dynb/info").read_text(), 10)
        dynb.send_signal(signal.SIGTERM)
        dynb.wait(10)
        time.sleep(1)
    text = diary.read_text() if diary.exists() else ""
    if text.count("wallpaper: started") != len(seen) - 1 or "GPU" not in text or "ended by signal 15" not in text:
        raise SystemExit(f"dynb.log does not tell every start, the graphics card and the end:\n{text}")
    empty = picture()[1]
    store = subprocess.Popen([BIN.with_name("dynb-store")], stdout=open(tmp / "store.log", "w"), stderr=subprocess.STDOUT)
    for _ in range(30):  # how much of the empty desktop its window covers, in percent
        time.sleep(1)
        n, now = picture()
        changed = sum(empty[i:i + n] != now[i:i + n] for i in range(0, len(now) - n, n * 97))
        seen["store"] = round(100 * changed * n * 97 / len(now)) if store.poll() is None else 0
        if seen["store"] >= STORE or store.poll() is not None:
            break
    if DESKTOP.startswith("sway"):
        store.kill()
        store.wait()
        time.sleep(1)
        seen["screens"] = screens(out)
    if DESKTOP == "gnome" or DESKTOP in XVFB:
        store.kill()
        store.wait()
        time.sleep(1)
        seen["screens"] = x11(out, server)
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
                           env=env, capture_output=True, text=True, timeout=600)
        logs = "".join(f"\n--- {p.name}\n{p.read_text()[-3000:]}" for p in tmp.glob("*.log"))
        line = next((l for l in r.stdout.splitlines() if l.startswith("SEEN ")), None)
        self.assertNotIn("is not built in", logs)
        self.assertTrue(line, f"{r.stdout}{r.stderr}{logs}")
        seen = json.loads(line[5:])
        print(seen, file=sys.stderr)
        store, screen = seen.pop("store"), seen.pop("screens", None)
        self.assertLess(seen.pop("empty"), 100, "the empty desktop should be plain, or this test proves nothing")
        self.assertGreaterEqual(store, STORE, f"the store does not show{logs}")
        self.assertEqual([n for n, c in seen.items() if c < PICTURE], [], f"backgrounds that do not show{logs}\ncolours: {seen}")
        self.assertFalse(screen, f"{logs}\nscreens: {screen}")


if __name__ == "__main__":
    inside(pathlib.Path(sys.argv[1]))
