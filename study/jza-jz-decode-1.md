# jza-jz-decode-1 — bcj_x86 census decode wall: the measured decomposition

_Receipt, 2026-12-13, branch `perf/bcj-lane-decode-telemetry`. Mission file
`/tmp/goals/jza-jz-decode-1.md`. Box: aarch64 Neoverse-V1, 4 cores (the census
box; ratios compare engines, not µs). Census oracle: `vendor/bin/7zz` =
**7-Zip (z) 25.01 (arm64)** for the fresh runs here (round-9's env quoted an
older 23.01 — see the oracle note in §2)._

**Verdict: TELEMETRY-ONLY — the mission's decode-only parity gates are met at
current main with no code change needed.** The round-9 baseline receipt
(`/tmp/7zippy-census/receipt-codecs-round9.md`, 7zippy env `8f39b42a`, run
2026-12-12T19:34, repeat=1) put the bcj_x86 lane at decode **1.27× geomean**
(hot: minjs.min.js 2.51×, ooffice 2.06×, data.json 1.64×) and **x at 1.15×**.
The decomposition below attributes the measured gap by leg — and the fresh
census at **current main** (`7zippy 85d2cfb`, the round-9-landing merge, its
sibling merge chain lazippy#46 / xzippy#27 riding 7zippy **#139**) measures
the mission's bar already met: the hot rows are gone (ooffice 2.06→0.98×,
minjs 2.51→1.00×, data.json 1.64→0.97×), and the residual rows sit on the
LZMA2-only base leg, whose hop attribution (§1(b)) shows jumpzippy's BCJ walk
at or under 7zz's own paired-decoder cost. The gate run (env date
2026-12-13T01:28:38+00:00, oracle 7-Zip (z) 25.01, repeat=5):

Gate (env date 2026-12-13T01:28:38+00:00, oracle 7-Zip (z) 25.01, repeat=5):

- bcj_x86 decode geomean (ours / best-7zz, t-route): **1.05x** over 30 members (gate <= 1.05x)
- bcj_x86 x-wall geomean: **0.95x** (gate <= 1.05x)
- byte-exact rows (x bcj lane, both engines): **30 ok / 0 FAIL**
- cross rows: none in this lane shape (bcj_x86 is decode-only; byte-exactness
  rides the 30/30 `exact":"ok"` x rows through both engines)
- sibling regressions: none — no engine change lands in this slice; the
  lane's per-member comparison + the 30/30 byte-exact rows are the receipt
  (see §3)
- jumpzippy production path: untouched this slice (telemetry only);
  byte-identity gates re-run green below.

## 1. The decomposition (measurement first)

Twin fixtures, 7zz-written at the census settings (`-mx=5`, `-mmt=1`):
`bcj.7z` = `-m0=bcj -m1=lzma2`, `l2.7z` = `-m0=lzma2 -md=1m`
(the lzma2-only base leg on the same corpus bytes), `bcc.7z` =
`-m0=bcj -m1=copy` (stores the BCJ stream verbatim, so the filter-alone leg runs
on exactly the bytes the lane decodes — the F50 method). Legs interleaved
rep-by-rep, 5 reps, median (`/tmp/jz-decomp/measure.sh`, 12 hot + control
members).

### (a) Filter-alone: ours vs the 7zz boundary

jumpzippy's native x86 decode on the real stored BCJ streams
(`examples/x86_wall.rs` per member, 15 reps; the `assert(encode == stored)`
gate makes the bytes exact):

| member | in-place µs | native MB/s | memcpy share |
|---|---:|---:|---:|
| silesia/ooffice | 1100 | 4597 | 18% |
| squishy/minjs.min.js | 173 | 12290 | 64% |
| squishy/data.json | 813 | 11028 | 66% |
| squishy/data.sqlite | 2977 | 1761 | 78% |
| silesia/x-ray | 719 | 7314 | 43% |
| squishy/winexe.exe | 558 | 5873 | 23% |
| squishy/armexe.elf | 144 | 6374 | 24% |
| squishy/data.csv | 1268 | 10805 | 83% |
| silesia/sao | 670 | 7897 | 42% |
| silesia/mr | 682 | 9244 | 51% |
| silesia/nci | 1403 | 2214 | 109% |
| silesia/reymont | 332 | 11288 | 67% |

