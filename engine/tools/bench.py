#!/usr/bin/env python3
"""Benchmark suite: measure every background, keep history, show what costs and what changed.

Usually called through ctl.sh (bench-all, bench-check, bench-baseline, bench-report).
  bench.py run [ID...]       measure, append to the history, print tables, write report.html
  bench.py check [ID...]     measure and compare with the baseline; exit 1 on a regression
  bench.py baseline          the latest result of every background becomes the baseline
  bench.py show | md         tables of the latest results again, or as markdown
How the numbers are made and how to read them: backgrounds/README.md, "Benchmarking".
"""
import argparse, datetime, fcntl, html, json, os, re, subprocess, sys

ENGINE = "@engine"
TARGET, LIMIT = 0.3, 1.0  # CPU ms per frame: aim, and hard limit
STATE = os.environ.get("DYNB_STATE") or os.path.expanduser("~/.local/state/dynb/bench")
HISTORY, BASELINE, REPORT = (os.path.join(STATE, f) for f in ("history.jsonl", "baseline.json", "report.html"))
REPO = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../.."))
# metric: (label, unit, smallest relative change that counts, smallest absolute change)
METRICS = {
    "cpu": ("CPU", "ms", 0.05, 0.01),
    "cpu_worst": ("worst CPU frame", "ms", 0.25, 0.1),
    "gpu": ("GPU", "ms", 0.08, 0.02),
    "instr": ("instructions", "k", 0.02, 5),
    "draws": ("GL draws", "", 0.02, 1),
    "upload": ("upload", "kB", 0.05, 1),
    "ram": ("RAM", "MB", 0.05, 2),
    "vram": ("video memory", "MB", 0.05, 2),
}
TIMES = ("cpu", "cpu_worst", "gpu")


# ---- statistics ----
def mean(v):
    return sum(v) / len(v) if v else 0.0

def pct(v, q):
    return sorted(v)[min(len(v) - 1, int(q * len(v)))] if v else 0.0

def floor(runs):
    """Frame i does the same work in every repeat (fixed seed), so the cheapest repeat of
    each frame is its cost without interference. Real spikes stay: they are in every repeat."""
    return [min(x) for x in zip(*runs)]

def noise(runs):
    """How far the mean of `floor` moves when any one repeat is left out (relative)."""
    full = mean(floor(runs))
    if len(runs) < 2 or not full:
        return 1.0 if full else 0.0
    return max(mean(floor(runs[:i] + runs[i + 1:])) for i in range(len(runs))) / full - 1

def shares(v):
    """Split of a total over the parts; `v` minus the fixed cost every part has."""
    low = min(v) if len(v) > 1 else 0
    v = [x - low for x in v]
    return [x / sum(v) for x in v] if sum(v) else [1 / len(v)] * len(v)

