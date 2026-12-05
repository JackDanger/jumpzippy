//! Filter-level wall for the x86 BCJ decode (F50 attribution).
//!
//! usage: x86_wall <member> [<bcj+copy .7z written by 7zz>] [reps]
//!
//! With the 7zz archive (`7zz a -t7z -m0=bcj -m1=copy -mmt=1`), the packed
//! stream (at offset 32, length = member size) is 7zz's BCJ-encoded bytes:
//! the run checks our encode reproduces them and our decode inverts them,
//! then times the decode legs on exactly those bytes.
use std::time::Instant;

fn median_ns(reps: usize, mut f: impl FnMut()) -> u128 {
    let mut v: Vec<u128> = (0..reps)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_nanos()
        })
        .collect();
    v.sort_unstable();
    v[v.len() / 2]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let orig = std::fs::read(&a[1]).expect("member");
    let reps: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(31);
    let packed = match a.get(2) {
        Some(p) => {
            let z = std::fs::read(p).expect("archive");
            let packed = z[32..32 + orig.len()].to_vec();
            assert!(jumpzippy::x86::encode(&orig, 0) == packed, "encode != 7zz");
            packed
        }
        None => jumpzippy::x86::encode(&orig, 0),
    };
    assert!(
        jumpzippy::x86::decode(&packed, 0) == orig,
        "decode != original"
    );
    assert!(jumpzippy::x86::reference::decode(&packed, 0) == orig);

    let r = median_ns(reps, || {
        std::hint::black_box(jumpzippy::x86::reference::decode(&packed, 0));
    });
    let n = median_ns(reps, || {
        std::hint::black_box(jumpzippy::x86::decode(&packed, 0));
    });
    let mut scratch = packed.clone();
    let ip = median_ns(reps, || {
        scratch.copy_from_slice(&packed);
        jumpzippy::x86::decode_in_place(&mut scratch, 0);
        std::hint::black_box(&scratch);
    });
    let cp = median_ns(reps, || {
        scratch.copy_from_slice(&packed);
        std::hint::black_box(&scratch);
    });
    let mb = orig.len() as f64 / 1e6;
    println!(
        "{}\t{}\tref_us={:.0}\tnative_us={:.0}\tinplace_us={:.0}\tmemcpy_us={:.0}\tref_MBps={:.0}\tnative_MBps={:.0}",
        a[1].rsplit('/').next().unwrap(),
        orig.len(),
        r as f64 / 1e3,
        n as f64 / 1e3,
        ip.saturating_sub(cp) as f64 / 1e3,
        cp as f64 / 1e3,
        mb / (r as f64 / 1e9),
        mb / (n as f64 / 1e9),
    );
}
