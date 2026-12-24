"""ctl.sh, the parts that need no build: update checks, refused releases, tag signatures, stop.

A copy of ctl.sh runs in a temp folder with its own HOME and XDG_RUNTIME_DIR. GitHub and cargo
are stubs, and so is every program that could reach the running wallpaper.
"""
import json, os, pathlib, shutil, subprocess, sys, tempfile, time, unittest

from test_install import ROOT, STUBS, run
from test_package import CURL

QUIET = tuple(s for s in STUBS if s != "curl")


@unittest.skipIf(sys.platform != "linux", "ctl.sh is Linux only")
class Ctl(unittest.TestCase):
    def setUp(self):
        self.tmp = pathlib.Path(tempfile.mkdtemp(prefix="dynb-ctl-"))
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        # characters that mean something in a pkill pattern
        self.repo = self.tmp / "d.y+(n)b"
        self.serve = self.tmp / "serve"
        for d in (self.repo / "engine/hyprland", self.repo / "engine/src", self.tmp / "bin", self.serve, self.tmp / "home"):
            d.mkdir(parents=True)
        self.ctl_sh = self.repo / "engine/hyprland/ctl.sh"
        shutil.copy(ROOT / "engine/hyprland/ctl.sh", self.ctl_sh)
        (self.repo / "engine/Cargo.toml").write_text('version = "1.0.0"\n')
        for name in QUIET:
            self.stub(name, f'echo "$*" >> "{self.tmp}/{name}.args"\nexit 1')
        self.stub("curl", CURL.split("\n", 1)[1])
        drop = ("DYNB_", "XDG_", "GIT_", "WAYLAND_", "HYPRLAND_", "DBUS_", "SSH_", "CARGO_TARGET")
        self.env = {k: v for k, v in os.environ.items() if not k.startswith(drop)}
        self.env.update(HOME=str(self.tmp / "home"), XDG_RUNTIME_DIR=str(self.tmp / "run"), DYNB_TEST="1",
                        DYNB_TARGET=str(self.tmp / "target"), SERVE=str(self.serve),
                        PATH=f"{self.tmp / 'bin'}{os.pathsep}{os.environ['PATH']}")
        self.cache = self.tmp / "home/.cache/dynb"

    def stub(self, name, body):
        path = self.tmp / "bin" / name
        path.write_text(f"#!/bin/sh\n{body}\n")
        path.chmod(0o755)

    def ctl(self, *args, ok=True):
        return run(self.ctl_sh, *args, env=self.env, ok=ok)

    def git(self, *args):
        return run("git", *args, env=self.env, cwd=self.repo).stdout.strip()

    def git_init(self):
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.name", "t")
        self.git("config", "user.email", "t@example.invalid")
        self.git("add", "engine")
        self.git("commit", "-q", "-m", "one")

    def offer(self, tag):
        (self.serve / "latest.json").write_text(json.dumps({"tag_name": tag}))

    def update_file(self):
        return dict(line.split("=", 1) for line in (self.cache / "update").read_text().splitlines())

    def key(self, name):
        key = self.tmp / name
        run("ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", key)
        return key

    def trust(self, key):
        public = " ".join(pathlib.Path(f"{key}.pub").read_text().split()[:2])
        lines = self.ctl_sh.read_text().split("\n")
        lines = [f'RELEASE_KEYS="{public}"' if x.startswith("RELEASE_KEYS=") else x for x in lines]
        self.ctl_sh.write_text("\n".join(lines))

    def test_offline_check_keeps_the_known_update(self):
        self.offer("v2.0.0")
        self.ctl("check")
        (self.serve / "latest.json").unlink()
        self.assertIn("check failed", self.ctl("check").stdout)
        u = self.update_file()
        self.assertEqual((u["ahead"], u["latest"], u["result"]), ("1", "v2.0.0", "check failed (offline?)"))

    def test_offline_check_on_main(self):
        self.cache.mkdir(parents=True)
        (self.cache / "update").write_text("checked=1\nahead=3\nlatest=main\nresult=main: 3 new commit(s)\n")
        conf = self.tmp / "home/.config/dynb/settings"
        conf.parent.mkdir(parents=True)
        conf.write_text("CHANNEL=main\n")
        self.ctl("check")  # no git repo here: the fetch fails
        u = self.update_file()
        self.assertEqual((u["ahead"], u["latest"], u["result"]), ("3", "main", "check failed (offline?)"))

    def test_update_builds_again_after_a_failed_build(self):
        self.git_init()
        self.git("tag", "v1.0.0")
        self.offer("v1.0.0")
        made = self.tmp / "target/release/dynb"
        made.parent.mkdir(parents=True)
        # like a build where the wallpaper links and the store then fails
        self.stub("cargo", f'touch "{made}"; chmod +x "{made}"; [ -f "{self.tmp}/works" ]')
        self.assertNotEqual(self.ctl("update", ok=False).returncode, 0)
        (self.tmp / "works").touch()
        self.assertIn("building", self.ctl("update").stdout)
        self.assertNotIn("building", self.ctl("update").stdout)

    def test_a_failed_build_stays_an_available_update(self):
        self.git_init()
        self.git("tag", "v1.0.0")
        self.offer("v1.0.0")
        made = self.tmp / "target/release/dynb"
        made.parent.mkdir(parents=True)
        self.stub("cargo", f'touch "{made}"; chmod +x "{made}"; [ -f "{self.tmp}/works" ]')
        self.ctl("update", ok=False)
        self.ctl("check")
        u = self.update_file()
        self.assertEqual((u["ahead"], u["latest"]), ("1", "v1.0.0"), u["result"])
        # the tray leaves it to the button
        self.assertEqual((self.cache / "refused").read_text(), "v1.0.0\n")
        (self.tmp / "works").touch()
        self.ctl("update")
        self.ctl("check")
        self.assertEqual(self.update_file()["ahead"], "0")

    def prebuilt(self):
        (self.repo / ".system").touch()
        (self.repo / "VERSION").write_text("v1.0.0\n")
        self.offer("v2.0.0")

    def test_an_unreachable_signature_is_a_failed_check(self):
        self.prebuilt()
        (self.serve / f"dynb-v2.0.0-linux-{os.uname().machine}.tar.gz.sig").touch()
        self.ctl("check")
        self.assertEqual(self.update_file()["ahead"], "1")
        # GitHub's API answers, the download server does not
        self.stub("curl", f'''case "$*" in */releases/latest) while [ "$1" != -o ]; do shift; done; cp "{self.serve}/latest.json" "$2"; printf 200 ;; *) printf 000; exit 7 ;; esac''')
        self.ctl("check")
        u = self.update_file()
        self.assertEqual((u["ahead"], u["latest"], u["result"]), ("1", "v2.0.0", "check failed (offline?)"))

    def test_only_a_wrong_release_is_remembered(self):
        self.prebuilt()
        key = self.key("key")
        self.trust(key)
        # properly signed, but the wallpaper does not start here (a missing system library)
        new = self.tmp / "new/dynb"
        (new / "engine/target/release").mkdir(parents=True)
        (new / "VERSION").write_text("v2.0.0\n")
        program = new / "engine/target/release/dynb"
        program.write_text("#!/bin/sh\nexit 127\n")
        program.chmod(0o755)
        tar = self.serve / f"dynb-v2.0.0-linux-{os.uname().machine}.tar.gz"
        run("tar", "-C", new.parent, "-czf", tar, "dynb")
        run("ssh-keygen", "-q", "-Y", "sign", "-n", "dynb-release", "-f", key, tar)
        self.assertIn("does not run", self.ctl("update", ok=False).stderr)
        self.assertFalse((self.cache / "refused").exists(), "does not run")
        # an ssh-keygen too old to verify
        self.stub("ssh-keygen", "exit 1")
        r = self.ctl("update", ok=False)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("cannot check the signature", r.stderr)
        self.assertFalse((self.cache / "refused").exists(), "old ssh-keygen")
        self.assertEqual((self.repo / "VERSION").read_text(), "v1.0.0\n")

    def test_stop_leaves_an_editor_on_a_plain_path(self):
        self.repo = self.tmp / "plain"
        (self.repo / "engine/hyprland").mkdir(parents=True)
        self.ctl_sh = self.repo / "engine/hyprland/ctl.sh"
        shutil.copy(ROOT / "engine/hyprland/ctl.sh", self.ctl_sh)
        self.test_stop_matches_only_the_running_script()

    def test_stop_matches_only_the_running_script(self):
        script = self.repo / "engine/hyprland/run.sh"
        script.write_text("#!/usr/bin/env bash\nsleep 30\ntrue\n")
        script.chmod(0o755)
        self.ctl("stop", ok=False)
        args = (self.tmp / "pkill.args").read_text().splitlines()
        pattern = next(a[3:] for a in args if a.startswith("-f "))
        procs = [subprocess.Popen(c, stdout=subprocess.DEVNULL, start_new_session=True) for c in (
            [str(script)],                          # as autostart does
            ["bash", str(script), "koi_pond"],      # with arguments
            ["tail", "-f", str(script)],            # an editor with the file open
        )]
        try:
            time.sleep(0.5)
            found = subprocess.run([shutil.which("pgrep", path=os.defpath), "-f", pattern], capture_output=True, text=True).stdout.split()
            self.assertEqual([str(p.pid) in found for p in procs], [True, True, False], pattern)
        finally:
            for p in procs:
                os.killpg(p.pid, 9)
                p.wait()

    def test_verify_refuses_bad_tags(self):
        self.git_init()
        key, other = self.key("key"), self.key("other")
        self.trust(key)
        self.git("config", "gpg.format", "ssh")
        for tag, signer in (("v1.0.0", key), ("v1.0.1", other)):
            self.git("config", "user.signingkey", str(signer))
            self.git("tag", "-s", "-m", tag, tag)
        self.git("tag", "-a", "-m", "v1.0.2", "v1.0.2")
        self.git("tag", "v1.0.3")
        # the good tag object, published again under a newer name
        self.git("update-ref", "refs/tags/v9.0.0", self.git("rev-parse", "refs/tags/v1.0.0"))
        self.assertEqual(self.ctl("verify", "v1.0.0").stdout.strip(), self.git("rev-parse", "HEAD"))
        for tag, why in (("v1.0.1", "not signed with the DynB release key"), ("v1.0.2", "is not signed"),
                         ("v1.0.3", "not a signed tag"), ("v9.0.0", "does not match the tag name")):
            with self.subTest(tag):
                r = self.ctl("verify", tag, ok=False)
                self.assertEqual(r.returncode, 1)  # the release is wrong, not this PC
                self.assertEqual(r.stdout, "")
                self.assertIn(why, r.stderr)

    def test_a_refused_download_is_remembered(self):
        (self.repo / ".system").touch()
        (self.repo / "VERSION").write_text("v1.0.0\n")
        self.offer("v2.0.0")
        self.trust(self.key("key"))
        tar = self.serve / f"dynb-v2.0.0-linux-{os.uname().machine}.tar.gz"
        # not there yet: try again later
        self.assertNotEqual(self.ctl("update", ok=False).returncode, 0)
        self.assertFalse((self.cache / "refused").exists())
        tar.write_text("not the release")
        run("ssh-keygen", "-q", "-Y", "sign", "-n", "dynb-release", "-f", self.key("other"), tar)
        self.assertIn("not signed", self.ctl("update", ok=False).stderr)
        self.assertEqual((self.cache / "refused").read_text(), "v2.0.0\n")


if __name__ == "__main__":
    unittest.main()
