"""Keeps the repo clean: CI fails on files that do not belong in it, or that are too big."""
import importlib.util, json, pathlib, re, struct, subprocess, tempfile, tomllib, unittest, zipfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
ALLOWED = [re.compile(p) for p in (
    r"[A-Z]+(\.md)?", r"\.gitignore", r"\.mcp\.json", r"\.claude/settings\.json", r"\.github/workflows/\w+\.yml", r"\.github/ISSUE_TEMPLATE/\w+\.yml", r"\.github/pull_request_template\.md",
    r"docs/media/\w+\.(png|gif|webp)",
    r"backgrounds/(README\.md|index\.json)",
    r"backgrounds/\w+/(manifest\.json|preview\.png)", r"backgrounds/\w+/src/(\w+/)?\w+\.(rs|frag|vert|glsl)",
    r"backgrounds/\w+/assets/\w+\.png",
    r"engine/(build\.rs|Cargo\.(toml|lock)|\.cargo/config\.toml)", r"engine/src/(\w+/)*\w+\.rs", r"engine/store/(Cargo\.toml|src/\w+\.rs)",
    r"engine/hyprland/\w+\.sh", r"engine/tools/(\w+\.py|publish\.sh|systems\.json)",
    r"engine/template/(manifest\.json|preview\.png|src/mod\.rs|assets/\.keep)",
    r"packaging/aur/[\w-]+/(PKGBUILD|\.SRCINFO)", r"packaging/windows/\w+\.py",
)]


# adding a library is a decision, not a side effect: list it here
CRATES = {
    "engine/Cargo.toml": {"femtovg", "glow", "png", "khronos-egl", "ksni", "libc", "smithay-client-toolkit",
                          "wayland-client", "wayland-egl", "x11-dl", "windows-sys", "serde_json"},
    "engine/store/Cargo.toml": {"eframe", "image", "serde", "serde_json", "libc", "windows-sys"},
}
# a background draws the same scene every time and reaches nothing outside `crate::api`
OUTSIDE = re.compile(r"\bstd::(\{[^}]*\b)?(env|fs|net|process|time)\b|\b(SystemTime|Instant|RandomState)\b")


def crates(manifest):
    """names of the libraries a Cargo.toml asks for, for every system"""
    return {name for part in (manifest, *manifest.get("target", {}).values())
            for kind in ("dependencies", "build-dependencies", "dev-dependencies") for name in part.get(kind, {})}


def numbers(version):
    return tuple(map(int, version.split(".")))


def limit_kb(path):
    if path.endswith((".gif", ".webp")):
        return 1800
    if path.endswith("preview.png"):
        return 150
    # rendered picture sheets: every version stays in the history, so replace them rarely
    if re.fullmatch(r"backgrounds/\w+/assets/sheet\d+_(day|night)\.png", path):
        return 4096
    return 250


def image_metadata(data):
    """names of metadata chunks (EXIF, GPS, text, XMP) in a PNG or WebP file"""
    found = []
    if data[:8] == b"\x89PNG\r\n\x1a\n":
        i = 8
        while i + 8 <= len(data):
            n, kind = struct.unpack(">I4s", data[i:i + 8])
            if kind in (b"eXIf", b"tEXt", b"zTXt", b"iTXt"):
                found.append(kind.decode())
            i += 12 + n
    elif data[:4] == b"RIFF" and data[8:12] == b"WEBP":
        i = 12
        while i + 8 <= len(data):
            kind, n = struct.unpack("<4sI", data[i:i + 8])
            if kind in (b"EXIF", b"XMP "):
                found.append(kind.decode())
            i += 8 + n + (n & 1)
    return found


