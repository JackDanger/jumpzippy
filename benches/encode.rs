use criterion::{black_box, criterion_group, criterion_main, Criterion, Throughput};

fn bench_encode(c: &mut Criterion) {
    // 64 KiB of seeded pseudo-random bytes simulating code sections.
    let input: Vec<u8> = {
        let mut state: u64 = 42;
        (0..64 * 1024)
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                (state >> 33) as u8
            })
            .collect()
    };

    let mut group = c.benchmark_group("encode");
    group.throughput(Throughput::Bytes(input.len() as u64));
    group.bench_function("bcj_x86_64k", |b| {
        b.iter(|| jumpzippy::x86::encode(black_box(&input), 0));
    });
    group.bench_function("bcj_arm_64k", |b| {
        b.iter(|| jumpzippy::arm::encode(black_box(&input), 0));
    });
    group.finish();
}

criterion_group!(benches, bench_encode);
criterion_main!(benches);
