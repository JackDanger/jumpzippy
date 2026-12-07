//! FFI anchor bench: the vendored 7-Zip C branch converters (the per-section
//! floor) next to jumpzippy's current paths, on fixed sectors.
//!
//! `cargo bench --features ffi-anchor --bench ffi_anchor [-- <filter>]`
//!
//! Matrix: {x86, arm, armt, ppc, ia64, sparc} x {dec, enc} x {exe, text}
//! x {1, 4, 16} MiB. Each iteration transforms all 5 seeds' sectors, so the
//! reported throughput is over 5 x size. Legs:
//! - `c`        7-Zip C, in place (scratch refresh is criterion setup, untimed)
//! - `rust_ip`  jumpzippy native in place (ISAs that are native)
//! - `rust_api` jumpzippy `&[u8] -> Vec<u8>` public API (alloc + copy + filter)
//!
//! `benches/section_grid.rs` prints the same comparison as a markdown table
//! with the scan/dense sections added (see study/ffi-anchor.md).
use std::time::Duration;

use criterion::{criterion_group, criterion_main, BatchSize, BenchmarkId, Criterion, Throughput};

mod ffi;
use ffi::shapes::{gen, Shape, SEEDS, SIZES};

fn bench(c: &mut Criterion) {
    for isa in ffi::ALL {
        for enc in [false, true] {
            for shape in [Shape::Exe, Shape::Text] {
                let dir = if enc { "enc" } else { "dec" };
                let mut g = c.benchmark_group(format!("{}/{dir}/{}", isa.name(), shape.name()));
                g.sample_size(10)
                    .warm_up_time(Duration::from_millis(300))
                    .measurement_time(Duration::from_secs(2));
                for size in SIZES {
                    let srcs: Vec<Vec<u8>> = SEEDS
                        .iter()
                        .map(|&s| {
                            let d = gen(isa, shape, size, s);
                            // decode legs run on encoded streams
                            if enc {
                                d
                            } else {
                                isa.c(true, &d, 0)
                            }
                        })
                        .collect();
                    g.throughput(Throughput::Bytes((size * SEEDS.len()) as u64));
                    let id = format!("{}MiB", size >> 20);
                    g.bench_function(BenchmarkId::new("c", &id), |b| {
                        b.iter_batched_ref(
                            || srcs.clone(),
                            |bufs| {
                                for buf in bufs.iter_mut() {
                                    isa.c_in_place(enc, buf, 0);
                                }
                            },
                            BatchSize::LargeInput,
                        )
                    });
                    if let Some(f) = isa.rust_in_place(enc) {
                        g.bench_function(BenchmarkId::new("rust_ip", &id), |b| {
                            b.iter_batched_ref(
                                || srcs.clone(),
                                |bufs| {
                                    for buf in bufs.iter_mut() {
                                        f(buf, 0);
                                    }
                                },
                                BatchSize::LargeInput,
                            )
                        });
                    }
                    g.bench_function(BenchmarkId::new("rust_api", &id), |b| {
                        b.iter_with_large_drop(|| {
                            srcs.iter().map(|s| isa.rust(enc, s, 0)).collect::<Vec<_>>()
                        })
                    });
                }
                g.finish();
            }
        }
    }
}

criterion_group!(benches, bench);
criterion_main!(benches);
