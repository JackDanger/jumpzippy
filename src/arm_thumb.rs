//! BCJ filter for ARM Thumb/Thumb-2 — converts BL/BLX offsets to absolute addresses.
//!
//! The ARM Thumb BCJ filter targets 16/32-bit Thumb BL and BLX instructions.
//!
//! Phase 1 backend: `lzma_rust2::filter::bcj::BcjWriter`/`BcjReader`.

use std::io::{Read, Write};

use lzma_rust2::filter::bcj::{BcjReader, BcjWriter};

/// Apply the ARM Thumb BCJ forward transform (relative → absolute addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut w = BcjWriter::new_arm_thumb(Vec::new(), pc as usize);
    w.write_all(data).expect("BcjWriter arm_thumb write_all");
    w.finish().expect("BcjWriter arm_thumb finish")
}

/// Apply the ARM Thumb BCJ inverse transform (absolute → relative addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
    let cursor = std::io::Cursor::new(data);
    let mut r = BcjReader::new_arm_thumb(cursor, pc as usize);
    let mut out = Vec::with_capacity(data.len());
    r.read_to_end(&mut out)
        .expect("BcjReader arm_thumb read_to_end");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arm_thumb_round_trip() {
        let data: Vec<u8> = (0u8..=255).cycle().take(512).collect();
        let encoded = encode(&data, 0);
        let decoded = decode(&encoded, 0);
        assert_eq!(decoded, data, "ARM Thumb BCJ round-trip failed");
    }

    #[test]
    fn arm_thumb_empty_input() {
        assert_eq!(encode(&[], 0), vec![]);
        assert_eq!(decode(&[], 0), vec![]);
    }
}