class Repo(unittest.TestCase):
    def setUp(self):
        out = subprocess.run(["git", "ls-files", "-z", "-co", "--exclude-standard"], cwd=ROOT, capture_output=True, text=True, check=True).stdout
        self.files = [f for f in out.split("\0") if f and (ROOT / f).is_file()]

    def test_only_expected_files(self):
        stray = [f for f in self.files if not any(p.fullmatch(f) for p in ALLOWED)]
        self.assertEqual(stray, [], "does not belong in the repo (or add a rule to ALLOWED)")

    def test_no_big_files(self):
        big = [f for f in self.files if (ROOT / f).stat().st_size > limit_kb(f) * 1024]
        self.assertEqual(big, [], "too big")

    def test_media_and_assets_are_used(self):
        text = "".join((ROOT / f).read_text() for f in self.files if f.endswith((".md", ".rs")))
        unused = [f for f in self.files if re.search(r"docs/media/|/assets/.*\.png", f) and f.split("/")[-1] not in text]
        self.assertEqual(unused, [], "nothing uses it")

    def test_no_private_data(self):
        """public repo: no keys, home paths or picture metadata (EXIF can hold GPS and camera)"""
        bad = []
        for f in self.files:
            data = (ROOT / f).read_bytes()
            if f.endswith((".png", ".webp", ".gif")):
                bad += [f"{f}: {m}" for m in image_metadata(data)]
            elif f != "engine/tools/test_repo.py" and re.search(rb"PRIVATE KEY-----|/home/\w+/|/Users/\w+/", data):
                bad.append(f)
        self.assertEqual(bad, [], "private data: remove it (images: re-save without metadata)")

    def manifests(self):
        return {f.split("/")[1]: json.loads((ROOT / f).read_text()) for f in self.files if re.fullmatch(r"backgrounds/\w+/manifest\.json", f)}

    def test_index_lists_every_background(self):
        index = json.loads((ROOT / "backgrounds/index.json").read_text())
        self.assertEqual({b["id"]: b for b in index["backgrounds"]}, self.manifests(), "run ctl.sh index")

    def test_manifests(self):
        now = numbers(tomllib.loads((ROOT / "engine/Cargo.toml").read_text())["package"]["version"])
        for name, m in self.manifests().items():
            with self.subTest(name):
                self.assertEqual(m["id"], name, "id is the folder name")
                self.assertEqual([k for k in ("name", "description", "author") if not m[k].strip()], [], "empty")
                self.assertRegex(m["version"], r"^\d+\.\d+\.\d+$")
                self.assertRegex(m["min_dynb"], r"^\d+\.\d+\.\d+$")
                self.assertGreaterEqual(numbers(m["version"]), (0, 1, 0))
                self.assertLessEqual(numbers(m["min_dynb"]), now, "needs a DynB that does not exist yet")
                self.assertIs(m["default"], name == "koi_pond", "koi_pond is the default")
                preview = (ROOT / f"backgrounds/{name}/preview.png").read_bytes()
                self.assertEqual(struct.unpack(">II", preview[16:24]), (640, 360), "preview.png: make it with ctl.sh thumb")

    def test_changed_backgrounds_have_a_new_version(self):
        """the store fetches a preview again, and shows an update, only for a new version"""
        git = lambda *a: subprocess.run(["git", *a], cwd=ROOT, capture_output=True, text=True).stdout
        tag = git("describe", "--tags", "--abbrev=0", "--match", "v[0-9]*").strip()
        if not tag:
            self.skipTest("no release tag here (shallow clone)")
        for name, m in self.manifests().items():
            old = git("show", f"{tag}:backgrounds/{name}/manifest.json")
            if old and git("diff", "--name-only", tag, "--", f"backgrounds/{name}"):
                self.assertGreater(numbers(m["version"]), numbers(json.loads(old)["version"]),
                                   f"{name} changed since {tag}: raise version in its manifest.json, then ctl.sh index")

    def test_backgrounds_use_only_the_api(self):
        bad = [f"{f}: {hit[0]}" for f in self.files if re.fullmatch(r"backgrounds/.*\.rs|engine/template/.*\.rs", f)
               for hit in OUTSIDE.finditer((ROOT / f).read_text())]
        self.assertEqual(bad, [], "backgrounds are deterministic and touch no files, network or clock: Rng, env.t")

    def test_no_new_crates(self):
        for f, known in CRATES.items():
            self.assertEqual(crates(tomllib.loads((ROOT / f).read_text())), known, f)

    def test_versions_agree(self):
        """what a release needs: both programs, Cargo.lock and the changelog name the same version"""
        now = tomllib.loads((ROOT / "engine/Cargo.toml").read_text())["package"]["version"]
        locked = {p["name"]: p["version"] for p in tomllib.loads((ROOT / "engine/Cargo.lock").read_text())["package"]}
        self.assertEqual((locked["dynb"], locked["dynb-store"]), (now, now), "Cargo.lock: run cargo build")
        self.assertEqual(tomllib.loads((ROOT / "engine/store/Cargo.toml").read_text())["package"]["version"], now)
        log = (ROOT / "CHANGELOG.md").read_text()
        versions = re.findall(r"^## \[(.+?)\]", log, re.M)
        self.assertEqual(versions[:2], ["Unreleased", now], "CHANGELOG.md sections")
        links = dict(re.findall(r"^\[(.+?)\]: https://github\.com/Ftoy99/dynb/(.+)$", log, re.M))
        want = {new: f"compare/v{old}...{'HEAD' if new == 'Unreleased' else 'v' + new}" for new, old in zip(versions, versions[1:])}
        self.assertEqual(links, {**want, versions[-1]: f"releases/tag/v{versions[-1]}"}, "links at the end of CHANGELOG.md")

    def test_docs_name_real_things(self):
        """commands and files the docs tell people and agents to use exist"""
        commands = set(re.findall(r"^  ([a-z][a-z |-]*)\)", (ROOT / "engine/hyprland/ctl.sh").read_text(), re.M))
        bad = []
        for f in self.files:
            if not f.endswith(".md") or f == "CHANGELOG.md":
                continue
            text = (ROOT / f).read_text()
            bad += [f"{f}: ctl.sh {c}" for c in re.findall(r"ctl\.sh ([a-z][a-z-]+)", text) if c not in commands]
            for path in re.findall(r"(?<![\w/~.])((?:engine|backgrounds|packaging|\.github)/[\w./-]*\w)", text):
                if not (ROOT / path).exists() and not path.startswith("engine/target"):
                    bad.append(f"{f}: {path}")
        self.assertEqual(bad, [])

    def test_readme_says_tested_only_for_tested_systems(self):
        page = (ROOT / "README.md").read_text()
        green = page[page.index("tested automatically</th>"):page.index("🟡")]
        said = set()
        for desktops, systems in re.findall(r"<tr><td>(.*?)</td><td>(.*?)</td></tr>", green):
            alts = [re.findall(r'alt="([^"]+)"', cell) for cell in (desktops, systems)]
            said |= {f"{s} {d}" for d in alts[0] for s in alts[1]}
        short = {re.sub("KDE Plasma$", "KDE", re.sub("^Arch Linux", "Arch", s)) for s in said}
        tested = {s["name"] for s in json.loads((ROOT / "engine/tools/systems.json").read_text())}
        self.assertTrue(short)
        self.assertEqual(short - tested, set(), "README says tested automatically, but systems.json does not have it")

    def test_windows_zip_has_every_background(self):
        spec = importlib.util.spec_from_file_location("pack", ROOT / "packaging/windows/pack.py")
        pack = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(pack)
        with tempfile.TemporaryDirectory() as tmp:
            tmp = pathlib.Path(tmp)
            for exe in ("dynb.exe", "dynb-store.exe"):
                (tmp / exe).write_bytes(b"MZ")
            with self.assertRaises(SystemExit):
                pack.pack("v0.0.0", tmp, tmp)
            (tmp / "dynb.exe").write_bytes(pack.WINDOWS_10)
            names = set(zipfile.ZipFile(pack.pack("v0.0.0", tmp, tmp)).namelist())
        ids = {f.split("/")[1] for f in self.files if re.fullmatch(r"backgrounds/\w+/src/mod\.rs", f)}
        want = {f"dynb/backgrounds/{i}/preview.png" for i in ids} | {"dynb/dynb.exe", "dynb/dynb-store.exe", "dynb/backgrounds/index.json"}
        self.assertEqual(want - names, set())


if __name__ == "__main__":
    unittest.main()
