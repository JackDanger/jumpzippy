# ARM (32-bit BL) — native transform (Phase 1)

_Receipt, 2026-12-07, branch `perf/native-transforms`. Box: aarch64 Neoverse-V1._

**Verdict: GO. Every section is at or under the 7-Zip C wall, in both directions, at
every size: 0.30–0.45× C.** It is byte-identical to the C oracle (every aligned `pc`)
and to the Phase 1 lzma-rust2 backend (every `pc`).

## The C's state machine (`C/Bra.c`, `z7_BranchConv_ARM`)

```c
size &= ~3; lim = p + size; pc += 8 - 4;            // + pointer-relative PC
for (;;) {
  for (;;) {                                         // scan, unrolled x2
    if (p >= lim) return p;  p += 4;  if (p[-1] == 0xeb) break;
    if (p >= lim) return p;  p += 4;  if (p[-1] == 0xeb) break;
  }
  v = GetUi32a(p - 4); c = BR_PC_GET >> 2;           // convert
  v = enc ? v + c : v - c; v &= 0x00ffffff; v |= 0xeb000000; SetUi32a(p - 4, v);
}
```

It is stateless: there is no carry between words, every aligned word is
independent, and a trailing partial word is never touched. There are two logical
sections: a **scan** (one byte compare and branch per word) and a **convert** (a
branchy load-modify-store per site).

## The native shape (`src/arm.rs`)

Same file-local, no-dependency, safe-Rust style as `x86.rs`. There is one
whole-stream in-place pass (`encode_in_place`/`decode_in_place`, which are new
and purely additive), and `encode`/`decode` keep their signatures and do one
`to_vec`.

- **Scan section:** 64-byte blocks via `as_chunks_mut::<64>()`. A block has a site
  iff `min over words of ((w >> 24) ^ 0xEB) == 0`. Written as a `u32::min`
  reduction over whole-word `from_le_bytes` loads, LLVM lowers it to 4×`ldp q`,
  `ushr`/`eor`/`umin` and one `uminv` per block (checked in the emitted asm).
  The first attempt used a bool-OR over byte loads. It stayed scalar
  (16×`ldrb`+`ccmp`), and a bool-OR over word loads lowered to an
  `xtn`/`tbl` shuffle. The min-reduction is the shape that vectorizes cleanly.
- **Convert section:** a block with a site is rewritten with a branchless
  per-word select, `site ? (((w<<2) ± p) >> 2) & 0xFFFFFF | 0xEB000000 : w`.
  It vectorizes to `add`/`bic`/`orr`/`cmeq`/`bit` over 4 lanes, and the 64-byte
  block goes back with two `stp q`. The C's convert is a predicted-taken branch
  per site, so the realistic 1-in-10 mix mispredicts. The native one has no
  data-dependent branch below block granularity.
- **pc arithmetic:** the Phase 1 / XZ byte-granular `((w<<2) ± (pc+i+8)) >> 2`.
  For encode it is exactly `w + ((pc+i+8)>>2)`, and LLVM folds it to that. For
  decode on an unaligned `pc` it keeps the Phase 1 result. On every aligned `pc` it
  equals the C (see `study/ffi-anchor.md` § Byte identity).
- `jumpzippy::arm::reference` keeps the lzma-rust2 backend as the oracle and the
  "before" leg.

## Byte identity

- `tests/ffi_oracle.rs` (`--features ffi-anchor`): native == C on every aligned `pc`
  and native == `reference` on every `pc`. It covers lengths 0..96 × 4 sections ×
  6 seeds × 7 PCs, random bytes at block-edge lengths (15/16/17/4095/4096/4097/65539),
  1 MiB sectors, and the full squishy + silesia corpora
  (`JUMPZIPPY_CORPUS=/tmp/7zippy-corpora/{squishy,silesia}`). All pass.
- `src/arm.rs` unit test `arm_matches_reference_on_bl_runs`: every word a BL,
  lengths straddling the 64-byte block edge, `pc` phases 0..3 and the 2^32 wrap.
  It runs without the feature, so CI covers it.

## Section grid — after (`cargo bench --features ffi-anchor --bench section_grid -- arm`)

`native in-place` vs `C` is the per-section comparison (both in place, scratch
refresh outside the timer). `api` is `arm::decode(&[u8]) -> Vec` (alloc + copy +
filter), and `reference` is the Phase 1 lzma-rust2 path.


| dir | section | size | C µs | native in-place µs | api (Vec) µs | reference µs | native/C | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| dec | exe | 1 MiB | 277 | 92 | 122 | 403 | 0.33x | ✅ |
| dec | exe | 4 MiB | 1130 | 486 | 644 | 1650 | 0.43x | ✅ |
| dec | exe | 16 MiB | 4519 | 1934 | 2691 | 6966 | 0.43x | ✅ |
| dec | text | 1 MiB | 101 | 37 | 69 | 192 | 0.37x | ✅ |
| dec | text | 4 MiB | 416 | 179 | 334 | 784 | 0.43x | ✅ |
| dec | text | 16 MiB | 1641 | 725 | 1427 | 3296 | 0.44x | ✅ |
| dec | scan | 1 MiB | 102 | 37 | 70 | 194 | 0.37x | ✅ |
| dec | scan | 4 MiB | 417 | 181 | 334 | 807 | 0.43x | ✅ |
| dec | scan | 16 MiB | 1643 | 734 | 1462 | 3312 | 0.45x | ✅ |
| dec | dense | 1 MiB | 258 | 98 | 131 | 414 | 0.38x | ✅ |
| dec | dense | 4 MiB | 1039 | 405 | 555 | 1727 | 0.39x | ✅ |
| dec | dense | 16 MiB | 4127 | 1585 | 2336 | 7211 | 0.38x | ✅ |
| enc | exe | 1 MiB | 273 | 82 | 115 | 433 | 0.30x | ✅ |
| enc | exe | 4 MiB | 1091 | 443 | 606 | 1795 | 0.41x | ✅ |
| enc | exe | 16 MiB | 4372 | 1765 | 7735 | 12339 | 0.40x | ✅ |
| enc | text | 1 MiB | 113 | 37 | 69 | 247 | 0.33x | ✅ |
| enc | text | 4 MiB | 464 | 182 | 342 | 1096 | 0.39x | ✅ |
| enc | text | 16 MiB | 1835 | 725 | 6452 | 9740 | 0.39x | ✅ |
| enc | scan | 1 MiB | 113 | 37 | 69 | 247 | 0.33x | ✅ |
| enc | scan | 4 MiB | 463 | 174 | 321 | 1067 | 0.38x | ✅ |
| enc | scan | 16 MiB | 1834 | 726 | 6661 | 9495 | 0.40x | ✅ |
| enc | dense | 1 MiB | 258 | 89 | 121 | 437 | 0.34x | ✅ |
| enc | dense | 4 MiB | 1043 | 365 | 521 | 1815 | 0.35x | ✅ |
| enc | dense | 16 MiB | 4165 | 1435 | 7355 | 12497 | 0.34x | ✅ |

The 16 MiB **encode** `api` cells (6.5–7.7 ms against 0.7–1.8 ms in place) are an
allocation effect around the `to_vec`, not the transform: the in-place leg and
every decode `api` cell at the same size don't show it, and the same effect is
in the x86 table. My best guess is that glibc hands out a fresh mmap and the
pages fault in again on each call, but I haven't profiled it. The umbrella decode path, which
is what the census measures, is the decode `api` cell.

## Section grid — before (Phase 1 lzma-rust2 path, from `study/ffi-anchor.md` Table B)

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


