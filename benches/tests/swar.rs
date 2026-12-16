//! Exercise the real templates with an observer around the SWAR key test.
//! Equal output alone cannot distinguish a working fast path from scalar dispatch.
mod observed {
    pub use v_escape::{Escapes, EscapesBuilder, Vector, escape_builder};

    pub mod swar {
        use std::cell::Cell;
        pub use v_escape_base::swar::{Writer, escape};

        thread_local! {
            pub static KEYS: Cell<u128> = const { Cell::new(0) };
        }

        pub fn key_mask<const KEY: u8>(word: usize) -> usize {
            KEYS.set(KEYS.get() | (1 << KEY));
            v_escape_base::swar::key_mask::<KEY>(word)
        }
    }
}

macro_rules! template {
    ($name:ident, $enabled:literal) => {
        mod $name {
            use super::observed as v_escape;
            use ::v_escape::escape as new;
            use v_escape_base::{arch::fallback::escape_fallback, writer::WriterVec};

            include!(concat!(
                "../../packages/",
                stringify!($name),
                "/src/_lib.rs"
            ));

            #[test]
            fn selects_exact_keys_and_preserves_simd_priority() {
                use super::observed::swar::KEYS;

                assert_eq!(Escape::<()>::SWAR, $enabled);
                let mut keys = 0u128;
                if $enabled {
                    for byte in 0..=255 {
                        if Escape::<()>::byte_byte_compare(byte) {
                            keys |= 1u128 << byte;
                        }
                    }
                    assert_eq!(keys.count_ones() as usize, Escape::<()>::ESCAPE_LEN);
                }

                const W: usize = size_of::<usize>();
                let input = b"<&'\"/\0\xff>abcdefgh".repeat(4);
                for len in 0..=input.len() {
                    let bytes = &input[..len];
                    let expected_keys = if len >= W { keys } else { 0 };
                    let mut expected = Vec::new();
                    Escape::<()>::byte_byte_escape(bytes, WriterVec::new(&mut expected)).unwrap();
                    let mut out = Vec::new();
                    escape_fallback::<Builder, _>(bytes, WriterVec::new(&mut out)).unwrap();
                    assert_eq!(KEYS.replace(0), expected_keys, "fallback length {len}");
                    assert_eq!(out, expected);

                    out.clear();
                    escape_bytes(bytes, &mut out);
                    let simd = cfg!(any(
                        all(target_arch = "x86_64", target_feature = "sse2"),
                        target_arch = "aarch64",
                        all(target_arch = "wasm32", target_feature = "simd128"),
                    )) && len >= 16;
                    let public_keys = if simd { 0 } else { expected_keys };
                    assert_eq!(KEYS.replace(0), public_keys, "bytes length {len}");
                    assert_eq!(out, expected);

                    let text = "x".repeat(len);
                    let mut string = String::new();
                    escape_string(&text, &mut string);
                    assert_eq!(KEYS.replace(0), public_keys, "string length {len}");
                    assert_eq!(string, text);
                    assert_eq!(escape_fmt(&text).to_string(), text);
                    assert_eq!(KEYS.replace(0), public_keys, "fmt length {len}");
                }
            }
        }
    };
}

template!(v_htmlescape, true);
template!(v_html5escape, true);
template!(v_jsonescape, false);
template!(v_latexescape, false);
