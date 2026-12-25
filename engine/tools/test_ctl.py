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

    def held(self):
        return (self.cache / "refused").read_text().splitlines()[0]

    def key(self, name):
        key = self.tmp / name
        run("ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", key)
        return key

    def trust(self, key):
        public = " ".join(pathlib.Path(f"{key}.pub").read_text().split()[:2])
        lines = self.ctl_sh.read_text().split("\n")
        lines = [f'RELEASE_KEYS="{public}"' if x.startswith("RELEASE_KEYS=") else x for x in lines]
        self.ctl_sh.write_text("\n".join(lines))

    def test_log(self):
        self.assertIn("no log yet", self.ctl("log").stdout)
        self.offer("v2.0.0")
        self.ctl("check")
        self.ctl("check")  # nothing new: no second line
        self.ctl("remove", f"{self.tmp}/home/x", ok=False)
        out = self.ctl("log").stdout.splitlines()
        self.assertEqual(len(out), 2, out)
        self.assertRegex(out[0], r"^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d ctl: updates: update available: v2\.0\.0")
        self.assertIn('bad id "~/x"', out[1])
        log = self.tmp / "home/.local/state/dynb/dynb.log"
        log.write_text("".join(f"{i}\n" for i in range(150)))
        self.assertEqual(self.ctl("log").stdout.split(), [str(i) for i in range(50, 150)])
        # a log that cannot be written changes nothing
        log.unlink()
        log.mkdir()
        self.offer("v3.0.0")
        r = self.ctl("check")
        self.assertEqual((r.stdout.strip(), r.stderr), ("update available: v3.0.0 (you have v1.0.0)", ""))

    def test_log_keeps_private_and_control_characters_out(self):
        # a home that is a link, and a user name that is a common word
        real = self.tmp / "people/test"
        real.mkdir(parents=True)
        (self.tmp / "home").rmdir()
        (self.tmp / "home").symlink_to(real)
        self.env.update(USER="test", LOGNAME="test")
        for said in (f"{real}/x", "/run/media/test/disk", "(`/mnt/test`)", "/test the test.log", "a\x1b[31mred\x07b\tc"):
            self.ctl("remove", said, ok=False)
        out = [line.split('"')[1] for line in self.ctl("log").stdout.splitlines()]
        self.assertEqual(out, ["~/x", "/run/media/user/disk", "(`/mnt/user`)", "/test the test.log", "aredb c"])

    def test_log_is_trimmed_while_it_grows(self):
        log = self.tmp / "home/.local/state/dynb/dynb.log"
        log.parent.mkdir(parents=True)
        log.write_text("".join(f"{i}\n" for i in range(200000)))
        self.ctl("remove", "!", ok=False)
        lines = log.read_text().splitlines()
        self.assertEqual((len(lines), lines[0], lines[99]), (101, "199900", "199999"))
        self.assertGreater((log.parent / "dynb.log.old").stat().st_size, 1 << 20)

    def test_the_log_has_the_reason_of_a_failed_build(self):
        self.env["CARGO_TERM_COLOR"] = "always"
        self.stub("cargo", r"""[ "$CARGO_TERM_COLOR" = never ] && e=error || e=$(printf '\033[31merror\033[0m')
echo "$e: the real reason"; echo "warning: the last line"; exit 1""")
        self.ctl("build", ok=False)
        self.assertIn("build failed: error: the real reason", self.ctl("log").stdout)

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
        self.assertEqual(self.held(), "v1.0.0")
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
        # this PC's fault, maybe: the tray leaves it alone for a week only
        self.assertEqual(self.held(), "v2.0.0")
        self.ctl("check")
        self.assertTrue((self.cache / "refused").exists(), "forgotten at once")
        old = time.time() - 8 * 86400
        os.utime(self.cache / "refused", (old, old))
        self.ctl("check")
        self.assertFalse((self.cache / "refused").exists(), "not forgotten after a week")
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

    def test_a_new_frame_rate_reaches_the_running_wallpaper(self):
        """by signal when it catches it, else (an older DynB, which the signal would end) by a restart"""
        del self.env["DYNB_TEST"]
        (self.repo / "engine/hyprland/run.sh").touch()
        got, ready, restarted = self.tmp / "got", self.tmp / "ready", self.tmp / "setsid.args"
        for catches in (True, False):
            with self.subTest(catches=catches):
                handler = f"signal.signal(signal.SIGUSR2, lambda *_: open({str(got)!r}, 'w').close()); " if catches else ""
                p = subprocess.Popen([sys.executable, "-c", f"import signal, time; {handler}open({str(ready)!r}, 'w').close()\nwhile 1: time.sleep(0.1)"])
                try:
                    while not ready.exists():
                        time.sleep(0.05)
                    self.stub("pgrep", f"echo {p.pid}")
                    self.ctl("fps", "60")
                    time.sleep(0.5)
                    self.assertIsNone(p.poll(), "it was ended")
                    self.assertEqual((got.exists(), restarted.exists()), (catches, not catches))
                finally:
                    p.kill()
                    p.wait()
                    ready.unlink(missing_ok=True)
                    got.unlink(missing_ok=True)
        self.assertIn("FPS=60", (self.tmp / "home/.config/dynb/settings").read_text())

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
        self.assertEqual(self.held(), "v2.0.0")


