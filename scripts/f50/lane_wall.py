#!/usr/bin/env python3
# F50 BCJ wall receipts (see docs/F50-bcj-decode-wall.md). Env: ZZ, BEFORE, AFTER, WORK.
import os, subprocess, sys, time, statistics, math
Z=os.environ.get("ZZ","7zz")
B=os.environ["BEFORE"]; A=os.environ["AFTER"]  # two 7zippy builds
W=os.environ.get("WORK","/tmp/bcjwall")
def t(cmd):
    s=time.perf_counter(); subprocess.run(cmd,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=True); return time.perf_counter()-s
N=int(sys.argv[1]); rb=[];ra=[]
for n in sys.argv[2:]:
    arc=f"{W}/{n}.lane.7z"
    z={k:[] for k in (1,2,3,4)}; b=[];a=[]
    for _ in range(N):
        for k in z: z[k].append(t([Z,"t",f"-mmt={k}",arc]))
        b.append(t([B,"t",arc])); a.append(t([A,"t",arc]))
    best=min(statistics.median(v) for v in z.values())
    mb=statistics.median(b); ma=statistics.median(a)
    rb.append(mb/best); ra.append(ma/best)
    print(f"{n:16s} 7zz_best_ms={best*1e3:7.1f} before_ms={mb*1e3:7.1f} after_ms={ma*1e3:7.1f}  before/7zz={mb/best:.2f} after/7zz={ma/best:.2f} saved_ms={(mb-ma)*1e3:.1f}",flush=True)
g=lambda r: math.exp(sum(map(math.log,r))/len(r))
print(f"geomean before/7zz={g(rb):.3f} after/7zz={g(ra):.3f}")
