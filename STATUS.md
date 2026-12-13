# jumpzippy STATUS

**Current focus:** Confidence audit vs all known competitors (branch `audit/confidence-jumpzippy`, 2026-12-08). The standing-rule competitor inventory is closed: [study/confidence-audit-jumpzippy.md](study/confidence-audit-jumpzippy.md) — 7-Zip 26.06 C (anchored since Phase 0) and the xz 5.6 simple-filter family (`external/xz`, v5.6.4, vendored this audit, byte-identical on every aligned `pc`); no SIMD BCJ exists anywhere (both ecosystems suppress auto-vectorization on these loops); no BCJ assembly rides 7zz's asm decode path (`LzmaDecOpt.S` is the LZMA range decoder only). The 144-row grid (6 ISAs × 2 directions × 4 sections × 3 sizes) is `ours-under` on every row: closest any competitor gets is 0.94× (7-Zip C, x86 dense enc), xz's closest is 0.62× (ia64 exe enc).

**Phase 2 transforms are done (branch `perf/native-transforms`, 2026-12-07). All six BCJ transforms are native**, and every logical section (scan / dense convert / exe / text, 1/4/16 MiB, encode and decode) is under the vendored 7-Zip 26.06 C wall: x86 0.16–0.94×, ARM 0.30–0.45×, ARM-Thumb 0.19–0.47×, PPC 0.15–0.37×, SPARC 0.32–0.54×, IA-64 0.61–0.89×. The FFI anchor (`external/7zip`, `external/xz` git submodules, `--features ffi-anchor`) is the per-section floor and byte-identity oracle: [study/ffi-anchor.md](study/ffi-anchor.md), with per-ISA receipts in `study/`. lzma-rust2 remains only as the `<isa>::reference` oracle. The earlier x86 receipt is [docs/F50-bcj-decode-wall.md](docs/F50-bcj-decode-wall.md).

| Piece | Status |
|---|---|
| x86 encode/decode | ✅ native 64-byte-window NEON/SSE2 scan + `tz` hit walk; every section ≤ 0.94× the 7-Zip C wall ([study/x86.md](study/x86.md)); byte-identical to C, `x86::reference` and 7zz |
| ARM encode/decode | ✅ native 64-byte block scan + branchless vector convert; 0.30–0.45× the 7-Zip C wall on every section ([study/arm.md](study/arm.md)); byte-identical to C and `arm::reference` |
| ARM-Thumb encode/decode | ✅ native stateless 64-byte blocks (vector scan + branchless compose); 0.19–0.47× the 7-Zip C wall ([study/armt.md](study/armt.md)) |
| PowerPC encode/decode | ✅ native BE-word blocks; 0.15–0.37× the 7-Zip C wall ([study/ppc.md](study/ppc.md)) |
| IA-64 encode/decode | ✅ native 3-stage branch-free bundle blocks; 0.61–0.89× the 7-Zip C wall ([study/ia64.md](study/ia64.md)) |
| SPARC encode/decode | ✅ native BE-word blocks; 0.32–0.54× the 7-Zip C wall ([study/sparc.md](study/sparc.md)) |
| unit tests (all variants) | ✅ |
| C oracle (`tests/ffi_oracle.rs`, `--features ffi-anchor`) | ✅ all six ISAs byte-identical to 7-Zip 26.06 C on every aligned pc |
| umbrella (7zippy `b1845fb`, scratch build) | ✅ rides the native paths unchanged: 234 passed / 0 failed; BCJ lanes ≤ LZMA2 band with the in-place hop lever ([study/census-lanes.md](study/census-lanes.md)) |
| census BCJ lanes ≤ 1.00× 7zz | ❌ NO-GO from jumpzippy: bounded by the LZMA2 decode band (1.38× this build, 1.08× census v24) plus the umbrella hop; receipt in [study/census-lanes.md](study/census-lanes.md) |
| bcj_x86 census decode wall (mission jza-jz-decode-1) | ✅ TELEMETRY-ONLY: gates met at 7zippy main with no code change — decode 1.05× / x 0.95× geomean vs best-7zz, byte-exact 30/30 ([study/jza-jz-decode-1.md](study/jza-jz-decode-1.md)) |
| oracle (round-trip vs 7zz) | 🟡 x86: encode == 7zz's stored BCJ stream on the 12 census members (manual receipt, F50) |
| SIMD optimization (Phase 2) | ✅ portable autovectorized blocks; NEON/SSE2 window mask for x86 |
| bench | ✅ `benches/ffi_anchor.rs` (criterion vs C), `benches/section_grid.rs` (per-section vs C + xz), `scripts/census_lanes.py`, `examples/x86_wall.rs` |
| confidence audit vs all known competitors | ✅ `study/confidence-audit-jumpzippy.md`: inventory closed (7-Zip C + xz 5.6 vendored; no SIMD BCJ exists; no BCJ asm in 7zz), 144-row grid all `ours-under` |
| fuzz | ⬜ |

**Phase 1 backend:** `lzma-rust2 v0.16` BCJ filter module, kept only as `<isa>::reference`.
**Phase 2:** native implementations, all six done (receipts in `study/`).

**Open levers (umbrella-side, from F50):** 7zippy `eval_coder` clones the full inner stream per hop
(`clone()`→`take()` measured −2.4…3.0 ms/member, lane 1.402× → 1.362× = the LZMA-only band);
a `decode_owned` path calling `x86::decode_in_place` would drop two more full-stream copies.

Symbols: ⬜ not started, 🟡 in progress, ✅ done, ❌ blocked.
