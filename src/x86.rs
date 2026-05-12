//! BCJ filter for x86/x86_64 — converts CALL/JMP relative offsets to absolute addresses.
//!
//! The x86 BCJ filter targets the `E8` (CALL near) and `E9` (JMP near) instructions,
//! which encode a 32-bit relative offset. Converting to absolute addresses makes the
//! 4-byte operands more repetitive (e.g. all calls to the same function share a value),
//! improving the subsequent LZMA/LZMA2 compression ratio.
//!
//! Phase 1 backend: `lzma_rust2::filter::bcj::BcjWriter`/`BcjReader`.

use std::io::{Read, Write};

use lzma_rust2::filter::bcj::{BcjReader, BcjWriter};

/// Apply the x86 BCJ forward transform (relative → absolute addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut w = BcjWriter::new_x86(Vec::new(), pc as usize);
    w.write_all(data).expect("BcjWriter x86 write_all");
    w.finish().expect("BcjWriter x86 finish")
}

/// Apply the x86 BCJ inverse transform (absolute → relative addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
    let cursor = std::io::Cursor::new(data);
    let mut r = BcjReader::new_x86(cursor, pc as usize);
    let mut out = Vec::with_capacity(data.len());
    r.read_to_end(&mut out).expect("BcjReader x86 read_to_end");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x86_round_trip() {
        // BCJ is self-inverse: decode(encode(x)) == x
        let data: Vec<u8> = (0u8..=255).cycle().take(512).collect();
        let encoded = encode(&data, 0);
        let decoded = decode(&encoded, 0);
        assert_eq!(decoded, data, "x86 BCJ round-trip failed");
    }

    #[test]
    fn x86_empty_input() {
        assert_eq!(encode(&[], 0), vec![]);
        assert_eq!(decode(&[], 0), vec![]);
    }

    #[test]
    fn x86_nonzero_pc() {
        let data: Vec<u8> = (0u8..=255).cycle().take(256).collect();
        let encoded = encode(&data, 0x1000);
        let decoded = decode(&encoded, 0x1000);
        assert_eq!(decoded, data, "x86 BCJ round-trip with pc=0x1000 failed");
    }
}
