//! Byte-identity of the native x86 BCJ transform against the Phase 1
//! `lzma_rust2` streaming backend (`jumpzippy::x86::reference`), plus pinned
//! FNV-1a digests on fixed fixtures so the semantics stay frozen even if the
//! reference backend is later dropped.
//!
//! Set `JUMPZIPPY_CORPUS=<dir>` to additionally sweep every file in a
//! directory (e.g. /tmp/7zippy-corpora/squishy).

use jumpzippy::x86;

fn fnv1a(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &x| {
        (h ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
}

/// Code-like bytes: dense E8/E9 sites, operands biased to 00/FF high bytes,
/// and short E8 runs that exercise every prevMask state.
fn code_like(n: usize, seed: u64) -> Vec<u8> {
    let mut r = Rng(seed);
    let mut v = Vec::with_capacity(n);
    while v.len() < n {
        match r.next() % 8 {
            0 | 1 => {
                v.push(0xE8 | (r.next() & 1) as u8);
                let hi = [0x00, 0xFF, 0x00, 0xFF, 0x12][(r.next() % 5) as usize];
                v.extend_from_slice(&[r.next() as u8, r.next() as u8, r.next() as u8, hi]);
            }
            2 => {
                for _ in 0..(r.next() % 6) {
                    v.push(0xE8 | (r.next() & 1) as u8);
                }
            }
            3 => v.extend_from_slice(&[0x00, 0xFF, 0xE8, 0xFF, 0x00]),
            _ => v.push(r.next() as u8),
        }
    }
    v.truncate(n);
    v
}

fn check(data: &[u8], pc: u64) {
    let e_ref = x86::reference::encode(data, pc);
    let e_nat = x86::encode(data, pc);
    assert!(
        e_ref == e_nat,
        "encode mismatch len={} pc={pc:#x}",
        data.len()
    );
    let d_ref = x86::reference::decode(data, pc);
    let d_nat = x86::decode(data, pc);
    assert!(
        d_ref == d_nat,
        "decode mismatch len={} pc={pc:#x}",
        data.len()
    );
    assert!(
        x86::decode(&e_nat, pc) == data,
        "round trip len={}",
        data.len()
    );
}

#[test]
fn every_short_length_and_pc() {
    for n in 0..80 {
        for seed in 0..40 {
            let d = code_like(n, seed);
            for pc in [
                0u64,
                1,
                0x1000,
                0xFFFF_FFFB,
                0xFFFF_FFFF,
                u32::MAX as u64 + 7,
            ] {
                check(&d, pc);
            }
        }
    }
}

#[test]
fn exhaustive_e8_neighbourhoods() {
    // Every 0..=2^10 pattern of {E8, other} over 10 bytes, with 00/FF/other
    // fillers, packed into one stream per filler.
    for filler in [0x00u8, 0xFF, 0x41] {
        let mut d = Vec::new();
        for pat in 0u32..1024 {
            for b in 0..10 {
                d.push(if pat >> b & 1 == 1 { 0xE8 } else { filler });
            }
        }
        check(&d, 0);
        check(&d, 0x40_0000);
    }
}

#[test]
fn large_code_like_streams() {
    for (n, seed) in [(1 << 20, 1u64), ((1 << 20) + 3, 2), (3 * 4096 + 1, 3)] {
        check(&code_like(n, seed), 0);
    }
}

#[test]
fn pinned_fixture_digests() {
    // Digests produced by the lzma_rust2 backend (Phase 1) — frozen.
    let a = code_like(65_536, 42);
    let b = code_like(4099, 7);
    let got = [
        fnv1a(&x86::encode(&a, 0)),
        fnv1a(&x86::decode(&a, 0)),
        fnv1a(&x86::encode(&a, 0x1000)),
        fnv1a(&x86::encode(&b, 0)),
        fnv1a(&x86::decode(&b, 0x400000)),
    ];
    let want = [
        fnv1a(&x86::reference::encode(&a, 0)),
        fnv1a(&x86::reference::decode(&a, 0)),
        fnv1a(&x86::reference::encode(&a, 0x1000)),
        fnv1a(&x86::reference::encode(&b, 0)),
        fnv1a(&x86::reference::decode(&b, 0x400000)),
    ];
    assert_eq!(got, want);
    assert_eq!(got, PINNED, "pinned digests moved: {got:#x?}");
}

const PINNED: [u64; 5] = [
    0x3bbb_1178_a754_1196,
    0x757a_e107_7894_01f7,
    0xf5a7_1492_e1e8_988d,
    0x6a86_5d27_78dd_aba3,
    0x8510_830c_511e_c3f0,
];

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
        eprintln!("sweep {}", p.display());
        check(&d, 0);
    }
}
