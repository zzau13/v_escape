//! Measure elapsed time for one pass through a mix of public API calls.
use benches::corpora;
use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use std::hint::black_box;

#[allow(dead_code, unused_imports, unused_macros)]
mod common;

fn aggregate(c: &mut Criterion) {
    let log = corpora::access_log();
    for (name, escape, cases) in [
        (
            "html",
            v_htmlescape::escape_string as fn(&str, &mut String),
            corpora::HTML,
        ),
        ("html5", v_html5escape::escape_string, corpora::HTML),
        ("json", v_jsonescape::escape_string, corpora::JSON),
        ("latex", v_latexescape::escape_string, corpora::LATEX),
    ] {
        let mut group = c.benchmark_group(name);
        let all: Vec<_> = common::CASES
            .into_iter()
            .chain(corpora::inputs(cases, &log))
            .collect();
        let fields: Vec<_> = corpora::inputs(cases, &log)
            .filter(|(key, _)| *key != "access-log")
            .collect();
        let full_words: Vec<_> = all
            .iter()
            .copied()
            .filter(|(_, s)| s.len() >= size_of::<usize>())
            .collect();

        for (mix, inputs) in [("all", all), ("full_words", full_words), ("fields", fields)] {
            let mut out = String::new();
            for (_, input) in &inputs {
                out.clear();
                escape(input, &mut out);
            }
            group.throughput(Throughput::Bytes(
                inputs.iter().map(|(_, s)| s.len() as u64).sum(),
            ));
            group.bench_function(mix, |b| {
                b.iter(|| {
                    for &(_, input) in &inputs {
                        out.clear();
                        escape(black_box(input), &mut out);
                        black_box(&out);
                    }
                });
            });
        }
    }
}

criterion_group!(suite, aggregate);
criterion_main!(suite);
