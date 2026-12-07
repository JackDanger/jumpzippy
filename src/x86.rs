//! BCJ filter for x86/x86_64 — converts CALL/JMP relative offsets to absolute addresses.
//!
//! The x86 BCJ filter targets the `E8` (CALL near) and `E9` (JMP near) instructions,
//! which encode a 32-bit relative offset. Converting to absolute addresses makes the
//! 4-byte operands more repetitive (e.g. all calls to the same function share a value),
//! improving the subsequent LZMA/LZMA2 compression ratio.
//!
//! ## Native backend (Phase 2, x86 first)
//!
//! [`encode`]/[`decode`] run jumpzippy's own single-pass, in-place transform
//! ([`encode_in_place`]/[`decode_in_place`]). It is byte-identical to the
//! 7-Zip / XZ x86 BCJ semantics (the `prevMask` state machine, the
//! "last 4 bytes are never converted" tail rule) and to the Phase 1
//! `lzma_rust2` backend, which stays available as [`reference`] for the
//! equivalence tests and the filter-level bench.
//!
//! The Phase 1 path paid for three things the filter itself does not need
//! (see `docs/F50-bcj-decode-wall.md`): the `BcjReader` 4 KiB staging
//! buffer (two extra memcpys of every byte + a `rotate_left` per chunk + a
//! filter call per 4 KiB), a byte-at-a-time bounds-checked opcode scan, and
//! `read_to_end`'s growth path. The native path copies the input once and
//! scans 8 bytes at a time for `E8`/`E9` with a SWAR test.

/// Apply the x86 BCJ forward transform (relative → absolute addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut out = data.to_vec();
    encode_in_place(&mut out, pc);
    out
}

/// Apply the x86 BCJ inverse transform (absolute → relative addresses).
///
/// `pc` is the starting program counter / byte offset for the filter (usually 0).
pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
    let mut out = data.to_vec();
    decode_in_place(&mut out, pc);
    out
}

/// In-place x86 BCJ forward transform over a whole stream.
pub fn encode_in_place(buf: &mut [u8], pc: u64) {
    x86_code::<true>(buf, pc);
}

/// In-place x86 BCJ inverse transform over a whole stream.
///
/// Callers that already own the decoded buffer (e.g. the LZMA2 output under a
/// BCJ folder) can use this to skip [`decode`]'s copy.
pub fn decode_in_place(buf: &mut [u8], pc: u64) {
    x86_code::<false>(buf, pc);
}

/// The Phase 1 `lzma_rust2` streaming backend, kept as the byte-identity
/// oracle for tests and as the "before" leg of the filter bench.
#[doc(hidden)]
pub mod reference {
    use std::io::{Read, Write};

    use lzma_rust2::filter::bcj::{BcjReader, BcjWriter};

    pub fn encode(data: &[u8], pc: u64) -> Vec<u8> {
        let mut w = BcjWriter::new_x86(Vec::new(), pc as usize);
        w.write_all(data).expect("BcjWriter x86 write_all");
        w.finish().expect("BcjWriter x86 finish")
    }

    pub fn decode(data: &[u8], pc: u64) -> Vec<u8> {
        let cursor = std::io::Cursor::new(data);
        let mut r = BcjReader::new_x86(cursor, pc as usize);
        let mut out = Vec::with_capacity(data.len());
        r.read_to_end(&mut out).expect("BcjReader x86 read_to_end");
        out
    }
}

/// `prevMask` → may this E8/E9 still be converted (masks 0,1,2,4 allowed).
const MASK_ALLOWED: u8 = 0b0001_0111;
/// `prevMask` → which operand byte to test (7-Zip's `kMaskToBitNumber`).
const MASK_TO_BIT_NUMBER: [u8; 8] = [0, 1, 2, 2, 3, 3, 3, 3];

#[inline(always)]
fn test_ms_byte(b: u8) -> bool {
    b.wrapping_add(1) <= 1 // b == 0x00 || b == 0xFF
}

const LO: u64 = 0x0101_0101_0101_0101;
const HI: u64 = 0x8080_8080_8080_8080;

/// Exact per-byte E8/E9 mask: bit 7 of byte k is set iff byte k is E8/E9.
/// (No borrow propagation: `(b & 0x7F) + 0x7F` never carries out of a byte.)
#[inline(always)]
fn e8e9_exact(w: u64) -> u64 {
    let x = (w & !LO) ^ (0xE8 * LO); // zero byte where E8/E9
    let nonzero = (x & !HI).wrapping_add(!HI) | x;
    !nonzero & HI
}

#[inline(always)]
fn load(buf: &[u8], j: usize) -> u64 {
    u64::from_le_bytes(buf[j..j + 8].try_into().unwrap())
}

