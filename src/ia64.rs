//! BCJ filter for Intel IA-64 — converts bundle branch offsets to absolute addresses.
//!
//! The IA-64 BCJ filter processes 128-bit instruction bundles, converting relative
//! branch targets in B-type instructions to absolute addresses.
//!
//! ## Native backend (Phase 2)
//!
//! [`encode`]/[`decode`] run jumpzippy's own single-pass, in-place transform
//! ([`encode_in_place`]/[`decode_in_place`]), modelled on 7-Zip's
//! `z7_BranchConv_IA64` (`C/Bra.c`). Every whole 16-byte bundle is
//! independent: its template (bits 0..5) enables slots `m-1..=2` where
//! `m = (0x334b0000 >> (t & 0x1e)) & 3`, and an enabled 41-bit slot with
//! opcode (bits 37..41) `5` and btype (bits 9..12) `0` has its 21-bit
//! immediate converted relative to `pc + i` in 16-byte units.
//!
//! 256-byte blocks (16 bundles) run three stages, each skipping the next
//! when it finds nothing:
//! - **template filter**: the enabled-slot set per template is a 3-bit field
//!   of one packed constant, so there's no table load and no branch per bundle;
//! - **slot check**: opcode/btype of every enabled slot, still branch-free;
//! - **convert**: only bundles with a real site.
//!
//! The arithmetic is the Phase 1 `lzma_rust2` / XZ formulation
//! `((imm21 << 4) ± (pc + i)) >> 4`, equal to 7-Zip's on every 16-aligned
//! `pc` (the only kind either container format produces), keeping the Phase 1
//! output for an unaligned `pc`. [`reference`] keeps that backend.

/// Apply the IA-64 BCJ forward transform (relative → absolute addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut out = data.to_vec();
    encode_in_place(&mut out, pc);
    out
}

/// Apply the IA-64 BCJ inverse transform (absolute → relative addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut out = data.to_vec();
    decode_in_place(&mut out, pc);
    out
}

/// In-place IA-64 BCJ forward transform over a whole stream.
pub fn encode_in_place(buf: &mut [u8], pc: u64) {
    ia64_code::<true>(buf, pc);
}

/// In-place IA-64 BCJ inverse transform over a whole stream.
pub fn decode_in_place(buf: &mut [u8], pc: u64) {
    ia64_code::<false>(buf, pc);
}

/// The Phase 1 `lzma_rust2` streaming backend, kept as the byte-identity
/// oracle for tests and as the "before" leg of the benches.
#[doc(hidden)]
pub mod reference {
    use std::io::{Read, Write};

    use lzma_rust2::filter::bcj::{BcjReader, BcjWriter};

    pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
        let mut w = BcjWriter::new_ia64(Vec::new(), pc as usize);
        w.write_all(data).expect("BcjWriter ia64 write_all");
        w.finish().expect("BcjWriter ia64 finish")
    }

    pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
        let cursor = std::io::Cursor::new(data);
        let mut r = BcjReader::new_ia64(cursor, pc as usize);
        let mut out = Vec::with_capacity(data.len());
        r.read_to_end(&mut out).expect("BcjReader ia64 read_to_end");
        out
    }
}

const BUNDLES: usize = 16;
const BLOCK: usize = 16 * BUNDLES;

/// 7-Zip's template test: `(TEMPLATES >> (t & 0x1e)) & 3` is `m`, and the
/// enabled slots are `m-1..=2` (m = 0: none). Templates 0x10/0x11,
/// 0x18/0x19, 0x1C/0x1D: m=3; 0x12/0x13: m=2; 0x16/0x17: m=1.
const TEMPLATES: u32 = 0x334b_0000;

#[inline(always)]
fn enabled(lo: u64) -> u64 {
    // m -> slot set: 0 -> 0b000, 1 -> 0b111, 2 -> 0b110, 3 -> 0b100.
    let m = (TEMPLATES >> (lo as u32 & 0x1E)) & 3;
    (0x4670u64 >> (4 * m)) & 7
}

// A slot is a site when opcode (slot bits 37..41) == 5 and btype (slot
// bits 9..12) == 0. Slot s starts at bundle bit 5 + 41 s: slot 0 lies in
// `lo`, slot 2 in `hi` (from bit 23), slot 1 has its btype in `lo` (bits
// 55..58) and its opcode in `hi` (bits 19..23).
const BR: u64 = 0xF << 37 | 7 << 9;
const BR5: u64 = 5 << 37;

#[inline(always)]
fn sites(lo: u64, hi: u64) -> u64 {
    let s0 = (lo & (BR << 5)) == BR5 << 5;
    let s1 = (lo & (7 << 55)) == 0 && (hi & (0xF << 19)) == 5 << 19;
    let s2 = (hi & (BR << 23)) == BR5 << 23;
    (s0 as u64 | (s1 as u64) << 1 | (s2 as u64) << 2) & enabled(lo)
}

/// The 41-bit slots of a bundle.
#[inline(always)]
fn slots(lo: u64, hi: u64) -> [u64; 3] {
    [lo >> 5, (lo >> 46) | (hi << 18), hi >> 23]
}

