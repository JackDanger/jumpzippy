//! BCJ filter for Intel IA-64 — converts bundle branch offsets to absolute addresses.
//!
//! The IA-64 BCJ filter processes 128-bit instruction bundles, converting relative
//! branch targets in B-type instructions to absolute addresses.
//!
//! Phase 1 backend: `lzma_rust2::filter::bcj::BcjWriter`/`BcjReader`.

use std::io::{Read, Write};

use lzma_rust2::filter::bcj::{BcjReader, BcjWriter};

/// Apply the IA-64 BCJ forward transform (relative → absolute addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut w = BcjWriter::new_ia64(Vec::new(), pc as usize);
    w.write_all(data).expect("BcjWriter ia64 write_all");
    w.finish().expect("BcjWriter ia64 finish")
}

/// Apply the IA-64 BCJ inverse transform (absolute → relative addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
    let cursor = std::io::Cursor::new(data);
    let mut r = BcjReader::new_ia64(cursor, pc as usize);
    let mut out = Vec::with_capacity(data.len());
    r.read_to_end(&mut out).expect("BcjReader ia64 read_to_end");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ia64_round_trip() {
        let data: Vec<u8> = (0u8..=255).cycle().take(512).collect();
        let encoded = encode(&data, 0);
        let decoded = decode(&encoded, 0);
        assert_eq!(decoded, data, "IA-64 BCJ round-trip failed");
    }

    #[test]
    fn ia64_empty_input() {
        assert_eq!(encode(&[], 0), vec![]);
        assert_eq!(decode(&[], 0), vec![]);
    }
}
