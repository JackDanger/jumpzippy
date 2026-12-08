#!/usr/bin/env python3 -I
"""Render study/confidence-audit-jumpzippy.md's six per-ISA grids from the
`cargo bench --features ffi-anchor --bench section_grid` output log (the
markdown table the bench prints, now with the xz leg).

Usage: python3 -I scripts/confidence_table.py <bench-log> [> grid.md]

Per-row verdict across both competitor legs:
ours-under <= 1.00 <= tie (±2% noise band) <= WE-ARE-SLOWER.
"""
import re
import sys

log = sys.argv[1] if len(sys.argv) > 1 else "/tmp/jz-grid-full.log"

# group rows per ISA from "### <name>" headers, preserving order
isa_rows, cur = {}, None
for line in open(log):
    if m := re.match(r"### (\w+)", line):
        cur = m.group(1)
        isa_rows.setdefault(cur, [])
    elif line.startswith("| dec | ") or line.startswith("| enc | "):
        f = [s.strip() for s in line.strip().strip("|").split("|")]
        size = int(f[2].split()[0])  # "4 MiB"
        isa_rows[cur].append((f[0], f[1], size, float(f[3]), float(f[4]), float(f[5])))

hdr = "| dir | section | size | 7-Zip C µs | xz µs | native µs | ours/C | ours/xz | verdict |"
sep = "|---|---|---:|---:|---:|---:|---:|---:|:---|"

def verdict(r_c: float, r_xz: float) -> str:
    r = max(r_c, r_xz)
    if r <= 1.00:
        return "ours-under ✅"
    if r <= 1.02:
        return "tie-within-noise 🟡"
    return f"WE-ARE-SLOWER ❌ ({(r - 1) * 100:.0f}% over)"

for isa, rs in isa_rows.items():
    print(f"\n### {isa}\n")
    print(hdr)
    print(sep)
    for d, sh, size, c, xz, nat in rs:
        print(f"| {d} | {sh} | {size} MiB | {c:.0f} | {xz:.0f} | {nat:.0f} "
              f"| {nat / c:.2f}x | {nat / xz:.2f}x | {verdict(nat / c, nat / xz)} |")