@unittest.skipIf(sys.platform != "linux", "ctl.sh is Linux only")
class Ready(Ctl):
    """a source install at a release tag takes the release's programs instead of compiling"""
    # only the helpers of Ctl, not its tests
    for name in [n for n in vars(Ctl) if n.startswith("test_")]:
        locals()[name] = None
    del name

    def program(self, version, extra=""):
        return f'#!/bin/sh\necho "dynb {version}"\n{extra}'

    def release(self, tag="v1.0.0", signer=None, version=None):
        """commit what is here as `tag`, and offer its signed Linux download"""
        key = self.tmp / "key"
        if not key.exists():
            self.key("key")
            self.trust(key)
            self.stub("curl", f'echo "$*" >> "{self.tmp}/curl.args"\n' + CURL.split("\n", 1)[1])
            self.stub("cargo", f'''echo "$*" >> "{self.tmp}/cargo.args"
mkdir -p "$CARGO_TARGET_DIR/release"
printf '#!/bin/sh\\necho "dynb built"\\n' > "$CARGO_TARGET_DIR/release/dynb"; chmod +x "$CARGO_TARGET_DIR/release/dynb"''')
            for bg in ("koi_pond", "opal"):
                (self.repo / f"backgrounds/{bg}/src").mkdir(parents=True)
                (self.repo / f"backgrounds/{bg}/manifest.json").write_text("{}")
                (self.repo / f"backgrounds/{bg}/src/mod.rs").write_text("")
            (self.repo / "backgrounds/index.json").write_text('{"backgrounds": [{"id": "koi_pond"}, {"id": "opal"}]}')
            self.git_init()
            self.git("config", "gpg.format", "ssh")
            self.git("config", "user.signingkey", str(key))
        (self.repo / "engine/Cargo.toml").write_text(f'version = "{tag[1:]}"\n')
        self.git("add", "engine", *(["backgrounds"] if (self.repo / "backgrounds/opal").exists() else []))
        self.git("commit", "-q", "--allow-empty", "-m", tag)
        self.git("tag", "-s", "-m", tag, tag)
        self.package(tag, signer or key, version=version)
        self.bin = self.tmp / "target/release/dynb"
        self.store = self.tmp / "target/release/dynb-store"

    def package(self, tag, signer, version=None, inside=None, extra=""):
        """offer the Linux download of `tag`; `inside` is the VERSION in it, `version` what it says"""
        new = self.tmp / f"new-{tag}/dynb"
        shutil.rmtree(new, ignore_errors=True)
        (new / "engine/target/release").mkdir(parents=True)
        (new / "VERSION").write_text(f"{inside or tag}\n")
        for name in ("dynb", "dynb-store"):
            path = new / "engine/target/release" / name
            path.write_text(self.program(version or tag[1:], extra))
            path.chmod(0o755)
            os.utime(path, (1, 1))  # built long before this checkout
        self.tar = self.serve / f"dynb-{tag}-linux-{os.uname().machine}.tar.gz"
        run("tar", "-C", new.parent, "-czf", self.tar, "dynb")
        pathlib.Path(f"{self.tar}.sig").unlink(missing_ok=True)
        run("ssh-keygen", "-q", "-Y", "sign", "-n", "dynb-release", "-f", signer, self.tar)

    def plant(self):
        """put an unsigned download into the cache, with no signature beside it"""
        good = self.tar
        data, sig = good.read_bytes(), pathlib.Path(f"{good}.sig").read_bytes()
        self.package("v1.0.0", self.key("evil"), extra="# evil\n")
        (self.cache / "download").mkdir(parents=True, exist_ok=True)
        shutil.copy(self.tar, self.cache / "download" / good.name)
        (self.cache / "download" / f"{good.name}.sig").unlink(missing_ok=True)
        good.write_bytes(data)
        pathlib.Path(f"{good}.sig").write_bytes(sig)

    def calls(self, name):
        path = self.tmp / f"{name}.args"
        lines = path.read_text().splitlines() if path.exists() else []
        path.unlink(missing_ok=True)
        return lines

    def settings(self, text):
        conf = self.tmp / "home/.config/dynb/settings"
        conf.parent.mkdir(parents=True, exist_ok=True)
        conf.write_text(text)

    def assertCompiled(self):
        self.assertEqual(len(self.calls("cargo")), 1)
        self.assertIn("built", self.bin.read_text())

    def assertFetched(self, version="1.0.0"):
        self.assertEqual(self.calls("cargo"), [])
        self.assertEqual(self.bin.read_text(), self.program(version))
        self.assertEqual(self.store.read_text(), self.program(version))

    def test_a_release_checkout_is_not_compiled(self):
        self.release()
        self.ctl("build")
        self.assertFetched()
        self.assertTrue(self.calls("curl"))
        for args in (["build", "--if-stale"], ["build", "--start"], ["build"]):
            self.ctl(*args)
        self.assertEqual((self.calls("cargo"), self.calls("curl")), ([], []))
        # the download is kept
        self.bin.unlink()
        self.ctl("build")
        self.assertFetched()
        self.assertEqual(self.calls("curl"), [])

    def test_backgrounds_need_no_download_and_no_build(self):
        self.release()
        self.git("sparse-checkout", "set", "--cone", "engine", "backgrounds/koi_pond")
        self.ctl("build")
        self.calls("curl")
        self.assertIn("available", self.ctl("list").stdout)
        time.sleep(1.1)  # the files checked out now are newer than the program
        self.ctl("install", "opal")
        self.assertTrue((self.repo / "backgrounds/opal/src/mod.rs").exists())
        self.ctl("use", "opal")
        self.assertIn("* opal                 installed", self.ctl("list").stdout)
        (self.repo / ".git/info/exclude").write_text("*.png\n")
        mine = self.repo / "backgrounds/opal/mine.png"  # git ignores it: it must still be there afterwards
        mine.touch()
        self.ctl("remove", "opal")
        self.assertFalse((self.repo / "backgrounds/opal/src").exists())
        self.assertTrue(mine.exists(), "removing a background deleted a file of the user")
        self.ctl("build", "--if-stale")
        self.assertEqual((self.calls("cargo"), self.calls("curl")), ([], []))

    def test_ignored_files_survive_a_changed_background_list(self):
        """git deletes a tracked folder outside the sparse set when all that is left in it is ignored"""
        mine = [self.repo / f for f in (".claude/worktrees/x/work.rs", "my docs/draft.png")]
        for path in mine:
            path.parent.mkdir(parents=True)
            (self.repo / path.relative_to(self.repo).parts[0] / "tracked").write_text("")
        self.git_init()
        self.git("add", ".claude", "my docs")
        self.release()
        (self.repo / ".git/info/exclude").write_text("worktrees/\n*.png\n")
        for path in mine:
            path.write_text("mine")
        self.git("sparse-checkout", "set", "--cone", "engine", "backgrounds/koi_pond", ".claude", "my docs")
        for args in (["install", "opal"], ["remove", "opal"]):
            self.ctl(*args)
            self.assertEqual([p.name for p in mine if not p.exists()], [], f"deleted by {args}")
        self.assertFalse((self.repo / "backgrounds/opal").exists())

    def test_edits_and_new_tags(self):
        self.release()
        self.ctl("build")
        time.sleep(1.1)
        (self.repo / "engine/src/a.rs").write_text("edited")
        self.ctl("build", "--if-stale")
        self.assertCompiled()
        (self.repo / "engine/src/a.rs").unlink()
        time.sleep(1.1)
        self.release("v1.1.0")
        self.ctl("build", "--if-stale")
        self.assertFetched("1.1.0")

    def test_what_still_compiles(self):
        def offline():
            self.stub("curl", "exit 7")

        def no_download():
            self.tar.unlink()

        def not_at_a_tag():
            self.git("commit", "-q", "--allow-empty", "-m", "after")

        def local_edit():
            (self.repo / "engine/Cargo.toml").write_text('version = "1.0.0"\n# mine\n')

        def local_background():
            (self.repo / "backgrounds/mine").mkdir()
            (self.repo / "backgrounds/mine/manifest.json").write_text("{}")

        cases = {"main channel": lambda: self.settings("CHANNEL=main\n"), "asked to": lambda: self.settings("COMPILE=always\n"),
                 "offline": offline, "no download": no_download, "not at a tag": not_at_a_tag,
                 "local edit": local_edit, "local background": local_background, "another version": None}
        for what, change in cases.items():
            with self.subTest(what):
                self.tearDown()
                self.setUp()
                self.release(version=None if change else "0.9.0")
                if change:
                    change()
                self.ctl("build")
                self.assertCompiled()

    def test_a_badly_signed_download_is_not_used(self):
        other = self.key("other")
        self.release(signer=other)
        r = self.ctl("build")
        self.assertIn("not signed with the DynB release key", r.stdout + r.stderr)
        self.assertCompiled()

    def test_a_cut_copy_leaves_the_old_wallpaper(self):
        self.release()
        self.ctl("build")
        time.sleep(1.1)
        self.release("v1.1.0")
        self.stub("mv", f'for a; do :; done; case "$a" in */dynb) kill -9 $PPID; exit 1 ;; esac; exec {shutil.which("mv")} "$@"')
        self.stub("cargo", "exit 1")  # killed before it could build either
        self.ctl("build", "--if-stale", ok=False)
        self.assertEqual(self.bin.read_text(), self.program("1.0.0"))
        self.assertEqual(self.store.read_text(), self.program("1.1.0"))
        (self.tmp / "bin/mv").unlink()
        self.calls("cargo")
        self.ctl("build", "--if-stale")
        self.assertFetched("1.1.0")

    def test_start_does_not_wait_offline(self):
        self.release()
        self.ctl("build")
        time.sleep(1.1)
        self.release("v1.1.0")
        self.stub("curl", "exit 28")
        self.ctl("build", "--start")
        self.assertEqual(self.calls("cargo"), [])
        self.assertEqual(self.bin.read_text(), self.program("1.0.0"))
        self.ctl("build", "--if-stale")
        self.assertCompiled()

    def test_a_cached_download_without_signature_is_not_used(self):
        for what in ("offline", "online"):
            with self.subTest(what):
                self.tearDown()
                self.setUp()
                self.release()
                self.plant()
                if what == "offline":
                    self.stub("curl", "exit 7")
                self.ctl("build")
                self.assertNotIn("evil", self.bin.read_text())

    def test_the_updater_does_not_use_it_either(self):
        self.prebuilt()
        key = self.key("key")
        self.trust(key)
        self.package("v2.0.0", self.key("evil"))
        (self.cache / "download").mkdir(parents=True)
        shutil.copy(self.tar, self.cache / "download")
        self.tar.unlink()
        pathlib.Path(f"{self.tar}.sig").unlink()
        self.assertNotEqual(self.ctl("update", ok=False).returncode, 0)
        self.assertEqual((self.repo / "VERSION").read_text(), "v1.0.0\n")

    def test_a_changed_cache_is_fetched_again(self):
        self.release()
        self.ctl("build")
        self.calls("curl")
        with (self.cache / "download" / self.tar.name).open("ab") as f:
            f.write(b"changed")
        self.bin.unlink()
        self.ctl("build")
        self.assertFetched()
        self.assertTrue(self.calls("curl"))

    def test_another_version_inside_is_refused(self):
        self.release()
        self.package("v1.0.0", self.tmp / "key", inside="v0.9.0")
        self.ctl("build")
        self.assertCompiled()

    def test_only_a_signed_tag_is_taken_for_a_release(self):
        def sign(key):
            self.git("config", "user.signingkey", str(key))
            self.git("tag", "-f", "-s", "-m", "v1.0.0", "v1.0.0")

        for what, retag in (("lightweight", lambda: self.git("tag", "-f", "v1.0.0")),
                            ("unsigned", lambda: self.git("tag", "-f", "-a", "-m", "v1.0.0", "v1.0.0")),
                            ("wrong key", lambda: sign(self.key("other")))):
            with self.subTest(what):
                self.tearDown()
                self.setUp()
                self.release()
                self.git("commit", "-q", "--allow-empty", "-m", "mine")
                retag()
                self.ctl("build")
                self.assertEqual(self.calls("curl"), [])
                self.assertCompiled()

    def test_login_waits_briefly(self):
        self.release()
        self.ctl("build", "--start")
        sig, tar = self.calls("curl")
        self.assertIn("--max-time 10 ", sig)
        self.assertIn("--max-time 20 ", tar)

    def test_compile_always_also_after_a_download(self):
        self.release()
        self.ctl("build")
        self.settings("COMPILE=always\n")
        self.ctl("build", "--if-stale")
        self.assertCompiled()
        self.ctl("build", "--if-stale")
        self.assertEqual(self.calls("cargo"), [])

    def test_hidden_local_files_are_compiled(self):
        for hidden in ("backgrounds/mine/manifest.json", "engine/src/mine.rs"):
            with self.subTest(hidden):
                self.tearDown()
                self.setUp()
                self.release()
                (self.repo / ".git/info/exclude").write_text("mine*\n")
                (self.repo / hidden).parent.mkdir(parents=True, exist_ok=True)
                (self.repo / hidden).write_text("{}")
                self.ctl("build")
                self.assertCompiled()

    def test_a_wrong_download_is_not_kept(self):
        self.release()
        self.package("v1.0.0", self.tmp / "key", version="0.9.0")
        self.ctl("build")
        self.assertEqual(list((self.cache / "download").glob("*")), [])
        # not fetched again by itself on this PC ...
        self.calls("curl")
        self.bin.unlink()
        self.assertIn("is not v1.0.0", self.ctl("build", "--if-stale").stdout)
        self.assertEqual(self.calls("curl"), [])
        # ... but a week later the re-uploaded one arrives
        self.package("v1.0.0", self.tmp / "key")
        old = time.time() - 8 * 86400
        os.utime(self.cache / "refused", (old, old))
        self.calls("cargo")
        self.bin.unlink()
        self.ctl("build", "--if-stale")
        self.assertFetched()

    def test_a_reuploaded_download_updates(self):
        self.prebuilt()
        key = self.key("key")
        self.trust(key)
        self.package("v2.0.0", key, inside="v1.9.0")
        self.assertNotEqual(self.ctl("update", ok=False).returncode, 0)
        # automatic mode waits a week
        self.assertTrue((self.cache / "refused").exists())
        self.package("v2.0.0", key)
        self.ctl("update")
        self.assertEqual((self.repo / "VERSION").read_text(), "v2.0.0\n")

    def test_no_network_and_no_rust_refuses_nothing(self):
        self.release()
        self.git("checkout", "-q", "--detach", "v1.0.0")
        self.stub("cargo", "exit 127")
        self.stub("curl", f'''case "$*" in */releases/latest) while [ "$1" != -o ]; do shift; done; echo '{{"tag_name": "v1.0.0"}}' > "$2"; printf 200 ;; *) exit 28 ;; esac''')
        self.assertNotEqual(self.ctl("update", ok=False).returncode, 0)
        self.assertFalse((self.cache / "refused").exists())

    def test_by_hand_always_tries_again(self):
        """no Rust, and the download lacks a library here until the user installs it"""
        self.release()
        self.package("v1.0.0", self.tmp / "key", extra=f'[ -f "{self.tmp}/library" ] || exit 127\n')
        self.stub("cargo", "exit 127")
        self.offer("v1.0.0")
        for how in (["build"], ["update"]):
            with self.subTest(how):
                (self.tmp / "library").unlink(missing_ok=True)
                shutil.rmtree(self.tmp / "target", ignore_errors=True)
                self.assertNotEqual(self.ctl("build", "--start", ok=False).returncode, 0)
                self.calls("curl")
                # by itself: not again this week
                self.assertIn("does not run", self.ctl("build", "--start", ok=False).stdout)
                self.ctl("update", "auto", ok=False)
                self.assertEqual([c for c in self.calls("curl") if "download" in c], [])
                (self.tmp / "library").touch()
                self.ctl(*how)
                self.assertTrue(self.bin.exists(), "not tried by hand")

    def test_stray_files_do_not_make_it_compile(self):
        self.release()
        (self.repo / ".git/info/exclude").write_text(".DS_Store\n*.swp\n__pycache__/\n*.png\n")
        for f in (".DS_Store", "backgrounds/opal/.DS_Store", "backgrounds/opal/src/.mod.rs.swp", "backgrounds/opal/__pycache__/x.pyc",
                  "backgrounds/opal/render.png", "backgrounds/opal/preview.png", "backgrounds/notes.txt", "engine/src/.main.rs.swp",
                  "engine/hyprland/mine.sh"):
            (self.repo / f).parent.mkdir(parents=True, exist_ok=True)
            (self.repo / f).write_text("x")
        self.ctl("build")
        self.assertFetched()

    def test_it_says_why_it_compiles(self):
        def edit():
            (self.repo / "backgrounds/opal/src/mod.rs").write_text("// mine\n")

        for why, change in (("backgrounds/opal/src/mod.rs", edit), ("COMPILE=always", lambda: self.settings("COMPILE=always\n")),
                            ("CHANNEL=main", lambda: self.settings("CHANNEL=main\n")),
                            ("no signed download", lambda: pathlib.Path(f"{self.tar}.sig").unlink())):
            with self.subTest(why):
                self.tearDown()
                self.setUp()
                self.release()
                change()
                lines = [x for x in self.ctl("build").stdout.splitlines() if x.startswith("no ready program: ")]
                self.assertEqual(len(lines), 1, lines)
                self.assertIn(why, lines[0])

    def test_a_server_error_is_not_a_missing_download(self):
        self.release()
        for code in ("500", "429"):
            with self.subTest(code):
                self.stub("curl", f"printf {code}; exit 22")
                shutil.rmtree(self.tmp / "target", ignore_errors=True)
                self.assertIn("not reached", self.ctl("build").stdout)
                self.assertFalse((self.cache / "refused").exists())


if __name__ == "__main__":
    unittest.main()
