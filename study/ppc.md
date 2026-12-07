# PowerPC (`bl`) — native transform

_Receipt, 2026-12-07, branch `perf/native-transforms`. Box: aarch64 Neoverse-V1._

**Verdict: GO. Every section is under the 7-Zip C wall, in both directions, at every
size: 0.15–0.37× C.** It is byte-identical to the C oracle (every 4-aligned `pc`) and to
`ppc::reference` (every `pc`), including the squishy + silesia corpora.

## The C (`C/Bra.c`, `z7_BranchConv_PPC`)

A stateless scan over aligned words, testing the native-endian load against the
byte-swapped constant `(v - 0x48000001) & 0xfc000003 == 0` (`bl`: opcode 18, AA=0,
LK=1). On a hit it does a big-endian load, `v ± (pc + i)`, `v &= 0x03ffffff`,
`v |= 0x48000000`.

## The native shape (`src/ppc.rs`)

This is the ARM shape (`study/arm.md`) over big-endian words. `from_be_bytes`
lowers to `rev32`. Scan: `min((w & 0xFC000003) ^ 0x48000001)` per 64-byte block.
Convert: a branchless select of `0x48000001 | ((w & 0x03FFFFFC) ± p) & 0x03FFFFFF`.
That's lzma-rust2's formula, which keeps LK set and ORs `p`'s low bits for an
unaligned `pc`. It equals the C on every aligned `pc`. The unit test
`ppc_matches_reference_on_site_runs` covers block edges and unaligned/wrapping `pc`
without the feature.

## Section grid — after (`cargo bench --features ffi-anchor --bench section_grid -- ppc`)


| dir | section | size | C µs | native in-place µs | api (Vec) µs | reference µs | native/C | verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| dec | exe | 1 MiB | 504 | 108 | 137 | 551 | 0.21x | ✅ |
| dec | exe | 4 MiB | 2023 | 558 | 711 | 2267 | 0.28x | ✅ |
| dec | exe | 16 MiB | 8063 | 2232 | 2939 | 9359 | 0.28x | ✅ |
| dec | text | 1 MiB | 270 | 39 | 70 | 340 | 0.15x | ✅ |
| dec | text | 4 MiB | 1076 | 182 | 327 | 1394 | 0.17x | ✅ |
| dec | text | 16 MiB | 4292 | 734 | 1424 | 5697 | 0.17x | ✅ |
| dec | scan | 1 MiB | 268 | 39 | 72 | 341 | 0.15x | ✅ |
| dec | scan | 4 MiB | 1082 | 178 | 323 | 1402 | 0.16x | ✅ |
| dec | scan | 16 MiB | 4322 | 742 | 1438 | 5701 | 0.17x | ✅ |
| dec | dense | 1 MiB | 330 | 120 | 150 | 620 | 0.36x | ✅ |
| dec | dense | 4 MiB | 1308 | 488 | 640 | 2498 | 0.37x | ✅ |
| dec | dense | 16 MiB | 5198 | 1924 | 2631 | 10080 | 0.37x | ✅ |
| enc | exe | 1 MiB | 412 | 107 | 136 | 572 | 0.26x | ✅ |
| enc | exe | 4 MiB | 1657 | 541 | 689 | 2335 | 0.33x | ✅ |
| enc | exe | 16 MiB | 6618 | 2174 | 8103 | 14608 | 0.33x | ✅ |
| enc | text | 1 MiB | 261 | 39 | 69 | 378 | 0.15x | ✅ |
| enc | text | 4 MiB | 1054 | 180 | 320 | 1572 | 0.17x | ✅ |
| enc | text | 16 MiB | 4211 | 743 | 6425 | 11814 | 0.18x | ✅ |
| enc | scan | 1 MiB | 261 | 39 | 70 | 376 | 0.15x | ✅ |
| enc | scan | 4 MiB | 1059 | 182 | 323 | 1577 | 0.17x | ✅ |
| enc | scan | 16 MiB | 4226 | 736 | 6689 | 11576 | 0.17x | ✅ |
| enc | dense | 1 MiB | 320 | 115 | 145 | 715 | 0.36x | ✅ |
| enc | dense | 4 MiB | 1280 | 469 | 623 | 2925 | 0.37x | ✅ |
| enc | dense | 16 MiB | 5085 | 1858 | 7778 | 16969 | 0.37x | ✅ |

## Section grid — before (Phase 1 lzma-rust2 path, `study/ffi-anchor.md` Table B)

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