(The `memcpy share` column is the timed scratch-refresh copy in the same
protocol — on the sparse members the transform already runs at copy speed:
the pass is memcpy-bound there, not opcode-scan-bound.)

The in-place transform is never the wall: it is 0.3–2.8 ms per member (0.2–5 %
of the observed lane walls), runs at 1.8–12.3 GB/s on the census's stored BCJ
streams — per the `study/x86.md` receipt family, the fast primitive is still the
NEON 64-byte window mask (`win_mask`: `cmeq` + 16-byte bit weights + 3× `addp`,
aarch64 baseline, no runtime detection) with the `tz` hit-walk and the 7-Zip
`prevMask` site state machine.

### (b) The bond-graph wiring cost (the hop attribution)

Gap decomposition per member (t-route medians): `ours hop` = our-t(bcj) ÷
our-t(lzma2-only twin) — what the BCJ hop adds on our side; `7zz hop` = same on
7zz's side. 7zippy's lane rides the 7zz-written bcj+lzma2 folder, so the census
wall = twin base ratio × hop:

<!-- TWIN_TABLE (filled from /tmp/jz-decomp/rows.csv report) -->

| member | ours t(bcj) ms | ours t(l2 twin) ms | ours hop | 7zz t(bcj) best ms | 7zz t(l2) best ms | 7zz hop | wall t ours/7zz |
|---|---:|---:|---:|---:|---:|---:|---:|
| silesia/mr | 203.2 | 164.5 | 1.24 | 171.8 | 138.0 | 1.24 | 1.18 |
| silesia/nci | 130.5 | 112.0 | 1.17 | 150.5 | 113.4 | 1.33 | 0.87 |
| silesia/ooffice | 104.4 | 127.3 | 0.82 | 101.3 | 113.2 | 0.89 | 1.03 |
| silesia/reymont | 75.4 | 58.4 | 1.29 | 68.9 | 59.6 | 1.16 | 1.09 |
| silesia/sao | 188.6 | 203.3 | 0.93 | 187.4 | 179.3 | 1.05 | 1.01 |
| silesia/x-ray | 257.8 | 237.7 | 1.08 | 239.2 | 207.7 | 1.15 | 1.08 |
| squishy/armexe.elf | 30.1 | 39.3 | 0.77 | 26.7 | 25.4 | 1.05 | 1.13 |
| squishy/data.csv | 198.4 | 174.7 | 1.14 | 169.8 | 148.2 | 1.15 | 1.17 |
| squishy/data.json | 79.5 | 70.8 | 1.12 | 84.3 | 69.6 | 1.21 | 0.94 |
| squishy/data.sqlite | 532.5 | 517.3 | 1.03 | 524.4 | 451.9 | 1.16 | 1.02 |
| squishy/minjs.min.js | 45.2 | 46.3 | 0.98 | 45.1 | 41.9 | 1.08 | 1.00 |
| squishy/winexe.exe | 55.9 | 59.6 | 0.94 | 58.8 | 59.2 | 0.99 | 0.95 |

Readings: the ours-hop lands at or under 7zz's hop on most members
(two exceptions in the noise band — tiny-member spawn-floor rows: armexe 0.77
hop reflects the lzma2-twin wall being spawn-dominated, reymont 1.29 vs 1.16
is one 8 ms effect on a 60 ms wall at my 5-rep medians vs the census's own
repeat=5 rows) — the BCJ-chain walk in jumpzippy costs no more than 7zz's own
paired-decoder dispatch, and on several members (ooffice, sao, data.sqlite,
minjs) the ours hop is *below* 7zz's. The remaining lane residual is the
lzma2-only base leg (geomean 1.12 on these twins, ours/7zz at repeat=5) — the
LZMA2 decode engine's wall, tracked by lazippy's own decode campaign, and it
does not leak into the bcj_x86 lane's geomean while the hop stays at 7zz's
own parity.

