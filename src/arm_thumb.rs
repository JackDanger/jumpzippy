//! BCJ filter for ARM Thumb/Thumb-2 — converts BL/BLX offsets to absolute addresses.
//!
//! The ARM Thumb BCJ filter targets 16/32-bit Thumb BL and BLX instructions.
//!
//! ## Native backend (Phase 2)
//!
//! [`encode`]/[`decode`] run jumpzippy's own single-pass, in-place transform
//! ([`encode_in_place`]/[`decode_in_place`]), modelled on 7-Zip's
//! `z7_BranchConv_ARMT` (`C/Bra.c`). The stream is little-endian halfwords;
//! a BL site at even offset `i` (`i + 4 <= len`) is a halfword with prefix
//! `11110` followed by one with prefix `11111`, and its 22-bit halfword
//! offset is converted relative to `pc + i + 4`.
//!
//! The C skips the second halfword after a site. That skip never changes the
//! result: a site's second halfword has prefix `11111`, so it can't start a
//! site itself, and the rewrite keeps both prefixes. The site set is a pure
//! function of the input, so the transform is stateless and runs in
//! 64-byte blocks:
//! - **scan**: a vectorized "any site" test per block; site-free blocks are
//!   skipped without a store.
//! - **convert**: a branchless per-halfword compose,
//!   `new[k] = site[k] ? hi(k) : site[k-1] ? lo(k-1) : h[k]`.
//!
//! The arithmetic is the Phase 1 `lzma_rust2` / XZ formulation
//! `((offset22 << 1) ± (pc + i + 4)) >> 1`, equal to 7-Zip's on every even
//! `pc` (the only kind either container format produces), and it keeps the
//! Phase 1 output for an odd `pc`. [`reference`] keeps that backend.

/// Apply the ARM Thumb BCJ forward transform (relative → absolute addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut out = data.to_vec();
    encode_in_place(&mut out, pc);
    out
}

/// Apply the ARM Thumb BCJ inverse transform (absolute → relative addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut out = data.to_vec();
    decode_in_place(&mut out, pc);
    out
}

/// In-place ARM Thumb BCJ forward transform over a whole stream.
pub fn encode_in_place(buf: &mut [u8], pc: u64) {
    armt_code::<true>(buf, pc);
}

/// In-place ARM Thumb BCJ inverse transform over a whole stream.
pub fn decode_in_place(buf: &mut [u8], pc: u64) {
    armt_code::<false>(buf, pc);
}

/// The Phase 1 `lzma_rust2` streaming backend, kept as the byte-identity
/// oracle for tests and as the "before" leg of the benches.
#[doc(hidden)]
pub mod reference {
    use std::io::{Read, Write};

    use lzma_rust2::filter::bcj::{BcjReader, BcjWriter};

    pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
        let mut w = BcjWriter::new_arm_thumb(Vec::new(), pc as usize);
        w.write_all(data).expect("BcjWriter arm_thumb write_all");
        w.finish().expect("BcjWriter arm_thumb finish")
    }

    pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
        let cursor = std::io::Cursor::new(data);
        let mut r = BcjReader::new_arm_thumb(cursor, pc as usize);
        let mut out = Vec::with_capacity(data.len());
        r.read_to_end(&mut out)
            .expect("BcjReader arm_thumb read_to_end");
        out
    }
}

/// Bytes of site starts per block; a block reads/writes 2 more (the second
/// halfword of a site starting at its last halfword).
const BLOCK: usize = 64;
const HW: usize = BLOCK / 2;

#[inline(always)]
fn is_hi(h: u16) -> bool {
    h & 0xF800 == 0xF000
}

#[inline(always)]
fn is_lo(h: u16) -> bool {
    h & 0xF800 == 0xF800
}

/// The converted (hi, lo) halfwords of a site; `p` = pc + 4 + i (mod 2^32).
#[inline(always)]
fn conv<const ENCODE: bool>(hi: u16, lo: u16, p: u32) -> (u16, u16) {
    let src = ((u32::from(hi) & 0x7FF) << 12) | ((u32::from(lo) & 0x7FF) << 1);
    let d = if ENCODE {
        src.wrapping_add(p)
    } else {
        src.wrapping_sub(p)
    } >> 1;
    (
        0xF000 | ((d >> 11) & 0x7FF) as u16,
        0xF800 | (d & 0x7FF) as u16,
    )
}

