#!/usr/bin/env python3
"""Start the packaged Windows program as a real wallpaper and look at the screen.

    python engine/tools/test_windows.py FOLDER PICTURES

FOLDER is the unzipped dynb/ folder. Without a graphics card, Mesa's opengl32.dll and
libgallium_wgl.dll must lie in it. Every picture of the screen and the logs go to PICTURES.
.github/workflows/windows.yml runs it on GitHub's Windows machines. It changes the
wallpaper and minimises all windows (the old wallpaper is set again at the end); DynB
itself gets its own settings folder. test_desktop.py is the same for Linux.
"""
import ctypes, os, pathlib, struct, subprocess, sys, tempfile, time, unittest, zlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
PLAIN, PICTURE = 250, 500  # colours: a one-colour desktop has up to 200 from its icons, a background more than 1000
STORE = 25  # percent of the screen its window has to cover
HALVES = ((200, 30, 120), (20, 140, 90))  # the "old wallpaper": left and right half (red, green, blue)


def samples(bgrx):
    """every 97th pixel as (red, green, blue)"""
    return [(bgrx[i + 2], bgrx[i + 1], bgrx[i]) for i in range(0, len(bgrx) - 3, 4 * 97)]


def same(a, b):
    """percent of the samples that are equal"""
    return 100 * sum(x == y for x, y in zip(a, b)) / max(len(a), 1)


def plain(s):
    """is this our two-coloured wallpaper? (some room for icons and Windows' own watermark)"""
    return len(set(s)) < PLAIN and all(sum(max(abs(a - b) for a, b in zip(p, c)) < 8 for p in s) > 0.35 * len(s) for c in HALVES)


