//! jumpzippy — Pure-Rust BCJ (Branch/Call/Jump) filters, part of the 7zippy umbrella.
//!
//! BCJ filters are pre-conditioners that convert architecture-specific relative
//! branch offsets to absolute addresses, making byte patterns more repetitive
//! and thus improving subsequent compression (typically LZMA).
//!
//! ## Backends
//!
//! [`x86`], [`arm`], [`arm_thumb`], [`ppc`] and [`sparc`] run jumpzippy's native single-pass in-place transforms
//! (Phase 2). [`ia64`] still wraps `lzma-rust2`'s BCJ filters (Phase 1).
//!
//! ## Supported architectures
//!
//! - [`x86`] — x86/x86_64 CALL/JMP instruction conversion
//! - [`arm`] — ARM 32-bit branch instruction conversion
//! - [`arm_thumb`] — ARM Thumb/Thumb-2 branch instruction conversion
//! - [`ppc`] — PowerPC branch instruction conversion
//! - [`ia64`] — Intel IA-64 bundle instruction conversion
//! - [`sparc`] — SPARC CALL/JMPL instruction conversion
//!
//! ## Usage
//!
//! ```rust
//! // Encode (forward transform: relative → absolute addresses)
//! let data: Vec<u8> = (0u8..=255).cycle().take(256).collect();
//! let encoded = jumpzippy::x86::encode(&data, 0);
//! // Decode (inverse transform: absolute → relative addresses)
//! let decoded = jumpzippy::x86::decode(&encoded, 0);
//! assert_eq!(decoded, data);
//! ```

#![deny(unsafe_op_in_unsafe_fn)]

pub mod arm;
pub mod arm_thumb;
pub mod error;
pub mod ia64;
pub mod ppc;
pub mod sparc;
pub mod x86;