def summarise(timings, details):
    """One background: raw `dynb --bench` outputs -> the record kept in the history (ms, MB)."""
    t0, names = timings[0], timings[0]["parts"]
    n = range(len(names))
    low = {k: floor([t[k] for t in timings]) for k in ("step", "draw", "flush", "submit", "wall")}
    cpu_runs = [[sum(f) for f in zip(t["step"], t["draw"], t["flush"])] for t in timings]
    cpu = floor(cpu_runs)
    gpu_runs = [t["gpu"] for t in timings if t["gpu"]]
    gpu = floor(gpu_runs)
    part = [[a + b for a, b in zip(floor([t["part_step"][p] for t in timings]), floor([t["part_draw"][p] for t in timings]))] for p in n]
    # flush and GPU time per part: split of the frame's value as seen in the detail runs
    dflush = [floor([d["detail"][p]["flush"] for d in details]) for p in n]
    dgpu = [floor([d["detail"][p]["gpu"] for d in details]) for p in n]
    fs, gs = shares([mean(v) for v in dflush]), shares([mean(v) for v in dgpu])
    gl = [dict(zip(details[0]["gl_names"], d["gl"])) for d in details[0]["detail"]]
    parts = {}
    for p in n:  # parts with the same name are one row
        e = parts.setdefault(names[p], dict.fromkeys(("cpu", "flush", "gpu", "instr", "draws", "upload"), 0.0))
        f = fs[p] * mean(low["flush"])
        for k, v in (("cpu", (mean(part[p]) + f) / 1e3), ("flush", f / 1e3), ("gpu", gs[p] * mean(gpu) / 1e3),
                     ("instr", mean(details[0]["detail"][p]["instr"]) / 1e3), ("draws", gl[p]["draws"]), ("upload", gl[p]["upload"] / 1e3)):
            e[k] = round(e[k] + v, 4)

    def spike(total, series):
        """worst frame, and the part furthest above its own usual cost in that frame"""
        if not total:
            return None
        i = max(range(len(total)), key=total.__getitem__)
        over = [s[i] - pct(s, 0.5) if i < len(s) else 0 for s in series]
        p = max(n, key=over.__getitem__)
        return {"frame": i, "ms": round(total[i] / 1e3, 4), "part": names[p], "over": round(over[p] / 1e3, 4)}

    ms = lambda v: round(v / 1e3, 4)
    best = lambda k: min(t[k] for t in timings)
    return {
        "id": t0["id"], "cpu": ms(mean(cpu)), "cpu_p50": ms(pct(cpu, 0.5)), "cpu_p95": ms(pct(cpu, 0.95)), "cpu_p99": ms(pct(cpu, 0.99)),
        "cpu_worst": ms(max(cpu)), "cpu_noise": round(noise(cpu_runs), 4),
        "step": ms(mean(low["step"])), "draw": ms(mean(low["draw"])), "flush": ms(mean(low["flush"])), "submit": ms(mean(low["submit"])),
        "wall_worst": ms(max(low["wall"])), "cpu_all": ms(best("proc_us")),
        "gpu": ms(mean(gpu)) if gpu else None, "gpu_p50": ms(pct(gpu, 0.5)), "gpu_p99": ms(pct(gpu, 0.99)), "gpu_worst": ms(max(gpu, default=0)),
        "gpu_noise": round(noise(gpu_runs), 4), "gpu_mhz": max(t["gpu_mhz"] for t in timings),
        "instr": round(mean(floor([t["instr"] for t in timings])) / 1e3, 1),
        "draws": round(sum(g["draws"] for g in gl), 1), "upload": round(sum(g["upload"] for g in gl) / 1e3, 2),
        "ram": round(best("anon_kb") / 1024, 1), "rss": round(best("rss_kb") / 1024, 1), "vram": round(best("vram_kb") / 1024, 1),
        "start": round(best("start_us") / 1e3), "load": ms(best("load_us")), "first": ms(best("first_us")),
        "spike": spike(cpu, [[a + b for a, b in zip(part[p], dflush[p])] for p in n]), "gpu_spike": spike(gpu, dgpu), "parts": parts,
    }

def compare(new, old, thr=0.05):
    """Changes that are larger than noise: [{id, metric, old, new, rel, kind, part}].
    kind: worse, better, or "load?" = slower with the same instructions, which the machine
    being busy explains as well as the code does (up to 15 %)."""
    out = []
    work = new["instr"] / old["instr"] - 1 if old.get("instr") else None
    for k, (_, _, rel, least) in METRICS.items():
        a, b = old.get(k), new.get(k)
        if a is None or b is None or abs(b - a) < least:
            continue
        r = (b - a) / a if a else 1.0
        need = max(rel, thr) if k in TIMES else rel
        for rec in (new, old):
            need = max(need, 2 * rec.get("gpu_noise" if k == "gpu" else "cpu_noise", 0)) if k in TIMES else need
        if abs(r) < need:
            continue
        kind = "worse" if r > 0 else "better"
        if k.startswith("cpu") and work is not None and abs(work) < 0.01 and abs(r) < 0.15 * (2 if k == "cpu_worst" else 1):
            kind = "load?"
        c = {"id": new["id"], "metric": k, "old": a, "new": b, "rel": r, "kind": kind, "part": None}
        pk = "cpu" if k == "cpu_worst" else k
        if any(pk in p for p in new["parts"].values()):  # the part that moved most
            d = {p: new["parts"].get(p, {}).get(pk, 0) - old["parts"].get(p, {}).get(pk, 0) for p in {**old["parts"], **new["parts"]}}
            c["part"] = max(d, key=lambda p: d[p] * (1 if r > 0 else -1))
        out.append(c)
    return out