def bmp(path, w, h):
    row = b"".join(bytes(HALVES[x >= w // 2][::-1]) for x in range(w))
    row += bytes(-len(row) % 4)
    path.write_bytes(struct.pack("<2sIHHIIiiHHIIiiII", b"BM", 54 + len(row) * h, 0, 0, 54,
                                 40, w, h, 1, 24, 0, len(row) * h, 0, 0, 0, 0) + row * h)


def png(path, w, h, bgrx):
    rgb = bytearray(w * h * 3)
    rgb[0::3], rgb[1::3], rgb[2::3] = bgrx[2::4], bgrx[1::4], bgrx[0::4]
    raw = b"".join(b"\0" + rgb[y * w * 3:(y + 1) * w * 3] for y in range(h))
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b""))


class Windows:
    """the few Win32 calls needed"""

    def __init__(self):
        from ctypes import wintypes as t
        self.user = ctypes.WinDLL("user32", use_last_error=True)
        self.gdi = ctypes.WinDLL("gdi32", use_last_error=True)
        self.kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        H, I, U, V, S = t.HANDLE, ctypes.c_int, t.UINT, ctypes.c_void_p, t.LPCWSTR
        for dll, name, res, args in (
            (self.user, "SetProcessDPIAware", t.BOOL, []),
            (self.user, "GetSystemMetrics", I, [I]),
            (self.user, "SystemParametersInfoW", t.BOOL, [U, U, V, U]),
            (self.user, "GetDC", H, [H]),
            (self.user, "ReleaseDC", I, [H, H]),
            (self.user, "FindWindowW", H, [S, S]),
            (self.user, "FindWindowExW", H, [H, H, S, S]),
            (self.user, "GetWindowLongPtrW", ctypes.c_ssize_t, [H, I]),
            (self.user, "PostMessageW", t.BOOL, [H, U, t.WPARAM, t.LPARAM]),
            (self.gdi, "CreateCompatibleDC", H, [H]),
            (self.gdi, "CreateCompatibleBitmap", H, [H, I, I]),
            (self.gdi, "SelectObject", H, [H, H]),
            (self.gdi, "BitBlt", t.BOOL, [H, I, I, I, I, H, I, I, t.DWORD]),
            (self.gdi, "GetDIBits", I, [H, H, U, U, V, V, U]),
            (self.gdi, "DeleteObject", t.BOOL, [H]),
            (self.gdi, "DeleteDC", t.BOOL, [H]),
            (self.kernel, "ProcessIdToSessionId", t.BOOL, [t.DWORD, ctypes.POINTER(t.DWORD)]),
        ):
            f = getattr(dll, name)
            f.restype, f.argtypes = res, args
        self.user.SetProcessDPIAware()  # real pixels
        self.w, self.h = self.user.GetSystemMetrics(0), self.user.GetSystemMetrics(1)

    def session(self):
        n = ctypes.c_ulong()
        self.kernel.ProcessIdToSessionId(os.getpid(), ctypes.byref(n))
        return n.value

    def picture(self):
        """the whole screen as top-down BGRX bytes, or None when Windows will not give one"""
        w, h = self.w, self.h
        screen = self.user.GetDC(None)
        dc = self.gdi.CreateCompatibleDC(screen)
        bitmap = self.gdi.CreateCompatibleBitmap(screen, w, h)
        old = self.gdi.SelectObject(dc, bitmap)
        ok = self.gdi.BitBlt(dc, 0, 0, w, h, screen, 0, 0, 0x00CC0020 | 0x40000000)  # SRCCOPY | CAPTUREBLT
        self.gdi.SelectObject(dc, old)
        head = ctypes.create_string_buffer(struct.pack("<IiiHHIIiiII", 40, w, -h, 1, 32, 0, 0, 0, 0, 0, 0), 56)
        data = ctypes.create_string_buffer(w * h * 4)
        ok = ok and self.gdi.GetDIBits(dc, bitmap, 0, h, data, head, 0) == h
        self.gdi.DeleteObject(bitmap)
        self.gdi.DeleteDC(dc)
        self.user.ReleaseDC(None, screen)
        return data.raw if ok else None

    def work_rows(self):
        """the rows above the taskbar: its clock and icons are not the wallpaper"""
        r = (ctypes.c_long * 4)()
        self.user.SystemParametersInfoW(0x30, 0, r, 0)  # SPI_GETWORKAREA
        return max(r[1], 0), min(r[3] or self.h, self.h)

    def wallpaper(self):
        path = ctypes.create_unicode_buffer(1024)
        self.user.SystemParametersInfoW(0x73, 1024, path, 0)
        return path.value

    def set_wallpaper(self, path):
        return self.user.SystemParametersInfoW(0x14, 0, ctypes.create_unicode_buffer(path), 3)

    def icons(self):
        """(the desktop with its icons exists, it is the layered one of Windows 11 24H2+)"""
        find = self.user.FindWindowExW
        progman = self.user.FindWindowW("Progman", None)
        if not progman:
            return False, False
        hosts, w = [progman], find(None, None, "WorkerW", None)
        while w:
            hosts.append(w)
            w = find(None, w, "WorkerW", None)
        layered = bool(self.user.GetWindowLongPtrW(progman, -20) & 0x00200000)  # WS_EX_NOREDIRECTIONBITMAP
        return any(find(h, None, "SHELLDLL_DefView", None) for h in hosts), layered

    def on_top(self, cls):
        """is there a top-level window of this class? (a wallpaper in the desktop is a child)"""
        return bool(self.user.FindWindowW(cls, None))

    def close(self, cls=None, title=None):
        if hwnd := self.user.FindWindowW(cls, title):
            self.user.PostMessageW(hwnd, 0x10, 0, 0)  # WM_CLOSE

    def minimise_all(self):
        if tray := self.user.FindWindowW("Shell_TrayWnd", None):
            self.user.PostMessageW(tray, 0x111, 419, 0)


def main(folder, out):
    folder, out = pathlib.Path(folder).resolve(), pathlib.Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    for name in ("dynb.exe", "dynb-store.exe"):
        if not (folder / name).is_file():
            sys.exit(f"FAIL: no {folder / name}")
    names = sorted(d.parent.name for d in (ROOT / "backgrounds").glob("*/manifest.json"))
    if not names:
        sys.exit("FAIL: no backgrounds to test")
    win, version = Windows(), sys.getwindowsversion()
    print(f"Windows build {version.build}, session {win.session()}, screen {win.w}x{win.h}", flush=True)

    def desktop_exists():
        return win.icons()[0]

    explorer = None
    if not desktop_exists():
        print("no desktop yet: starting explorer.exe", flush=True)
        explorer = subprocess.Popen(["explorer.exe"])
        end = time.monotonic() + 60
        while not desktop_exists() and time.monotonic() < end:
            time.sleep(1)
        if not desktop_exists():
            sys.exit("FAIL: NO INTERACTIVE DESKTOP on this machine (Explorer shows no icons view): nothing was tested")
        time.sleep(10)
    print("layered desktop (Windows 11 24H2+ kind)" if win.icons()[1] else "classic desktop", flush=True)

    def look(name):
        """take a picture, keep it, return the samples above the taskbar"""
        data = win.picture()
        if data is None:
            sys.exit("FAIL: NO INTERACTIVE DESKTOP on this machine (Windows gives no picture of the screen)")
        png(out / f"{name}.png", win.w, win.h, data)
        top, bottom = win.work_rows()
        return samples(data[top * win.w * 4:bottom * win.w * 4])

    tmp = pathlib.Path(tempfile.mkdtemp(prefix="dynb-windows-"))
    before, started, failed = win.wallpaper(), [], []
    env = dict(os.environ, APPDATA=str(tmp / "roaming"), LOCALAPPDATA=str(tmp / "local"), GALLIUM_DRIVER="llvmpipe")
    usage = tmp / "local/dynb/run/usage"

    def start(exe, *args):
        with open(out / f"{exe}{len(started)}.log", "w") as log:
            started.append(subprocess.Popen([folder / exe, *args], env=env, stdout=log, stderr=log))
        return started[-1]

    def gone(p, secs=30):
        try:
            p.wait(secs)
            return True
        except subprocess.TimeoutExpired:
            return False

    try:
        bmp(tmp / "old.bmp", win.w, win.h)
        win.set_wallpaper(str(tmp / "old.bmp"))
        for _ in range(5):  # GitHub's machines start with a message about the paging file; closing it opens the settings
            win.close(title="System Properties")
            win.close(title="Performance Options")
            time.sleep(1)
        win.minimise_all()
        time.sleep(5)
        empty = look("0-empty")
        if not plain(empty):
            sys.exit("FAIL: the picture of the screen does not show the test wallpaper just set, so this machine's desktop "
                     f"cannot be photographed (or a window covers it): {len(set(empty))} colours, see 0-empty.png")

        dynb = None
        for name in names:
            old, dynb = dynb, start("dynb.exe", "--preset", name, "--fps", "30")
            if old and not gone(old, 90):  # the new one takes over and stops it
                failed.append(f"{name}: the wallpaper before it did not stop")
                old.kill()
            usage.unlink(missing_ok=True)
            end = time.monotonic() + 90
            while dynb.poll() is None and not usage.exists() and time.monotonic() < end:
                time.sleep(0.5)
            for _ in range(20):  # a slow computer needs a moment longer
                time.sleep(1)
                n = len(set(look(name)))
                if n >= PICTURE or dynb.poll() is not None:
                    break
            print(f"{name}: {n} colours", flush=True)
            if dynb.poll() is not None:
                failed.append(f"{name}: DynB ended with code {dynb.returncode}")
            elif n < PICTURE:
                failed.append(f"{name}: does not show ({n} colours)")
            elif win.on_top("dynb_wallpaper"):  # DynB's fallback: covers the icons too
                failed.append(f"{name}: shows, but not as part of the desktop")

        win.close("dynb_ctl")
        if not gone(dynb):
            failed.append("DynB did not quit when asked")
            dynb.kill()
        time.sleep(3)
        back = same(empty, look("quit"))
        print(f"after quitting: {back:.0f}% as before", flush=True)
        if back < 97:
            failed.append(f"the old wallpaper is not back after quitting ({back:.0f}% as before, see quit.png)")

        diary = tmp / "local/dynb/dynb.log"
        text = diary.read_text(errors="replace") if diary.exists() else ""
        (out / "dynb.log").write_text(text)
        if text.count("wallpaper: started") != len(names) or "GPU" not in text:
            failed.append("dynb.log does not tell every start and the graphics card")

        empty = look("store-before")
        store = start("dynb-store.exe")
        for _ in range(30):
            time.sleep(1)
            covered = 100 - same(empty, look("store")) if store.poll() is None else 0
            if covered >= STORE or store.poll() is not None:
                break
        print(f"store window: {covered:.0f}% of the screen", flush=True)
        if covered < STORE:
            failed.append(f"the store window does not show ({covered:.0f}% of the screen)")
    finally:
        for p in started:
            if p.poll() is None:
                p.kill()
        win.set_wallpaper(before)
        if explorer:
            explorer.kill()
        for p in sorted(out.glob("*.log")):
            if text := p.read_text(errors="replace").strip():
                print(f"--- {p.name}\n{text[-3000:]}", flush=True)
    if failed:
        sys.exit("FAIL: " + "; ".join(failed))
    print("OK: every background and the store show, and the old wallpaper came back")


class Helpers(unittest.TestCase):
    """the parts that need no Windows"""

    def test_plain_wallpaper_is_told_from_a_picture(self):
        a, b = (bytes(c[::-1]) + b"\0" for c in HALVES)
        self.assertTrue(plain(samples(a * 5000 + b * 5000)))
        self.assertFalse(plain(samples(a * 10000)))
        noise = bytes(i % 251 for i in range(4 * 100000))
        self.assertFalse(plain(samples(noise)))
        self.assertEqual(same(samples(noise), samples(noise)), 100)

    def test_pictures_are_written(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = pathlib.Path(tmp)
            bmp(tmp / "a.bmp", 3, 2)
            self.assertEqual((tmp / "a.bmp").stat().st_size, 54 + 12 * 2)
            png(tmp / "a.png", 2, 1, b"\1\2\3\0\4\5\6\0")
            data = (tmp / "a.png").read_bytes()
            n = struct.unpack(">I", data[33:37])[0]
            self.assertEqual(zlib.decompress(data[41:41 + n]), b"\0\3\2\1\6\5\4")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(*sys.argv[1:])
