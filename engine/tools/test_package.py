"""The download itself: unpack it, use it, and update an older release to it.

    DYNB_PACKAGE=dynb-vX.Y.Z-linux-x86_64.tar.gz python3 engine/tools/test_package.py

The update is done by the older release's own ctl.sh, with GitHub replaced by local files.
The older release is the newest public one before the package, or the tarballs in DYNB_OLD
(separated by ':'). The release key is not used: a throwaway key signs, and its public half
goes into the temp copy of the old ctl.sh. Everything happens in a temp HOME, as in
test_install.py. The wallpaper is never started: only asked for its version.
"""
import hashlib, json, os, pathlib, re, shutil, subprocess, tempfile, unittest, urllib.request

from test_install import ROOT, STUBS, read, run

PACKAGE = os.environ.get("DYNB_PACKAGE", "")
REPO = "Ftoy99/dynb"
PROGRAMS = ("engine/target/release/dynb", "engine/target/release/dynb-store")
SCRIPTS = ("engine/hyprland/ctl.sh", "engine/hyprland/run.sh")
NEEDED = (*PROGRAMS, *SCRIPTS, "engine/tools/bench.py", "backgrounds/index.json", ".system", "VERSION", "LICENSE")
# GitHub from a folder: the latest release is $SERVE/latest.json, every download a file in $SERVE
CURL = r"""#!/bin/sh
out=/dev/null
code=
case "$*" in *http_code*) code=1 ;; esac
while [ $# -gt 1 ]; do [ "$1" = -o ] && out=$2; shift; done
case "$1" in
  */releases/latest) cp "$SERVE/latest.json" "$out" && printf 200 ;;
  *) cp "$SERVE/${1##*/}" "$out" 2>/dev/null || { [ -z "$code" ] || printf 404; exit 22; }
     [ -z "$code" ] || printf 200 ;;
esac
"""


def version(tag):
    return tuple(map(int, tag.lstrip("v").split(".")))


def files(folder):
    return {str(p.relative_to(folder)): hashlib.sha256(p.read_bytes()).hexdigest() for p in folder.rglob("*") if p.is_file()}


def public_release(before, to):
    """download the newest public release older than `before`; its code runs here, so check its signature"""
    token = os.environ.get("GH_TOKEN")
    request = urllib.request.Request(f"https://api.github.com/repos/{REPO}/releases?per_page=30",
                                     headers={"Authorization": f"Bearer {token}"} if token else {})
    with urllib.request.urlopen(request, timeout=30) as r:
        tags = [x["tag_name"] for x in json.load(r) if not x["draft"] and not x["prerelease"]]
    tag = max((t for t in tags if version(t) < version(before)), key=version)
    tar = to / f"dynb-{tag}-linux-x86_64.tar.gz"
    for f in (tar, pathlib.Path(f"{tar}.sig")):
        urllib.request.urlretrieve(f"https://github.com/{REPO}/releases/download/{tag}/{f.name}", f)
    keys = to / "release-keys"
    key = re.search(r'^RELEASE_KEYS="(.*?)"$', (ROOT / SCRIPTS[0]).read_text(), re.M | re.S)[1]
    keys.write_text("".join(f"dynb-release {k}\n" for k in key.splitlines()))
    with tar.open("rb") as data:
        subprocess.run(["ssh-keygen", "-Y", "verify", "-f", keys, "-I", "dynb-release", "-n", "dynb-release", "-s", f"{tar}.sig"],
                       stdin=data, check=True, capture_output=True)
    return tar