# ---- measuring ----
def dynb(*args):
    r = subprocess.run([os.environ["DYNB_BIN"], *args], capture_output=True, text=True, timeout=100)
    if r.returncode:
        raise RuntimeError((r.stderr.strip().splitlines() or ["exit code %d" % r.returncode])[-1])
    return r.stdout

def backgrounds():
    return dict(l.split() if " " in l.strip() else (l.strip(), "") for l in dynb("--bench", "list").splitlines())

def git(*a):
    r = subprocess.run(["git", "-C", REPO, *a], capture_output=True, text=True)
    return r.stdout.strip() if r.returncode == 0 else ""

def measure(ids, o, raw=None):
    """Repeats go round all backgrounds, so a busy moment does not hit one of them only."""
    raw = raw if raw is not None else {}
    jobs = [(i, []) for _ in range(o.repeats) for i in ids] + [(i, ["--detail"]) for _ in range(2) for i in ids]
    failed = []
    for k, (i, extra) in enumerate(jobs):
        if i in failed:
            continue
        if sys.stderr.isatty():
            print(f"\r{k + 1}/{len(jobs)} {i:24}", end="", file=sys.stderr, flush=True)
        try:
            j = json.loads(dynb("--bench", i, "--size", o.size, "--secs", str(o.secs), "--frames", str(o.frames), *extra))
            raw.setdefault(i, ([], []))[bool(extra)].append(j)
        except (RuntimeError, subprocess.TimeoutExpired, ValueError) as e:
            print(f"{i}: failed: {e}", file=sys.stderr)
            failed.append(i)
    if sys.stderr.isatty():
        print("\r" + " " * 40 + "\r", end="", file=sys.stderr)
    return raw, failed

