#!/usr/bin/env python3
"""Render benches/ffi_anchor.rs criterion results as a markdown table.

usage: python3 -I scripts/ffi_table.py [target/criterion]

Each cell is criterion's median point estimate for one iteration, which
transforms all 5 seeds' sectors (so ms here = 5 x size). Ratios are
rust / C, where rust = the native in-place leg when the ISA has one,
else the public API leg (the path the ISA rides today).
"""
import json, os, sys

root = sys.argv[1] if len(sys.argv) > 1 else "target/criterion"
cells = {}
for d, _, files in os.walk(root):
    if "benchmark.json" not in files or not d.endswith("new"):
        continue
    b = json.load(open(os.path.join(d, "benchmark.json")))
    e = json.load(open(os.path.join(d, "estimates.json")))
    g = b["group_id"].split("/")
    if len(g) != 3:
        continue
    cells[(g[0], g[1], g[2], b["value_str"], b["function_id"])] = e["median"]["point_estimate"]

isas = ["x86", "arm", "armt", "ppc", "ia64", "sparc"]
print("| isa | dir | shape | size | C ms | rust in-place ms | rust API ms | rust/C |")
print("|---|---|---|---:|---:|---:|---:|---:|")
for isa in isas:
    for dr in ["dec", "enc"]:
        for sh in ["exe", "text"]:
            for sz in ["1MiB", "4MiB", "16MiB"]:
                k = (isa, dr, sh, sz)
                c = cells.get(k + ("c",))
                if c is None:
                    continue
                ip = cells.get(k + ("rust_ip",))
                api = cells.get(k + ("rust_api",))
                r = ip if ip is not None else api
                f = lambda v: "—" if v is None else f"{v / 1e6:.2f}"
                print(f"| {isa} | {dr} | {sh} | {sz} | {f(c)} | {f(ip)} | {f(api)} | {r / c:.2f}x |")
