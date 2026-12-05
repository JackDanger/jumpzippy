# jumpzippy STATUS

**Current focus:** Phase 2 started — x86 is native (F50, 2026-12-05: filter 1.9–5.4× faster than the Phase 1 path, bcj_x86 lane wall 1.449× → 1.402× vs 7zz; receipt [docs/F50-bcj-decode-wall.md](docs/F50-bcj-decode-wall.md)). Other ISAs still on lzma-rust2.

| Piece | Status |
|---|---|
| x86 encode/decode | ✅ native single-pass in-place + SWAR scan; byte-identical to lzma-rust2 (`x86::reference`) and 7zz |
| ARM encode/decode | ✅ (lzma-rust2 backend) |
| ARM-Thumb encode/decode | ✅ (lzma-rust2 backend) |
| PowerPC encode/decode | ✅ (lzma-rust2 backend) |
| IA-64 encode/decode | ✅ (lzma-rust2 backend) |
| SPARC encode/decode | ✅ (lzma-rust2 backend) |
| unit tests (all variants) | ✅ |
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
