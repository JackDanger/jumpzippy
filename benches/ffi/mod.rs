//! Bench-only FFI anchor: the vendored 7-Zip C branch converters
//! (`external/7zip/C/{Bra.c,Bra86.c,BraIA64.c,Delta.c}`, compiled by
//! `build.rs` under `--features ffi-anchor`).
//!
//! This is a measurement and byte-identity **oracle**. The jumpzippy library
//! never links against it on its production path; only `benches/` and
//! `tests/ffi_oracle.rs` (which `#[path]`-include this module) call it.
#![allow(dead_code)]

pub mod shapes;

use std::os::raw::{c_int, c_uint};

pub type VecFn = fn(&[u8], u64) -> Vec<u8>;
type ConvFn = unsafe extern "C" fn(data: *mut u8, size: usize, pc: u32) -> *mut u8;

extern "C" {
    // Bra86.c — the only stateful converter (`state` = prevMask carry).
    fn z7_BranchConvSt_X86_Dec(data: *mut u8, size: usize, pc: u32, state: *mut u32) -> *mut u8;
    fn z7_BranchConvSt_X86_Enc(data: *mut u8, size: usize, pc: u32, state: *mut u32) -> *mut u8;

    // Bra.c — stateless RISC converters.
    fn z7_BranchConv_ARM_Dec(data: *mut u8, size: usize, pc: u32) -> *mut u8;
    fn z7_BranchConv_ARM_Enc(data: *mut u8, size: usize, pc: u32) -> *mut u8;
    fn z7_BranchConv_ARMT_Dec(data: *mut u8, size: usize, pc: u32) -> *mut u8;
    fn z7_BranchConv_ARMT_Enc(data: *mut u8, size: usize, pc: u32) -> *mut u8;
    fn z7_BranchConv_PPC_Dec(data: *mut u8, size: usize, pc: u32) -> *mut u8;
    fn z7_BranchConv_PPC_Enc(data: *mut u8, size: usize, pc: u32) -> *mut u8;
    fn z7_BranchConv_SPARC_Dec(data: *mut u8, size: usize, pc: u32) -> *mut u8;
    fn z7_BranchConv_SPARC_Enc(data: *mut u8, size: usize, pc: u32) -> *mut u8;
    fn z7_BranchConv_IA64_Dec(data: *mut u8, size: usize, pc: u32) -> *mut u8;
    fn z7_BranchConv_IA64_Enc(data: *mut u8, size: usize, pc: u32) -> *mut u8;
    fn z7_BranchConv_ARM64_Dec(data: *mut u8, size: usize, pc: u32) -> *mut u8;
    fn z7_BranchConv_ARM64_Enc(data: *mut u8, size: usize, pc: u32) -> *mut u8;

    // xz 5.6 simple filters (external/xz, via benches/ffi/xz_shim.c). One
    // in-place entry per ISA; `is_encoder` selects the direction, like
    // upstream's generic coder. Returns bytes processed.
    fn jz_xz_x86(buf: *mut u8, size: usize, now_pos: u32, is_encoder: c_int) -> usize;
    fn jz_xz_arm(buf: *mut u8, size: usize, now_pos: u32, is_encoder: c_int) -> usize;
    fn jz_xz_armthumb(buf: *mut u8, size: usize, now_pos: u32, is_encoder: c_int) -> usize;
    fn jz_xz_powerpc(buf: *mut u8, size: usize, now_pos: u32, is_encoder: c_int) -> usize;
    fn jz_xz_sparc(buf: *mut u8, size: usize, now_pos: u32, is_encoder: c_int) -> usize;
    fn jz_xz_ia64(buf: *mut u8, size: usize, now_pos: u32, is_encoder: c_int) -> usize;

    // Delta.c
    fn Delta_Init(state: *mut u8);
    fn Delta_Encode(state: *mut u8, delta: c_uint, data: *mut u8, size: usize);
    fn Delta_Decode(state: *mut u8, delta: c_uint, data: *mut u8, size: usize);
}

/// The six BCJ transforms jumpzippy ships.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Isa {
    X86,
    Arm,
    ArmThumb,
    Ppc,
    Ia64,
    Sparc,
}