#[inline(always)]
fn hw(b: &[u8], k: usize) -> u16 {
    u16::from_le_bytes(b[2 * k..2 * k + 2].try_into().unwrap())
}

/// Zero iff halfwords (a, b) are a site (prefixes 11110, 11111).
#[inline(always)]
fn not_site(a: u16, b: u16) -> u16 {
    ((a & 0xF800) ^ 0xF000) | ((b & 0xF800) ^ 0xF800)
}

#[inline(always)]
fn block<const ENCODE: bool>(b: &mut [u8; BLOCK + 2], p: u32) {
    // Scan: u16 min-reduction over two overlapping halfword streams
    // (vectorizes to and/eor/orr/umin + one uminv per block).
    let mut m = u16::MAX;
    for k in 0..HW {
        m = m.min(not_site(hw(b, k), hw(b, k + 1)));
    }
    if m != 0 {
        return;
    }
    // Convert: branchless compose over the block's 33 halfwords.
    let mut out = [0u16; HW + 1];
    let mut prev_site = false; // a site starting at k - 1
    let mut prev_lo = 0u16;
    for (k, o) in out.iter_mut().enumerate().take(HW) {
        let (a, c) = (hw(b, k), hw(b, k + 1));
        let site = not_site(a, c) == 0;
        let (nh, nl) = conv::<ENCODE>(a, c, p.wrapping_add(2 * k as u32));
        *o = if site {
            nh
        } else if prev_site {
            prev_lo
        } else {
            a
        };
        prev_site = site;
        prev_lo = nl;
    }
    out[HW] = if prev_site { prev_lo } else { hw(b, HW) };
    for (k, o) in out.iter().enumerate() {
        b[2 * k..2 * k + 2].copy_from_slice(&o.to_le_bytes());
    }
}

fn armt_code<const ENCODE: bool>(buf: &mut [u8], pc: u64) {
    let len = buf.len();
    let base = (pc as u32).wrapping_add(4);
    let mut j = 0usize;
    while j + BLOCK + 2 <= len {
        let b: &mut [u8; BLOCK + 2] = (&mut buf[j..j + BLOCK + 2]).try_into().unwrap();
        block::<ENCODE>(b, base.wrapping_add(j as u32));
        j += BLOCK;
    }
    // tail: site starts at even i >= j with i + 4 <= len
    let mut i = j;
    while i + 4 <= len {
        let hi = u16::from_le_bytes([buf[i], buf[i + 1]]);
        let lo = u16::from_le_bytes([buf[i + 2], buf[i + 3]]);
        if is_hi(hi) && is_lo(lo) {
            let (a, c) = conv::<ENCODE>(hi, lo, base.wrapping_add(i as u32));
            buf[i..i + 2].copy_from_slice(&a.to_le_bytes());
            buf[i + 2..i + 4].copy_from_slice(&c.to_le_bytes());
            i += 4;
        } else {
            i += 2;
        }
    }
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

    #[test]
    fn arm_thumb_matches_reference_on_bl_runs() {
        // BL pairs at every halfword phase, back-to-back pairs, lone
        // prefixes, lengths straddling the block edge (64 + 2), odd lengths.
        for n in [
            0usize, 1, 3, 4, 5, 63, 64, 65, 66, 67, 68, 130, 131, 200, 1027,
        ] {
            for phase in 0..4usize {
                let d: Vec<u8> = (0..n)
                    .map(|i| match (i + phase) % 6 {
                        1 => 0xF0 | (i as u8 & 7),
                        3 => 0xF8 | (i as u8 & 7),
                        5 if i % 7 == 0 => 0xF0,
                        _ => (i * 37) as u8,
                    })
                    .collect();
                for pc in [0u64, 1, 2, 3, 0xFFFF_FFFE, 0x1_0000_0001] {
                    assert_eq!(
                        encode(&d, pc),
                        reference::encode(&d, pc),
                        "n={n} ph={phase} pc={pc}"
                    );
                    assert_eq!(
                        decode(&d, pc),
                        reference::decode(&d, pc),
                        "n={n} ph={phase} pc={pc}"
                    );
                }
            }
        }
    }
}
