#!/usr/bin/env python3
"""Test DynB on every system in systems.json. Needs Docker and python3.

    engine/tools/test_systems.py                 all systems
    engine/tools/test_systems.py ubuntu fedora   only the ones with these words in the name
    engine/tools/test_systems.py --fresh         download the systems and their updates again
    engine/tools/test_systems.py --list

To add a system, add an entry to systems.json: a name, a Docker image, the desktop to start
(`kwin`, `hyprland`, `niri`, `cosmic-comp`, or the command of any desktop made with wlroots, such as `labwc`) and the
command that installs what is needed. Each system starts DynB in that desktop, without a
screen or graphics card, and checks that every background shows on the screen, one after
another (test_desktop.py). The program is built once, on an old system, so it runs on all of
them; DYNB_BIN=path tests a ready one instead. The first run downloads the images. KDE needs
a graphics device to exist (/dev/dri), even a pretend one; Hyprland needs a real one, and what runs inside
KDE like it (niri, cosmic-comp) is only tried with a real one.
"""
import json, os, pathlib, re, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor

from test_desktop import NESTED  # desktops that run inside KDE

ROOT = pathlib.Path(__file__).resolve().parents[2]
BUILD = "rust:slim-bookworm"
AT_ONCE = 2  # systems at the same time: each needs about 1 GB of memory
FRESH = ["--pull", "--no-cache"] if "--fresh" in sys.argv else []


def docker(*args, log):
    with open(log, "a") as f:
        return subprocess.run(["docker", "run", "--rm", "--cap-add", "SYS_NICE", "-v", f"{ROOT}:/dynb:ro", *args], stdout=f, stderr=f).returncode == 0


def build(logs):
    out = ROOT / "engine/target/systems"
    out.mkdir(parents=True, exist_ok=True)
    print("building ...", flush=True)
    log = logs / "build.log"
    ok = docker(*(["--pull", "always"] if FRESH else []), "-v", f"{out}:/out", "-v", "dynb-test-cargo:/usr/local/cargo/registry", "-e", "CARGO_TARGET_DIR=/out", "-w", "/dynb/engine", BUILD, "sh", "-ec",
                f"trap 'chown -R {os.getuid()}:{os.getgid()} /out' EXIT; "
                "apt-get update -q; apt-get install -qy --no-install-recommends pkg-config libwayland-dev libxkbcommon-dev libegl-dev libgles-dev libgl-dev libdbus-1-dev libfontconfig-dev;"
                "cargo build --release --locked --workspace", log=log)
    if not ok:
        sys.exit(f"build failed:\n{log.read_text()[-3000:]}")
    return out / "release/dynb"


def test(system, program, logs):
    name = system["name"].replace(" ", "_")
    log, tag, start = logs / f"{name}.log", f"dynb-test:{name.lower()}", time.monotonic()
    with open(log, "w") as f:  # Docker keeps the prepared system, so the next run is quick
        ready = subprocess.run(["docker", "build", *FRESH, "-t", tag, "-"], stdout=f, stderr=f, text=True,
                               input=f"FROM {system['image']}\nRUN {system['setup']}\nRUN echo tester:x:1234:1234::/tmp:/bin/sh >> /etc/passwd\n").returncode == 0
    # it must be called dynb: a new one looks for the old one by that name
    # KDE (also around Hyprland, niri and COSMIC here) draws nothing without a graphics device, even when it does not use it
    nodes = list(pathlib.Path("/dev/dri").glob("*[0-9]"))
    gpu = ["--device", "/dev/dri", *(f"--group-add={n.stat().st_gid}" for n in nodes)] if nodes else []
    ok = ready and docker("--user", "1234:1234", *gpu, "-v", f"{program}:/opt/dynb:ro", "-v", f"{program.with_name('dynb-store')}:/opt/dynb-store:ro", "-e", "DYNB_BIN=/opt/dynb", "-e", "DYNB_TEST_SEALED=1",
                "-e", f"DYNB_DESKTOP_TEST={system['desktop']}", "-e", "PYTHONDONTWRITEBYTECODE=1",
                tag, "python3", "-m", "unittest", "discover", "-v", "-s", "/dynb/engine/tools", "-p", "test_desktop.py", log=log)
    print(f"{'ok    ' if ok else 'FAILED'}  {system['name']} ({system['desktop'].split()[0]}), {time.monotonic() - start:.0f} s", flush=True)
    if not ok:
        lines = list(dict.fromkeys(log.read_text().splitlines()))  # each once: DynB says the same at every start
        why = [line for line in lines[:-25] if re.match(r'waited|[\w.]*(Error|Expired|Exception): |  File "/dynb', line)]
        print("        " + "\n        ".join(why + lines[-25:]), flush=True)
    return ok


def main(words):
    systems = json.loads((ROOT / "engine/tools/systems.json").read_text())
    words = [w for w in words if w != "--fresh"]
    if words == ["--list"]:
        return print("\n".join(s["name"] for s in systems))
    systems = [s for s in systems if not words or any(w.lower() in s["name"].lower() for w in words)]
    if not systems:
        sys.exit("no such system, see --list")
    if any(s["desktop"] in ("kwin", *NESTED) for s in systems) and not os.path.exists("/dev/dri"):
        sys.exit("KDE needs a graphics device in /dev/dri; `sudo modprobe vgem` makes a pretend one")
    if os.environ.get("GITHUB_ACTIONS"):  # Hyprland needs a real graphics device; niri and COSMIC are not tried without one
        print("".join(f"skipped {s['name']}: no graphics device\n" for s in systems if s["desktop"] in NESTED), end="")
        systems = [s for s in systems if s["desktop"] not in NESTED]
    logs = pathlib.Path(tempfile.mkdtemp(prefix="dynb-systems-"))
    program = pathlib.Path(os.environ["DYNB_BIN"]).resolve() if "DYNB_BIN" in os.environ else build(logs)
    for p in (program, program.with_name("dynb-store")):
        if not p.is_file():
            sys.exit(f"{p} is missing, build with `cargo build --release --workspace`")
    with ThreadPoolExecutor(AT_ONCE) as pool:
        results = list(pool.map(lambda s: test(s, program, logs), systems))
    print(f"{sum(results)} of {len(results)} systems ok, logs in {logs}")
    sys.exit(not all(results))


if __name__ == "__main__":
    main(sys.argv[1:])