/// Convert a slot's immediate (imm20 at bits 13..33, sign at bit 36);
/// `p` = pc + i (mod 2^32).
#[inline(always)]
fn conv_slot<const ENCODE: bool>(ins: u64, p: u32) -> u64 {
    const FIELD: u64 = 0x8F_FFFF << 13;
    let imm = (((ins >> 13) & 0xF_FFFF) | ((ins >> 36) & 1) << 20) as u32;
    let v = if ENCODE {
        (imm << 4).wrapping_add(p)
    } else {
        (imm << 4).wrapping_sub(p)
    } >> 4;
    (ins & !FIELD) | (u64::from(v & 0xF_FFFF) << 13) | (u64::from((v >> 20) & 1) << 36)
}

/// Rewrite the slots set in `c` (branch-free select per slot).
#[inline(always)]
fn conv<const ENCODE: bool>(lo: u64, hi: u64, c: u64, p: u32) -> (u64, u64) {
    let [a, b, d] = slots(lo, hi);
    let sel = |s: u32, old: u64| {
        let new = conv_slot::<ENCODE>(old, p);
        if c >> s & 1 == 1 {
            new
        } else {
            old
        }
    };
    let (a, b, d) = (sel(0, a), sel(1, b), sel(2, d));
    const S0: u64 = ((1 << 41) - 1) << 5;
    const S1LO: u64 = !0 << 46;
    const S1HI: u64 = (1 << 23) - 1;
    let lo = (lo & !(S0 | S1LO)) | ((a << 5) & S0) | (b << 46);
    let hi = ((b >> 18) & S1HI) | (d << 23);
    (lo, hi)
}

#[inline(always)]
fn halves(b: &[u8], k: usize) -> (u64, u64) {
    (
        u64::from_le_bytes(b[16 * k..16 * k + 8].try_into().unwrap()),
        u64::from_le_bytes(b[16 * k + 8..16 * k + 16].try_into().unwrap()),
    )
}

#[inline(always)]
fn store(b: &mut [u8], k: usize, lo: u64, hi: u64) {
    b[16 * k..16 * k + 8].copy_from_slice(&lo.to_le_bytes());
    b[16 * k + 8..16 * k + 16].copy_from_slice(&hi.to_le_bytes());
}

fn ia64_code<const ENCODE: bool>(buf: &mut [u8], pc: u64) {
    let (blocks, tail) = buf.as_chunks_mut::<BLOCK>();
    let mut p = pc as u32;
    for blk in blocks {
        // Stage 1: any enabled template? (`& 3` distributes over `|`.)
        let mut en = 0u32;
        for k in 0..BUNDLES {
            en |= TEMPLATES >> (u32::from(blk[16 * k]) & 0x1E);
        }
        if en & 3 != 0 {
            // Stage 2: site bits per bundle, branch-free.
            let mut c = [0u64; BUNDLES];
            let mut any = 0u64;
            for (k, c) in c.iter_mut().enumerate() {
                let (lo, hi) = halves(blk, k);
                *c = sites(lo, hi);
                any |= *c;
            }
            // Stage 3: convert the bundles that have one.
            if any != 0 {
                for (k, &c) in c.iter().enumerate() {
                    if c != 0 {
                        let (lo, hi) = halves(blk, k);
                        let (lo, hi) = conv::<ENCODE>(lo, hi, c, p.wrapping_add(16 * k as u32));
                        store(blk, k, lo, hi);
                    }
                }
            }
        }
        p = p.wrapping_add(BLOCK as u32);
    }
    for b in tail.as_chunks_mut::<16>().0 {
        let (lo, hi) = halves(b, 0);
        let c = sites(lo, hi);
        if c != 0 {
            let (lo, hi) = conv::<ENCODE>(lo, hi, c, p);
            store(b, 0, lo, hi);
        }
        p = p.wrapping_add(16);
    }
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

    #[test]
    fn ia64_matches_reference_on_branch_bundles() {
        // Every template, every slot made a branch or not, lengths around
        // the 256-byte block edge, unaligned and wrapping pc.
        let mut d = Vec::new();
        let mut x = 0x1234_5678_9abc_def0_u64;
        for t in 0..32u8 {
            for mk in 0..8u32 {
                let mut b = 0u128;
                for _ in 0..2 {
                    x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                    b = (b << 64) | u128::from(x);
                }
                b = (b & !0x1F) | u128::from(t);
                for s in 0..3 {
                    if mk >> s & 1 == 1 {
                        let at = 5 + 41 * s;
                        b &= !((0xFu128 << 37 | 7 << 9) << at);
                        b |= 5u128 << (37 + at);
                    }
                }
                d.extend_from_slice(&b.to_le_bytes());
            }
        }
        for n in [0usize, 15, 16, 17, 255, 256, 257, 271, 272, 1000, d.len()] {
            let d = &d[..n.min(d.len())];
            for pc in [0u64, 1, 4, 16, 0xFFFF_FFF0, 0x1_0000_0007] {
                assert_eq!(encode(d, pc), reference::encode(d, pc), "n={n} pc={pc}");
                assert_eq!(decode(d, pc), reference::decode(d, pc), "n={n} pc={pc}");
            }
        }
    }
}
