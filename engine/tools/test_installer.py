"""install.sh, the promises it makes to the user: only a release, no sudo, no changed config.

GitHub is a local repo, its ctl.sh writes down how it is called, and every program that could
reach this desktop is a stub. HOME is a temp folder.
"""
import os, pathlib, shutil, sys, tempfile, unittest

from test_install import ROOT, run

SCRIPT = ROOT / "engine/hyprland/install.sh"
CTL = '#!/bin/sh\necho "$*" >> "$HOME/ctl.args"\n[ "$1" = "$CTL_FAILS" ] && exit 1\n[ "$1" = bench ] && printf "cpu 1.0\\nrss_avg 80\\nfps 60\\n"\nexit 0\n'


@unittest.skipIf(sys.platform != "linux", "install.sh is Linux only")
class Installer(unittest.TestCase):
    def setUp(self):
        self.tmp = pathlib.Path(tempfile.mkdtemp(prefix="dynb-installer-"))
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        self.home, self.bin, self.origin = self.tmp / "home", self.tmp / "bin", self.tmp / "origin"
        for d in (self.home / ".config/hypr", self.bin, self.origin / "engine/hyprland", self.origin / "backgrounds/koi_pond"):
            d.mkdir(parents=True)
        (self.home / ".config/hypr/hyprland.conf").write_text("# mine\n")
        # only these programs exist: a missing one is really missing
        for name in ("sh", "bash", "git", "cut", "sort", "head", "grep", "sed", "paste", "id", "rm"):
            (self.bin / name).symlink_to(shutil.which(name))
        for name in ("python3", "ssh-keygen", "wl-copy", "notify-send", "busctl", "cargo", "pkg-config"):
            self.stub(name, "echo StatusNotifierItem dynb")
        self.stub("sleep", "exit 0")
        self.stub("sudo", f"echo used > {self.tmp}/sudo")
        self.stub("pgrep", 'case "$*" in "-x dynb") exit 0 ;; esac; exit 1')
        self.stub("hyprctl", "echo dynb")
        self.stub("curl", """echo '{ "tag_name": "v1.0.1", }'""")
        self.env = {"HOME": str(self.home), "PATH": str(self.bin), "XDG_SESSION_TYPE": "wayland", "CTL_FAILS": "-",
                    "GIT_CONFIG_COUNT": "2", "GIT_CONFIG_KEY_0": f"url.{self.origin.as_uri()}.insteadOf",
                    "GIT_CONFIG_VALUE_0": "https://github.com/Ftoy99/dynb.git",
                    "GIT_CONFIG_KEY_1": "uploadpack.allowFilter", "GIT_CONFIG_VALUE_1": "true",
                    "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@example.invalid",
                    "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@example.invalid"}
        ctl = self.origin / "engine/hyprland/ctl.sh"
        ctl.write_text(CTL)
        ctl.chmod(0o755)
        (self.origin / "backgrounds/koi_pond/manifest.json").write_text("{}")
        self.git("init", "-q", "-b", "main")
        self.git("add", ".")
        self.git("commit", "-q", "-m", "one")
        self.git("tag", "v1.0.1")
        self.git("tag", "v1.0.2-rc1")
        self.git("commit", "-q", "--allow-empty", "-m", "not released")

    def tearDown(self):
        self.assertFalse((self.tmp / "sudo").exists(), "sudo was used")
        self.assertEqual((self.home / ".config/hypr/hyprland.conf").read_text(), "# mine\n", "the config was changed")

    def stub(self, name, body):
        path = self.bin / name
        path.write_text(f"#!/bin/sh\n{body}\n")
        path.chmod(0o755)

    def git(self, *args, cwd=None):
        return run("git", *args, env=self.env, cwd=cwd or self.origin).stdout.strip()

    def sh(self, *args, ok=True):
        return run("bash", SCRIPT, *args, env=self.env, ok=ok)

    def stops(self, *args):
        r = self.sh(*args, ok=False)
        self.assertNotEqual(r.returncode, 0)
        return r.stderr

    def test_installs_the_release_and_starts_it(self):
        out = self.sh("install").stdout
        self.assertEqual(self.git("describe", "--tags", "--exact-match", cwd=self.home / "dynb"), "v1.0.1")
        self.assertEqual((self.home / "ctl.args").read_text().split("\n")[:3], ["build", "start", "bench 10"])
        for said in ("installing v1.0.1", "rss_avg 80", f"exec-once = {self.home}/dynb/engine/hyprland/run.sh"):
            self.assertIn(said, out)

    def test_without_the_api_it_takes_the_newest_release_tag(self):
        self.stub("curl", "exit 22")
        self.assertIn("installing v1.0.1\n", self.sh("install").stdout)

    def test_an_existing_folder_is_left_alone(self):
        (self.home / "dynb").mkdir()
        (self.home / "dynb/mine").write_text("x")
        self.assertIn("exists already", self.stops("install"))
        self.assertEqual(os.listdir(self.home / "dynb"), ["mine"])

    def test_missing_programs_are_named_not_installed(self):
        (self.bin / "wl-copy").unlink()
        self.assertRegex(self.stops("install"), "Ask the user before running: .*wl-c")
        self.assertFalse((self.home / "dynb").exists())

    def test_needs_a_desktop(self):
        self.env["XDG_SESSION_TYPE"] = "tty"
        self.assertIn("no desktop session", self.stops("check"))

    def test_other_desktops(self):
        self.env["XDG_SESSION_TYPE"] = "x11"
        self.stub("hyprctl", "exit 1")
        out = self.sh("install").stdout
        self.assertIn(f"{self.home}/dynb/engine/hyprland/run.sh\n", out)
        self.assertNotIn("hyprland.conf", out)

    def test_failures_stop_it(self):
        self.env["CTL_FAILS"] = "build"
        self.assertIn("no programs", self.stops("install"))
        self.assertEqual((self.home / "ctl.args").read_text(), "build\n")
        self.stub("pgrep", "exit 1")
        r = self.sh("verify", ok=False)
        self.assertEqual((r.returncode, "FAILED: dynb is running" in r.stdout), (1, True))

    def test_a_failed_clone_leaves_nothing(self):
        self.stub("curl", """echo '{ "tag_name": "v9.9.9", }'""")
        self.assertIn("could not clone v9.9.9", self.stops("install"))
        self.assertFalse((self.home / "dynb").exists())

    def test_autostart_fits_the_config_and_other_wallpapers(self):
        self.stub("hyprctl", 'echo "configProvider: lua dynb"')
        self.stub("pgrep", 'case "$*" in "-x dynb") ;; -lx*) echo "7 hyprpaper" ;; *) exit 1 ;; esac')
        out = self.sh("install").stdout
        line = next(x for x in out.splitlines() if x.startswith("    hl.exec_cmd("))
        self.assertEqual(line.strip(), f'hl.exec_cmd("bash -c \\"sleep 3; exec {self.home}/dynb/engine/hyprland/run.sh\\"")')
        self.assertIn("Ask before stopping hyprpaper", out)


if __name__ == "__main__":
    unittest.main()
