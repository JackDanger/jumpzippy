# ARM-Thumb (BL pairs) — native transform

_Receipt, 2026-12-07, branch `perf/native-transforms`. Box: aarch64 Neoverse-V1._

**Verdict: GO. Every section is under the 7-Zip C wall, in both directions, at every
size: 0.19–0.47× C.** It is byte-identical to the C oracle (every even `pc`) and to
`arm_thumb::reference` (every `pc`), including the squishy + silesia corpora.

## The C's state machine (`C/Bra.c`, `z7_BranchConv_ARMT`)

The C walks little-endian halfwords with a 2×-unrolled `(b3 & (b1 ^ 8)) >= 0xf8`
test, which is true when halfword `k` has prefix `11110` and `k+1` has `11111`. On a hit it rewrites
the 22-bit halfword offset relative to `pc + i + 4` and skips the second
halfword. `size &= ~1`, and the last site start is `len - 4`.

**The skip is a no-op.** A site's second halfword has prefix `11111`, so it can't
start a site, and the rewrite keeps both prefixes. The site set is therefore a pure
function of the input bytes, and the converter is stateless and block-parallel,
like ARM.

## The native shape (`src/arm_thumb.rs`)

- 64-byte blocks of site starts, each reading and writing 66 bytes (the second
  halfword of a site starting at the block's last halfword). A later block never
  re-reads that halfword as a start (prefix `11111`).
- **Scan:** `min over k of not_site(h[k], h[k+1])`, a `u16` min-reduction over two
  overlapping halfword streams. A block without a site is skipped without a store.
- **Convert:** a branchless compose over the 33 halfwords,
  `site[k] ? hi(k) : site[k-1] ? lo(k-1) : h[k]`.
- The pc arithmetic is the Phase 1 / XZ `((off22 << 1) ± (pc+i+4)) >> 1`, equal to the C on
  even `pc`. For odd `pc` the Phase 1 output is kept.
- The first cut built the halfword array from byte pairs and a bool reduction, and LLVM left
  it scalar (1.39–1.49× C). Whole-halfword slice loads plus the min-reduction
  vectorize it (0.19–0.48×). This is the same lesson as `study/arm.md`.
- The unit test `arm_thumb_matches_reference_on_bl_runs` (BL pairs at every phase,
  back-to-back pairs, lone prefixes, block-edge and odd lengths, pc 0..3 and
  the 2^32 wrap) runs without the feature.

## Section grid — after (`cargo bench --features ffi-anchor --bench section_grid -- armt`)


| dir | section | size | C µs | native in-place µs | api (Vec) µs | reference µs | native/C | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| dec | exe | 1 MiB | 611 | 273 | 303 | 952 | 0.45x | ✅ |
| dec | exe | 4 MiB | 2445 | 1158 | 1332 | 3973 | 0.47x | ✅ |
| dec | exe | 16 MiB | 9827 | 4632 | 5371 | 16169 | 0.47x | ✅ |
| dec | text | 1 MiB | 274 | 53 | 86 | 574 | 0.19x | ✅ |
| dec | text | 4 MiB | 1106 | 231 | 377 | 2309 | 0.21x | ✅ |
| dec | text | 16 MiB | 4419 | 913 | 1631 | 9696 | 0.21x | ✅ |
| dec | scan | 1 MiB | 274 | 53 | 86 | 573 | 0.19x | ✅ |
| dec | scan | 4 MiB | 1105 | 230 | 384 | 2318 | 0.21x | ✅ |
| dec | scan | 16 MiB | 4416 | 917 | 1631 | 9696 | 0.21x | ✅ |
| dec | dense | 1 MiB | 592 | 275 | 309 | 704 | 0.46x | ✅ |
| dec | dense | 4 MiB | 2363 | 1111 | 1283 | 2860 | 0.47x | ✅ |
| dec | dense | 16 MiB | 9438 | 4423 | 5163 | 11527 | 0.47x | ✅ |
| enc | exe | 1 MiB | 611 | 267 | 300 | 900 | 0.44x | ✅ |
| enc | exe | 4 MiB | 2479 | 1145 | 1320 | 3718 | 0.46x | ✅ |
| enc | exe | 16 MiB | 9926 | 4569 | 10524 | 28620 | 0.46x | ✅ |
| enc | text | 1 MiB | 274 | 54 | 86 | 560 | 0.20x | ✅ |
| enc | text | 4 MiB | 1108 | 232 | 396 | 2330 | 0.21x | ✅ |
| enc | text | 16 MiB | 4420 | 927 | 6630 | 23294 | 0.21x | ✅ |
| enc | scan | 1 MiB | 274 | 54 | 86 | 559 | 0.20x | ✅ |
| enc | scan | 4 MiB | 1107 | 233 | 397 | 2324 | 0.21x | ✅ |
| enc | scan | 16 MiB | 4422 | 928 | 6862 | 23049 | 0.21x | ✅ |
| enc | dense | 1 MiB | 592 | 271 | 306 | 671 | 0.46x | ✅ |
| enc | dense | 4 MiB | 2363 | 1093 | 1268 | 2765 | 0.46x | ✅ |
| enc | dense | 16 MiB | 9459 | 4355 | 10297 | 16212 | 0.46x | ✅ |

## Section grid — before (Phase 1 lzma-rust2 path, `study/ffi-anchor.md` Table B)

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
