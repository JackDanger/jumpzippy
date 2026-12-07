# SPARC (`call`) — native transform

_Receipt, 2026-12-07, branch `perf/native-transforms`. Box: aarch64 Neoverse-V1._

**Verdict: GO. Every section is under the 7-Zip C wall, in both directions, at every
size: 0.32–0.54× C.** It is byte-identical to the C oracle (every 4-aligned `pc`) and to
`sparc::reference` (every `pc`), including the squishy + silesia corpora.

## The C (`C/Bra.c`, `z7_BranchConv_SPARC`)

A stateless scan over aligned big-endian words. A `call` (op=01) whose 30-bit word
displacement fits in 23 signed bits (the top 10 bits are `0x100` or `0x1FF`) is
detected with the rotate trick `rotl(v,2) + (flag<<2) - 1` and rewritten as
`((v<<2) ± (pc+i))` with the 23-bit result sign-extended back into the 30-bit field.

## The native shape (`src/sparc.rs`)

This is the ARM shape over big-endian words. Scan:
`min(((w>>22) ^ 0x100), ((w>>22) ^ 0x1FF))` per 64-byte block. Convert: a branchless
select of `0x40000000 | sext23→30((((w<<2) ± p) >> 2))`. The sign extension is
`((d << 9) as i32 >> 9) & 0x3FFFFFFF`, which replaces lzma-rust2's
`((0 - bit22) << 22) & 0x3FFFFFFF` and is identical on every `pc`. The dense
section is the most expensive (0.53–0.54× C) because every word pays the shift and sign-extend
chain. The unit test `sparc_matches_reference_on_site_runs` covers both
displacement signs, block edges and unaligned/wrapping `pc` without the feature.

## Section grid — after (`cargo bench --features ffi-anchor --bench section_grid -- sparc`)


| dir | section | size | C µs | native in-place µs | api (Vec) µs | reference µs | native/C | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| dec | exe | 1 MiB | 493 | 176 | 203 | 477 | 0.36x | ✅ |
| dec | exe | 4 MiB | 1975 | 797 | 951 | 1968 | 0.40x | ✅ |
| dec | exe | 16 MiB | 7881 | 3189 | 3884 | 8159 | 0.40x | ✅ |
| dec | text | 1 MiB | 226 | 72 | 102 | 261 | 0.32x | ✅ |
| dec | text | 4 MiB | 919 | 293 | 446 | 1078 | 0.32x | ✅ |
| dec | text | 16 MiB | 3642 | 1173 | 1837 | 4360 | 0.32x | ✅ |
| dec | scan | 1 MiB | 226 | 72 | 103 | 261 | 0.32x | ✅ |
| dec | scan | 4 MiB | 920 | 299 | 438 | 1082 | 0.33x | ✅ |
| dec | scan | 16 MiB | 3637 | 1171 | 1871 | 4386 | 0.32x | ✅ |
| dec | dense | 1 MiB | 345 | 181 | 213 | 1459 | 0.53x | ✅ |
| dec | dense | 4 MiB | 1371 | 732 | 890 | 5936 | 0.53x | ✅ |
| dec | dense | 16 MiB | 5485 | 2916 | 3610 | 23885 | 0.53x | ✅ |
| enc | exe | 1 MiB | 491 | 167 | 195 | 499 | 0.34x | ✅ |
| enc | exe | 4 MiB | 1969 | 797 | 940 | 2023 | 0.40x | ✅ |
| enc | exe | 16 MiB | 7901 | 3180 | 9100 | 13295 | 0.40x | ✅ |
| enc | text | 1 MiB | 226 | 74 | 103 | 209 | 0.33x | ✅ |
| enc | text | 4 MiB | 915 | 297 | 437 | 910 | 0.32x | ✅ |
| enc | text | 16 MiB | 3656 | 1173 | 6835 | 9104 | 0.32x | ✅ |
| enc | scan | 1 MiB | 225 | 74 | 104 | 208 | 0.33x | ✅ |
| enc | scan | 4 MiB | 916 | 300 | 444 | 926 | 0.33x | ✅ |
| enc | scan | 16 MiB | 3667 | 1181 | 7082 | 8931 | 0.32x | ✅ |
| enc | dense | 1 MiB | 342 | 183 | 214 | 1466 | 0.53x | ✅ |
| enc | dense | 4 MiB | 1370 | 738 | 895 | 5970 | 0.54x | ✅ |
| enc | dense | 16 MiB | 5496 | 2947 | 8851 | 29138 | 0.54x | ✅ |

## Section grid — before (Phase 1 lzma-rust2 path, `study/ffi-anchor.md` Table B)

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
