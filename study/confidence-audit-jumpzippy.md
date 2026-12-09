# Confidence audit — jumpzippy BCJ (x86 / arm / armt / ppc / ia64 / sparc)

_Receipt, 2026-12-08, branch `audit/confidence-jumpzippy`. Box: aarch64 Neoverse-V1,
4 cores (same box as the Phase 0–2 receipts; compare ratios, not µs). Grid run
21:12:58–21:16:01 under `/tmp/jz-fleet/bench.lock` (fleet bench-lock protocol),
`cargo bench --features ffi-anchor --bench section_grid`, default per-size reps
(41/21/11), rendered by `scripts/confidence_table.py /tmp/jz-grid-full.log`._

**Verdict: GO — no weaker row. Across the 144 grid cells (6 ISAs × 2 directions ×
4 sections × 3 sizes), jumpzippy's native in-place path is the fastest known
implementation on every row against every competitor from the standing-rule
inventory: `ours-under` on all 144 rows, 0 `tie-within-noise`, 0
`WE-ARE-SLOWER`. Worst-case competitor margins (the closest any competitor gets):

| competitor | worst margin for us | where |
|---|---:|---|
| 7-Zip 26.06 C (`C/Bra.c` + `C/Bra86.c`) | 0.94× | x86 dense enc 1 MiB (0.93–0.94× across dense, all sizes) |
| xz 5.6.4 simple filters | 0.62× | ia64 exe enc (0.59× dec; every other ISA ≤ 0.54×) |

