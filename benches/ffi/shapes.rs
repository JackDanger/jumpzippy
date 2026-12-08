//! Deterministic fixed-sector generators for the FFI anchor grid.
//!
//! Shapes (the "logical sections" of every BCJ transform):
//! - `Exe`:   ISA-shaped instruction stream, ~1/10 slots are convertible
//!   branch sites (the census-realistic mix of scan + convert).
//! - `Text`:  ASCII prose / markup (what BCJ lanes see on non-code members).
//! - `Scan`:  instruction-shaped with **zero** convertible sites — isolates
//!   the opcode-scan section.
//! - `Dense`: every slot is a convertible site — isolates the convert /
//!   rewrite section.
use super::Isa;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Exe,
    Text,
    Scan,
    Dense,
}

pub const ALL_SHAPES: [Shape; 4] = [Shape::Exe, Shape::Text, Shape::Scan, Shape::Dense];

impl Shape {
    pub fn name(self) -> &'static str {
        match self {
            Shape::Exe => "exe",
            Shape::Text => "text",
            Shape::Scan => "scan",
            Shape::Dense => "dense",
        }
    }
}

pub struct Rng(pub u64);
impl Rng {
    #[inline]
    pub fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 32
    }
    #[inline]
    pub fn u8(&mut self) -> u8 {
        self.next() as u8
    }
    #[inline]
    pub fn u32(&mut self) -> u32 {
        (self.next() as u32) ^ ((self.next() as u32) << 16)
    }
    #[inline]
    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    pub fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.below(xs.len() as u64) as usize]
    }
}

pub fn gen(isa: Isa, shape: Shape, n: usize, seed: u64) -> Vec<u8> {
    let mut r = Rng(seed ^ 0x9E37_79B9_7F4A_7C15 ^ ((isa as u64) << 40));
    for _ in 0..4 {
        r.next();
    }
    let mut v = if shape == Shape::Text {
        text(&mut r, n)
    } else {
        match isa {
            Isa::X86 => x86(&mut r, n, shape),
            Isa::Arm => words(&mut r, n, shape, arm_word),
            Isa::ArmThumb => armt(&mut r, n, shape),
            Isa::Ppc => words(&mut r, n, shape, ppc_word),
            Isa::Sparc => words(&mut r, n, shape, sparc_word),
            Isa::Ia64 => ia64(&mut r, n, shape),
        }
    };
    v.truncate(n);
    v
}

/// P(site) per slot.
fn site(r: &mut Rng, shape: Shape) -> bool {
    match shape {
        Shape::Dense => true,
        Shape::Scan => false,
        _ => r.below(10) == 0,
    }
}

fn text(r: &mut Rng, n: usize) -> Vec<u8> {
    const WORDS: [&str; 24] = [
        "the",
        "of",
        "and",
        "to",
        "in",
        "a",
        "is",
        "that",
        "for",
        "it",
        "with",
        "as",
        "was",
        "on",
        "<div>",
        "</p>",
        "class=\"x\"",
        "function",
        "return",
        "value",
        "1999",
        "data",
        "{\"k\":",
        "Lorem",
    ];
    let mut v = Vec::with_capacity(n + 16);
    while v.len() < n {
        v.extend_from_slice(r.pick(&WORDS).as_bytes());
        v.push(match r.below(12) {
            0 => b'\n',
            1 => b',',
            2 => b'.',
            _ => b' ',
        });
    }
    v
}

/// x86: skewed opcode bytes; sites are E8/E9 + rel32 whose MS byte is
/// 00/FF (the convertible form). `Scan` never emits E8/E9.
fn x86(r: &mut Rng, n: usize, shape: Shape) -> Vec<u8> {
    const OPS: [u8; 16] = [
        0x48, 0x89, 0x8B, 0x00, 0xFF, 0x0F, 0x83, 0xC3, 0x74, 0x75, 0x85, 0x31, 0x4C, 0x24, 0x10,
        0x01,
    ];
    let mut v = Vec::with_capacity(n + 16);
    while v.len() < n {
        if site(r, shape) || (shape == Shape::Exe && r.below(4) == 0) {
            if shape == Shape::Scan {
                v.push(r.pick(&OPS));
                continue;
            }
            v.push(0xE8 | (r.u8() & 1));
            let hi = if r.below(2) == 0 { 0x00 } else { 0xFF };
            v.extend_from_slice(&[r.u8(), r.u8(), r.u8() & 0x0F, hi]);
        } else {
            for _ in 0..1 + r.below(4) {
                let b = if r.below(3) == 0 {
                    r.u8()
                } else {
                    r.pick(&OPS)
                };
                v.push(if b & 0xFE == 0xE8 { 0x90 } else { b });
            }
        }
    }
    v
}

fn words(r: &mut Rng, n: usize, shape: Shape, f: fn(&mut Rng, bool) -> [u8; 4]) -> Vec<u8> {
    let mut v = Vec::with_capacity(n + 4);
    while v.len() < n {
        let s = site(r, shape);
        v.extend_from_slice(&f(r, s));
    }
    v
}

/// ARM (LE): byte 3 == 0xEB is BL-always.
fn arm_word(r: &mut Rng, s: bool) -> [u8; 4] {
    const TOP: [u8; 10] = [0xE5, 0xE1, 0xE3, 0xE2, 0xE8, 0xE9, 0x1A, 0x0A, 0xEA, 0xE0];
    let w = r.u32();
    let top = if s { 0xEB } else { r.pick(&TOP) };
    [w as u8, (w >> 8) as u8, (w >> 16) as u8, top]
}

