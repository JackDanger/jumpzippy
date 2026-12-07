//! BCJ filter for PowerPC — converts branch offsets to absolute addresses.
//!
//! The PowerPC BCJ filter targets the B (branch) and BL (branch-and-link) instructions,
//! converting the 26-bit relative offset to an absolute address.
//!
//! ## Native backend (Phase 2)
//!
//! [`encode`]/[`decode`] run jumpzippy's own single-pass, in-place transform
//! ([`encode_in_place`]/[`decode_in_place`]), modelled on 7-Zip's
//! `z7_BranchConv_PPC` (`C/Bra.c`): the stream is 4-byte aligned **big-endian**
//! words (a trailing partial word is never converted); a word with
//! `(w & 0xFC000003) == 0x48000001` (`bl`, AA=0, LK=1) has its 26-bit
//! byte offset converted relative to `pc + i`.
//! The converter is stateless, so it runs like [`crate::arm`]:
//! - **scan**: 64-byte blocks, a `u32` min-reduction "any site" test
//!   (vectorized); site-free blocks are skipped without a store.
//! - **convert**: a branchless per-word select over a hit block.
//!
//! The arithmetic is the Phase 1 `lzma_rust2` / XZ formulation, equal to
//! 7-Zip's on every 4-aligned `pc` (the only kind either container format
//! produces), keeping the Phase 1 output for an unaligned `pc` too.
//! [`reference`] keeps that backend for the equivalence tests and benches.

/// Apply the PowerPC BCJ forward transform (relative → absolute addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut out = data.to_vec();
    encode_in_place(&mut out, pc);
    out
}

/// Apply the PowerPC BCJ inverse transform (absolute → relative addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut out = data.to_vec();
    decode_in_place(&mut out, pc);
    out
}

/// In-place PowerPC BCJ forward transform over a whole stream.
pub fn encode_in_place(buf: &mut [u8], pc: u64) {
    code::<true>(buf, pc);
}

/// In-place PowerPC BCJ inverse transform over a whole stream.
pub fn decode_in_place(buf: &mut [u8], pc: u64) {
    code::<false>(buf, pc);
}

/// The Phase 1 `lzma_rust2` streaming backend, kept as the byte-identity
/// oracle for tests and as the "before" leg of the benches.
#[doc(hidden)]
pub mod reference {
    use std::io::{Read, Write};

    use lzma_rust2::filter::bcj::{BcjReader, BcjWriter};

    pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
        let mut w = BcjWriter::new_ppc(Vec::new(), pc as usize);
        w.write_all(data).expect("BcjWriter ppc write_all");
        w.finish().expect("BcjWriter ppc finish")
    }

    pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
        let cursor = std::io::Cursor::new(data);
        let mut r = BcjReader::new_ppc(cursor, pc as usize);
        let mut out = Vec::with_capacity(data.len());
        r.read_to_end(&mut out).expect("BcjReader ppc read_to_end");
        out
    }
}

const BLOCK: usize = 64;
const WORDS: usize = BLOCK / 4;

/// Zero iff big-endian word `w` is a site.
#[inline(always)]
fn not_site(w: u32) -> u32 {
    (w & 0xFC00_0003) ^ 0x4800_0001
}

/// Convert one word if it is a site. `p` = pc + byte offset (mod 2^32).
#[inline(always)]
fn conv<const ENCODE: bool>(w: u32, p: u32) -> u32 {
    let s = w & 0x03FF_FFFC;
    let d = if ENCODE {
        s.wrapping_add(p)
    } else {
        s.wrapping_sub(p)
    };
    // lzma-rust2: b3' = (b3 & 3) | d as u8, i.e. LK stays set.
    let new = 0x4800_0001 | (d & 0x03FF_FFFF);
    if not_site(w) == 0 {
        new
    } else {
        w
    }
}

#[inline(always)]
fn word(b: &[u8], k: usize) -> u32 {
    u32::from_be_bytes(b[4 * k..4 * k + 4].try_into().unwrap())
}

#[inline(always)]
fn block_has_site(b: &[u8; BLOCK]) -> bool {
    let mut m = u32::MAX;
    for k in 0..WORDS {
        m = m.min(not_site(word(b, k)));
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
        b[4 * k..4 * k + 4].copy_from_slice(&w.to_be_bytes());
    }
}

fn code<const ENCODE: bool>(buf: &mut [u8], pc: u64) {
    let (blocks, tail) = buf.as_chunks_mut::<BLOCK>();
    let mut p = pc as u32;
    for b in blocks {
        if block_has_site(b) {
            convert_block::<ENCODE>(b, p);
        }
        p = p.wrapping_add(BLOCK as u32);
    }
    for w in tail.as_chunks_mut::<4>().0 {
        *w = conv::<ENCODE>(u32::from_be_bytes(*w), p).to_be_bytes();
        p = p.wrapping_add(4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ppc_round_trip() {
        let data: Vec<u8> = (0u8..=255).cycle().take(512).collect();
        let encoded = encode(&data, 0);
        let decoded = decode(&encoded, 0);
        assert_eq!(decoded, data, "PowerPC BCJ round-trip failed");
    }

    #[test]
    fn ppc_empty_input() {
        assert_eq!(encode(&[], 0), vec![]);
        assert_eq!(decode(&[], 0), vec![]);
    }

    #[test]
    fn ppc_matches_reference_on_site_runs() {
        // Every word a site (both forms), lengths straddling the block
        // edge, unaligned and wrapping pc.
        for n in [0usize, 3, 4, 7, 60, 64, 67, 68, 128, 200, 1027] {
            let d: Vec<u8> = (0..n)
                .map(|i| match i % 4 {
                    0 => 0x48 | (i as u8 & 3),
                    3 => 0x01 | (i as u8 & 0xFC),
                    _ => (i * 37) as u8,
                })
                .collect();
            for pc in [0u64, 1, 2, 3, 4, 0xFFFF_FFFC, 0x1_0000_0003] {
                assert_eq!(encode(&d, pc), reference::encode(&d, pc), "n={n} pc={pc}");
                assert_eq!(decode(&d, pc), reference::decode(&d, pc), "n={n} pc={pc}");
            }
        }
    }
}