pub const ALL: [Isa; 6] = [
    Isa::X86,
    Isa::Arm,
    Isa::ArmThumb,
    Isa::Ppc,
    Isa::Ia64,
    Isa::Sparc,
];

impl Isa {
    pub fn name(self) -> &'static str {
        match self {
            Isa::X86 => "x86",
            Isa::Arm => "arm",
            Isa::ArmThumb => "armt",
            Isa::Ppc => "ppc",
            Isa::Ia64 => "ia64",
            Isa::Sparc => "sparc",
        }
    }

    pub fn from_name(s: &str) -> Option<Isa> {
        ALL.into_iter().find(|i| i.name() == s)
    }

    fn risc(self, encode: bool) -> ConvFn {
        match (self, encode) {
            (Isa::Arm, false) => z7_BranchConv_ARM_Dec,
            (Isa::Arm, true) => z7_BranchConv_ARM_Enc,
            (Isa::ArmThumb, false) => z7_BranchConv_ARMT_Dec,
            (Isa::ArmThumb, true) => z7_BranchConv_ARMT_Enc,
            (Isa::Ppc, false) => z7_BranchConv_PPC_Dec,
            (Isa::Ppc, true) => z7_BranchConv_PPC_Enc,
            (Isa::Ia64, false) => z7_BranchConv_IA64_Dec,
            (Isa::Ia64, true) => z7_BranchConv_IA64_Enc,
            (Isa::Sparc, false) => z7_BranchConv_SPARC_Dec,
            (Isa::Sparc, true) => z7_BranchConv_SPARC_Enc,
            (Isa::X86, _) => unreachable!("x86 is the stateful converter"),
        }
    }

    /// The C converter, in place, over a whole stream (one call, initial
    /// state, like jumpzippy's whole-stream API). Returns bytes processed;
    /// the unprocessed tail is left as-is, which is the 7z stream-end rule.
    pub fn c_in_place(self, encode: bool, buf: &mut [u8], pc: u32) -> usize {
        let p = buf.as_mut_ptr();
        // SAFETY: the converters read/write only within [p, p+len).
        let end = unsafe {
            if self == Isa::X86 {
                let mut st = 0u32;
                if encode {
                    z7_BranchConvSt_X86_Enc(p, buf.len(), pc, &mut st)
                } else {
                    z7_BranchConvSt_X86_Dec(p, buf.len(), pc, &mut st)
                }
            } else {
                (self.risc(encode))(p, buf.len(), pc)
            }
        };
        end as usize - p as usize
    }

    pub fn c(self, encode: bool, data: &[u8], pc: u32) -> Vec<u8> {
        let mut v = data.to_vec();
        self.c_in_place(encode, &mut v, pc);
        v
    }

    /// The xz 5.6 simple filter, in place, one whole-stream call with the
    /// fresh state `lzma_simple_coder_init` hands the first buffer.
    /// Matched settings for xz's generic coder would add an in→out copy;
    /// this leg is their bare conversion loop (see xz_shim.c).
    pub fn xz_in_place(self, encode: bool, buf: &mut [u8], pc: u32) -> usize {
        let p = buf.as_mut_ptr();
        // SAFETY: the converters read/write only within [p, p+len).
        let n = unsafe {
            let e: c_int = if encode { 1 } else { 0 };
            match self {
                Isa::X86 => jz_xz_x86(p, buf.len(), pc, e),
                Isa::Arm => jz_xz_arm(p, buf.len(), pc, e),
                Isa::ArmThumb => jz_xz_armthumb(p, buf.len(), pc, e),
                Isa::Ppc => jz_xz_powerpc(p, buf.len(), pc, e),
                Isa::Sparc => jz_xz_sparc(p, buf.len(), pc, e),
                Isa::Ia64 => jz_xz_ia64(p, buf.len(), pc, e),
            }
        };
        debug_assert!(n <= buf.len());
        n
    }

    pub fn xz(self, encode: bool, data: &[u8], pc: u32) -> Vec<u8> {
        let mut v = data.to_vec();
        self.xz_in_place(encode, &mut v, pc);
        v
    }

    /// jumpzippy's public `&[u8] -> Vec<u8>` API (whatever backend it rides).
    pub fn rust(self, encode: bool, data: &[u8], pc: u64) -> Vec<u8> {
        use jumpzippy::*;
        match (self, encode) {
            (Isa::X86, true) => x86::encode(data, pc),
            (Isa::X86, false) => x86::decode(data, pc),
            (Isa::Arm, true) => arm::encode(data, pc),
            (Isa::Arm, false) => arm::decode(data, pc),
            (Isa::ArmThumb, true) => arm_thumb::encode(data, pc),
            (Isa::ArmThumb, false) => arm_thumb::decode(data, pc),
            (Isa::Ppc, true) => ppc::encode(data, pc),
            (Isa::Ppc, false) => ppc::decode(data, pc),
            (Isa::Ia64, true) => ia64::encode(data, pc),
            (Isa::Ia64, false) => ia64::decode(data, pc),
            (Isa::Sparc, true) => sparc::encode(data, pc),
            (Isa::Sparc, false) => sparc::decode(data, pc),
        }
    }

    /// jumpzippy's native in-place entry point (every ISA is native now;
    /// `Option` kept so a future ISA can land before its native path).
    pub fn rust_in_place(self, encode: bool) -> Option<fn(&mut [u8], u64)> {
        use jumpzippy::*;
        Some(match (self, encode) {
            (Isa::X86, true) => x86::encode_in_place,
            (Isa::X86, false) => x86::decode_in_place,
            (Isa::Arm, true) => arm::encode_in_place,
            (Isa::Arm, false) => arm::decode_in_place,
            (Isa::ArmThumb, true) => arm_thumb::encode_in_place,
            (Isa::ArmThumb, false) => arm_thumb::decode_in_place,
            (Isa::Sparc, true) => sparc::encode_in_place,
            (Isa::Sparc, false) => sparc::decode_in_place,
            (Isa::Ia64, true) => ia64::encode_in_place,
            (Isa::Ia64, false) => ia64::decode_in_place,
            (Isa::Ppc, true) => ppc::encode_in_place,
            (Isa::Ppc, false) => ppc::decode_in_place,
        })
    }

    /// The Phase 1 `lzma_rust2` streaming backend each native ISA keeps as
    /// `reference`.
    pub fn reference(self, encode: bool) -> Option<VecFn> {
        use jumpzippy::*;
        Some(match (self, encode) {
            (Isa::X86, true) => x86::reference::encode,
            (Isa::X86, false) => x86::reference::decode,
            (Isa::Arm, true) => arm::reference::encode,
            (Isa::Arm, false) => arm::reference::decode,
            (Isa::ArmThumb, true) => arm_thumb::reference::encode,
            (Isa::ArmThumb, false) => arm_thumb::reference::decode,
            (Isa::Sparc, true) => sparc::reference::encode,
            (Isa::Sparc, false) => sparc::reference::decode,
            (Isa::Ia64, true) => ia64::reference::encode,
            (Isa::Ia64, false) => ia64::reference::decode,
            (Isa::Ppc, true) => ppc::reference::encode,
            (Isa::Ppc, false) => ppc::reference::decode,
        })
    }
}

/// 7-Zip `Delta.c` over a whole stream from the initial (zero) state.
pub fn c_delta(encode: bool, buf: &mut [u8], dist: u32) {
    let mut st = [0u8; 256];
    // SAFETY: state is DELTA_STATE_SIZE (256) bytes; data is in-bounds.
    unsafe {
        Delta_Init(st.as_mut_ptr());
        if encode {
            Delta_Encode(st.as_mut_ptr(), dist, buf.as_mut_ptr(), buf.len());
        } else {
            Delta_Decode(st.as_mut_ptr(), dist, buf.as_mut_ptr(), buf.len());
        }
    }
}

/// 7-Zip ARM64 converter (not a jumpzippy transform; exposed for completeness).
pub fn c_arm64(encode: bool, buf: &mut [u8], pc: u32) -> usize {
    let p = buf.as_mut_ptr();
    // SAFETY: in-bounds.
    let end = unsafe {
        if encode {
            z7_BranchConv_ARM64_Enc(p, buf.len(), pc)
        } else {
            z7_BranchConv_ARM64_Dec(p, buf.len(), pc)
        }
    };
    end as usize - p as usize
}
