# F50 — where the BCJ decode wall lives (x86 lane)

_Receipt, 2026-12-05. Answers 7zippy adversarial review F50 / DECODE_LEDGER
"Where the remaining decode walls live" for the bcj family (census v19
`bcj_x86` 1.45–1.50×, chain_bcj 1.28–1.66×)._

**Box:** aarch64 Neoverse-V2, 4 cores (the census box was Neoverse-V1, so
ratios carry over and absolute ms do not). 7zz = official `7z2501-linux-arm64`
(7-Zip 25.01, ASM build). Umbrella = 7zippy `ce4bb84` with siblings at their
`main` heads, built `--release --no-default-features --features "lzma lzma2 bcj"`
twice: once on jumpzippy `93a05f9` (before) and once on this branch (after).
Corpus = the 12 census `bcj_x86` members (silesia ooffice/reymont/sao/x-ray/xml,
squishy armexe.elf/engine.wasm/markup.xml/minjs.min.js/photo.jpg/symbols.dwarf/winexe.exe).

## Bottom line

| leg (ours / best-7zz `t`, geomean of 12, median of 5) | wall |
|---|---:|
| LZMA2-only twin (`-m0=lzma2 -mf=off -mx=5`), same members | **1.358×** |
| bcj_x86 lane (`-m0=bcj -m1=lzma2 -mmt=1 -mx=5`), jumpzippy before | **1.449×** (census v19 said 1.45, so the result reproduces) |
| bcj_x86 lane, jumpzippy after (this PR) | **1.402×** |
| bcj_x86 lane, after + umbrella `clone()`→`take()` in `eval_coder` (measured in a scratch clone, not landed) | **1.362×** (the LZMA band) |

The BCJ hop added +0.09 above the LZMA-only band. About half of that was
jumpzippy's x86 filter path, which this PR fixes. The other half is the
umbrella's bond-graph walk copying full streams, and it is a one-line lever in
7zippy. Whatever is left of the bcj lane wall is the LZMA2 range-coder wall,
which already belongs to the DECODE_LEDGER campaign.

## 1. Filter level: jumpzippy vs 7zz on identical bytes

`7zz a -t7z -m0=bcj -m1=copy -mmt=1` stores 7zz's BCJ-encoded stream verbatim
(packed stream at offset 32). `examples/x86_wall.rs` checks that **our encode
is byte-identical to 7zz's output and our decode inverts it on all 12 members**,
then times the decode on those exact bytes (median of 31). We cannot time 7zz's
filter in isolation, so its cost is `7zz t` on the bcj+copy archive minus
`7zz t` on a `-m0=copy -mf=off` twin (median of 41, `scripts/f50/filter_7zz.py`).
That difference includes 7zz's coder-mixer hop.

| member | MB | ours before (lzma-rust2 `BcjReader`) µs | ours after (native) µs | 7zz filter hop µs |
|---|---:|---:|---:|---:|
| ooffice | 6.15 | 4827 | 2572 | 3757 |
| reymont | 6.63 | 4588 | 888 | 2786 |
| sao | 7.25 | 4774 | 1293 | 3604 |
| x-ray | 8.47 | 5610 | 1438 | 4107 |
| xml | 5.35 | 3367 | 708 | 2780 |
| armexe.elf | 1.18 | 772 | 273 | 895 |
| engine.wasm | 0.87 | 507 | 114 | 713 |
| markup.xml | 7.97 | 5136 | 1075 | 3443 |
| minjs.min.js | 3.60 | 2518 | 473 | 2020 |
| photo.jpg | 6.51 | 4409 | 1388 | 3284 |
| symbols.dwarf | 1.08 | 633 | 142 | 800 |
| winexe.exe | 4.06 | 2788 | 976 | 2336 |

Before, the transform ran at about 1.3–1.7 GB/s on every member regardless of
content, because the cost was per byte. After, it runs at 2.4–7.6 GB/s, and
code-dense members (ooffice, winexe, armexe) are the slower ones because the
per-site work now dominates.

### Why the Phase 1 path was slow (code-level)