def records(raw, o, versions, failed):
    """History lines. Nothing personal in them: no host name, user, paths or window titles."""
    commit, dirty = git("rev-parse", "--short", "HEAD"), bool(git("status", "--porcelain", "--", "engine", "backgrounds"))
    commit = os.environ.get("DYNB_COMMIT") or (commit + ("+dirty" if dirty else "") if commit else "?")
    cpu = next((l.split(":", 1)[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")), "?")
    out = []
    for i, (timings, details) in raw.items():
        if i in failed:
            continue
        gpu, _, driver = timings[0]["gl_renderer"].partition(" (")
        out.append({
            "date": datetime.datetime.now().strftime("%Y-%m-%d %H:%M:%S"), "commit": commit, "version": versions.get(i, ""),
            "engine": timings[0]["engine"], "cpu_model": cpu, "gpu_model": gpu, "driver": (driver.rstrip(")") + ", " + timings[0]["gl_version"]).strip(", "),
            "size": o.size, "secs": o.secs, "frames": o.frames, "repeats": len(timings), "busy": round(os.getloadavg()[0], 1), **summarise(timings, details),
        })
    return out


# ---- history ----
NEEDED = {"id", "cpu_model", "gpu_model", "size", "secs", "frames", "cpu", "cpu_noise", "gpu_noise", "parts"}
def load(path):
    """Records of a .jsonl file; a line cut off by a crash, or not a record, is skipped."""
    out = []
    for l in open(path) if os.path.exists(path) else []:
        try:
            r = json.loads(l)
        except ValueError:
            continue
        if isinstance(r, dict) and NEEDED <= r.keys():
            out.append(r)
    return out

def save(path, recs, mode):
    with open(path, mode + "+") as f:
        if f.tell() and not open(path).read().endswith("\n"):
            f.write("\n")  # the last write was cut off
        f.writelines(json.dumps(r, separators=(",", ":")) + "\n" for r in recs)

def key(r):
    """Only results with the same key can be compared."""
    return r["cpu_model"], r["gpu_model"], r["size"], r["secs"], r["frames"]

def view(ids, size):
    """Per background the latest record at `size` (else at the size measured last), the one
    before and the baseline; plus all for the trend."""
    hist = [r for r in load(HISTORY) if r["id"] in ids]
    if not hist:
        sys.exit("no results yet: run ctl.sh bench-all")
    last = key(([r for r in hist if r["size"] == size] or hist)[-1])
    hist = [r for r in hist if key(r) == last]
    base = {r["id"]: r for r in load(BASELINE) if key(r) == last}
    trend = {}
    for r in hist:
        trend.setdefault(r["id"], []).append(r)
    rows = [(v[-1], v[-2] if len(v) > 1 else None, base.get(i)) for i, v in trend.items()]
    rows.sort(key=lambda r: (r[0]["id"] == ENGINE, -r[0]["cpu"]))
    return rows, trend


# ---- output ----
def budget(r):
    return "over limit" if r["cpu"] > LIMIT else "over target" if r["cpu"] > TARGET else "ok"

def delta(new, old, k):
    """relative change; ~ when it is within noise, ? when a busy machine explains it"""
    if not old or not old.get(k) or new.get(k) is None:
        return "-"
    hit = next((c for c in compare(new, old) if c["metric"] == k), None)
    return f"{new[k] / old[k] - 1:+.0%}" + ("" if hit and hit["kind"] != "load?" else "?" if hit else "~")

def noisy(r):
    """what cannot be trusted: repeats disagree by more than 5 %, and by more than `compare` ignores anyway"""
    return [k.upper() for k in ("cpu", "gpu") if r[k + "_noise"] > 0.05 and r[k + "_noise"] * (r[k] or 0) > METRICS[k][3]]

def top_costs(rows, k, n=12):
    every = [(p[k], r, name, p) for r, _, _ in rows if r["id"] != ENGINE for name, p in r["parts"].items()]
    return sorted(every, key=lambda x: -x[0])[:n]

def spikes(r):
    """Worst frames of a record: [what, worst ms, usual ms, why]"""
    out = []
    for k, s in (("cpu", r["spike"]), ("gpu", r["gpu_spike"])):
        usual = r[k + "_p50"]
        if s and s["ms"] > 1.3 * usual + 0.02:
            mine = s["over"] > 0.4 * (s["ms"] - usual)
            out.append([k.upper(), s["ms"], usual, f"{s['part']} (+{s['over']:.3f} ms)" if mine else "no single part" + (", likely other programs on the GPU" if k == "gpu" else "")])
    if r["wall_worst"] > 1.5 * r["cpu_worst"] + 0.1:
        out.append(["wait", r["wall_worst"], r["cpu_p50"], "the CPU waits for the GPU (readback, full queue) or is kept from running"])
    return out

def num(v, d=3):
    return "-" if v is None else f"{v:.{d}f}"

def change_text(c):
    label, unit, *_ = METRICS[c["metric"]]
    return f"{c['id']}: {label} {c['old']:g} -> {c['new']:g} {unit} ({c['rel']:+.0%}{', mostly ' + c['part'] if c['part'] else ''})"

def changes(rows, against, kinds=("worse", "better", "load?")):
    return [c for r, p, b in rows for c in compare(r, {"prev": p, "base": b}[against] or r) if c["kind"] in kinds]

HEAD = ["background", "CPU ms", "p99", "worst", "all threads", "GPU ms", "p99", "RAM MB", "VRAM", "start ms", "CPU vs last", "vs base", "GPU vs last", "vs base", "budget"]
def cells(r, p, b):
    return [r["id"], num(r["cpu"]), num(r["cpu_p99"]), num(r["cpu_worst"]), num(r["cpu_all"]), num(r["gpu"]), num(r["gpu_p99"]), num(r["ram"], 0), num(r["vram"], 0),
            str(r["start"]), delta(r, p, "cpu"), delta(r, b, "cpu"), delta(r, p, "gpu"), delta(r, b, "gpu"),
            ("reference" if r["id"] == ENGINE else budget(r)) + (" (noisy: " + "+".join(noisy(r)) + ")" if noisy(r) else "")]

def table(head, rows, md=False):
    if md:
        return "\n".join("| " + " | ".join(x) + " |" for x in [head, ["---"] * len(head), *rows])
    w = [max(len(x[i]) for x in [head, *rows]) for i in range(len(head))]
    return "\n".join("  ".join(c.ljust(w[i]) if i in (0, len(head) - 1) else c.rjust(w[i]) for i, c in enumerate(x)).rstrip() for x in [head, *rows])

def summary(rows, md=False):
    r = rows[0][0]
    h = "### " if md else ""
    out = [f"{h}DynB benchmark {r['date'][:16]}, commit {r['commit']}, engine v{r['engine']}",
           f"{r['cpu_model']}, {r['gpu_model']} ({r['driver']})",
           f"{r['size']}, {r['frames']} frames after {r['secs']:g} s of scene time, best of {r['repeats']} repeats, machine load {r['busy']}", "",
           table(HEAD, [cells(*x) for x in rows], md), "",
           f"CPU = step + draw + flush per frame, mean (aim {TARGET} ms, limit {LIMIT:g} ms).",
           "all threads = with Mesa's own threads and about 0.04 ms of measuring (see @engine). ~ within noise, ? busy machine or code, can't tell.", ""]
    for k, label in (("cpu", "CPU"), ("gpu", "GPU")):
        out += [f"{h}What takes the {label} time", table(["background", f"{label} ms", "of it", "GL draws", "upload kB", "part"], [
            [r["id"], num(v), f"{v / (r[k] or 1):.0%}", num(p["draws"], 0), num(p["upload"], 1), name] for v, r, name, p in top_costs(rows, k, 10)], md), ""]
    out += [f"{h}Worst frames", table(["background", "", "ms", "usual", "because of"], [
        [r["id"], k, num(v), num(u), why] for r, _, _ in rows if r["id"] != ENGINE for k, v, u, why in spikes(r)], md), ""]
    for against, label in (("prev", "the run before"), ("base", "the baseline")):
        c = changes(rows, against)
        out += [f"{h}Changed against {label}: " + ("nothing above noise" if not c else "")] + [f"{'- ' if md else '  '}{x['kind']:6} {change_text(x)}" for x in c]
    return "\n".join(out)

CSS = """
:root{--bg:#fcfcfb;--card:#fff;--ink:#1b1b1a;--dim:#65645f;--line:#e2e1dc;--c0:#2a78d6;--c1:#1baf7a;--c2:#eda100;--c3:#4a3aa7;--c4:#e34948;--c5:#e87ba4;--c9:#b9b8b2;--good:#007a3d;--bad:#c0282d}
@media(prefers-color-scheme:dark){:root{--bg:#1a1a19;--card:#232322;--ink:#f1f0ec;--dim:#a5a49d;--line:#3a3a37;--c0:#3987e5;--c1:#199e70;--c2:#c98500;--c3:#9085e9;--c4:#e66767;--c5:#d55181;--c9:#6d6c66;--good:#4cc38a;--bad:#ff8a84}}
*{box-sizing:border-box}body{margin:0 auto;padding:24px;max-width:1180px;background:var(--bg);color:var(--ink);font:14px/1.45 system-ui,sans-serif}
h1{font-size:22px;margin:0}h2{font-size:16px;margin:32px 0 4px}p{margin:4px 0 12px;color:var(--dim)}
table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}th{color:var(--dim);font-weight:500;font-size:12px}
th,td{text-align:right;padding:5px 8px;border-bottom:1px solid var(--line);white-space:nowrap}th:first-child,td:first-child,.l{text-align:left!important}
.wrap{overflow-x:auto}.good{color:var(--good)}.bad{color:var(--bad);font-weight:600}.dim{color:var(--dim)}
.row{display:grid;grid-template-columns:130px 1fr 70px;gap:4px 12px;align-items:center;margin:10px 0 2px}.track{position:relative;height:20px;display:flex;gap:2px}
.track i{display:block;height:100%;border-radius:2px;min-width:1px}.mark{position:absolute;top:-3px;bottom:-3px;width:0;border-left:1.5px dashed var(--dim)}
.key{margin:0 0 0 142px;font-size:12px;color:var(--dim)}.key span{margin-right:14px;white-space:nowrap}.key b{display:inline-block;width:9px;height:9px;border-radius:2px;margin-right:4px}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:12px}.card{background:var(--card);border:1px solid var(--line);border-radius:6px;padding:10px 12px}
svg{display:block;width:100%;height:auto;overflow:visible}svg text{fill:var(--dim);font-size:10px}ul{margin:4px 0;padding-left:18px}
"""

def report(rows, trend):
    e, r0 = html.escape, rows[0][0]
    bgs = [r for r, _, _ in rows if r["id"] != ENGINE]
    tone = lambda s: "bad" if s[:1] == "+" and s[-1] == "%" else "good" if s[:1] == "-" and s[-1] == "%" else "dim"

    def bars(k, marks):
        scale = max([r[k] or 0 for r in bgs] + marks + [0.001])
        out = ""
        for r in sorted(bgs, key=lambda r: -(r[k] or 0)):
            ps = sorted(r["parts"].items(), key=lambda p: -p[1][k])
            seg = [(n, p[k], f"c{i}") for i, (n, p) in enumerate(ps[:6]) if p[k] > 0]
            if rest := sum(p[k] for _, p in ps[6:]):
                seg.append((f"{len(ps) - 6} others", rest, "c9"))
            track = "".join(f'<i style="width:{v / scale:.2%};background:var(--{c})" title="{e(n)}: {v:.3f} ms"></i>' for n, v, c in seg)
            track += "".join(f'<span class="mark" style="left:{m / scale:.2%}" title="{m:g} ms"></span>' for m in marks)
            out += f'<div class="row"><div>{e(r["id"])}</div><div class="track">{track}</div><div>{num(r[k])} ms</div></div><div class="key">'
            out += "".join(f'<span><b style="background:var(--{c})"></b>{e(n)} {v:.3f}</span>' for n, v, c in seg) + "</div>"
        return out

    def line(recs, k, color, label):
        v = [r[k] or 0 for r in recs][-40:]
        top = max(v) or 1
        pts = [(4 + 222 * i / max(1, len(v) - 1), 46 - 40 * x / top) for i, x in enumerate(v)]
        dots = "".join(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="3" fill="var(--{color})"><title>{e(r["date"][:16])} {e(r["commit"])}: {r[k] or 0:.3f} ms</title></circle>' for (x, y), r in zip(pts, recs[-40:]))
        path = " ".join(f"{x:.1f},{y:.1f}" for x, y in pts)
        return f'<svg viewBox="0 0 270 60" role="img"><line x1="0" x2="230" y1="46" y2="46" stroke="var(--line)"/><polyline points="{path}" fill="none" stroke="var(--{color})" stroke-width="2"/>{dots}<text x="236" y="{pts[-1][1] + 3:.1f}">{v[-1]:.3f}</text><text x="0" y="58">{label}, 0 to {top:.3f} ms</text></svg>'

    def tab(head, body, left=()):
        c = lambda i: ' class="l"' if i in left else ""
        return '<div class="wrap"><table><tr>' + "".join(f"<th{c(i)}>{e(h)}</th>" for i, h in enumerate(head)) + "</tr>" + "".join(
            "<tr>" + "".join(x if x.startswith("<td") else f"<td{c(i)}>{e(x)}</td>" for i, x in enumerate(b)) + "</tr>" for b in body) + "</table></div>"

    main = []
    for x in rows:
        c = cells(*x)
        for i in range(10, 14):
            c[i] = f'<td class="{tone(c[i])}">{e(c[i])}</td>'
        c[14] = f'<td class="l {"good" if c[14].startswith("ok") else "bad" if "limit" in c[14] else "dim"}">{e(c[14])}</td>'
        main.append(c)
    news = ""
    for against, label in (("prev", "the run before"), ("base", "the baseline")):
        c = changes(rows, against)
        items = "".join(f'<li class="{ {"worse": "bad", "better": "good"}.get(x["kind"], "dim")}">{x["kind"]}: {e(change_text(x))}</li>' for x in c)
        news += f"<p>Against {label}: {'' if c else 'nothing above noise.'}</p><ul>{items}</ul>"
    top = lambda k: tab(["background", "part", "ms", "share", "GL draws", "upload kB", "k instr"], [
        [r["id"], n, num(v), f"{v / (r[k] or 1):.0%}", num(p["draws"], 0), num(p["upload"], 1), num(p["instr"], 0)] for v, r, n, p in top_costs(rows, k)], (1,))
    worst = tab(["background", "", "worst ms", "usual ms", "because of"], [[r["id"], k, num(v), num(u), why] for r in bgs for k, v, u, why in spikes(r)], (1, 4))
    trends = "".join(f'<div class="card"><b>{e(r["id"])}</b>{line(trend[r["id"]], "cpu", "c0", "CPU")}{line(trend[r["id"]], "gpu", "c1", "GPU") if r["gpu"] is not None else ""}</div>' for r, _, _ in rows)
    return f"""<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>DynB benchmark</title><style>{CSS}</style>
<h1>DynB benchmark</h1><p>{e(r0["date"][:16])}, commit {e(r0["commit"])}, engine v{e(r0["engine"])}. {e(r0["cpu_model"])}, {e(r0["gpu_model"])}, {e(r0["driver"])}.<br>
{e(r0["size"])}, {r0["frames"]} frames after {r0["secs"]:g} s of scene time, best of {r0["repeats"]} repeats, machine load {r0["busy"]}.</p>
<h2>Where we are</h2><p>Per frame, most expensive first. {ENGINE} is an empty scene: what the engine costs on its own. "All threads" adds Mesa's own threads and about 0.04 ms of measuring. Changes marked ~ are within noise; ? means a busy machine explains it as well as the code.</p>{tab(HEAD, main, (14,))}
<h2>What changed</h2>{news}
<h2>CPU time per part</h2><p>ms per frame. Dashed lines: aim {TARGET} ms, limit {LIMIT:g} ms.</p>{bars("cpu", [TARGET, LIMIT])}
<h2>GPU time per part</h2><p>ms per frame at up to {r0["gpu_mhz"]:.0f} MHz. On a desktop the GPU often runs at a lower clock, so it takes longer there.</p>{bars("gpu", [])}
<h2>What takes the CPU time</h2>{top("cpu")}<h2>What takes the GPU time</h2>{top("gpu")}
<h2>Worst frames</h2><p>CPU spikes come back in every repeat, so they belong to the scene. GPU spikes can also come from other programs that draw at the same time.</p>{worst}
<h2>Over time</h2><p>Every run, oldest left. Hover a point for its commit.</p><div class="grid">{trends}</div></html>"""

def kv(r, path):
    """The `ctl.sh bench ID` result file (tray, store and bench-copy read it)."""
    total = r["cpu"] or 1
    with open(path, "w") as f:
        f.write(f"mode offline, {r['frames']} frames at {r['size']} after {r['secs']:g} s of scene time, best of {r['repeats']}, one output\n")
        f.write(f"gl_renderer {r['gpu_model']}\ngl_version {r['driver']}\nbackground {r['id']} v{r['version']}\n")
        for n, p in sorted(r["parts"].items(), key=lambda p: -p[1]["cpu"]):
            f.write(f"part {n} {p['cpu'] - p['flush']:.3f} {(p['cpu'] - p['flush']) / total * 100:.1f}\n")
        f.write(f"flush {r['flush']:.3f}\nstep {r['step']:.3f}\ntotal {r['cpu']:.3f}\nworst {r['cpu_worst']:.3f}\n")
        if r["gpu"] is not None:
            f.write(f"gpu {r['gpu']:.3f}\n")

def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("cmd", choices=["run", "check", "baseline", "show", "md"])
    a.add_argument("ids", nargs="*", help="backgrounds (default: all built in)")
    a.add_argument("--quick", dest="repeats", action="store_const", const=3, help="3 repeats instead of 5")
    a.add_argument("--thorough", dest="repeats", action="store_const", const=12, help="12 repeats")
    a.add_argument("--size", default="2560x1440")
    a.add_argument("--secs", type=float, default=30, help="scene time before measuring")
    a.add_argument("--frames", type=int, default=300)
    a.add_argument("--threshold", type=float, default=5, help="check: smallest time change in %% that counts")
    a.add_argument("--kv", help=argparse.SUPPRESS)
    o = a.parse_args()
    o.repeats = o.repeats or 5
    if not re.fullmatch(r"[1-9]\d{1,4}x[1-9]\d{1,4}", o.size):
        a.error("--size must look like 2560x1440")
    versions = backgrounds()
    if bad := [i for i in o.ids if i not in versions]:
        sys.exit(f"not built in: {', '.join(bad)} (have: {', '.join(versions)})")
    os.makedirs(STATE, exist_ok=True)
    if o.cmd == "baseline":
        new = {key(r) + (r["id"],): r for r in load(BASELINE) + load(HISTORY) if r["id"] in versions}
        if not new:
            sys.exit("no results yet: run ctl.sh bench-all")
        save(BASELINE, new.values(), "w")
        print("baseline:\n" + "\n".join(f"  {r['id']} {r['size']} {r['cpu']:.3f} ms ({r['commit']})" for r in new.values()))
        return 0
    failed, worse, unclear, new = [], [], [], []
    if o.cmd in ("run", "check"):
        lock = open(os.path.join(STATE, "lock"), "w")
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError:
            sys.exit("another benchmark is running")
        ids = [ENGINE] + [i for i in o.ids or versions if i != ENGINE]
        raw, failed = measure(ids, o)
        recs = records(raw, o, versions, failed)
        if o.cmd == "check":
            base = {key(r) + (r["id"],): r for r in load(HISTORY) + load(BASELINE)}  # baseline wins over history
            bad = lambda *kinds: [c for r in recs if (b := base.get(key(r) + (r["id"],))) for c in compare(r, b, o.threshold / 100) if c["kind"] in kinds and c["rel"] > 0]
            # a slow moment of the machine is not a regression: measure those again before saying so
            if again := sorted({c["id"] for c in bad("worse", "load?") if c["metric"] in TIMES}):
                print("slower, measuring again: " + ", ".join(again), file=sys.stderr)
                raw, f2 = measure(again, o, raw)
                failed += f2
                recs = records(raw, o, versions, failed)
            worse, unclear = bad("worse"), bad("load?")
            if new := [r["id"] for r in recs if key(r) + (r["id"],) not in base]:
                print("nothing to compare with yet: " + ", ".join(new))
        save(HISTORY, recs, "a")
        if o.kv and recs[-1:] and recs[-1]["id"] in o.ids:
            kv(recs[-1], o.kv)
        if not recs:
            sys.exit("nothing measured")
    rows, trend = view(versions, o.size)
    print(summary(rows, o.cmd == "md"))
    with open(REPORT, "w") as f:
        f.write(report(rows, trend))
    if o.cmd != "md":
        print(f"\nreport: {REPORT}")
    if o.cmd == "check":
        if unclear:
            print("\nslower twice with the same instructions (busy machine, or cache and memory use), not counted:\n" + "\n".join("  " + change_text(c) for c in unclear))
        if failed:
            print("\nfailed: " + ", ".join(failed))
        if worse:
            print("\nREGRESSION\n" + "\n".join("  " + change_text(c) for c in worse))
        elif not failed:
            print("\nnothing compared: run ctl.sh bench-baseline first" if len(new) == len(recs) else "\ncheck ok: no regression")
    return 1 if failed or worse else 0

if __name__ == "__main__":
    sys.exit(main())
