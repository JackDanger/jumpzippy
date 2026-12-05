use criterion::{black_box, criterion_group, criterion_main, Criterion, Throughput};

fn bench_decode(c: &mut Criterion) {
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
    // Pre-encode so decode bench works on actual BCJ-encoded data.
    let encoded_x86 = jumpzippy::x86::encode(&input, 0);
    let encoded_arm = jumpzippy::arm::encode(&input, 0);

    let mut group = c.benchmark_group("decode");
    group.throughput(Throughput::Bytes(input.len() as u64));
    group.bench_function("bcj_x86_64k", |b| {
        b.iter(|| jumpzippy::x86::decode(black_box(&encoded_x86), 0));
    });
    group.bench_function("bcj_x86_64k_reference", |b| {
        b.iter(|| jumpzippy::x86::reference::decode(black_box(&encoded_x86), 0));
    });
    group.bench_function("bcj_arm_64k", |b| {
        b.iter(|| jumpzippy::arm::decode(black_box(&encoded_arm), 0));
    });
    group.finish();
}

criterion_group!(benches, bench_decode);
criterion_main!(benches);
