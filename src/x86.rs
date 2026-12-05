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

/// Bit 7 of byte k is set at (at least) the lowest k whose byte is E8/E9.
/// Bytes above the lowest hit may carry false positives from borrow
/// propagation; only `trailing_zeros` of the result is used, which is exact.
#[inline(always)]
fn e8e9_mask(w: u64) -> u64 {
    let z = (w & !LO) ^ (0xE8 * LO);
    z.wrapping_sub(LO) & !z & HI
}

/// Whole-stream x86 BCJ transform. Semantics follow 7-Zip's `x86_Convert`
/// (as also implemented by lzma-rust2/XZ): position counter starts at
/// `pc + 5`, the last 4 bytes are never an opcode site.
fn x86_code<const ENCODE: bool>(buf: &mut [u8], pc: u64) {
    let len = buf.len();
    if len < 5 {
        return;
    }
    let end = len - 5; // last index an opcode may sit at
    let base = (pc as usize).wrapping_add(5);
    let mut prev_pos: isize = -1;
    let mut prev_mask: u32 = 0;
    let mut i = 0usize;

    loop {
        // ── scan for the next E8/E9 at index <= end ─────────────────────
        while i + 8 <= len {
            let w = u64::from_le_bytes(buf[i..i + 8].try_into().unwrap());
            let m = e8e9_mask(w);
            if m != 0 {
                i += (m.trailing_zeros() / 8) as usize;
                break;
            }
            i += 8;
        }
        if i + 8 > len {
            // tail (< 8 bytes left): bytewise
            while i <= end && (buf[i] & 0xFE) != 0xE8 {
                i += 1;
            }
        }
        if i > end {
            return;
        }

        // ── buf[i] is E8/E9; the 7-Zip prevMask state machine ────────────
        let op: &mut [u8; 5] = (&mut buf[i..i + 5]).try_into().unwrap();
        let d = i as isize - prev_pos;
        if (d & !3) != 0 {
            prev_mask = 0;
        } else {
            prev_mask = (prev_mask << (d - 1)) & 7;
            if prev_mask != 0
                && ((MASK_ALLOWED >> prev_mask) & 1 == 0
                    || test_ms_byte(op[4 - MASK_TO_BIT_NUMBER[prev_mask as usize] as usize]))
            {
                prev_pos = i as isize;
                prev_mask = (prev_mask << 1) | 1;
                i += 1;
                continue;
            }
        }
        prev_pos = i as isize;

        if test_ms_byte(op[4]) {
            let mut src = i32::from_le_bytes([op[1], op[2], op[3], op[4]]);
            let cur = base.wrapping_add(i) as i32;
            let mut dest;
            loop {
                dest = if ENCODE {
                    src.wrapping_add(cur)
                } else {
                    src.wrapping_sub(cur)
                };
                if prev_mask == 0 {
                    break;
                }
                let index = MASK_TO_BIT_NUMBER[prev_mask as usize] as u32 * 8;
                if !test_ms_byte((dest >> (24 - index)) as u8) {
                    break;
                }
                src = dest ^ ((1i32 << (32 - index)).wrapping_sub(1));
            }
            let b = dest.to_le_bytes();
            op[1] = b[0];
            op[2] = b[1];
            op[3] = b[2];
            op[4] = (!(((dest >> 24) & 1) - 1)) as u8;
            i += 5;
        } else {
            prev_mask = (prev_mask << 1) | 1;
            i += 1;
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
    fn e8e9_mask_lowest_hit_exact() {
        for k in 0..8 {
            for op in [0xE8u8, 0xE9] {
                for fill in [0x00u8, 0xE7, 0xEA, 0xFF, 0x68, 0x69] {
                    let mut b = [fill; 8];
                    b[k] = op;
                    let m = e8e9_mask(u64::from_le_bytes(b));
                    assert_eq!(
                        m.trailing_zeros() / 8,
                        k as u32,
                        "k={k} op={op:x} fill={fill:x}"
                    );
                }
            }
        }
        for fill in 0u8..=255 {
            if fill & 0xFE != 0xE8 {
                assert_eq!(e8e9_mask(u64::from_le_bytes([fill; 8])), 0, "fill={fill:x}");
            }
        }
    }
}
