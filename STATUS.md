# jumpzippy STATUS

**Current focus:** Phase 2 started — x86 is native (F50, 2026-12-05: filter 1.9–5.4× faster than the Phase 1 path, bcj_x86 lane wall 1.449× → 1.402× vs 7zz; receipt [docs/F50-bcj-decode-wall.md](docs/F50-bcj-decode-wall.md)). ARM native (2026-12-07, every section ≤ 0.45× the vendored 7-Zip C: [study/arm.md](study/arm.md)). The FFI anchor (vendored 7-Zip C in `external/7zip`, `--features ffi-anchor`) is the per-section floor: [study/ffi-anchor.md](study/ffi-anchor.md). ARM-Thumb native (0.19–0.47× C, [study/armt.md](study/armt.md)). PPC (0.15–0.37×) and SPARC (0.32–0.54×) native. Remaining on lzma-rust2: IA-64. x86 realigned: dense 2.9× → 0.89–0.94× C, exe 0.31×, scan 0.16× ([study/x86.md](study/x86.md)).

| Piece | Status |
|---|---|
| x86 encode/decode | ✅ native 64-byte-window NEON/SSE2 scan + `tz` hit walk; every section ≤ 0.94× the 7-Zip C wall ([study/x86.md](study/x86.md)); byte-identical to C, `x86::reference` and 7zz |
| ARM encode/decode | ✅ native 64-byte block scan + branchless vector convert; 0.30–0.45× the 7-Zip C wall on every section ([study/arm.md](study/arm.md)); byte-identical to C and `arm::reference` |
| ARM-Thumb encode/decode | ✅ native stateless 64-byte blocks (vector scan + branchless compose); 0.19–0.47× the 7-Zip C wall ([study/armt.md](study/armt.md)) |
| PowerPC encode/decode | ✅ native BE-word blocks; 0.15–0.37× the 7-Zip C wall ([study/ppc.md](study/ppc.md)) |
| IA-64 encode/decode | ✅ (lzma-rust2 backend) |
| SPARC encode/decode | ✅ native BE-word blocks; 0.32–0.54× the 7-Zip C wall ([study/sparc.md](study/sparc.md)) |
| unit tests (all variants) | ✅ |
| C oracle (`tests/ffi_oracle.rs`, `--features ffi-anchor`) | ✅ all six ISAs byte-identical to 7-Zip 26.06 C on every aligned pc |
| oracle (round-trip vs 7zz) | 🟡 x86: encode == 7zz's stored BCJ stream on the 12 census members (manual receipt, F50) |
| SIMD optimization (Phase 2) | ⬜ |
| bench | 🟡 criterion decode (native vs reference) + `examples/x86_wall.rs` filter wall |
| fuzz | ⬜ |

**Phase 1 backend:** `lzma-rust2 v0.16` BCJ filter module.
**Phase 2:** Replace with native implementations (x86 done).

**Open levers (umbrella-side, from F50):** 7zippy `eval_coder` clones the full inner stream per hop
(`clone()`→`take()` measured −2.4…3.0 ms/member, lane 1.402× → 1.362× = the LZMA-only band);
a `decode_owned` path calling `x86::decode_in_place` would drop two more full-stream copies.

Symbols: ⬜ not started, 🟡 in progress, ✅ done, ❌ blocked.
