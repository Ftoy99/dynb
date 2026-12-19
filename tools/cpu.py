#!/usr/bin/env python3
"""Measure CPU and memory of running dynb processes (or given PIDs).

Usage: tools/cpu.py [seconds] [pid ...]
Prints CPU as % of one core (summed over processes), RSS, and AMD GPU busy % if the
kernel exposes it. Without PIDs it finds `qml wallpaper.qml` and preview processes.
"""
import os, sys, time, glob, subprocess

secs = float(sys.argv[1]) if len(sys.argv) > 1 else 20
pids = [int(p) for p in sys.argv[2:]]
if not pids:
    out = subprocess.run(["pgrep", "-f", r"^/usr/lib/qt6/bin/qml (wallpaper|preview)"], capture_output=True, text=True).stdout
    pids = [int(x) for x in out.split()]
if not pids:
    sys.exit("no dynb process found")
tck = os.sysconf("SC_CLK_TCK")

def cpu(p):
    f = open(f"/proc/{p}/stat").read().rsplit(")", 1)[1].split()
    return int(f[11]) + int(f[12])   # utime + stime

def rss(p):
    for line in open(f"/proc/{p}/status"):
        if line.startswith("VmRSS"):
            return int(line.split()[1]) / 1024
    return 0

gpu_files = glob.glob("/sys/class/drm/card*/device/gpu_busy_percent")
a = {p: cpu(p) for p in pids}
gpu = []
t0 = time.time()
while time.time() - t0 < secs:
    time.sleep(0.5)
    for g in gpu_files:
        gpu.append(int(open(g).read()))
dt = time.time() - t0
b = {p: cpu(p) for p in pids}
total = sum(b[p] - a[p] for p in pids) / tck / dt * 100
print(f"cpu {total:.1f}% of one core over {dt:.0f}s ({len(pids)} proc, {os.cpu_count()} cores)")
for p in pids:
    print(f"  pid {p}: cpu {(b[p] - a[p]) / tck / dt * 100:.1f}%  rss {rss(p):.0f} MB")
if gpu:
    print(f"gpu busy avg {sum(gpu) / len(gpu):.0f}% (whole GPU, all apps)")