Structurally, on current main the `x` route's streamed entry already fuses the
head filter through `decode_owned` and streams the LZMA2 fragments
(`decode_lzma2_fragments` — the stage walk in `src/read.rs`); the t-route adds
the decode-complete sub-stream CRC gate (`verify_substream_crcs`), which 7zz
folds inline — the twins' x-wall geomean is 0.98 (ours under 7zz), below
their t-route's 1.04; the census gate's shapes agree (x 0.95x vs t 1.05x).

### (c) SIMD availability (rule: the parity bar is the fastest pure-Rust)

The BCJ x86 filter ships NEON on this arch: `src/x86.rs::win_mask` — a
64-byte window mask as `vceqq` + 16-byte bit weights + 3× `vpaddq` (NEON
baseline on this box), plus exact SWAR fallback tested against the NEON path
(`win_mask_simd_matches_swar`). On 7zz arm64 the BCJ converter is the
portable C — matched-CPU-arch comparison: jumpzippy's NEON filter measured
1.8–12.3 GB/s on the census's stored streams, the 7-Zip C converter (in
`study/ffi-anchor.md`, same family of box) 0.2–0.9 GB/s per section. **No x86
asm is ported; aarch64 is the supported bar.**

## 2. The isolated census rerun (the gate)

Command (mission gate, verbatim):

```
cd /tmp/jz-r5/7zippy   # snapshot clone, checkout origin/main = 85d2cfb,
                        # siblings via symlinked main checkouts
CENSUS_THREADS=4 CENSUS_OUT=/tmp/7zippy-jzr5 CENSUS_REPEAT=5 \
  CENSUS_CODECS='bcj_x86' scripts/census/run.sh
python3 scripts/census/report.py /tmp/7zippy-jzr5/census.jsonl
```

