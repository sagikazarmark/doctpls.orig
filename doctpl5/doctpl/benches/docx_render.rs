use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use doctpl::DocTemplateEngine;

#[allow(dead_code)]
mod docx_fixture_data {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/testing/docx_fixtures.rs"
    ));
}

use docx_fixture_data::benchmark_fixtures;

fn benchmark_docx_render(c: &mut Criterion) {
    let engine = DocTemplateEngine::new();
    let mut group = c.benchmark_group("docx_render");
    group.sample_size(10);

    for case in benchmark_fixtures().expect("failed to build benchmark fixtures") {
        group.throughput(Throughput::Bytes(case.template.len() as u64));
        group.bench_with_input(BenchmarkId::from_parameter(case.name), &case, |b, case| {
            b.iter(|| {
                engine
                    .render_docx(black_box(&case.template), black_box(&case.data))
                    .unwrap()
            });
        });
    }

    group.finish();
}

criterion_group!(benches, benchmark_docx_render);
criterion_main!(benches);
