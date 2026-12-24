#!/usr/bin/env python3
"""Pack the Windows zip from a release build: pack.py vX.Y.Z [BIN_DIR] [OUT_DIR]

One dynb/ folder: the two programs (every background is compiled in) and, for the store
window, the catalogue with each background's manifest and preview. Used by CI and release.yml.
"""
import hashlib, pathlib, sys, zipfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
WINDOWS_10 = b"8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a"


def files(bin_dir):
    """(source, name in the zip)"""
    out = [(bin_dir / exe, exe) for exe in ("dynb.exe", "dynb-store.exe")]
    out += [(ROOT / f, f) for f in ("README.md", "CHANGELOG.md", "LICENSE", "backgrounds/index.json")]
    for m in sorted(ROOT.glob("backgrounds/*/manifest.json")):
        out += [(f, f.relative_to(ROOT).as_posix()) for f in (m, m.with_name("preview.png"))]
    return [(src, "dynb/" + name) for src, name in out]


def pack(version, bin_dir, out_dir):
    # without its manifest (engine/build.rs) Windows 11 never shows the wallpaper window
    if WINDOWS_10 not in (bin_dir / "dynb.exe").read_bytes():
        sys.exit("dynb.exe has no Windows 10/11 manifest")
    path = out_dir / f"dynb-{version}-windows-x86_64.zip"
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for src, name in files(bin_dir):
            z.write(src, name)
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    pathlib.Path(f"{path}.sha256").write_bytes(f"{digest}  {path.name}\n".encode())
    return path


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    a = sys.argv[1:] + [None, None]
    print(pack(a[0], pathlib.Path(a[1] or ROOT / "engine/target/release"), pathlib.Path(a[2] or ".")))