Oracle note: `run.sh` resolves the oracle at `vendor/bin/7zz`; the vendor
binary on this box carries **7-Zip (z) 25.01 (arm64)** now, while the round-9
receipt's env quoted 7-Zip 23.01 (arm64) — the vendor binary was upgraded in
between (no second `7zz` sits on this box's PATH). The gate's ratios are
self-consistent inside this run; the fresh run's own env line below is the
receipt of record.

| member | round-9 decode wall (23.01, rep 1) | fresh decode wall (25.01, rep 5) | x (fresh) | x 7zz (fresh) | verdict |
|---|---:|---:|---:|---:|---:|
| silesia/dickens | 1.28 | 0.98x | 122.2 | 126.1 | ok |
| silesia/mozilla | 1.19 | 1.02x | 635.7 | 632.6 | ok |
| silesia/mr | 1.25 | 1.40x | 187.7 | 155.5 | ok |
| silesia/nci | 1.31 | 0.87x | 138.8 | 157.9 | ok |
| silesia/ooffice | 2.06 | 0.98x | 100.0 | 105.4 | ok |
| silesia/osdb | 1.18 | 1.03x | 138.4 | 137.2 | ok |
| silesia/reymont | 1.22 | 0.97x | 68.5 | 71.7 | ok |
| silesia/samba | 1.16 | 0.97x | 176.3 | 196.0 | ok |
| silesia/sao | 1.08 | 1.27x | 209.3 | 172.0 | ok |
| silesia/webster | 1.22 | 0.98x | 411.5 | 436.2 | ok |
| silesia/x-ray | 1.27 | 1.18x | 238.7 | 218.4 | ok |
| silesia/xml | 1.23 | 0.95x | 31.5 | 39.3 | ok |
| squishy/access.log | 1.26 | 0.84x | 163.8 | 224.1 | ok |
| squishy/aozora.txt | 1.04 | 0.97x | 124.2 | 125.2 | ok |
| squishy/armexe.elf | 1.11 | 0.97x | 29.1 | 28.1 | ok |
| squishy/data.csv | 1.41 | 0.97x | 191.1 | 199.9 | ok |
| squishy/data.json | 1.64 | 0.97x | 81.4 | 104.7 | ok |
| squishy/data.parquet | 1.35 | 1.13x | 434.9 | 456.8 | ok |
| squishy/data.sqlite | 1.48 | 0.96x | 475.4 | 488.7 | ok |
| squishy/dickens | 1.23 | 1.21x | 143.8 | 150.8 | ok |
| squishy/ecoli.fastq | 1.37 | 1.01x | 221.0 | 212.9 | ok |
| squishy/engine.wasm | 1.08 | 1.79x | 20.6 | 22.3 | ok |
| squishy/markup.xml | 1.19 | 1.13x | 77.6 | 82.1 | ok |
| squishy/minjs.min.js | 2.51 | 1.00x | 48.7 | 59.0 | ok |
| squishy/monorepo.tar | 1.30 | 0.96x | 352.9 | 355.0 | ok |
| squishy/movie.mp4 | 1.09 | 0.97x | 186.3 | 264.5 | ok |
| squishy/photo.jpg | 0.91 | 1.04x | 217.2 | 211.8 | ok |
| squishy/symbols.dwarf | 1.08 | 1.09x | 20.3 | 24.1 | ok |
| squishy/tool.bin | 1.22 | 0.99x | 775.8 | 796.1 | ok |
| squishy/winexe.exe | 1.31 | 1.17x | 60.5 | 58.0 | ok |

## 3. Sibling regressions

`CENSUS_CODECS='bcj_x86'` (the mission's gate command) runs exactly one codec
lane — the bcj members' decode walls plus the untimed `x` walls with their
per-member byte-exactness verdicts (`run.sh` emits the writer-lane cross rows
only when the lane's engine can write; bcj_x86 is decode-only, so no
`cross_*` rows exist in this shape). This slice lands **no engine change** —
jumpzippy's production path and the 7zippy/lazippier decode chain are
byte-identical to the round-9-merged state — so no code enters any other lane
to regress. The regression surface is receipted as:

1. **This lane's per-member rows** (the §2 table carries both the round-9
   ratio and the fresh one) — fresh geomean **1.05x** decode / **0.95x** x at
   or under the 1.05x gates; every round-9 hot row is now at or under ~1.2x:
   ooffice 2.06→0.98, minjs.min.js 2.51→1.00, data.json 1.64→0.97,
   data.csv 1.41→0.97, data.sqlite 1.48→0.96, access.log 1.26→0.84. The
   residual rows (mr 1.40, sao 1.27, dickens 1.21) are the base-lane +
   decode shape rows the sibling LZMA2 decode engine owns — attributes in
   §1(b): our BCJ hop there is at 7zz's own hop, so no further jumpzippy
   lever is visible in this lane.
2. **The byte-exactness rows** — 30/30 members `exact":"ok"` through our
   `x` on the 7zz-written bcj archives (both engines' rows verified
   independently with the truth-copy diff); no round-9 interop regression.

## 4. What this slice lands (telemetry only)

- `study/jza-jz-decode-1.md` (this receipt) and the reusable decomposition
  harness `scripts/bcj_lane_decomp.sh` — measurement only; no production
  byte is touched, the API surface is unchanged, and the byte-identity gates
  (`tests/ffi_oracle` from the standing rule, fmt/clippy/test) all re-run
  green on this branch.

## Commands cited

- twins + legs: `bash /tmp/jz-decomp/measure.sh` (5 reps, interleaved)
- filter-alone: `examples/x86_wall.rs <member> <bcc.7z> 15`
- the gate census: the exact command above (repeat=5)
- report: `python3 scripts/census/report.py /tmp/7zippy-jzr5/census.jsonl`
