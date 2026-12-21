"""Keeps the repo clean: CI fails on files that do not belong in it, or that are too big."""
import json, pathlib, re, subprocess, unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
ALLOWED = [re.compile(p) for p in (
    r"[A-Z]+(\.md)?", r"\.gitignore", r"\.mcp\.json", r"\.claude/settings\.json", r"\.github/workflows/\w+\.yml", r"\.github/ISSUE_TEMPLATE/\w+\.yml", r"\.github/pull_request_template\.md",
    r"docs/media/\w+\.(png|gif|webp)",
    r"backgrounds/(README\.md|index\.json)",
    r"backgrounds/\w+/(manifest\.json|preview\.png)", r"backgrounds/\w+/src/(\w+/)?\w+\.(rs|frag|vert|glsl)",
    r"backgrounds/\w+/assets/\w+\.png",
    r"engine/(build\.rs|Cargo\.(toml|lock))", r"engine/src/(\w+/)*\w+\.rs", r"engine/store/(Cargo\.toml|src/\w+\.rs)",
    r"engine/hyprland/\w+\.sh", r"engine/tools/\w+\.py",
    r"engine/template/(manifest\.json|preview\.png|src/mod\.rs|assets/\.keep)",
    r"packaging/aur/[\w-]+/(PKGBUILD|\.SRCINFO)",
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


class Repo(unittest.TestCase):
    def setUp(self):
        out = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, text=True, check=True).stdout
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

    def test_index_lists_every_background(self):
        dirs = {f.split("/")[1] for f in self.files if re.fullmatch(r"backgrounds/\w+/manifest\.json", f)}
        data = json.loads((ROOT / "backgrounds/index.json").read_text())
        items = data if isinstance(data, list) else data["backgrounds"]
        self.assertEqual(dirs - {b["id"] for b in items}, set(), "run ctl.sh index")


if __name__ == "__main__":
    unittest.main()
