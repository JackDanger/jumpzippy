#!/usr/bin/env python3
"""BCJ census lane decode walls: ours / best-7zz `t`, before vs after.

usage: ZZ=7zz BEFORE=<7zippy> AFTER=<7zippy> WORK=<dir> \
       python3 -I scripts/census_lanes.py <reps> <member paths...>

Lanes (the census shapes, 7zz writes every archive):
  lzma2  -m0=lzma2 -mf=off -mmt=1 -mx=5   (the LZMA2-only band, no filter)
  x86    -m0=bcj   -m1=lzma2 -mmt=1 -mx=5 (census bcj_x86 / chain_bcj filter)
  arm    -m0=arm   -m1=lzma2 -mmt=1 -mx=5 (census chain_arm filter)

The 7zz wall is the best median over -mmt=1..4. Every reported wall is the
median of <reps> runs, with the legs interleaved inside each rep.
"""
import math, os, statistics, subprocess, sys, time

Z = os.environ.get("ZZ", "7zz")
B = os.environ["BEFORE"]
A = os.environ["AFTER"]
W = os.environ.get("WORK", "/tmp/jz-lanes")
LANES = {
    "lzma2": ["-m0=lzma2", "-mf=off"],
    "x86": ["-m0=bcj", "-m1=lzma2"],
    "arm": ["-m0=arm", "-m1=lzma2"],
}


def run(cmd):
    subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)


def t(cmd):
    s = time.perf_counter()
    run(cmd)
    return time.perf_counter() - s


def gm(r):
    return math.exp(sum(map(math.log, r)) / len(r))


os.makedirs(W, exist_ok=True)
N = int(sys.argv[1])
res = {l: ([], [], []) for l in LANES}  # before/7zz, after/7zz, after/before
for m in sys.argv[2:]:
    n = os.path.basename(m)
    for lane, opts in LANES.items():
        arc = f"{W}/{n}.{lane}.7z"
        if not os.path.exists(arc):
            run([Z, "a", "-t7z", *opts, "-mmt=1", "-mx=5", arc, m])
        # correctness gate: both builds must test the archive OK
        run([B, "t", arc])
        run([A, "t", arc])
        z = {k: [] for k in (1, 2, 3, 4)}
        b, a = [], []
        for _ in range(N):
            for k in z:
                z[k].append(t([Z, "t", f"-mmt={k}", arc]))
            b.append(t([B, "t", arc]))
            a.append(t([A, "t", arc]))
        best = min(statistics.median(v) for v in z.values())
        mb, ma = statistics.median(b), statistics.median(a)
        res[lane][0].append(mb / best)
        res[lane][1].append(ma / best)
        res[lane][2].append(ma / mb)
        print(
            f"| {n} | {lane} | {best*1e3:.1f} | {mb*1e3:.1f} | {ma*1e3:.1f} | "
            f"{mb/best:.3f} | {ma/best:.3f} |",
            flush=True,
        )
print()
print("| lane | before / 7zz (geomean) | after / 7zz (geomean) | after / before |")
print("|---|---:|---:|---:|")
for lane, (rb, ra, rr) in res.items():
    if rb:
        print(f"| {lane} | {gm(rb):.3f} | {gm(ra):.3f} | {gm(rr):.3f} |")
