//! BCJ filter for ARM 32-bit — converts B/BL relative offsets to absolute addresses.
//!
//! The ARM BCJ filter targets 32-bit ARM branch instructions (B and BL), converting
//! the 24-bit relative offset to an absolute address. This increases byte repetition
//! for subsequent LZMA/LZMA2 compression.
//!
//! Phase 1 backend: `lzma_rust2::filter::bcj::BcjWriter`/`BcjReader`.

use std::io::{Read, Write};

use lzma_rust2::filter::bcj::{BcjReader, BcjWriter};

/// Apply the ARM BCJ forward transform (relative → absolute addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut w = BcjWriter::new_arm(Vec::new(), pc as usize);
    w.write_all(data).expect("BcjWriter arm write_all");
    w.finish().expect("BcjWriter arm finish")
}

/// Apply the ARM BCJ inverse transform (absolute → relative addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
    let cursor = std::io::Cursor::new(data);
    let mut r = BcjReader::new_arm(cursor, pc as usize);
    let mut out = Vec::with_capacity(data.len());
    r.read_to_end(&mut out).expect("BcjReader arm read_to_end");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arm_round_trip() {
        let data: Vec<u8> = (0u8..=255).cycle().take(512).collect();
        let encoded = encode(&data, 0);
        let decoded = decode(&encoded, 0);
        assert_eq!(decoded, data, "ARM BCJ round-trip failed");
    }

    #[test]
    fn arm_empty_input() {
        assert_eq!(encode(&[], 0), vec![]);
        assert_eq!(decode(&[], 0), vec![]);
    }
}
