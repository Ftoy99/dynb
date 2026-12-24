"""Keeps the repo clean: CI fails on files that do not belong in it, or that are too big."""
import importlib.util, json, pathlib, re, struct, subprocess, tempfile, unittest, zipfile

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


def limit_kb(path):
    if path.endswith((".gif", ".webp")):
        return 1800
    if path.endswith("preview.png"):
        return 190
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

    def test_index_lists_every_background(self):
        manifests = [json.loads((ROOT / f).read_text()) for f in self.files if re.fullmatch(r"backgrounds/\w+/manifest\.json", f)]
        data = json.loads((ROOT / "backgrounds/index.json").read_text())
        items = data if isinstance(data, list) else data["backgrounds"]
        self.assertEqual({b["id"]: b["version"] for b in items}, {m["id"]: m["version"] for m in manifests}, "run ctl.sh index")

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
