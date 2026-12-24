"""Install, use, remove and update, for real: clones this repo and compiles it, so it is slow.

    DYNB_INSTALL_TEST=1 python3 -m unittest discover -v -s engine/tools -p test_install.py

Tests what is committed (HEAD). Everything happens in a temp folder with its own HOME,
XDG_RUNTIME_DIR and build folder; only cargo's download cache is the real one. Nothing is
fetched from GitHub. It never touches the running wallpaper: DYNB_TEST=1 keeps ctl.sh from
restarting it, and the programs that could reach it are replaced by stubs that fail the test.
"""
import os, pathlib, shutil, subprocess, tempfile, unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
STUBS = ("pkill", "pgrep", "setsid", "notify-send", "hyprctl", "wl-copy", "curl")
KOI, EXTRA, OLD_EXTRA = "koi_pond", "red_eclipse", "opal"


def run(*cmd, env=None, cwd=None, ok=True):
    r = subprocess.run([str(c) for c in cmd], env=env, cwd=cwd, capture_output=True, text=True)
    if ok and r.returncode:
        raise AssertionError(f"{cmd} exited {r.returncode}:\n{r.stdout}{r.stderr}")
    return r


def read(path):
    return path.read_bytes() if path.exists() else None


@unittest.skipUnless(os.environ.get("DYNB_INSTALL_TEST") == "1", "slow: set DYNB_INSTALL_TEST=1")
class Install(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        real = pathlib.Path.home()
        cls.real_settings = real / ".config/dynb/settings"
        cls.before = read(cls.real_settings)
        cls.tmp = pathlib.Path(tempfile.mkdtemp(prefix="dynb-install-"))
        cls.addClassCleanup(shutil.rmtree, cls.tmp, ignore_errors=True)
        cls.repo = cls.tmp / "dynb"
        cls.called = cls.tmp / "stubs.log"
        (cls.tmp / "bin").mkdir()
        for name in STUBS:
            stub = cls.tmp / "bin" / name
            stub.write_text(f'#!/bin/sh\necho "{name} $*" >> "{cls.called}"\nexit 1\n')
            stub.chmod(0o755)
        # nothing that points at this session, this checkout or a git hook
        drop = ("DYNB_", "XDG_", "GIT_", "WAYLAND_", "HYPRLAND_", "DBUS_", "CARGO_TARGET")
        cls.env = {k: v for k, v in os.environ.items() if not k.startswith(drop)}
        cls.env.update(
            HOME=str(cls.tmp / "home"), XDG_RUNTIME_DIR=str(cls.tmp / "run"), DYNB_TEST="1",
            DYNB_TARGET=str(cls.tmp / "target"), PATH=f"{cls.tmp / 'bin'}{os.pathsep}{os.environ['PATH']}",
            CARGO_HOME=os.environ.get("CARGO_HOME", str(real / ".cargo")),
            RUSTUP_HOME=os.environ.get("RUSTUP_HOME", str(real / ".rustup")),
            COMPILE="always",  # on a release commit ctl.sh would download the programs instead
        )
        # the origin of the installs: HEAD is its main, with the release tags
        cls.origin = cls.tmp / "origin.git"
        run("git", "init", "-q", "--bare", "-b", "main", cls.origin, env=cls.env)
        run("git", "fetch", "-q", ROOT, "HEAD:refs/heads/main", "+refs/tags/*:refs/tags/*", env=cls.env, cwd=cls.origin)
        run("git", "config", "uploadpack.allowFilter", "true", env=cls.env, cwd=cls.origin)

    def tearDown(self):
        self.assertFalse(self.called.exists(), self.called.exists() and self.called.read_text())
        self.assertEqual(read(self.real_settings), self.before, "the real settings changed")

    # both tests use the same folder, one after the other: cargo then reuses the build folder safely
    def clone(self, *backgrounds, ref=None):
        shutil.rmtree(self.repo, ignore_errors=True)
        shutil.rmtree(self.tmp / "home", ignore_errors=True)
        (self.tmp / "home").mkdir()
        run("git", "clone", "-q", "--filter=blob:none", "--sparse", self.origin.as_uri(), self.repo, env=self.env)
        if ref:
            self.git("checkout", "-q", "--detach", ref)
        self.git("sparse-checkout", "set", "--cone", "engine", *(f"backgrounds/{b}" for b in backgrounds))
        # it is this script that the stubs and DYNB_TEST keep harmless
        self.assertIn("DYNB_TEST", (self.repo / "engine/hyprland/ctl.sh").read_text())

    def git(self, *args):
        return run("git", *args, env=self.env, cwd=self.repo).stdout.strip()

    def ctl(self, *args, ok=True):
        return run(self.repo / "engine/hyprland/ctl.sh", *args, env=self.env, ok=ok)

    def folders(self):
        return {d.name for d in (self.repo / "backgrounds").iterdir() if d.is_dir()}

    def settings(self):
        text = (self.tmp / "home/.config/dynb/settings").read_text()
        return dict(line.split("=", 1) for line in text.splitlines() if "=" in line)

    def built_in(self, name):
        """is the background with this display name compiled into the wallpaper?"""
        return name.encode() in (self.tmp / "target/release/dynb").read_bytes()

    def test_install_use_remove(self):
        self.clone(KOI)
        self.ctl("build")
        self.assertEqual(self.folders(), {KOI})
        self.assertFalse(self.built_in("Red Eclipse"))

        self.ctl("install", EXTRA)
        self.ctl("use", EXTRA)
        self.assertEqual(self.folders(), {KOI, EXTRA})
        self.assertTrue(self.built_in("Red Eclipse"))
        self.assertEqual((self.settings()["PRESET"], self.settings()["PRESETS"]), (EXTRA, f"{KOI},{EXTRA}"))

        self.ctl("remove", EXTRA)
        self.assertEqual(self.folders(), {KOI})
        self.assertFalse(self.built_in("Red Eclipse"))
        self.assertEqual((self.settings()["PRESET"], self.settings()["PRESETS"]), (KOI, KOI))

        r = self.ctl("remove", KOI, ok=False)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("cannot be removed", r.stderr)
        self.assertEqual(self.folders(), {KOI})

    def test_update_keeps_the_settings(self):
        head = run("git", "rev-parse", "main", env=self.env, cwd=self.origin).stdout.strip()
        # the newest release before this commit
        tags = run("git", "tag", "--merged", "main", "--sort=-v:refname", env=self.env, cwd=self.origin).stdout.split()
        old = next((t for t in tags if run("git", "rev-parse", f"{t}^{{commit}}", env=self.env, cwd=self.origin).stdout.strip() != head), None)
        self.assertIsNotNone(old, "no older release tag (shallow clone?)")

        self.clone(KOI, OLD_EXTRA, ref=old)
        mine = {"PRESET": OLD_EXTRA, "FPS": "120", "SPEED": "1", "MONITORS": "same",
                "PRESETS": f"{KOI},{OLD_EXTRA}", "UPDATE": "auto", "CHANNEL": "main"}
        conf = self.tmp / "home/.config/dynb/settings"
        conf.parent.mkdir(parents=True)
        conf.write_text("".join(f"{k}={v}\n" for k, v in mine.items()))
        self.ctl("build")
        self.assertIn("new commit", self.ctl("check").stdout)
        self.ctl("update")
        self.assertEqual(self.git("rev-parse", "HEAD"), head)
        self.assertEqual(self.settings(), mine)
        self.assertEqual(self.folders(), {KOI, OLD_EXTRA})
        self.assertTrue(self.built_in("Opal"))


if __name__ == "__main__":
    unittest.main()
