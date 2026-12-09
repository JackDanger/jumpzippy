# jumpzippy

Pure-Rust BCJ (Branch/Call/Jump) filters for x86, ARM, ARM-Thumb, PowerPC, IA-64, and SPARC,
part of the [7zippy](https://github.com/JackDanger/7zippy) umbrella of pure-Rust compression codecs.

BCJ filters are pre-conditioners used in 7z archives before LZMA/LZMA2 compression.
They convert architecture-specific relative branch offsets to absolute addresses,
increasing byte repetition and improving compression ratio.

All six transforms are native, single-pass and in-place (`<isa>::{encode,decode}_in_place`),
and each is at or under the vendored 7-Zip C converter on every section (see `study/`).
See [STATUS.md](./STATUS.md) for the current implementation state.

## Usage

```rust
// Encode (forward transform: relative → absolute addresses)
let data: Vec<u8> = (0u8..=255).cycle().take(256).collect();
let encoded = jumpzippy::x86::encode(&data, 0);

// Decode (inverse transform: absolute → relative addresses)
let decoded = jumpzippy::x86::decode(&encoded, 0);
assert_eq!(decoded, data);
```

## Supported ISAs

| Module | Architecture |
|--------|-------------|
| `jumpzippy::x86` | x86/x86_64 CALL/JMP |
| `jumpzippy::arm` | ARM 32-bit B/BL |
| `jumpzippy::arm_thumb` | ARM Thumb/Thumb-2 BL/BLX |
| `jumpzippy::ppc` | PowerPC B/BL |
| `jumpzippy::ia64` | Intel IA-64 bundles |
| `jumpzippy::sparc` | SPARC CALL/JMPL |

## Build & Test

```sh
cargo build
cargo test
cargo bench --no-run   # verify bench targets compile

# FFI anchor (bench/test-only 7-Zip C + xz oracles):
git submodule update --init --depth 1 external/7zip external/xz
cargo test --release --features ffi-anchor --test ffi_oracle
cargo bench --features ffi-anchor --bench section_grid -- arm
```
