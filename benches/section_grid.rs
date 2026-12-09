//! Per-section timing grid: 7-Zip C (FFI anchor) vs xz 5.6 (second
//! competitor) vs jumpzippy, printed as markdown for study/*.md.
//!
//! `cargo bench --features ffi-anchor --bench section_grid -- [isa..] [--dir dec|enc|both] [--reps N]`
//!
//! Sections (see `benches/ffi/shapes.rs`): `scan` (no sites: opcode scan
//! only), `dense` (every slot a site: convert/rewrite only), `exe` (realistic
//! mix), `text` (non-code member). Each cell = median over 5 seeds of the
//! per-seed median over N reps; legs are interleaved rep by rep so clock
//! drift hits all legs alike. In-place legs time only the transform (the
//! scratch refresh copy is outside the timer); `api` is the public
//! `&[u8] -> Vec` call (alloc + copy + filter).
use std::hint::black_box;
use std::time::Instant;

mod ffi;
use ffi::shapes::{gen, ALL_SHAPES, SEEDS, SIZES};
use ffi::Isa;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut isas = Vec::new();
    let mut dirs = vec![false, true];
    let mut reps_override = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--bench" => {}
            "--dir" => {
                dirs = match it.next().map(String::as_str) {
                    Some("dec") => vec![false],
                    Some("enc") => vec![true],
                    _ => vec![false, true],
                }
            }
            "--reps" => reps_override = it.next().and_then(|s| s.parse().ok()),
            s => {
                if let Some(i) = Isa::from_name(s) {
                    isas.push(i)
                }
            }
        }
    }
    if isas.is_empty() {
        isas = ffi::ALL.to_vec();
    }

    for isa in isas {
        println!("\n### {}\n", isa.name());
        println!("| dir | section | size | C µs | xz µs | native in-place µs | api (Vec) µs | reference µs | native/C | verdict |");
        println!("|---|---|---:|---:|---:|---:|---:|---:|---:|:---:|");
        for &enc in &dirs {
            for shape in ALL_SHAPES {
                for size in SIZES {
                    let reps = reps_override.unwrap_or(match size >> 20 {
                        1 => 41,
                        4 => 21,
                        _ => 11,
                    });
                    let ip = isa.rust_in_place(enc);
                    let rf = isa.reference(enc);
                    let (mut c_s, mut x_s, mut n_s, mut a_s, mut r_s) =
                        (vec![], vec![], vec![], vec![], vec![]);
                    for &seed in &SEEDS {
                        let d = gen(isa, shape, size, seed);
                        let src = if enc { d } else { isa.c(true, &d, 0) };
                        let mut scratch = src.clone();
                        let (mut c, mut x, mut n, mut a, mut r) =
                            (vec![], vec![], vec![], vec![], vec![]);
                        for _ in 0..reps {
                            scratch.copy_from_slice(&src);
                            let t = Instant::now();
                            isa.c_in_place(enc, &mut scratch, 0);
                            c.push(t.elapsed().as_secs_f64());
                            black_box(&scratch);
                            scratch.copy_from_slice(&src);
                            let t = Instant::now();
                            isa.xz_in_place(enc, &mut scratch, 0);
                            x.push(t.elapsed().as_secs_f64());
                            black_box(&scratch);
                            if let Some(f) = ip {
                                scratch.copy_from_slice(&src);
                                let t = Instant::now();
                                f(&mut scratch, 0);
                                n.push(t.elapsed().as_secs_f64());
                                black_box(&scratch);
                            }
                            let t = Instant::now();
                            let v = isa.rust(enc, black_box(&src), 0);
                            a.push(t.elapsed().as_secs_f64());
                            drop(black_box(v));
                            if let Some(f) = rf {
                                let t = Instant::now();
                                let v = f(black_box(&src), 0);
                                r.push(t.elapsed().as_secs_f64());
                                drop(black_box(v));
                            }
                        }
                        c_s.push(median(c));
                        x_s.push(median(x));
                        a_s.push(median(a));
                        if !n.is_empty() {
                            n_s.push(median(n));
                        }
                        if !r.is_empty() {
                            r_s.push(median(r));
                        }
                    }
                    let us = |v: &Vec<f64>| {
                        if v.is_empty() {
                            "—".to_string()
                        } else {
                            format!("{:.0}", median(v.clone()) * 1e6)
                        }
                    };
                    let c = median(c_s.clone());
                    // The native wall is the in-place transform once the ISA
                    // has one; before that it is the API path it rides.
                    let nat = if n_s.is_empty() {
                        median(a_s.clone())
                    } else {
                        median(n_s.clone())
                    };
                    let ratio = nat / c;
                    println!(
                        "| {} | {} | {} MiB | {} | {} | {} | {} | {} | {:.2}x | {} |",
                        if enc { "enc" } else { "dec" },
                        shape.name(),
                        size >> 20,
                        us(&c_s),
                        us(&x_s),
                        us(&n_s),
                        us(&a_s),
                        us(&r_s),
                        ratio,
                        if ratio <= 1.0 { "✅" } else { "❌" },
                    );
                }
            }
        }
    }
}