`lzma_rust2::filter::bcj::BcjReader` (0.16.5 `src/filter/bcj.rs`) as driven
by `Cursor` + `read_to_end`:

1. **4 KiB staging buffer.** Every byte is memcpy'd `Cursor → filter_buf`, then
   filtered, then memcpy'd `filter_buf → out`. There is a `rotate_left` per
   refill, and the filter runs again on every 4 KiB with its state
   (`prev_mask`, `pos`) saved and reloaded through `self`. `read_to_end` also
   grows and probes the output Vec in small reads.
2. **Byte-at-a-time opcode scan** (`x86.rs`: `if b != 0xE9 && b != 0xE8 { i += 1; continue }`),
   with a bounds-checked `buf[i]` and the loop-carried `prev_pos`/`prev_mask`
   live across it. Most bytes are not E8/E9, so this loop sets the floor for
   the whole filter.
3. **Table loads in the state machine** (`MASK_TO_ALLOWED_STATUS[]`,
   `MASK_TO_BIT_NUMBER[]`) and an `is_encoder` check on a runtime field inside
   the convert loop.

The encoder and decoder share one function. The only asymmetry is the sign of
`± (pos + i)`, so the state carry is symmetric and the decoder has no extra
work.

### What 7zz's loop does differently (`C/Bra86.c`, 7-Zip 25.01)

- **Word scan.** `v = GetUi32(p) ^ 0xe8e8e8e8`, then four
  `(v & (0xfe << 8n)) == 0` tests per 4-byte step in a separate `main_loop`
  that runs while `mask == 0`.
- **Table-free mask.** The `prevMask` state is kept bit-reversed and shifted
  right once per skipped byte, the allowed-state test is `mask > 4 || mask == 3`,
  and the byte under test is `p[mask >> 1]`.
- **Branchless MS-byte tests.** The convert-or-skip test is
  `v += 1<<24; if (v & 0xfe000000) continue`, the output byte is
  `v &= (1<<25)-1; v -= 1<<24`, and the re-convert is one conditional, not a loop.
- Pointer-relative PC (`pc -= (UInt32)p`), `Z7_ATTRIB_NO_VECTOR`, and in-place
  operation on the mixer's buffer.

### The fix landed here (`src/x86.rs`)

- A **single-pass, in-place transform** over the whole stream: one `to_vec`
  for the `&[u8] → Vec` API and no staging buffer, chunk loop or rotate.
  `encode_in_place`/`decode_in_place` are public so the umbrella can skip that
  copy too.
- An **8-byte SWAR scan** for E8/E9: `z = (w & !0x01…) ^ 0xE8…` and
  `(z - 0x01…) & !z & 0x80…`. Only the exact lowest hit (`trailing_zeros`) is
  used. The scan is twice as wide as 7zz's 4-byte step.
- The state machine keeps the 7-Zip/XZ formulation (so it is easy to audit
  against the reference) but uses a bitmask instead of the allowed-status
  table and a `const ENCODE: bool` instead of the runtime flag.
- The Phase 1 backend stays as `jumpzippy::x86::reference`. It is the oracle
  for the tests and the "before" leg of `examples/x86_wall.rs` and the
  `bcj_x86_64k_reference` criterion bench.

**Byte identity** (`tests/x86_equivalence.rs`): native == reference for encode
and decode on every length 0..80 × 40 seeds × 6 PCs (including the 2^32 wrap),
on all 2^10 E8-neighbourhood patterns × 3 fillers, on 1 MiB code-like streams,
and on 5 pinned FNV-1a digests on fixed fixtures (frozen from the reference
backend). With `JUMPZIPPY_CORPUS=/tmp/7zippy-corpora/{squishy,silesia}` it also
sweeps every member up to 64 MiB, and all pass. The 7zippy suite (`ce4bb84`, default features, 7zz on PATH) built against this branch passes: 246 passed, 2 ignored. Separately, encode equals 7zz's
stored BCJ stream byte for byte on all 12 census members.

## 2. Umbrella level: the hop above the filter

`scripts/f50/hop_wall.py` measures `7zippy t` on bcj+copy minus `7zippy t` on
the copy twin, which is our whole BCJ hop including the bond-graph walk:

