//! Byte-identity of every jumpzippy BCJ transform against the vendored
//! 7-Zip C converters (`--features ffi-anchor`), and — for ISAs that went
//! native — against the Phase 1 `lzma_rust2` backend (`<isa>::reference`).
//!
//! `JUMPZIPPY_CORPUS=<dir>` additionally sweeps every file in a directory.

#[path = "../benches/ffi/mod.rs"]
mod ffi;

use ffi::shapes::{gen, Rng, ALL_SHAPES};
use ffi::{Isa, ALL};

const PCS: [u64; 7] = [
    0,
    1,
    4,
    0x1000,
    0x40_0000,
    0xFFFF_FFF0,
    u32::MAX as u64 + 0x10,
];

/// The C converters fold `pc` into the operand at instruction granularity
/// (e.g. ARM `(pc + i + 8) >> 2`), XZ / lzma-rust2 at byte granularity
/// (`((src << 2) + pc + i + 8) >> 2`). Both formats require a start offset
/// aligned to the ISA's instruction alignment (7z always uses 0), and the
/// two agree on every aligned `pc`; the C oracle is checked there. The
/// jumpzippy semantics for unaligned `pc` stay those of the Phase 1 backend
/// (checked against `reference`).
fn pc_align(isa: Isa) -> u64 {
    match isa {
        Isa::X86 => 1,
        Isa::ArmThumb => 2,
        Isa::Arm | Isa::Ppc | Isa::Sparc => 4,
        Isa::Ia64 => 16,
    }
}

fn check(isa: Isa, data: &[u8], pc: u64, what: &str) {
    for enc in [false, true] {
        let c = isa.c(enc, data, pc as u32);
        let r = isa.rust(enc, data, pc);
        if pc.is_multiple_of(pc_align(isa)) && c != r {
            let at = c.iter().zip(&r).position(|(a, b)| a != b).unwrap_or(0);
            panic!(
                "{} {} vs C: len={} pc={pc:#x} {what}: first diff @{at} c={:02x?} rust={:02x?}",
                isa.name(),
                if enc { "encode" } else { "decode" },
                data.len(),
                &c[at.saturating_sub(4)..(at + 8).min(c.len())],
                &r[at.saturating_sub(4)..(at + 8).min(r.len())],
            );
        }
        // XZ's simple filters fold `pc` at byte granularity, like the
        // Phase 1 backend; same aligned-pc-only comparison as the C oracle.
        // xz's unprocessed tail (their returning count) is what the next
        // buffer call re-processes, so whole-stream calls leave the same
        // trailing bytes unfiltered as 7-Zip and jumpzippy do.
        let x = isa.xz(enc, data, pc as u32);
        if pc.is_multiple_of(pc_align(isa)) && x != r {
            let at = x.iter().zip(&r).position(|(a, b)| a != b).unwrap_or(0);
            panic!(
                "{} {} vs XZ: len={} pc={pc:#x} {what}: first diff @{at} xz={:02x?} rust={:02x?}",
                isa.name(),
                if enc { "encode" } else { "decode" },
                data.len(),
                &x[at.saturating_sub(4)..(at + 8).min(x.len())],
                &r[at.saturating_sub(4)..(at + 8).min(r.len())],
            );
        }
        if let Some(f) = isa.reference(enc) {
            assert!(f(data, pc) == r, "{} vs reference {what}", isa.name());
        }
        if let Some(f) = isa.rust_in_place(enc) {
            let mut b = data.to_vec();
            f(&mut b, pc);
            assert!(b == r, "{} in_place {what}", isa.name());
        }
    }
    // Round trip only holds on aligned pc (the >> shift drops the low bits).
    if !pc.is_multiple_of(pc_align(isa)) {
        return;
    }
    let e = isa.rust(true, data, pc);
    assert!(
        isa.rust(false, &e, pc) == data,
        "{} round trip {what}",
        isa.name()
    );
}

#[test]
fn every_short_length_shape_and_pc() {
    for isa in ALL {
        for n in 0..96 {
            for shape in ALL_SHAPES {
                for seed in 0..6 {
                    let d = gen(isa, shape, n, seed);
                    for pc in PCS {
                        check(isa, &d, pc, shape.name());
                    }
                }
            }
        }
    }
}

#[test]
fn random_bytes_sweep() {
    for isa in ALL {
        let mut r = Rng(7);
        for n in [1usize, 3, 15, 16, 17, 255, 4095, 4096, 4097, 65_539] {
            for _ in 0..8 {
                let d: Vec<u8> = (0..n).map(|_| r.u8()).collect();
                let pc = r.next() & !(pc_align(isa) - 1);
                check(isa, &d, pc, "random");
            }
        }
    }
}

#[test]
fn large_fixed_sectors() {
    for isa in ALL {
        for shape in ALL_SHAPES {
            for (n, seed) in [(1 << 20, 1u64), ((1 << 20) + 7, 2), (3 * 4096 + 5, 3)] {
                check(isa, &gen(isa, shape, n, seed), 0, shape.name());
            }
        }
    }
}

#[test]
fn corpus_sweep() {
    let Ok(dir) = std::env::var("JUMPZIPPY_CORPUS") else {
        return;
    };
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if !p.is_file() {
            continue;
        }
        let d = std::fs::read(&p).unwrap();
        if d.len() > 64 << 20 {
            continue;
        }
        for isa in ALL {
            eprintln!("sweep {} {}", isa.name(), p.display());
            check(isa, &d, 0, &p.display().to_string());
        }
    }
}

/// The section shapes must isolate what they claim: `Scan` has no
/// convertible site (C encode is the identity) and `Dense` converts heavily.
#[test]
fn shapes_isolate_sections() {
    use ffi::shapes::Shape;
    for isa in ALL {
        let n = 1 << 16;
        let s = gen(isa, Shape::Scan, n, 1);
        assert!(isa.c(true, &s, 0) == s, "{} scan has sites", isa.name());
        let d = gen(isa, Shape::Dense, n, 1);
        let e = isa.c(true, &d, 0x1234_5670);
        let changed = e.iter().zip(&d).filter(|(a, b)| a != b).count();
        assert!(
            changed > n / 8,
            "{} dense changed only {changed}",
            isa.name()
        );
        let x = gen(isa, Shape::Exe, n, 1);
        let e = isa.c(true, &x, 0x1234_5670);
        assert!(e != x, "{} exe has no sites", isa.name());
    }
}