const WIN: usize = 64;

/// One bit per byte of the 64-byte window at `j`: bit k set iff
/// `buf[j + k]` is E8/E9. Portable SWAR form (also the cross-check for the
/// SIMD forms below): each lane's exact mask (bits 7, 15, ..) is gathered to
/// 8 contiguous bits with the multiply trick (all partial products land on
/// distinct bits, so nothing carries).
#[cfg_attr(any(target_arch = "aarch64", target_arch = "x86_64"), allow(dead_code))]
#[inline(always)]
fn win_mask_swar(buf: &[u8], j: usize) -> u64 {
    let win: &[u8; WIN] = buf[j..j + WIN].try_into().unwrap();
    let mut m = 0u64;
    for k in 0..WIN / 8 {
        let e = e8e9_exact(load(win, 8 * k)) >> 7;
        m |= (e.wrapping_mul(0x0102_0408_1020_4080) >> 56) << (8 * k);
    }
    m
}

/// NEON (baseline on aarch64): `cmeq` per byte, AND with per-lane bit
/// weights, three pairwise adds fold 64 bytes into the 64-bit mask.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn win_mask(buf: &[u8], j: usize) -> u64 {
    use core::arch::aarch64::*;
    const W: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
    let win: &[u8; WIN] = buf[j..j + WIN].try_into().unwrap();
    let p = win.as_ptr();
    // SAFETY: NEON is part of the aarch64 baseline; the four 16-byte loads
    // stay inside the 64-byte `win` borrowed above.
    unsafe {
        let fe = vdupq_n_u8(0xFE);
        let e8 = vdupq_n_u8(0xE8);
        let w = vld1q_u8(W.as_ptr());
        let hit = |o: usize| vandq_u8(vceqq_u8(vandq_u8(vld1q_u8(p.add(o)), fe), e8), w);
        let s1 = vpaddq_u8(hit(0), hit(16));
        let s2 = vpaddq_u8(hit(32), hit(48));
        let s3 = vpaddq_u8(s1, s2);
        let s4 = vpaddq_u8(s3, s3);
        vgetq_lane_u64::<0>(vreinterpretq_u64_u8(s4))
    }
}