| member | hop before ms | hop after (this PR) ms | after + `take()` ms | jumpzippy native filter ms | 7zz hop ms |
|---|---:|---:|---:|---:|---:|
| ooffice | 11.4 | 9.1 | 6.6 | 2.6 | 3.8 |
| x-ray | 14.9 | 10.4 | 7.4 | 1.4 | 4.1 |
| markup.xml | 13.4 | 9.1 | 6.4 | 1.1 | 3.4 |
| winexe.exe | 7.0 | 5.0 | 3.6 | 1.0 | 2.3 |

Even after this PR, most of our hop is not the filter. It is full-stream
copies in `src/pipeline/mod.rs::eval_coder` (7zippy):

- `cache[dep_out].clone()` copies the whole inner coder output (6–8 MB, fresh
  pages) once per hop. Changing it to `.take()` is safe because the walk
  already enforces single-in/single-out coders. That change is worth 2.4–3.0 ms
  per member and closes the lane to **1.362×**, the LZMA band.
- `packed.to_vec()` for the head coder, and `Coder::decode(&[u8]) -> Vec`
  forcing jumpzippy to copy once more. A `decode_owned(Vec<u8>)` path calling
  `jumpzippy::x86::decode_in_place` would remove both.

These levers are 7zippy-side and are **not landed by this PR**, by the brief.
The take() number comes from a scratch clone in `/tmp`.

## 3. End-to-end lane walls (per member)

`scripts/f50/lane_wall.py`. Ours / best-of-`-mmt=1..4` 7zz `t`, median of 5:

| member | 7zz ms | before | after | LZMA2-only twin (after) |
|---|---:|---:|---:|---:|
| ooffice | 72.3 | 1.46 | 1.43 | 1.39 |
| reymont | 45.6 | 1.52 | 1.45 | 1.40 |
| sao | 128.4 | 1.49 | 1.46 | 1.43 |
| x-ray | 163.1 | 1.55 | 1.52 | 1.49 |
| xml | 21.5 | 1.51 | 1.39 | 1.28 |
| armexe.elf | 17.8 | 1.36 | 1.33 | 1.31 |
| engine.wasm | 13.6 | 1.31 | 1.28 | 1.26 |
| markup.xml | 55.5 | 1.51 | 1.44 | 1.37 |
| minjs.min.js | 31.4 | 1.45 | 1.39 | 1.33 |
| photo.jpg | 161.5 | 1.49 | 1.48 | 1.44 |
| symbols.dwarf | 13.2 | 1.31 | 1.27 | 1.26 |
| winexe.exe | 41.2 | 1.45 | 1.41 | 1.36 |
| **geomean** | | **1.449** | **1.402** | **1.358** |

Run to run, the "after" leg drifts about ±0.01 (a second run gave 1.401).
The chain_bcj writer lanes go through the same `jumpzippy::x86::decode` and
`eval_coder` hop, so they should see the same per-member millisecond savings.
They were not re-measured here.

## Reproduce

```sh
# 7zz + corpora (7zippy checkout): vendor/bin/7zz, /tmp/7zippy-corpora/{silesia,squishy}
for m in <members>; do
  7zz a -t7z -m0=bcj -m1=copy  -mmt=1        $W/$n.bcjcopy.7z $m
  7zz a -t7z -m0=copy -mf=off  -mmt=1        $W/$n.copy.7z    $m
  7zz a -t7z -m0=bcj -m1=lzma2 -mmt=1 -mx=5  $W/$n.lane.7z    $m
done
cargo run --release --example x86_wall -- <member> $W/<n>.bcjcopy.7z 31
ZZ=7zz WORK=$W python3 scripts/f50/filter_7zz.py <names...>
ZZ=7zz BEFORE=<7zippy@old> AFTER=<7zippy@new> WORK=$W python3 scripts/f50/lane_wall.py 5 <names...>
BEFORE=... AFTER=... WORK=$W python3 scripts/f50/hop_wall.py <names...>
JUMPZIPPY_CORPUS=/tmp/7zippy-corpora/squishy cargo test --release --test x86_equivalence
```