/// PPC (BE): `(b0 & 0xFC) == 0x48 && (b3 & 3) == 1` is `bl`.
fn ppc_word(r: &mut Rng, s: bool) -> [u8; 4] {
    const TOP: [u8; 8] = [0x7C, 0x80, 0x38, 0x90, 0x4E, 0x41, 0x40, 0x94];
    let w = r.u32();
    if s {
        [
            0x48 | (w as u8 & 3),
            (w >> 8) as u8,
            (w >> 16) as u8,
            (w >> 24) as u8 & 0xFC | 1,
        ]
    } else {
        // Allowed to be a `b` (0x48, no link) but never `bl`.
        let top = if r.below(8) == 0 { 0x48 } else { r.pick(&TOP) };
        [top, (w >> 8) as u8, (w >> 16) as u8, (w >> 24) as u8 & 0xFC]
    }
}

/// SPARC (BE): CALL with disp30 inside +/-2^22 words.
fn sparc_word(r: &mut Rng, s: bool) -> [u8; 4] {
    const TOP: [u8; 8] = [0x9D, 0x90, 0x80, 0xC2, 0x81, 0x01, 0x10, 0xD0];
    let w = r.u32();
    if s {
        if r.below(2) == 0 {
            [0x40, (w >> 8) as u8 & 0x3F, (w >> 16) as u8, w as u8]
        } else {
            [0x7F, (w >> 8) as u8 | 0xC0, (w >> 16) as u8, w as u8]
        }
    } else {
        // CALL far (not in the convertible window) or a non-CALL.
        if r.below(8) == 0 {
            [
                0x41 | (w as u8 & 0x3C),
                (w >> 8) as u8,
                (w >> 16) as u8,
                w as u8,
            ]
        } else {
            [r.pick(&TOP), (w >> 8) as u8, (w >> 16) as u8, w as u8]
        }
    }
}

/// ARM-Thumb (LE halfwords): BL pair = hi `F000|imm11`, lo `F800|imm11`.
fn armt(r: &mut Rng, n: usize, shape: Shape) -> Vec<u8> {
    let mut v = Vec::with_capacity(n + 4);
    while v.len() < n {
        if site(r, shape) {
            let (a, b) = (r.u32(), r.u32());
            v.extend_from_slice(&[a as u8, 0xF0 | (a >> 8) as u8 & 7]);
            v.extend_from_slice(&[b as u8, 0xF8 | (b >> 8) as u8 & 7]);
        } else {
            let h = r.u32() as u16;
            // Scan: no BL prefix halfwords at all.
            let h = if shape == Shape::Scan && h & 0xF000 == 0xF000 {
                h & 0x7FFF
            } else {
                h
            };
            v.extend_from_slice(&h.to_le_bytes());
        }
    }
    v
}

/// IA-64: 16-byte bundles, template in bits 0..5, three 41-bit slots at
/// bits 5/46/87. A convertible slot has opcode (bits 37..40) == 5 and
/// btype (bits 9..11) == 0 on a B-unit slot of a branch template.
fn ia64(r: &mut Rng, n: usize, shape: Shape) -> Vec<u8> {
    // Templates whose slot mask (7-Zip `0x334b0000 >> t`) is non-zero.
    const BR_T: [u8; 10] = [0x10, 0x11, 0x12, 0x13, 0x16, 0x17, 0x18, 0x19, 0x1C, 0x1D];
    const NON_BR_T: [u8; 10] = [0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x08, 0x09, 0x0A, 0x0B];
    let mut v = Vec::with_capacity(n + 16);
    while v.len() < n {
        let mut b = u128::from(r.u32())
            | u128::from(r.u32()) << 32
            | u128::from(r.u32()) << 64
            | u128::from(r.u32()) << 96;
        let branchy = match shape {
            Shape::Dense => true,
            Shape::Scan => false,
            _ => r.below(4) == 0,
        };
        let t = if branchy {
            r.pick(&BR_T)
        } else {
            r.pick(&NON_BR_T)
        };
        b = (b & !0x1F) | u128::from(t);
        if branchy {
            let mask = (0x334b_0000u32 >> (t & 0x1E)) & 3;
            // 7-Zip slot mask m in {1,2,3}: slots m-1.. 2 are B slots.
            for slot in (mask as usize).saturating_sub(1)..3 {
                if mask == 0 {
                    break;
                }
                let bit = 5 + 41 * slot;
                let mut ins = (b >> bit) & ((1u128 << 41) - 1);
                let make = shape == Shape::Dense || r.below(2) == 0;
                if make {
                    ins &= !(0xF << 37);
                    ins |= 5 << 37;
                    ins &= !(7 << 9);
                }
                b = (b & !(((1u128 << 41) - 1) << bit)) | (ins << bit);
            }
        }
        v.extend_from_slice(&b.to_le_bytes());
    }
    v
}

pub const MIB: usize = 1 << 20;
pub const SIZES: [usize; 3] = [MIB, 4 * MIB, 16 * MIB];
pub const SEEDS: [u64; 5] = [1, 2, 3, 4, 5];