Per-ISA worst cells: x86 0.94×/0.50× (C/xz), arm 0.43×/0.33×, armt 0.46×/0.35×,
ppc 0.38×/0.30×, ia64 0.87×/0.62×, sparc 0.54×/0.54×. Because no row reaches the
tie band (±2% — the bench's same-protocol legs reproduce across sizes to ≈ ±0.01),
there is no mechanism/lever section below: every lever the prior per-ISA receipts
named has landed, and the remaining gap rows are receipts of already-under margins,
not follow-ups.**

## 1. Competitor inventory (reconciled against the standing-rule receipt list)

| # | competitor | vendored | evidence |
|---|---|---|---|
| 1 | 7-Zip 26.06 C branch converters | ✅ `external/7zip` (`d3296e3`, depth 1 — stays) | the complete upstream converter registry is four TUs: `C/Bra.c` ("Branch converters for RISC code") instantiates `z7_BranchConv_{ARM,ARM64,ARMT,PPC,SPARC,IA64,RISCV}_?nc` (one `Z7_BRANCH_FUNCS_IMP` each, Enc+Dec), `C/Bra86.c` holds the stateful x86 pair `z7_BranchConvSt_X86_{Dec,Enc}`, and `C/BraIA64.c` is an empty TU ("the code was moved to Bra.c"). No `BraARC.c` or further variant exists (`C/` = `Bra.c`, `Bra.h`, `Bra86.c`, `BraIA64.c`). `CPP/7zip/Compress/BranchMisc.cpp` is a thin C++ wrapper (`BraFunc(data, size, _pc)`), no intrinsics |
| 2 | xz / liblzma 5.6 "simple filters" family | ✅ `external/xz` (submodule added this audit: `tukaani-project/xz` pinned `v5.6.4`, depth 1, `shallow=true`) | v5.6.4 is the **last 5.6.x release** (2025-01-23; NEWS 5.8.3+: "No new 5.2.x, 5.4.x, or 5.6.x releases will be made"). `src/liblzma/simple/` carries all six ISAs our crate ships (`x86/arm/armthumb/powerpc/sparc/ia64.c`) plus `arm64.c`/`riscv.c` (outside this crate's scope). The filter set has lived on this path since the 2007 git import; the IA-64 filter was never dropped or rewritten (upstream history: only const fixes a 2024 "optimize the loop conditions" touch). Filter IDs `0x04..0x0B` in `api/lzma/bcj.h` — the IA-64 (0x06) filter is present in every release line |
| 3 | Intel ISA-L-style BCJ SIMD variants | ❌ **none exists** | ISA-L itself has no BCJ (its compression component is igzip/deflate; erasure coding + CRC + SHA fill the rest). Checked and ruled out by direct tree inspection: `mcmilk/7-Zip-zstd` (the fork's own additions are zstd/brotli/lizard/lz4/Fast-LZMA2 codecs + crypto; the BCJ codecs listed by `7z i` are mainline's), Lizard ("high compression/decompression speed is achieved without any SSE and AVX extensions"), BSC/libbsc, LZAV ("portable, cross-platform, scalar"), LZHAM ("doesn't include any sort of preprocessing … that's up to you"), zstd and brotli trees (no preprocessor layer). **The strongest inverse evidence:** both mainline ecosystems actively *suppress* auto-vectorization on these loops — 7-Zip marks every converter `Z7_ATTRIB_NO_VECTOR` (`C/Bra.c`, `C/Bra86.c`), and xz's `arm64.c` carries `#pragma clang loop vectorize(disable)` with the comment that Clang 14's default `-O2` auto-vectorization *doubled size and cost 40 %*. No vectorized BCJ competitor surfaced in any inspectable primary tree; the BCJ set is bespoke scalar C |
| 4 | 7zz arm64 asm decode path | n/a — not a BCJ converter | `Asm/arm64/LzmaDecOpt.S` (+ `Asm/x86/LzmaDecOpt.asm`) is an asm port of **`LzmaDec_DecodeReal_3()` only** — the LZMA range-decoder inner loop ("Branch macros" there are range-coder probability updates, not BCJ). The entire `Asm/` tree contains no branch-converter assembly (`arm64/` = `7zAsm.S` + `LzmaDecOpt.S` only; `C/7zip_gcc_c.mak:332,337` builds exactly those). BCJ always rides the 7zz decode path as the separately-compiled C transform applied after LzmaDec output (`BranchMisc.cpp: _pc += processed`), so no per-section BCJ wall can hide in that asm. The end-to-end "BCJ lane riding the asm decoder" question was answered by the standing receipt `study/census-lanes.md`: NO-GO from jumpzippy — the lane is bounded by the LZMA2 decode band (1.376–1.383×; census v24 band 1.080×), and with all six transforms native plus the umbrella hop lever (7zippy#87), the BCJ lanes sit *below* the LZMA2-only band |
| 5 | BCJ2 (encode+decode) | n/a — out of this crate's surface | `jumpzippy` ships the six per-ISA pre-filter families (`src/lib.rs`); the 4-stream BCJ2 coder is umbrella/lzma-rust2 territory and no `bcj2` symbol exists anywhere in this crate (`grep -rli bcj2 src/ study/ docs/` = ∅). No competitor leg required here |

LZMA SDK cross-check: 7-zip.org's SDK (26.06, 2026-11-06) is "subset of source code
of 7-Zip"; its last filter additions were ARM64 (23.01) and RISC-V (24.05) — no
further variants. Nothing else in the inventory list qualifies (brotli/puffin:
none, confirmed; the SIMD section below is the closing note for "ISA-L-style").

## 2. The xz leg — vendor, build, matched settings, byte identity

**Vendor.** `git submodule add --depth 1 … external/xz`, pinned to tag `v5.6.4`
(the series-final release the objective names; the 5.7/5.8 line changed the x86
filter later — see the pin note below).

**Build** (`build.rs::build_xz`, behind the same `ffi-anchor` feature): one TU,
`benches/ffi/xz_shim.c`, includes the six `src/liblzma/simple/*.c` files directly
(upstream keeps each converter `static` behind `simple_coder.c`, so including them
is how the bare conversion loop is reachable — the same single-converter,
whole-stream-protocol the 7-Zip anchor runs). `-O2` like both upstreams and the
7-Zip anchor, with `HAVE_STDBOOL_H/HAVE_STDINT_H/HAVE_INTTYPES_H/HAVE__BOOL=1,
SIZEOF_SIZE_T=8` standing in for the generated `config.h`. Bench/test only: the
library never links it, and `cc` remains an optional dependency of the
`ffi-anchor` feature.

**Matched settings.** One call over the whole section with the fresh state
`lzma_simple_coder_init` hands the first buffer (`prev_mask = 0,
prev_pos = (u32)(-5)` for x86), `now_pos` = the same `pc` the other legs receive,
`is_encoder` selecting the direction. xz's production path pays strictly more per
byte than this leg: `simple_coder.c` additionally copies `in→out` and queues
carryover between calls, and each `*_code` leaves the same unprocessed tail
(`< granularity`: 1 byte x86, 2 armt, 4 arm/ppc/sparc, 16 ia64) that 7-Zip and
jumpzippy leave. Legs are interleaved rep-by-rep over the same scratch-refresh
protocol, medians over 5 seeds of per-seed medians.

**Byte identity across all four oracle families** (the gate the objective
demands) — `tests/ffi_oracle.rs` now checks jumpzippy ⇄ C ⇄ *xz* ⇄
`<isa>::reference` for all six ISAs, in both directions: every length 0..96 ×
4 shapes × 6 seeds × 7 `pc`s (incl. the 2³² wrap), random-byte sweeps,
1 MiB fixed sectors per shape, and every census member under `JUMPZIPPY_CORPUS`.
**All pass on this branch: xz 5.6.4 is byte-identical to jumpzippy — and to the
7-Zip C anchor — on every aligned `pc`, on every sweep, in both directions**
(5/5 oracle tests + the 22 s corpus sweep). This closes the compatibility
question from the inventory angle too: the xz file-format spec (§5.3.2, not §6.1)
defines the same filter semantics and reserves the .7z filter-ID ranges "to ease
.7z compatibility", NEWS 5.4.0 states the cross-implementation intent ("will be
supported by … LZMA SDK, and 7-Zip"), and the xz converters are co-authored with
Pavlov on the same mask algorithms — but the hard byte-level receipt is this
test's, not any sentence in the docs. Same aligned-`pc`-only surface as the C
oracle: XZ folds `pc` at byte granularity (the historical split documented in
`study/ffi-anchor.md` § "Byte identity"); both container formats require an
aligned start offset (7z writes 0), and jumpzippy keeps the byte-granularity fold
for unaligned `pc`, `reference`-checked on every `pc`.

**Pin note.** xz master (5.8.x) later revised `simple/x86.c` (GHSA-6237-3fq8-r2hg:
a >4 GiB single-call buffer bug, "the new code is both simpler and faster",
landing 2026-12-03 in 5.8.5) and added raw `lzma_bcj_*` twin APIs in 5.7.x. The
audit pins the series the objective names; the revision is a candidate follow-up
leg if a 5.8-series audit is wanted — the 5.6.4-vs-jumpzippy tables here are
byte-identity-gated as pinned.

## 3. Grid — ours vs each competitor, per section, decode and encode

Per-row verdict across both competitor legs: `ours-under` ≤ 1.00 ≤
`tie-within-noise` (±2%; no row needed it — same-protocol legs reproduce across
sizes to ≈ ±0.01) ≤ `WE-ARE-SLOWER`. `native` = jumpzippy in-place (the
production-shaped wall; `api` alloc+copy cells in the raw bench are an order
_not_ compared here — 16 MiB API cells ride the allocator, e.g. x86 enc 16 MiB
6–10 ms, and never gate the verdict, exactly as in the prior receipts).

### x86

| dir | section | size | 7-Zip C µs | xz µs | native µs | ours/C | ours/xz | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---|
| dec | exe | 1 MiB | 1014 | 1478 | 316 | 0.31x | 0.21x | ours-under ✅ |
| dec | exe | 4 MiB | 4050 | 5879 | 1265 | 0.31x | 0.22x | ours-under ✅ |
| dec | exe | 16 MiB | 16156 | 23453 | 5152 | 0.32x | 0.22x | ours-under ✅ |
| dec | text | 1 MiB | 252 | 815 | 41 | 0.16x | 0.05x | ours-under ✅ |
| dec | text | 4 MiB | 1042 | 3255 | 187 | 0.18x | 0.06x | ours-under ✅ |
| dec | text | 16 MiB | 4259 | 13002 | 753 | 0.18x | 0.06x | ours-under ✅ |
| dec | scan | 1 MiB | 254 | 815 | 41 | 0.16x | 0.05x | ours-under ✅ |
| dec | scan | 4 MiB | 1045 | 3256 | 187 | 0.18x | 0.06x | ours-under ✅ |
| dec | scan | 16 MiB | 4230 | 12999 | 745 | 0.18x | 0.06x | ours-under ✅ |
| dec | dense | 1 MiB | 526 | 968 | 473 | 0.90x | 0.49x | ours-under ✅ |
| dec | dense | 4 MiB | 2105 | 3879 | 1894 | 0.90x | 0.49x | ours-under ✅ |
| dec | dense | 16 MiB | 8420 | 15523 | 7831 | 0.93x | 0.50x | ours-under ✅ |
| enc | exe | 1 MiB | 972 | 1469 | 313 | 0.32x | 0.21x | ours-under ✅ |
| enc | exe | 4 MiB | 3885 | 5865 | 1257 | 0.32x | 0.21x | ours-under ✅ |
| enc | exe | 16 MiB | 15539 | 23471 | 5020 | 0.32x | 0.21x | ours-under ✅ |
| enc | text | 1 MiB | 253 | 815 | 42 | 0.17x | 0.05x | ours-under ✅ |
| enc | text | 4 MiB | 1058 | 3255 | 187 | 0.18x | 0.06x | ours-under ✅ |
| enc | text | 16 MiB | 4292 | 13007 | 746 | 0.17x | 0.06x | ours-under ✅ |
| enc | scan | 1 MiB | 252 | 815 | 42 | 0.17x | 0.05x | ours-under ✅ |
| enc | scan | 4 MiB | 1050 | 3253 | 185 | 0.18x | 0.06x | ours-under ✅ |
| enc | scan | 16 MiB | 4289 | 13004 | 743 | 0.17x | 0.06x | ours-under ✅ |
| enc | dense | 1 MiB | 503 | 968 | 471 | 0.94x | 0.49x | ours-under ✅ |
| enc | dense | 4 MiB | 2007 | 3881 | 1879 | 0.94x | 0.48x | ours-under ✅ |
| enc | dense | 16 MiB | 8037 | 15510 | 7514 | 0.93x | 0.48x | ours-under ✅ |

### arm

| dir | section | size | 7-Zip C µs | xz µs | native µs | ours/C | ours/xz | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---|
| dec | exe | 1 MiB | 274 | 364 | 94 | 0.34x | 0.26x | ours-under ✅ |
| dec | exe | 4 MiB | 1109 | 1459 | 482 | 0.43x | 0.33x | ours-under ✅ |
| dec | exe | 16 MiB | 4486 | 5827 | 1927 | 0.43x | 0.33x | ours-under ✅ |
| dec | text | 1 MiB | 101 | 202 | 38 | 0.37x | 0.19x | ours-under ✅ |
| dec | text | 4 MiB | 414 | 817 | 167 | 0.40x | 0.20x | ours-under ✅ |
| dec | text | 16 MiB | 1641 | 3260 | 697 | 0.42x | 0.21x | ours-under ✅ |
| dec | scan | 1 MiB | 101 | 202 | 39 | 0.39x | 0.19x | ours-under ✅ |
| dec | scan | 4 MiB | 414 | 818 | 169 | 0.41x | 0.21x | ours-under ✅ |
| dec | scan | 16 MiB | 1641 | 3261 | 692 | 0.42x | 0.21x | ours-under ✅ |
| dec | dense | 1 MiB | 256 | 464 | 98 | 0.38x | 0.21x | ours-under ✅ |
| dec | dense | 4 MiB | 1035 | 1849 | 399 | 0.39x | 0.22x | ours-under ✅ |
| dec | dense | 16 MiB | 4126 | 7393 | 1584 | 0.38x | 0.21x | ours-under ✅ |
| enc | exe | 1 MiB | 270 | 365 | 88 | 0.33x | 0.24x | ours-under ✅ |
| enc | exe | 4 MiB | 1090 | 1457 | 437 | 0.40x | 0.30x | ours-under ✅ |
| enc | exe | 16 MiB | 4379 | 5837 | 1755 | 0.40x | 0.30x | ours-under ✅ |
| enc | text | 1 MiB | 113 | 202 | 43 | 0.38x | 0.21x | ours-under ✅ |
| enc | text | 4 MiB | 463 | 817 | 172 | 0.37x | 0.21x | ours-under ✅ |
| enc | text | 16 MiB | 1830 | 3263 | 703 | 0.38x | 0.22x | ours-under ✅ |
| enc | scan | 1 MiB | 113 | 202 | 37 | 0.33x | 0.18x | ours-under ✅ |
| enc | scan | 4 MiB | 461 | 817 | 169 | 0.37x | 0.21x | ours-under ✅ |
| enc | scan | 16 MiB | 1830 | 3262 | 710 | 0.39x | 0.22x | ours-under ✅ |
| enc | dense | 1 MiB | 258 | 465 | 89 | 0.34x | 0.19x | ours-under ✅ |
| enc | dense | 4 MiB | 1039 | 1849 | 358 | 0.34x | 0.19x | ours-under ✅ |
| enc | dense | 16 MiB | 4152 | 7400 | 1429 | 0.34x | 0.19x | ours-under ✅ |

### armt (ARM-Thumb)

| dir | section | size | 7-Zip C µs | xz µs | native µs | ours/C | ours/xz | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---|
| dec | exe | 1 MiB | 627 | 1053 | 274 | 0.44x | 0.26x | ours-under ✅ |
| dec | exe | 4 MiB | 2530 | 4228 | 1156 | 0.46x | 0.27x | ours-under ✅ |
| dec | exe | 16 MiB | 10083 | 16951 | 4620 | 0.46x | 0.27x | ours-under ✅ |
| dec | text | 1 MiB | 274 | 430 | 53 | 0.19x | 0.12x | ours-under ✅ |
| dec | text | 4 MiB | 1108 | 1715 | 224 | 0.20x | 0.13x | ours-under ✅ |
| dec | text | 16 MiB | 4429 | 6854 | 904 | 0.20x | 0.13x | ours-under ✅ |
| dec | scan | 1 MiB | 274 | 430 | 55 | 0.20x | 0.13x | ours-under ✅ |
| dec | scan | 4 MiB | 1108 | 1715 | 223 | 0.20x | 0.13x | ours-under ✅ |
| dec | scan | 16 MiB | 4425 | 6858 | 901 | 0.20x | 0.13x | ours-under ✅ |
| dec | dense | 1 MiB | 593 | 795 | 273 | 0.46x | 0.34x | ours-under ✅ |
| dec | dense | 4 MiB | 2372 | 3178 | 1101 | 0.46x | 0.35x | ours-under ✅ |
| dec | dense | 16 MiB | 9471 | 12704 | 4396 | 0.46x | 0.35x | ours-under ✅ |
| enc | exe | 1 MiB | 627 | 1055 | 273 | 0.44x | 0.26x | ours-under ✅ |
| enc | exe | 4 MiB | 2505 | 4245 | 1160 | 0.46x | 0.27x | ours-under ✅ |
| enc | exe | 16 MiB | 10023 | 16983 | 4613 | 0.46x | 0.27x | ours-under ✅ |
| enc | text | 1 MiB | 274 | 431 | 56 | 0.20x | 0.13x | ours-under ✅ |
| enc | text | 4 MiB | 1108 | 1717 | 225 | 0.20x | 0.13x | ours-under ✅ |
| enc | text | 16 MiB | 4437 | 6861 | 912 | 0.21x | 0.13x | ours-under ✅ |
| enc | scan | 1 MiB | 274 | 431 | 54 | 0.20x | 0.13x | ours-under ✅ |
| enc | scan | 4 MiB | 1108 | 1716 | 229 | 0.21x | 0.13x | ours-under ✅ |
| enc | scan | 16 MiB | 4430 | 6848 | 915 | 0.21x | 0.13x | ours-under ✅ |
| enc | dense | 1 MiB | 593 | 795 | 275 | 0.46x | 0.35x | ours-under ✅ |
| enc | dense | 4 MiB | 2372 | 3180 | 1102 | 0.46x | 0.35x | ours-under ✅ |
| enc | dense | 16 MiB | 9485 | 12710 | 4396 | 0.46x | 0.35x | ours-under ✅ |

### ppc

| dir | section | size | 7-Zip C µs | xz µs | native µs | ours/C | ours/xz | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---|
| dec | exe | 1 MiB | 483 | 787 | 138 | 0.29x | 0.18x | ours-under ✅ |
| dec | exe | 4 MiB | 1923 | 3167 | 565 | 0.29x | 0.18x | ours-under ✅ |
| dec | exe | 16 MiB | 7703 | 12654 | 2243 | 0.29x | 0.18x | ours-under ✅ |
| dec | text | 1 MiB | 259 | 152 | 39 | 0.15x | 0.26x | ours-under ✅ |
| dec | text | 4 MiB | 1047 | 615 | 177 | 0.17x | 0.29x | ours-under ✅ |
| dec | text | 16 MiB | 4207 | 2448 | 735 | 0.17x | 0.30x | ours-under ✅ |
| dec | scan | 1 MiB | 256 | 425 | 39 | 0.15x | 0.09x | ours-under ✅ |
| dec | scan | 4 MiB | 1049 | 1693 | 180 | 0.17x | 0.11x | ours-under ✅ |
| dec | scan | 16 MiB | 4234 | 7024 | 743 | 0.18x | 0.11x | ours-under ✅ |
| dec | dense | 1 MiB | 320 | 593 | 121 | 0.38x | 0.20x | ours-under ✅ |
| dec | dense | 4 MiB | 1279 | 2366 | 487 | 0.38x | 0.21x | ours-under ✅ |
| dec | dense | 16 MiB | 5096 | 9455 | 1950 | 0.38x | 0.21x | ours-under ✅ |
| enc | exe | 1 MiB | 486 | 789 | 125 | 0.26x | 0.16x | ours-under ✅ |
| enc | exe | 4 MiB | 1973 | 3169 | 546 | 0.28x | 0.17x | ours-under ✅ |
| enc | exe | 16 MiB | 8040 | 12410 | 2181 | 0.27x | 0.18x | ours-under ✅ |
| enc | text | 1 MiB | 273 | 152 | 43 | 0.16x | 0.28x | ours-under ✅ |
| enc | text | 4 MiB | 1075 | 614 | 181 | 0.17x | 0.29x | ours-under ✅ |
| enc | text | 16 MiB | 4307 | 2452 | 737 | 0.17x | 0.30x | ours-under ✅ |
| enc | scan | 1 MiB | 275 | 429 | 39 | 0.14x | 0.09x | ours-under ✅ |
| enc | scan | 4 MiB | 1082 | 1703 | 181 | 0.17x | 0.11x | ours-under ✅ |
| enc | scan | 16 MiB | 4282 | 6188 | 740 | 0.17x | 0.12x | ours-under ✅ |
| enc | dense | 1 MiB | 331 | 594 | 116 | 0.35x | 0.20x | ours-under ✅ |
| enc | dense | 4 MiB | 1311 | 2366 | 471 | 0.36x | 0.20x | ours-under ✅ |
| enc | dense | 16 MiB | 5203 | 9457 | 1859 | 0.36x | 0.20x | ours-under ✅ |

### ia64

| dir | section | size | 7-Zip C µs | xz µs | native µs | ours/C | ours/xz | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---|
| dec | exe | 1 MiB | 372 | 524 | 304 | 0.82x | 0.58x | ours-under ✅ |
| dec | exe | 4 MiB | 1502 | 2113 | 1256 | 0.84x | 0.59x | ours-under ✅ |
| dec | exe | 16 MiB | 6017 | 8411 | 4976 | 0.83x | 0.59x | ours-under ✅ |
| dec | text | 1 MiB | 213 | 329 | 146 | 0.68x | 0.44x | ours-under ✅ |
| dec | text | 4 MiB | 887 | 1334 | 605 | 0.68x | 0.45x | ours-under ✅ |
| dec | text | 16 MiB | 3525 | 5335 | 2422 | 0.69x | 0.45x | ours-under ✅ |
| dec | scan | 1 MiB | 51 | 131 | 31 | 0.61x | 0.24x | ours-under ✅ |
| dec | scan | 4 MiB | 215 | 535 | 161 | 0.75x | 0.30x | ours-under ✅ |
| dec | scan | 16 MiB | 878 | 2122 | 679 | 0.77x | 0.32x | ours-under ✅ |
| dec | dense | 1 MiB | 589 | 1241 | 501 | 0.85x | 0.40x | ours-under ✅ |
| dec | dense | 4 MiB | 2357 | 4971 | 1996 | 0.85x | 0.40x | ours-under ✅ |
| dec | dense | 16 MiB | 9432 | 19807 | 7974 | 0.85x | 0.40x | ours-under ✅ |
| enc | exe | 1 MiB | 372 | 524 | 318 | 0.86x | 0.61x | ours-under ✅ |
| enc | exe | 4 MiB | 1498 | 2110 | 1307 | 0.87x | 0.62x | ours-under ✅ |
| enc | exe | 16 MiB | 6005 | 8416 | 5221 | 0.87x | 0.62x | ours-under ✅ |
| enc | text | 1 MiB | 214 | 330 | 164 | 0.76x | 0.50x | ours-under ✅ |
| enc | text | 4 MiB | 883 | 1334 | 680 | 0.77x | 0.51x | ours-under ✅ |
| enc | text | 16 MiB | 3517 | 5335 | 2709 | 0.77x | 0.51x | ours-under ✅ |
| enc | scan | 1 MiB | 51 | 131 | 36 | 0.70x | 0.27x | ours-under ✅ |
| enc | scan | 4 MiB | 217 | 535 | 169 | 0.78x | 0.32x | ours-under ✅ |
| enc | scan | 16 MiB | 873 | 2119 | 707 | 0.81x | 0.33x | ours-under ✅ |
| enc | dense | 1 MiB | 584 | 1242 | 501 | 0.86x | 0.40x | ours-under ✅ |
| enc | dense | 4 MiB | 2357 | 4963 | 1999 | 0.85x | 0.40x | ours-under ✅ |
| enc | dense | 16 MiB | 9440 | 19830 | 7980 | 0.85x | 0.40x | ours-under ✅ |

### sparc

| dir | section | size | 7-Zip C µs | xz µs | native µs | ours/C | ours/xz | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---|
| dec | exe | 1 MiB | 530 | 372 | 188 | 0.36x | 0.51x | ours-under ✅ |
| dec | exe | 4 MiB | 2139 | 1484 | 802 | 0.37x | 0.54x | ours-under ✅ |
| dec | exe | 16 MiB | 8542 | 5904 | 3190 | 0.37x | 0.54x | ours-under ✅ |
| dec | text | 1 MiB | 223 | 151 | 72 | 0.32x | 0.48x | ours-under ✅ |
| dec | text | 4 MiB | 905 | 615 | 292 | 0.32x | 0.47x | ours-under ✅ |
| dec | text | 16 MiB | 3654 | 2448 | 1170 | 0.32x | 0.48x | ours-under ✅ |
| dec | scan | 1 MiB | 227 | 152 | 73 | 0.32x | 0.48x | ours-under ✅ |
| dec | scan | 4 MiB | 915 | 614 | 293 | 0.32x | 0.48x | ours-under ✅ |
| dec | scan | 16 MiB | 3695 | 2478 | 1184 | 0.32x | 0.48x | ours-under ✅ |
| dec | dense | 1 MiB | 345 | 1412 | 182 | 0.53x | 0.13x | ours-under ✅ |
| dec | dense | 4 MiB | 1378 | 5722 | 735 | 0.53x | 0.13x | ours-under ✅ |
| dec | dense | 16 MiB | 5763 | 28358 | 3099 | 0.54x | 0.11x | ours-under ✅ |
| enc | exe | 1 MiB | 402 | 375 | 191 | 0.48x | 0.51x | ours-under ✅ |
| enc | exe | 4 MiB | 1615 | 1479 | 805 | 0.50x | 0.54x | ours-under ✅ |
| enc | exe | 16 MiB | 6666 | 6460 | 3440 | 0.52x | 0.53x | ours-under ✅ |
| enc | text | 1 MiB | 228 | 152 | 75 | 0.33x | 0.49x | ours-under ✅ |
| enc | text | 4 MiB | 923 | 616 | 296 | 0.32x | 0.48x | ours-under ✅ |
| enc | text | 16 MiB | 3839 | 2467 | 1184 | 0.31x | 0.48x | ours-under ✅ |
| enc | scan | 1 MiB | 228 | 151 | 73 | 0.32x | 0.48x | ours-under ✅ |
| enc | scan | 4 MiB | 917 | 617 | 294 | 0.32x | 0.47x | ours-under ✅ |
| enc | scan | 16 MiB | 3665 | 2456 | 1175 | 0.32x | 0.48x | ours-under ✅ |
| enc | dense | 1 MiB | 344 | 1399 | 183 | 0.53x | 0.13x | ours-under ✅ |
| enc | dense | 4 MiB | 1388 | 5694 | 745 | 0.54x | 0.13x | ours-under ✅ |
| enc | dense | 16 MiB | 5530 | 22510 | 2947 | 0.53x | 0.13x | ours-under ✅ |

### Reading the grid

- **No slower row, no tie row.** The two competitors split the "who's second"
  role in content-shaped ways that reinforce the verdict. xz is uniformly
  slower than the 7-Zip C anchor on x86 / arm / armt / ia64 rows (1.3–3.2× of C
  everywhere). It beats the C anchor only where almost nothing converts: ppc
  text rows (0.56–0.59× of C) and sparc text/scan + exe-decode rows
  (0.64–0.70× of C) — their lean straight-line scan wins where the C's
  per-word branch chains mispredict — and on those same ISAs xz is up to 4.9×
  slower than C the moment a dense convert section runs. Measured against
  whichever competitor is **stronger on the row**, the closest any competitor
  ever gets across all 144 rows is **0.94×** of us (7-Zip C, x86 dense enc,
  1 MiB); per-ISA closest margins: x86 0.94×, arm 0.43×, armt 0.46×, ppc 0.38×,
  ia64 0.87× (C is the strong competitor on ia64 rows), sparc 0.54× (xz).
- The prior receipts' mechanisms carry over unchanged (x86 `study/x86.md`,
  arm `study/arm.md`, armt `study/armt.md`, ppc `study/ppc.md`,
  ia64 `study/ia64.md`, sparc `study/sparc.md`, anchor + methodology
  `study/ffi-anchor.md`): the remaining near-C cells (x86 dense 0.90–0.94×,
  ia64 0.61–0.87×) are the documented post-levers state, all levers landed,
  byte-identity gates green.
- Bench provenance: single run on this box (4-core Neoverse-V1), one lock hold,
  in-place legs only on the timer; the exact printed bench log (with the api and
  reference columns this receipt drops) is reproducible via
  `cargo bench --features ffi-anchor --bench section_grid` and rendered by
  `scripts/confidence_table.py`.

## Gates (this branch)

| gate | result |
|---|---:|
| `cargo test` (unit + bench compile + doc-tests) | ✅ |
| `cargo test --release --features ffi-anchor --test ffi_oracle` (C ⇄ xz ⇄ ours ⇄ reference, both directions, aligned pcs) | ✅ 5/5 |
| `JUMPZIPPY_CORPUS=/tmp/bzgate` corpus sweep (12 silesia + 16 squishy members, all six ISAs, both directions) | ✅ (22 s) |
| `cargo clippy --all-targets -- -D warnings` | ✅ |
| byte-identity of the production path | ✅ — the production path is untouched by this audit (vendor + bench/test + build feature only; public API surface unchanged), and the oracle gates above additionally verify ours ⇄ competitors' outputs byte-for-byte on every aligned `pc` |
