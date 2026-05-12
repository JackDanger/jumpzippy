# jumpzippy STATUS

**Current focus:** Phase 1 wrapper complete (lzma-rust2 BCJ backend). Phase 2: native SIMD-optimized implementations.

| Piece | Status |
|---|---|
| x86 encode/decode | ✅ (lzma-rust2 backend) |
| ARM encode/decode | ✅ (lzma-rust2 backend) |
| ARM-Thumb encode/decode | ✅ (lzma-rust2 backend) |
| PowerPC encode/decode | ✅ (lzma-rust2 backend) |
| IA-64 encode/decode | ✅ (lzma-rust2 backend) |
| SPARC encode/decode | ✅ (lzma-rust2 backend) |
| unit tests (all variants) | ✅ |
| oracle (round-trip vs 7zz) | ⬜ |
| SIMD optimization (Phase 2) | ⬜ |
| bench | ⬜ |
| fuzz | ⬜ |

**Phase 1 backend:** `lzma-rust2 v0.16` BCJ filter module.
**Phase 2:** Replace with native SIMD-optimized implementations.

Symbols: ⬜ not started, 🟡 in progress, ✅ done, ❌ blocked.
