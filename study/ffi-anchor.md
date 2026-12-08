# FFI anchor — the per-section floor (Phase 0)

_Receipt, 2026-12-07, branch `perf/native-transforms`._

**Oracle:** 7-Zip 26.06 C (`external/7zip`, git submodule at `d3296e3`,
`git submodule update --init --depth 1 external/7zip`). `build.rs` compiles
only the branch converters, `C/{Bra.c,Bra86.c,BraIA64.c,Delta.c}`, with
`-O2` (what upstream's `CPP/7zip/7zip_gcc.mak` uses) under `--features ffi-anchor`.
The FFI declarations live in `benches/ffi/mod.rs`. The benches and
`tests/ffi_oracle.rs` are the only code that calls them. The library
never links the C on its production path, and without the feature `cc` isn't
even a build dependency.

> The brief named `Arm.c/Armt.c/PPC.c/IA64.c/SPARC.c`. Those files do not exist
> in 7-Zip 26.x: Igor Pavlov merged every RISC converter (ARM, ARMT, PPC,
> SPARC, IA64, ARM64, RISCV) into `Bra.c` as `z7_BranchConv_<ISA>_{Enc,Dec}`,
> and `BraIA64.c` is now an empty TU ("the code was moved to Bra.c"). x86 is
> `z7_BranchConvSt_X86_{Enc,Dec}` in `Bra86.c`.

**Box:** aarch64 Neoverse-V1, 4 cores, rustc 1.100.1, gcc 13.3.0. Numbers are
for this box only. Compare ratios across boxes, not absolute µs.

## Byte identity (C oracle ⇄ jumpzippy ⇄ Phase 1)

`cargo test --release --features ffi-anchor --test ffi_oracle` checks encode and decode for
all six ISAs: every length 0..96 × 4 shapes × 6 seeds × 7 PCs (including the 2^32
wrap), random bytes at block-edge lengths, 1 MiB fixed sectors per shape, and
(`JUMPZIPPY_CORPUS=…`) every squishy + silesia member. All of these pass at the
Phase 0 commit: **every current transform equals the 7-Zip C output on every
aligned `pc`.**

On an **unaligned** `pc` the RISC converters differ. 7-Zip folds `pc` in
at instruction granularity (ARM: `v ± ((pc+i+8) >> 2)`), while XZ /
lzma-rust2 fold it in at byte granularity (`((v<<2) ± (pc+i+8)) >> 2`). The
decode results differ, and the Phase 1 backend isn't even round-trip there.
Both container formats require an aligned start offset (7z always writes 0),
so the oracle test checks C identity on aligned `pc` only. jumpzippy keeps
its Phase 1 output for unaligned `pc`, so callers see no behaviour change, and
each native ISA is checked against its `reference` on every `pc`.

## Sections

`benches/ffi/shapes.rs` generates fixed sectors that isolate each logical section of a
branch converter. `tests/ffi_oracle.rs::shapes_isolate_sections` checks against the C
that each one does what it claims:

| section | what it isolates |
|---|---|
| `scan` | instruction-shaped, **zero** convertible sites, so only the opcode scan runs (C encode is the identity) |
| `dense` | every slot is a site, so only the convert/rewrite runs |
| `exe` | ISA-shaped stream with about 1 site in 10 slots, the realistic mix |
| `text` | ASCII prose and markup, what BCJ lanes see on non-code members |

## Table A (final) — criterion, all six native (2026-12-08)

The same bench after every transform went native. **Every cell is at or under the C:
0.15–0.91× (the worst is IA-64 enc/exe/1 MiB at 0.91×).** The per-section grids
(scan/dense too) are in `study/{x86,arm,armt,ppc,ia64,sparc}.md`, and the umbrella and
census lanes in `study/census-lanes.md`.

| isa | dir | shape | size | C ms | rust in-place ms | rust API ms | rust/C |
|---|---|---|---:|---:|---:|---:|---:|
| x86 | dec | exe | 1MiB | 5.07 | 1.58 | 3.41 | 0.31x |
| x86 | dec | exe | 4MiB | 20.30 | 6.33 | 12.84 | 0.31x |
| x86 | dec | exe | 16MiB | 81.01 | 25.86 | 46.97 | 0.32x |
| x86 | dec | text | 1MiB | 1.29 | 0.21 | 1.95 | 0.16x |
| x86 | dec | text | 4MiB | 5.21 | 0.94 | 7.50 | 0.18x |
| x86 | dec | text | 16MiB | 21.17 | 3.87 | 26.10 | 0.18x |
| x86 | enc | exe | 1MiB | 4.85 | 1.56 | 3.30 | 0.32x |
| x86 | enc | exe | 4MiB | 19.41 | 6.27 | 13.21 | 0.32x |
| x86 | enc | exe | 16MiB | 77.56 | 25.11 | 52.21 | 0.32x |
| x86 | enc | text | 1MiB | 1.29 | 0.20 | 1.93 | 0.16x |
| x86 | enc | text | 4MiB | 5.24 | 0.93 | 7.79 | 0.18x |
| x86 | enc | text | 16MiB | 21.37 | 3.86 | 31.92 | 0.18x |
| arm | dec | exe | 1MiB | 1.37 | 0.60 | 2.35 | 0.44x |
| arm | dec | exe | 4MiB | 5.50 | 2.46 | 9.33 | 0.45x |
| arm | dec | exe | 16MiB | 22.40 | 9.64 | 31.61 | 0.43x |
| arm | dec | text | 1MiB | 0.52 | 0.19 | 1.93 | 0.36x |
| arm | dec | text | 4MiB | 2.06 | 0.89 | 7.53 | 0.43x |
| arm | dec | text | 16MiB | 8.17 | 3.70 | 26.61 | 0.45x |
| arm | enc | exe | 1MiB | 1.37 | 0.55 | 2.20 | 0.40x |
| arm | enc | exe | 4MiB | 5.50 | 2.19 | 9.11 | 0.40x |
| arm | enc | exe | 16MiB | 22.09 | 8.70 | 35.06 | 0.39x |
| arm | enc | text | 1MiB | 0.57 | 0.19 | 2.00 | 0.33x |
| arm | enc | text | 4MiB | 2.28 | 0.89 | 7.81 | 0.39x |
| arm | enc | text | 16MiB | 9.13 | 3.74 | 29.40 | 0.41x |
| armt | dec | exe | 1MiB | 3.11 | 1.45 | 3.17 | 0.46x |
| armt | dec | exe | 4MiB | 12.44 | 5.80 | 12.49 | 0.47x |
| armt | dec | exe | 16MiB | 49.89 | 23.17 | 44.63 | 0.46x |
| armt | dec | text | 1MiB | 1.38 | 0.27 | 1.96 | 0.20x |
| armt | dec | text | 4MiB | 5.52 | 1.15 | 7.87 | 0.21x |
| armt | dec | text | 16MiB | 22.05 | 4.57 | 28.74 | 0.21x |
| armt | enc | exe | 1MiB | 3.12 | 1.43 | 3.10 | 0.46x |
| armt | enc | exe | 4MiB | 12.45 | 5.73 | 12.83 | 0.46x |
| armt | enc | exe | 16MiB | 49.99 | 22.86 | 48.76 | 0.46x |
| armt | enc | text | 1MiB | 1.39 | 0.27 | 2.03 | 0.20x |
| armt | enc | text | 4MiB | 5.53 | 1.15 | 8.04 | 0.21x |
| armt | enc | text | 16MiB | 22.04 | 4.62 | 31.96 | 0.21x |
| ppc | dec | exe | 1MiB | 2.07 | 0.68 | 2.37 | 0.33x |
| ppc | dec | exe | 4MiB | 8.25 | 2.80 | 9.40 | 0.34x |
| ppc | dec | exe | 16MiB | 32.98 | 11.23 | 32.82 | 0.34x |
| ppc | dec | text | 1MiB | 1.31 | 0.20 | 1.97 | 0.15x |
| ppc | dec | text | 4MiB | 5.28 | 0.93 | 7.45 | 0.18x |
| ppc | dec | text | 16MiB | 21.04 | 3.76 | 30.32 | 0.18x |
| ppc | enc | exe | 1MiB | 1.96 | 0.66 | 2.43 | 0.34x |
| ppc | enc | exe | 4MiB | 7.75 | 2.72 | 9.84 | 0.35x |
| ppc | enc | exe | 16MiB | 30.80 | 10.82 | 36.60 | 0.35x |
| ppc | enc | text | 1MiB | 1.35 | 0.20 | 1.96 | 0.15x |
| ppc | enc | text | 4MiB | 5.38 | 0.92 | 7.97 | 0.17x |
| ppc | enc | text | 16MiB | 21.53 | 3.82 | 29.07 | 0.18x |
| ia64 | dec | exe | 1MiB | 1.84 | 1.55 | 3.11 | 0.84x |
| ia64 | dec | exe | 4MiB | 7.42 | 6.21 | 12.74 | 0.84x |
| ia64 | dec | exe | 16MiB | 29.82 | 25.02 | 46.54 | 0.84x |
| ia64 | dec | text | 1MiB | 1.09 | 0.74 | 2.41 | 0.68x |
| ia64 | dec | text | 4MiB | 4.37 | 3.03 | 9.62 | 0.69x |
| ia64 | dec | text | 16MiB | 17.54 | 12.17 | 38.31 | 0.69x |
| ia64 | enc | exe | 1MiB | 1.85 | 1.68 | 3.39 | 0.91x |
| ia64 | enc | exe | 4MiB | 7.40 | 6.66 | 13.99 | 0.90x |
| ia64 | enc | exe | 16MiB | 29.76 | 26.80 | 52.69 | 0.90x |
| ia64 | enc | text | 1MiB | 1.08 | 0.82 | 2.49 | 0.76x |
| ia64 | enc | text | 4MiB | 4.36 | 3.36 | 10.29 | 0.77x |
| ia64 | enc | text | 16MiB | 17.53 | 13.54 | 40.51 | 0.77x |
| sparc | dec | exe | 1MiB | 2.01 | 1.01 | 2.71 | 0.50x |
| sparc | dec | exe | 4MiB | 7.99 | 4.03 | 10.61 | 0.50x |
| sparc | dec | exe | 16MiB | 31.92 | 15.87 | 37.73 | 0.50x |
| sparc | dec | text | 1MiB | 1.16 | 0.37 | 2.11 | 0.31x |
| sparc | dec | text | 4MiB | 4.60 | 1.48 | 8.15 | 0.32x |
| sparc | dec | text | 16MiB | 18.20 | 5.85 | 29.97 | 0.32x |
| sparc | enc | exe | 1MiB | 2.69 | 0.98 | 2.74 | 0.37x |
| sparc | enc | exe | 4MiB | 10.78 | 3.99 | 11.26 | 0.37x |
| sparc | enc | exe | 16MiB | 42.94 | 15.84 | 42.68 | 0.37x |
| sparc | enc | text | 1MiB | 1.16 | 0.37 | 2.19 | 0.31x |
| sparc | enc | text | 4MiB | 4.60 | 1.48 | 8.66 | 0.32x |
| sparc | enc | text | 16MiB | 18.23 | 5.87 | 34.60 | 0.32x |

## Table A0 — the same bench at Phase 1 (only x86 F50 + ARM native)


`cargo bench --features ffi-anchor --bench ffi_anchor && python3 -I scripts/ffi_table.py`.
One iteration transforms all 5 seeds' sectors, so each cell is 5 × size. Median
point estimate. `c` and `rust in-place` are in place, with the scratch refresh in
untimed setup. `rust API` is the public `&[u8] -> Vec<u8>` call (alloc +
copy + filter), and for an ISA without a native path it is the Phase 1
lzma-rust2 `BcjReader`/`BcjWriter`. At that commit native ARM had just landed. The other rows are the
"current walls" the brief asked for (x86 F50 shape, lzma-rust2 for the rest).

| isa | dir | shape | size | C ms | rust in-place ms | rust API ms | rust/C |
|---|---|---|---:|---:|---:|---:|---:|
| x86 | dec | exe | 1MiB | 5.07 | 5.11 | 6.92 | 1.01x |
| x86 | dec | exe | 4MiB | 20.29 | 20.41 | 26.43 | 1.01x |
| x86 | dec | exe | 16MiB | 80.91 | 81.43 | 103.28 | 1.01x |
| x86 | dec | text | 1MiB | 1.29 | 0.76 | 2.50 | 0.59x |
| x86 | dec | text | 4MiB | 5.21 | 3.03 | 9.46 | 0.58x |
| x86 | dec | text | 16MiB | 21.21 | 12.07 | 34.05 | 0.57x |
| x86 | enc | exe | 1MiB | 4.88 | 5.16 | 5.41 | 1.06x |
| x86 | enc | exe | 4MiB | 19.57 | 20.64 | 24.49 | 1.05x |
| x86 | enc | exe | 16MiB | 77.94 | 82.51 | 109.88 | 1.06x |
| x86 | enc | text | 1MiB | 1.29 | 0.76 | 0.99 | 0.59x |
| x86 | enc | text | 4MiB | 5.22 | 3.03 | 4.05 | 0.58x |
| x86 | enc | text | 16MiB | 21.35 | 12.07 | 38.37 | 0.57x |
| arm | dec | exe | 1MiB | 1.37 | 0.61 | 0.82 | 0.45x |
| arm | dec | exe | 4MiB | 5.60 | 2.46 | 4.56 | 0.44x |
| arm | dec | exe | 16MiB | 21.88 | 9.74 | 32.38 | 0.45x |
| arm | dec | text | 1MiB | 0.52 | 0.19 | 1.01 | 0.37x |
| arm | dec | text | 4MiB | 2.06 | 0.89 | 4.48 | 0.43x |
| arm | dec | text | 16MiB | 8.19 | 3.62 | 27.04 | 0.44x |
| arm | enc | exe | 1MiB | 1.37 | 0.53 | 0.78 | 0.39x |
| arm | enc | exe | 4MiB | 5.54 | 2.21 | 4.39 | 0.40x |
| arm | enc | exe | 16MiB | 22.05 | 8.71 | 35.47 | 0.39x |
| arm | enc | text | 1MiB | 0.57 | 0.19 | 1.00 | 0.33x |
| arm | enc | text | 4MiB | 2.29 | 0.89 | 4.43 | 0.39x |
| arm | enc | text | 16MiB | 9.13 | 3.68 | 31.41 | 0.40x |
| armt | dec | exe | 1MiB | 3.12 | — | 4.89 | 1.57x |
| armt | dec | exe | 4MiB | 12.46 | — | 20.59 | 1.65x |
| armt | dec | exe | 16MiB | 49.98 | — | 100.14 | 2.00x |
| armt | dec | text | 1MiB | 1.38 | — | 3.04 | 2.20x |
| armt | dec | text | 4MiB | 5.53 | — | 12.45 | 2.25x |
| armt | dec | text | 16MiB | 22.07 | — | 68.30 | 3.09x |
| armt | enc | exe | 1MiB | 3.12 | — | 4.64 | 1.49x |
| armt | enc | exe | 4MiB | 12.47 | — | 19.97 | 1.60x |
| armt | enc | exe | 16MiB | 50.00 | — | 158.30 | 3.17x |
| armt | enc | text | 1MiB | 1.39 | — | 2.87 | 2.07x |
| armt | enc | text | 4MiB | 5.52 | — | 14.79 | 2.68x |
| armt | enc | text | 16MiB | 22.06 | — | 134.35 | 6.09x |
| ppc | dec | exe | 1MiB | 2.41 | — | 2.84 | 1.18x |
| ppc | dec | exe | 4MiB | 9.60 | — | 11.47 | 1.19x |
| ppc | dec | exe | 16MiB | 38.43 | — | 67.06 | 1.75x |
| ppc | dec | text | 1MiB | 1.33 | — | 1.73 | 1.30x |
| ppc | dec | text | 4MiB | 5.27 | — | 7.18 | 1.36x |
| ppc | dec | text | 16MiB | 21.03 | — | 44.92 | 2.14x |
| ppc | enc | exe | 1MiB | 2.46 | — | 2.97 | 1.21x |
| ppc | enc | exe | 4MiB | 9.85 | — | 12.08 | 1.23x |
| ppc | enc | exe | 16MiB | 39.19 | — | 74.96 | 1.91x |
| ppc | enc | text | 1MiB | 1.34 | — | 1.95 | 1.45x |
| ppc | enc | text | 4MiB | 5.38 | — | 8.12 | 1.51x |
| ppc | enc | text | 16MiB | 21.49 | — | 58.74 | 2.73x |
| ia64 | dec | exe | 1MiB | 1.84 | — | 2.60 | 1.41x |
| ia64 | dec | exe | 4MiB | 7.43 | — | 10.80 | 1.45x |
| ia64 | dec | exe | 16MiB | 29.75 | — | 61.76 | 2.08x |
| ia64 | dec | text | 1MiB | 1.09 | — | 1.67 | 1.53x |
| ia64 | dec | text | 4MiB | 4.39 | — | 6.88 | 1.57x |
| ia64 | dec | text | 16MiB | 17.62 | — | 46.06 | 2.61x |
| ia64 | enc | exe | 1MiB | 1.84 | — | 2.68 | 1.45x |
| ia64 | enc | exe | 4MiB | 7.44 | — | 10.97 | 1.48x |
| ia64 | enc | exe | 16MiB | 29.84 | — | 71.11 | 2.38x |
| ia64 | enc | text | 1MiB | 1.08 | — | 1.71 | 1.59x |
| ia64 | enc | text | 4MiB | 4.37 | — | 7.21 | 1.65x |
| ia64 | enc | text | 16MiB | 17.56 | — | 56.38 | 3.21x |
| sparc | dec | exe | 1MiB | 2.70 | — | 2.40 | 0.89x |
| sparc | dec | exe | 4MiB | 10.78 | — | 9.92 | 0.92x |
| sparc | dec | exe | 16MiB | 42.97 | — | 58.40 | 1.36x |
| sparc | dec | text | 1MiB | 1.16 | — | 1.36 | 1.17x |
| sparc | dec | text | 4MiB | 4.60 | — | 6.57 | 1.43x |
| sparc | dec | text | 16MiB | 18.22 | — | 41.01 | 2.25x |
| sparc | enc | exe | 1MiB | 2.01 | — | 2.42 | 1.21x |
| sparc | enc | exe | 4MiB | 8.00 | — | 9.78 | 1.22x |
| sparc | enc | exe | 16MiB | 31.88 | — | 67.00 | 2.10x |
| sparc | enc | text | 1MiB | 1.17 | — | 1.13 | 0.97x |
| sparc | enc | text | 4MiB | 4.62 | — | 6.18 | 1.34x |
| sparc | enc | text | 16MiB | 18.22 | — | 48.09 | 2.64x |

## Table B — section grid before any rewrite (`benches/section_grid.rs`)

`cargo bench --features ffi-anchor --bench section_grid`. Each cell is the median over
5 seeds of the per-seed median (41/21/11 reps at 1/4/16 MiB), with the legs
interleaved rep by rep. The ratio uses `native in-place` when the ISA has one,
else `api`, the path the ISA rode at Phase 0 (x86 native from F50, the
other five lzma-rust2).

### x86

| dir | section | size | C µs | native in-place µs | api (Vec) µs | reference µs | native/C | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| dec | exe | 1 MiB | 989 | 1010 | 1046 | 1493 | 1.02x | ❌ |
| dec | exe | 4 MiB | 3956 | 4062 | 4236 | 6096 | 1.03x | ❌ |
| dec | exe | 16 MiB | 15814 | 16254 | 16937 | 24519 | 1.03x | ❌ |
| dec | text | 1 MiB | 252 | 150 | 181 | 894 | 0.59x | ✅ |
| dec | text | 4 MiB | 1035 | 607 | 761 | 3685 | 0.59x | ✅ |
| dec | text | 16 MiB | 4176 | 2418 | 3113 | 15155 | 0.58x | ✅ |
| dec | scan | 1 MiB | 252 | 150 | 181 | 900 | 0.59x | ✅ |
| dec | scan | 4 MiB | 1033 | 608 | 757 | 3682 | 0.59x | ✅ |
| dec | scan | 16 MiB | 4179 | 2419 | 3125 | 15164 | 0.58x | ✅ |
| dec | dense | 1 MiB | 491 | 1444 | 1486 | 565 | 2.94x | ❌ |
| dec | dense | 4 MiB | 1960 | 5783 | 5959 | 2388 | 2.95x | ❌ |
| dec | dense | 16 MiB | 7836 | 23160 | 23901 | 9804 | 2.96x | ❌ |
| enc | exe | 1 MiB | 1052 | 1014 | 1050 | 1466 | 0.96x | ✅ |
| enc | exe | 4 MiB | 4205 | 4064 | 4243 | 5937 | 0.97x | ✅ |
| enc | exe | 16 MiB | 16642 | 16273 | 21774 | 36847 | 0.98x | ✅ |
| enc | text | 1 MiB | 252 | 150 | 183 | 907 | 0.59x | ✅ |
| enc | text | 4 MiB | 1057 | 608 | 772 | 3700 | 0.58x | ✅ |
| enc | text | 16 MiB | 4281 | 2424 | 8014 | 27923 | 0.57x | ✅ |
| enc | scan | 1 MiB | 252 | 150 | 182 | 905 | 0.59x | ✅ |
| enc | scan | 4 MiB | 1061 | 609 | 779 | 3710 | 0.57x | ✅ |
| enc | scan | 16 MiB | 4287 | 2420 | 7465 | 26191 | 0.56x | ✅ |
| enc | dense | 1 MiB | 493 | 1446 | 1483 | 544 | 2.93x | ❌ |
| enc | dense | 4 MiB | 1981 | 5794 | 5975 | 2253 | 2.92x | ❌ |
| enc | dense | 16 MiB | 7945 | 23148 | 28477 | 21898 | 2.91x | ❌ |

### arm

| dir | section | size | C µs | native in-place µs | api (Vec) µs | reference µs | native/C | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| dec | exe | 1 MiB | 290 | — | 416 | — | 1.44x | ❌ |
| dec | exe | 4 MiB | 1095 | — | 1674 | — | 1.53x | ❌ |
| dec | exe | 16 MiB | 4364 | — | 7258 | — | 1.66x | ❌ |
| dec | text | 1 MiB | 113 | — | 197 | — | 1.75x | ❌ |
| dec | text | 4 MiB | 463 | — | 819 | — | 1.77x | ❌ |
| dec | text | 16 MiB | 1830 | — | 3472 | — | 1.90x | ❌ |
| dec | scan | 1 MiB | 113 | — | 196 | — | 1.74x | ❌ |
| dec | scan | 4 MiB | 461 | — | 790 | — | 1.71x | ❌ |
| dec | scan | 16 MiB | 1828 | — | 3217 | — | 1.76x | ❌ |
| dec | dense | 1 MiB | 260 | — | 420 | — | 1.62x | ❌ |
| dec | dense | 4 MiB | 1042 | — | 1717 | — | 1.65x | ❌ |
| dec | dense | 16 MiB | 4150 | — | 7120 | — | 1.72x | ❌ |
| enc | exe | 1 MiB | 286 | — | 424 | — | 1.48x | ❌ |
| enc | exe | 4 MiB | 1164 | — | 1757 | — | 1.51x | ❌ |
| enc | exe | 16 MiB | 4615 | — | 16836 | — | 3.65x | ❌ |
| enc | text | 1 MiB | 101 | — | 251 | — | 2.48x | ❌ |
| enc | text | 4 MiB | 415 | — | 1075 | — | 2.59x | ❌ |
| enc | text | 16 MiB | 1640 | — | 13992 | — | 8.53x | ❌ |
| enc | scan | 1 MiB | 101 | — | 251 | — | 2.48x | ❌ |
| enc | scan | 4 MiB | 413 | — | 1062 | — | 2.57x | ❌ |
| enc | scan | 16 MiB | 1639 | — | 14277 | — | 8.71x | ❌ |
| enc | dense | 1 MiB | 257 | — | 440 | — | 1.71x | ❌ |
| enc | dense | 4 MiB | 1035 | — | 1798 | — | 1.74x | ❌ |
| enc | dense | 16 MiB | 4126 | — | 17316 | — | 4.20x | ❌ |

### armt

| dir | section | size | C µs | native in-place µs | api (Vec) µs | reference µs | native/C | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| dec | exe | 1 MiB | 611 | — | 962 | — | 1.57x | ❌ |
| dec | exe | 4 MiB | 2459 | — | 3991 | — | 1.62x | ❌ |
| dec | exe | 16 MiB | 9862 | — | 16201 | — | 1.64x | ❌ |
| dec | text | 1 MiB | 274 | — | 569 | — | 2.08x | ❌ |
| dec | text | 4 MiB | 1106 | — | 2338 | — | 2.11x | ❌ |
| dec | text | 16 MiB | 4418 | — | 9619 | — | 2.18x | ❌ |
| dec | scan | 1 MiB | 274 | — | 571 | — | 2.09x | ❌ |
| dec | scan | 4 MiB | 1107 | — | 2374 | — | 2.14x | ❌ |
| dec | scan | 16 MiB | 4414 | — | 9629 | — | 2.18x | ❌ |
| dec | dense | 1 MiB | 592 | — | 706 | — | 1.19x | ❌ |
| dec | dense | 4 MiB | 2362 | — | 2860 | — | 1.21x | ❌ |
| dec | dense | 16 MiB | 9431 | — | 11618 | — | 1.23x | ❌ |
| enc | exe | 1 MiB | 623 | — | 907 | — | 1.46x | ❌ |
| enc | exe | 4 MiB | 2487 | — | 3714 | — | 1.49x | ❌ |
| enc | exe | 16 MiB | 9975 | — | 31697 | — | 3.18x | ❌ |
| enc | text | 1 MiB | 274 | — | 562 | — | 2.05x | ❌ |
| enc | text | 4 MiB | 1106 | — | 2329 | — | 2.11x | ❌ |
| enc | text | 16 MiB | 4426 | — | 26157 | — | 5.91x | ❌ |
| enc | scan | 1 MiB | 274 | — | 564 | — | 2.06x | ❌ |
| enc | scan | 4 MiB | 1108 | — | 2331 | — | 2.10x | ❌ |
| enc | scan | 16 MiB | 4426 | — | 26663 | — | 6.02x | ❌ |
| enc | dense | 1 MiB | 592 | — | 673 | — | 1.14x | ❌ |
| enc | dense | 4 MiB | 2362 | — | 2765 | — | 1.17x | ❌ |
| enc | dense | 16 MiB | 9456 | — | 20741 | — | 2.19x | ❌ |

### ppc

| dir | section | size | C µs | native in-place µs | api (Vec) µs | reference µs | native/C | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| dec | exe | 1 MiB | 501 | — | 548 | — | 1.09x | ❌ |
| dec | exe | 4 MiB | 2023 | — | 2259 | — | 1.12x | ❌ |
| dec | exe | 16 MiB | 8026 | — | 9284 | — | 1.16x | ❌ |
| dec | text | 1 MiB | 267 | — | 337 | — | 1.26x | ❌ |
| dec | text | 4 MiB | 1066 | — | 1385 | — | 1.30x | ❌ |
| dec | text | 16 MiB | 4306 | — | 5730 | — | 1.33x | ❌ |
| dec | scan | 1 MiB | 271 | — | 337 | — | 1.24x | ❌ |
| dec | scan | 4 MiB | 1076 | — | 1354 | — | 1.26x | ❌ |
| dec | scan | 16 MiB | 4280 | — | 5435 | — | 1.27x | ❌ |
| dec | dense | 1 MiB | 328 | — | 619 | — | 1.89x | ❌ |
| dec | dense | 4 MiB | 1301 | — | 2514 | — | 1.93x | ❌ |
| dec | dense | 16 MiB | 5200 | — | 10234 | — | 1.97x | ❌ |
| enc | exe | 1 MiB | 411 | — | 549 | — | 1.34x | ❌ |
| enc | exe | 4 MiB | 1647 | — | 2264 | — | 1.37x | ❌ |
| enc | exe | 16 MiB | 6610 | — | 18117 | — | 2.74x | ❌ |
| enc | text | 1 MiB | 262 | — | 341 | — | 1.30x | ❌ |
| enc | text | 4 MiB | 1053 | — | 1420 | — | 1.35x | ❌ |
| enc | text | 16 MiB | 4212 | — | 14931 | — | 3.55x | ❌ |
| enc | scan | 1 MiB | 262 | — | 341 | — | 1.30x | ❌ |
| enc | scan | 4 MiB | 1050 | — | 1430 | — | 1.36x | ❌ |
| enc | scan | 16 MiB | 4210 | — | 15277 | — | 3.63x | ❌ |
| enc | dense | 1 MiB | 320 | — | 730 | — | 2.28x | ❌ |
| enc | dense | 4 MiB | 1282 | — | 2990 | — | 2.33x | ❌ |
| enc | dense | 16 MiB | 5087 | — | 21753 | — | 4.28x | ❌ |

### ia64

| dir | section | size | C µs | native in-place µs | api (Vec) µs | reference µs | native/C | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| dec | exe | 1 MiB | 366 | — | 493 | — | 1.35x | ❌ |
| dec | exe | 4 MiB | 1488 | — | 2049 | — | 1.38x | ❌ |
| dec | exe | 16 MiB | 5965 | — | 8501 | — | 1.43x | ❌ |
| dec | text | 1 MiB | 214 | — | 311 | — | 1.45x | ❌ |
| dec | text | 4 MiB | 882 | — | 1292 | — | 1.46x | ❌ |
| dec | text | 16 MiB | 3525 | — | 5393 | — | 1.53x | ❌ |
| dec | scan | 1 MiB | 51 | — | 153 | — | 2.98x | ❌ |
| dec | scan | 4 MiB | 221 | — | 653 | — | 2.95x | ❌ |
| dec | scan | 16 MiB | 873 | — | 2827 | — | 3.24x | ❌ |
| dec | dense | 1 MiB | 585 | — | 1046 | — | 1.79x | ❌ |
| dec | dense | 4 MiB | 2339 | — | 4288 | — | 1.83x | ❌ |
| dec | dense | 16 MiB | 9348 | — | 17442 | — | 1.87x | ❌ |
| enc | exe | 1 MiB | 364 | — | 491 | — | 1.35x | ❌ |
| enc | exe | 4 MiB | 1489 | — | 2054 | — | 1.38x | ❌ |
| enc | exe | 16 MiB | 5980 | — | 18165 | — | 3.04x | ❌ |
| enc | text | 1 MiB | 214 | — | 311 | — | 1.45x | ❌ |
| enc | text | 4 MiB | 880 | — | 1299 | — | 1.48x | ❌ |
| enc | text | 16 MiB | 3531 | — | 15124 | — | 4.28x | ❌ |
| enc | scan | 1 MiB | 51 | — | 155 | — | 3.02x | ❌ |
| enc | scan | 4 MiB | 217 | — | 695 | — | 3.21x | ❌ |
| enc | scan | 16 MiB | 872 | — | 12710 | — | 14.57x | ❌ |
| enc | dense | 1 MiB | 584 | — | 1057 | — | 1.81x | ❌ |
| enc | dense | 4 MiB | 2340 | — | 4264 | — | 1.82x | ❌ |
| enc | dense | 16 MiB | 9362 | — | 26952 | — | 2.88x | ❌ |

### sparc

| dir | section | size | C µs | native in-place µs | api (Vec) µs | reference µs | native/C | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| dec | exe | 1 MiB | 495 | — | 471 | — | 0.95x | ✅ |
| dec | exe | 4 MiB | 1982 | — | 1959 | — | 0.99x | ✅ |
| dec | exe | 16 MiB | 7883 | — | 8135 | — | 1.03x | ❌ |
| dec | text | 1 MiB | 226 | — | 265 | — | 1.17x | ❌ |
| dec | text | 4 MiB | 917 | — | 1095 | — | 1.19x | ❌ |
| dec | text | 16 MiB | 3645 | — | 4537 | — | 1.24x | ❌ |
| dec | scan | 1 MiB | 226 | — | 261 | — | 1.15x | ❌ |
| dec | scan | 4 MiB | 915 | — | 1058 | — | 1.16x | ❌ |
| dec | scan | 16 MiB | 3640 | — | 4232 | — | 1.16x | ❌ |
| dec | dense | 1 MiB | 338 | — | 1460 | — | 4.33x | ❌ |
| dec | dense | 4 MiB | 1368 | — | 5936 | — | 4.34x | ❌ |
| dec | dense | 16 MiB | 5483 | — | 23958 | — | 4.37x | ❌ |
| enc | exe | 1 MiB | 496 | — | 495 | — | 1.00x | ✅ |
| enc | exe | 4 MiB | 1968 | — | 2041 | — | 1.04x | ❌ |
| enc | exe | 16 MiB | 7878 | — | 18198 | — | 2.31x | ❌ |
| enc | text | 1 MiB | 226 | — | 215 | — | 0.95x | ✅ |
| enc | text | 4 MiB | 912 | — | 919 | — | 1.01x | ❌ |
| enc | text | 16 MiB | 3652 | — | 13694 | — | 3.75x | ❌ |
| enc | scan | 1 MiB | 226 | — | 213 | — | 0.94x | ✅ |
| enc | scan | 4 MiB | 913 | — | 923 | — | 1.01x | ❌ |
| enc | scan | 16 MiB | 3658 | — | 13961 | — | 3.82x | ❌ |
| enc | dense | 1 MiB | 341 | — | 1472 | — | 4.32x | ❌ |
| enc | dense | 4 MiB | 1370 | — | 6005 | — | 4.38x | ❌ |
| enc | dense | 16 MiB | 5484 | — | 34185 | — | 6.23x | ❌ |

### Reading it

- **x86, the "landed" native template, isn't at the floor.** The SWAR scan
  section is 0.58× C, but the **dense convert section is 2.9× C** and exe is
  1.02–1.03× C on decode. Its per-site state machine (prevMask shift, the re-convert
  loop, byte stores) costs about 18 cycles per site against the C's 6. x86 has since
  been realigned to 0.16–0.94× C on every section (`study/x86.md`).
- Every lzma-rust2 path is above the floor on every section. On the scan
  section that is the 4 KiB staging and the bounds-checked byte loop F50 found
  for x86. The 16 MiB encode API cells grow 2–9× because `BcjWriter`'s
  `Vec` keeps reallocating and faulting in fresh pages.
