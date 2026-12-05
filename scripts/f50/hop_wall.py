#!/usr/bin/env python3
# F50 BCJ wall receipts (see docs/F50-bcj-decode-wall.md). Env: ZZ, BEFORE, AFTER, WORK.
import os, subprocess, sys, time, statistics
B=os.environ["BEFORE"]; A=os.environ["AFTER"]  # two 7zippy builds
W=os.environ.get("WORK","/tmp/bcjwall")
def t(cmd):
    s=time.perf_counter(); subprocess.run(cmd,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=True); return time.perf_counter()-s
for n in sys.argv[1:]:
    r={}
    for lab,bin_ in (("before",B),("after",A)):
        x=[];y=[]
        for _ in range(21):
            x.append(t([bin_,"t",f"{W}/{n}.bcjcopy.7z"])); y.append(t([bin_,"t",f"{W}/{n}.copy.7z"]))
        r[lab]=(statistics.median(x)-statistics.median(y))*1e3
        r[lab+"_copy"]=statistics.median(y)*1e3
    print(f"{n:16s} copy_ms={r['after_copy']:.1f} hop_before_ms={r['before']:.2f} hop_after_ms={r['after']:.2f}",flush=True)
