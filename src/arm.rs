//! BCJ filter for ARM 32-bit — converts B/BL relative offsets to absolute addresses.
//!
//! The ARM BCJ filter targets 32-bit ARM branch instructions (B and BL), converting
//! the 24-bit relative offset to an absolute address. This increases byte repetition
//! for subsequent LZMA/LZMA2 compression.
//!
//! ## Native backend (Phase 2)
//!
//! [`encode`]/[`decode`] run jumpzippy's own single-pass, in-place transform
//! ([`encode_in_place`]/[`decode_in_place`]), modelled on 7-Zip's
//! `z7_BranchConv_ARM` (`C/Bra.c`): the stream is a sequence of 4-byte
//! aligned little-endian words (a trailing partial word is never converted),
//! and a word whose top byte is `0xEB` (BL, condition "always") has its
//! 24-bit word offset converted relative to `pc + i + 8`. The converter is
//! stateless, so each word is independent.
//!
//! Two sections, both portable safe Rust that LLVM vectorizes:
//! - **scan**: 64-byte blocks are tested for any `0xEB` top byte; blocks
//!   with no site are skipped without a store.
//! - **convert**: a block with a site is rewritten with a branchless
//!   per-word select (`site ? converted : word`), so a realistic 1-in-10
//!   site density costs no branch mispredictions.
//!
//! The byte arithmetic follows the Phase 1 `lzma_rust2` / XZ formulation,
//! `((offset24 << 2) ± (pc + i + 8)) >> 2`, which equals 7-Zip's
//! `offset24 ± ((pc + i + 8) >> 2)` on every 4-aligned `pc` (the only kind
//! either container format produces) and keeps the Phase 1 output for an
//! unaligned `pc` too. [`reference`] keeps that backend for the
//! equivalence tests and benches.

/// Apply the ARM BCJ forward transform (relative → absolute addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut out = data.to_vec();
    encode_in_place(&mut out, pc);
    out
}

/// Apply the ARM BCJ inverse transform (absolute → relative addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut out = data.to_vec();
    decode_in_place(&mut out, pc);
    out
}

/// In-place ARM BCJ forward transform over a whole stream.
pub fn encode_in_place(buf: &mut [u8], pc: u64) {
    arm_code::<true>(buf, pc);
}

/// In-place ARM BCJ inverse transform over a whole stream.
pub fn decode_in_place(buf: &mut [u8], pc: u64) {
    arm_code::<false>(buf, pc);
}

/// The Phase 1 `lzma_rust2` streaming backend, kept as the byte-identity
/// oracle for tests and as the "before" leg of the benches.
#[doc(hidden)]
pub mod reference {
    use std::io::{Read, Write};

    use lzma_rust2::filter::bcj::{BcjReader, BcjWriter};

    pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
        let mut w = BcjWriter::new_arm(Vec::new(), pc as usize);
        w.write_all(data).expect("BcjWriter arm write_all");
        w.finish().expect("BcjWriter arm finish")
    }

    pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
        let cursor = std::io::Cursor::new(data);
        let mut r = BcjReader::new_arm(cursor, pc as usize);
        let mut out = Vec::with_capacity(data.len());
        r.read_to_end(&mut out).expect("BcjReader arm read_to_end");
        out
    }
}

const BLOCK: usize = 64;
const WORDS: usize = BLOCK / 4;

/// Convert one word if it is a BL site. `p` = pc + 8 + byte offset (mod 2^32).
#[inline(always)]
fn conv<const ENCODE: bool>(w: u32, p: u32) -> u32 {
    let s = w << 2;
    let d = if ENCODE {
        s.wrapping_add(p)
    } else {
        s.wrapping_sub(p)
    };
    let new = ((d >> 2) & 0x00FF_FFFF) | 0xEB00_0000;
    if w >> 24 == 0xEB {
        new
    } else {
        w
    }
}

#[inline(always)]
fn word(b: &[u8], k: usize) -> u32 {
    u32::from_le_bytes(b[4 * k..4 * k + 4].try_into().unwrap())
}

#[inline(always)]
fn block_has_site(b: &[u8; BLOCK]) -> bool {
    // min-reduction of (top byte ^ 0xEB): zero iff some word is a site.
    // (Vectorizes to eor/ushr/umin + one horizontal uminv per block.)
    let mut m = u32::MAX;
    for k in 0..WORDS {
        m = m.min((word(b, k) >> 24) ^ 0xEB);
    }
    m == 0
}

#[inline(always)]
fn convert_block<const ENCODE: bool>(b: &mut [u8; BLOCK], p: u32) {
    let mut w = [0u32; WORDS];
    for (k, w) in w.iter_mut().enumerate() {
        *w = conv::<ENCODE>(word(b, k), p.wrapping_add(4 * k as u32));
    }
    for (k, w) in w.iter().enumerate() {
        b[4 * k..4 * k + 4].copy_from_slice(&w.to_le_bytes());
    }
}

fn arm_code<const ENCODE: bool>(buf: &mut [u8], pc: u64) {
    // 7-Zip: `size &= ~3` — a trailing partial word is never converted.
    let base = (pc as u32).wrapping_add(8);
    let (blocks, tail) = buf.as_chunks_mut::<BLOCK>();
    let mut p = base;
    for b in blocks {
        if block_has_site(b) {
            convert_block::<ENCODE>(b, p);
        }
        p = p.wrapping_add(BLOCK as u32);
    }
    for w in tail.as_chunks_mut::<4>().0 {
        *w = conv::<ENCODE>(u32::from_le_bytes(*w), p).to_le_bytes();
        p = p.wrapping_add(4);
    }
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

    #[test]
    fn arm_matches_reference_on_bl_runs() {
        // Every word a BL, every pc phase, lengths straddling block edges.
        for n in [0usize, 3, 4, 7, 60, 64, 67, 68, 128, 200, 1027] {
            let d: Vec<u8> = (0..n)
                .map(|i| if i % 4 == 3 { 0xEB } else { (i * 37) as u8 })
                .collect();
            for pc in [0u64, 1, 2, 3, 4, 0xFFFF_FFFC, 0x1_0000_0003] {
                assert_eq!(encode(&d, pc), reference::encode(&d, pc), "n={n} pc={pc}");
                assert_eq!(decode(&d, pc), reference::decode(&d, pc), "n={n} pc={pc}");
            }
        }
    }
}
