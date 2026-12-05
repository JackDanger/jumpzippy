#!/usr/bin/env python3
# F50 BCJ wall receipts (see docs/F50-bcj-decode-wall.md). Env: ZZ, BEFORE, AFTER, WORK.
import os, subprocess, sys, time, statistics
Z=os.environ.get("ZZ","7zz")
W=os.environ.get("WORK","/tmp/bcjwall")
def t(a):
    s=time.perf_counter(); subprocess.run([Z,"t",a,"-mmt=1"],stdout=subprocess.DEVNULL,check=True); return time.perf_counter()-s
for n in sys.argv[1:]:
    A=[];B=[]
    for _ in range(41):
        A.append(t(f"{W}/{n}.bcjcopy.7z")); B.append(t(f"{W}/{n}.copy.7z"))
    a=statistics.median(A)*1e6; b=statistics.median(B)*1e6; ma=min(A)*1e6; mb=min(B)*1e6
    print(f"{n}\tbcjcopy_us={a:.0f}\tcopy_us={b:.0f}\tfilter_med_us={a-b:.0f}\tfilter_min_us={ma-mb:.0f}")