@unittest.skipUnless(PACKAGE, "set DYNB_PACKAGE to a release tarball")
class Package(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        real = pathlib.Path.home() / ".config/dynb/settings"
        cls.real_settings, cls.before = real, read(real)
        cls.tar = pathlib.Path(PACKAGE).resolve()
        cls.tmp = pathlib.Path(tempfile.mkdtemp(prefix="dynb-package-"))
        cls.addClassCleanup(shutil.rmtree, cls.tmp, ignore_errors=True)
        cls.new = cls.unpack(cls.tar, "new")
        cls.tag = (cls.new / "VERSION").read_text().strip()

    @classmethod
    def unpack(cls, tar, name):
        (cls.tmp / name).mkdir()
        run("tar", "-xzf", tar, "-C", cls.tmp / name)
        return cls.tmp / name / "dynb"

    def setUp(self):
        # a fresh PC: empty HOME, nothing of this session, the fake GitHub offers nothing yet
        self.box = pathlib.Path(tempfile.mkdtemp(dir=self.tmp))
        self.called, self.serve, self.repo = self.box / "stubs.log", self.box / "serve", self.box / "home/dynb"
        for d in ("bin", "serve", "home", "run", "fake/release"):
            (self.box / d).mkdir(parents=True)
        for name in STUBS:
            self.script(self.box / "bin" / name, f'#!/bin/sh\necho "{name} $*" >> "{self.called}"\nexit 1\n')
        self.script(self.box / "bin/curl", CURL)
        # stands in for the wallpaper when run.sh starts it
        self.script(self.box / "fake/release/dynb", f'#!/bin/sh\necho "$DYNB_REPO $*" > "{self.box}/started"\n')
        drop = ("DYNB_", "XDG_", "WAYLAND_", "HYPRLAND_", "DBUS_", "DISPLAY", "SSH_", "GH_", "GITHUB_")
        self.env = {k: v for k, v in os.environ.items() if not k.startswith(drop)}
        self.env.update(HOME=str(self.box / "home"), XDG_RUNTIME_DIR=str(self.box / "run"), DYNB_TEST="1",
                        SERVE=str(self.serve), PATH=f"{self.box / 'bin'}{os.pathsep}{os.environ['PATH']}")

    def tearDown(self):
        self.assertFalse(self.called.exists(), self.called.exists() and self.called.read_text())
        self.assertEqual(read(self.real_settings), self.before, "the real settings changed")

    def script(self, path, text):
        path.write_text(text)
        path.chmod(0o755)

    def ctl(self, *args, ok=True):
        return run(self.repo / SCRIPTS[0], *args, env=self.env, ok=ok)

    def settings(self):
        text = (self.box / "home/.config/dynb/settings").read_text()
        return dict(line.split("=", 1) for line in text.splitlines() if "=" in line)

    def autostart(self):
        """run what the autostart line of the Hyprland config runs; returns what it starts"""
        run(self.repo / SCRIPTS[1], env={**self.env, "DYNB_TARGET": str(self.box / "fake")})
        # run.sh up to 1.1.1 stops a running wallpaper first; the stub did nothing
        if set((read(self.called) or b"").splitlines()) == {b"pkill -x dynb"}:
            self.called.unlink()
        return (self.box / "started").read_text().split()

    def use_opal(self):
        self.ctl("install", "opal")
        self.ctl("use", "opal")
        self.ctl("fps", "60")
        self.assertEqual(self.autostart()[:5], [str(self.repo), "--preset", "opal", "--fps", "60"])

    def test_contents(self):
        self.assertEqual([f for f in NEEDED if not (self.new / f).is_file()], [], "missing from the package")
        self.assertEqual([f for f in (*PROGRAMS, *SCRIPTS) if not os.access(self.new / f, os.X_OK)], [], "not executable")
        self.assertEqual(self.tar.name, f"dynb-{self.tag}-linux-x86_64.tar.gz", "VERSION does not fit the file name")
        for program in PROGRAMS:
            self.assertNotIn("not found", run("ldd", self.new / program, env=self.env).stdout, program)
        self.assertEqual(run(self.new / PROGRAMS[0], "--version", env=self.env).stdout.strip(), f"dynb {self.tag[1:]}")
        ids = [b["id"] for b in json.loads((self.new / "backgrounds/index.json").read_text())["backgrounds"]]
        self.assertIn("koi_pond", ids)
        self.assertEqual([f"{i}/{f}" for i in ids for f in ("manifest.json", "preview.png")
                          if not (self.new / "backgrounds" / i / f).is_file()], [], "background files missing")
        checksum = pathlib.Path(f"{self.tar}.sha256")
        if checksum.exists():
            self.assertEqual(checksum.read_text().split()[0], hashlib.sha256(self.tar.read_bytes()).hexdigest())

    def test_use(self):
        shutil.copytree(self.new, self.repo)
        self.use_opal()
        self.assertIn("* opal", self.ctl("list").stdout)

    def old_releases(self):
        given = os.environ.get("DYNB_OLD")
        if given:
            return [pathlib.Path(p).resolve() for p in given.split(os.pathsep)]
        return [public_release(self.tag, self.box)]

    def install_old(self, tar):
        """an older release, used for a while, that trusts our throwaway key"""
        shutil.rmtree(self.repo, ignore_errors=True)
        shutil.copytree(self.unpack(tar, f"old-{os.urandom(4).hex()}"), self.repo)
        key = self.box / "key"
        if not key.exists():
            run("ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", key)
        public = " ".join(pathlib.Path(f"{key}.pub").read_text().split()[:2])
        ctl = self.repo / SCRIPTS[0]
        text, n = re.subn(r'^RELEASE_KEYS="[^"]*"$', f'RELEASE_KEYS="{public}"', ctl.read_text(), flags=re.M)
        self.assertEqual(n, 1, f"{tar.name} cannot update itself")
        ctl.write_text(text)
        self.assertNotEqual((self.repo / "VERSION").read_text().strip(), self.tag)
        self.use_opal()
        return key

    def offer(self, tar, key=None):
        """make `tar` the latest release, signed with `key`"""
        shutil.rmtree(self.serve)
        self.serve.mkdir()
        (self.serve / "latest.json").write_text(json.dumps({"tag_name": self.tag}))
        served = self.serve / f"dynb-{self.tag}-linux-x86_64.tar.gz"
        shutil.copy(tar, served)
        if key:
            run("ssh-keygen", "-q", "-Y", "sign", "-n", "dynb-release", "-f", key, served)

    def test_update(self):
        for old in self.old_releases():
            with self.subTest(old=old.name):
                key = self.install_old(old)
                mine = self.settings()
                self.offer(self.tar, key)
                self.assertIn("update available", self.ctl("check").stdout)
                self.ctl("update")
                self.assertEqual(self.settings(), mine)
                have = files(self.repo)
                self.assertEqual([f for f, h in files(self.new).items() if have.get(f) != h], [], "not updated")
                self.assertEqual(self.autostart()[1:5], ["--preset", "opal", "--fps", "60"])
                self.assertIn("up to date", self.ctl("update").stdout)

    def test_bad_downloads_are_refused(self):
        old = self.old_releases()[0]
        key = self.install_old(old)
        other = self.box / "other"
        run("ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", other)
        # one byte changed after signing
        data = bytearray(self.tar.read_bytes())
        data[len(data) // 2] ^= 1
        changed = self.box / "changed.tar.gz"
        changed.write_bytes(data)
        # properly signed, but the wallpaper is not in it
        cut = self.unpack(self.tar, f"cut-{os.urandom(4).hex()}")
        (cut / PROGRAMS[0]).unlink()
        run("tar", "-C", cut.parent, "-czf", self.box / "cut.tar.gz", "dynb")
        kept = files(self.repo)
        for what, tar, signer, after, why in (
            ("changed", self.tar, key, changed, "not signed with the DynB release key"),
            ("unsigned", self.tar, None, None, "no signed download"),
            ("wrong key", self.tar, other, None, "not signed with the DynB release key"),
            ("incomplete", self.box / "cut.tar.gz", key, None, "does not run"),
        ):
            with self.subTest(what):
                self.offer(tar, signer)
                if after:
                    shutil.copy(after, self.serve / f"dynb-{self.tag}-linux-x86_64.tar.gz")
                r = self.ctl("update", ok=False)
                self.assertNotEqual(r.returncode, 0)
                self.assertIn(why, r.stderr)
                self.assertEqual(files(self.repo), kept, "the old version changed")
                self.ctl("use", "opal")
                self.assertEqual(self.autostart()[1:3], ["--preset", "opal"])


if __name__ == "__main__":
    unittest.main()
