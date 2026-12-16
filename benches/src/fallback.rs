use benches::corpora;
use criterion::{Bencher, Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use v_escape_base::{Escapes, EscapesBuilder, arch::fallback::escape_fallback, writer::WriterVec};

mod common;

// Expand the actual templates locally to access their private builders and
// bypass SIMD dispatch even on machines that support AVX2.
macro_rules! template {
    ($name:ident) => {
        #[allow(dead_code, unexpected_cfgs)]
        mod $name {
            use v_escape::escape as new;
            include!(concat!(
                "../../packages/",
                stringify!($name),
                "/src/_lib.rs"
            ));
            pub(super) fn scalar(input: &str) -> impl FnMut(&mut criterion::Bencher) {
                super::measure::<Builder, false>(input)
            }
            pub(super) fn fallback(input: &str) -> impl FnMut(&mut criterion::Bencher) {
                super::measure::<Builder, true>(input)
            }
        }
    };
}

template!(v_htmlescape);
template!(v_html5escape);
template!(v_jsonescape);
template!(v_latexescape);

fn measure<E: EscapesBuilder, const DISPATCH: bool>(input: &str) -> impl FnMut(&mut Bencher) {
    move |b| {
        let mut out = Vec::with_capacity(input.len());
        b.iter(|| {
            out.clear();
            let bytes = black_box(input.as_bytes());
            let writer = WriterVec::new(&mut out);
            if DISPATCH {
                escape_fallback::<E, _>(bytes, writer).unwrap();
            } else {
                E::Escapes::<()>::byte_byte_escape(bytes, writer).unwrap();
            }
            black_box(&out);
        });
    }
}

fn functions(c: &mut Criterion) {
    macro_rules! compare {
        ($name:ident, $cases:expr) => {
            common::register_cases!(
                c,
                concat!(stringify!($name), "/scalar"),
                $name::scalar,
                $cases
            );
            common::register_cases!(
                c,
                concat!(stringify!($name), "/fallback"),
                $name::fallback,
                $cases
            );
        };
    }
    compare!(v_htmlescape, corpora::HTML);
    compare!(v_html5escape, corpora::HTML);
    compare!(v_jsonescape, corpora::JSON);
    compare!(v_latexescape, corpora::LATEX);
}

criterion_group!(suite, functions);
criterion_main!(suite);