/// SSE2 (baseline on x86_64): four `pmovmskb`.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn win_mask(buf: &[u8], j: usize) -> u64 {
    use core::arch::x86_64::*;
    let win: &[u8; WIN] = buf[j..j + WIN].try_into().unwrap();
    let p = win.as_ptr();
    // SAFETY: SSE2 is part of the x86_64 baseline; the four unaligned
    // 16-byte loads stay inside the 64-byte `win` borrowed above.
    unsafe {
        let fe = _mm_set1_epi8(0xFEu8 as i8);
        let e8 = _mm_set1_epi8(0xE8u8 as i8);
        let mm = |o: usize| {
            let v = _mm_loadu_si128(p.add(o) as *const __m128i);
            _mm_movemask_epi8(_mm_cmpeq_epi8(_mm_and_si128(v, fe), e8)) as u16 as u64
        };
        mm(0) | mm(16) << 16 | mm(32) << 32 | mm(48) << 48
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
#[inline(always)]
fn win_mask(buf: &[u8], j: usize) -> u64 {
    win_mask_swar(buf, j)
}

/// One E8/E9 at `pos` (<= len - 5) through the 7-Zip prevMask state
/// machine. Returns the next position an opcode may sit at.
#[inline(always)]
fn site<const ENCODE: bool>(
    buf: &mut [u8],
    pos: usize,
    base: u32,
    prev_pos: &mut isize,
    prev_mask: &mut u32,
) -> usize {
    let op: &mut [u8; 5] = (&mut buf[pos..pos + 5]).try_into().unwrap();
    // The operand is loaded once; its MS byte is op[4].
    let mut src = i32::from_le_bytes(op[1..5].try_into().unwrap());
    let d = pos as isize - *prev_pos;
    *prev_pos = pos as isize;
    let mut pm = 0;
    if (d & !3) == 0 {
        pm = (*prev_mask << (d - 1)) & 7;
        if pm != 0
            && ((MASK_ALLOWED >> pm) & 1 == 0
                || test_ms_byte(op[4 - MASK_TO_BIT_NUMBER[pm as usize] as usize]))
        {
            *prev_mask = (pm << 1) | 1;
            return pos + 1;
        }
    }
    if !test_ms_byte((src >> 24) as u8) {
        *prev_mask = (pm << 1) | 1;
        return pos + 1;
    }
    *prev_mask = pm;
    let cur = base.wrapping_add(pos as u32) as i32;
    let mut dest;
    loop {
        dest = if ENCODE {
            src.wrapping_add(cur)
        } else {
            src.wrapping_sub(cur)
        };
        if pm == 0 {
            break;
        }
        let index = MASK_TO_BIT_NUMBER[pm as usize] as u32 * 8;
        if !test_ms_byte((dest >> (24 - index)) as u8) {
            break;
        }
        src = dest ^ ((1i32 << (32 - index)).wrapping_sub(1));
    }
    // bits 0..24 of dest, MS byte = 0x00/0xFF from bit 24 (sign-extend).
    let out = ((dest << 7) >> 7) as u32;
    op[1..5].copy_from_slice(&out.to_le_bytes());
    pos + 5
}

/// Whole-stream x86 BCJ transform. Semantics follow 7-Zip's `x86_Convert`
/// (as also implemented by lzma-rust2/XZ): position counter starts at
/// `pc + 5`, the last 4 bytes are never an opcode site.
///
/// Fixed 64-byte windows advance unconditionally (`j += 64`) and the next
/// window's mask is built before the current one's sites are rewritten, so
/// no load hangs off a data-dependent position and a site's operand store
/// never feeds a later window load (bytes it wrote lie below the skip point
/// and are masked off). Hits are walked with `trailing_zeros` on a one-bit-
/// per-byte mask and cleared with `m & (m - 1)`, so `tz` is off the
/// loop-carried chain (a hit inside a converted operand is skipped by a
/// rarely-taken `pos < i` test), and the variable trip count costs about one loop-exit mispredict per 64 bytes
/// instead of one per site.
fn x86_code<const ENCODE: bool>(buf: &mut [u8], pc: u64) {
    let len = buf.len();
    if len < 5 {
        return;
    }
    let end = len - 5; // last index an opcode may sit at
    let base = (pc as u32).wrapping_add(5);
    let mut prev_pos: isize = -1;
    let mut prev_mask: u32 = 0;
    let mut i = 0usize; // next index an opcode may sit at
    let mut j = 0usize; // window start

    // Full windows only while every position in them is <= end, so the
    // hit walk needs no end test: j + WIN - 1 <= len - 5.
    let full = |j: usize| j + WIN + 4 <= len;
    if full(0) {
        let mut m = win_mask(buf, 0);
        loop {
            let nj = j + WIN;
            let mn = if full(nj) { win_mask(buf, nj) } else { 0 };
            while m != 0 {
                let pos = j + m.trailing_zeros() as usize;
                m &= m - 1; // loop-carried chain: sub + and only
                if pos < i {
                    continue; // inside a converted operand (rare)
                }
                i = site::<ENCODE>(buf, pos, base, &mut prev_pos, &mut prev_mask);
            }
            j = nj;
            if !full(j) {
                break;
            }
            m = mn;
        }
    }
    // tail (< WIN + 4 bytes left): bytewise
    let mut p = i.max(j);
    while p <= end {
        if buf[p] & 0xFE == 0xE8 {
            p = site::<ENCODE>(buf, p, base, &mut prev_pos, &mut prev_mask);
        } else {
            p += 1;
        }
    }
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

    #[test]
    fn win_mask_simd_matches_swar() {
        let mut s = 7u64;
        for _ in 0..20_000 {
            let mut b = [0u8; WIN];
            for x in b.iter_mut() {
                s = s
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let r = (s >> 33) as u8;
                *x = if r & 3 == 0 { 0xE8 | (r >> 7) } else { r };
            }
            assert_eq!(win_mask(&b, 0), win_mask_swar(&b, 0), "{b:02x?}");
            for (k, &x) in b.iter().enumerate() {
                assert_eq!(win_mask(&b, 0) >> k & 1 == 1, x & 0xFE == 0xE8);
            }
        }
    }

    #[test]
    fn e8e9_exact_every_byte() {
        // Every byte value in every lane, against every other-lane filler.
        for k in 0..8 {
            for v in 0u8..=255 {
                for fill in [0x00u8, 0x7F, 0x80, 0xE7, 0xE8, 0xE9, 0xEA, 0xFF] {
                    let mut b = [fill; 8];
                    b[k] = v;
                    let m = e8e9_exact(u64::from_le_bytes(b));
                    for (l, &x) in b.iter().enumerate() {
                        let want = x & 0xFE == 0xE8;
                        assert_eq!(
                            m >> (8 * l + 7) & 1 == 1,
                            want,
                            "k={k} v={v:x} fill={fill:x}"
                        );
                        assert_eq!(m >> (8 * l) & 0x7F, 0);
                    }
                }
            }
        }
    }
}
