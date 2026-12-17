use proc_macro2::{Ident, TokenStream};
use quote::quote;

pub fn replacement_fn(mappings: &[(u8, String)]) -> TokenStream {
    let replacements = mappings.iter().map(|(byte, replacement)| {
        quote! { #byte => Some(#replacement), }
    });

    quote! {
        fn replacement(byte: u8) -> Option<&'static str> {
            match byte {
                #(#replacements)*
                _ => None,
            }
        }
    }
}

pub fn build_tests(package: &Ident, mappings: &[(u8, String)]) -> anyhow::Result<TokenStream> {
    let escapes = String::from_utf8(mappings.iter().map(|(byte, _)| *byte).collect())
        .map_err(|e| anyhow::anyhow!("escape characters must be valid UTF-8: {}", e))?;
    let escaped: String = mappings
        .iter()
        .map(|(_, replacement)| replacement.as_str())
        .collect();
    let replacement = replacement_fn(mappings);

    // Keep this contract independent of the template, including the unescaped slash.
    let html5 = (package == "v_html5escape").then(|| {
        quote! {
            #[test]
            fn escapes_only_html_sensitive_characters() {
                let input = "&<>\"'/7?";
                let expected = "&amp;&lt;&gt;&quot;&#x27;/7?";
                check(input, expected);

                #[cfg(feature = "bytes")]
                check_bytes(
                    &[input.as_bytes(), &[0xff]].concat(),
                    &[expected.as_bytes(), &[0xff]].concat(),
                );
            }
        }
    });

    Ok(quote! {
        #![cfg(any(feature = "string", feature = "fmt", feature = "bytes"))]

        const ESCAPES: &str = #escapes;
        const ESCAPED: &str = #escaped;

        #replacement

        #[cfg(feature = "bytes")]
        fn check_bytes(input: &[u8], expected: &[u8]) {
            let mut output = Vec::new();
            #package::escape_bytes(input, &mut output);
            assert_eq!(output, expected, "escape_bytes");
        }

        fn check(input: &str, expected: &str) {
            #[cfg(feature = "string")]
            {
                let mut output = String::new();
                #package::escape_string(input, &mut output);
                assert_eq!(output, expected, "escape_string");
            }
            #[cfg(feature = "fmt")]
            assert_eq!(#package::escape_fmt(input).to_string(), expected, "escape_fmt");
            #[cfg(feature = "bytes")]
            check_bytes(input.as_bytes(), expected.as_bytes());
        }

        #[cfg(any(feature = "string", feature = "bytes"))]
        #[test]
        fn appends_to_existing_output() {
            #[cfg(feature = "string")]
            {
                let mut output = String::from("π");
                #package::escape_string(ESCAPES, &mut output);
                assert_eq!(output, format!("π{ESCAPED}"));
            }
            #[cfg(feature = "bytes")]
            {
                let mut output = vec![0xfe];
                #package::escape_bytes(ESCAPES.as_bytes(), &mut output);
                assert_eq!(output, [&[0xfe][..], ESCAPED.as_bytes()].concat());
            }
        }

        fn reference(input: &str) -> String {
            let mut output = String::new();
            for c in input.chars() {
                if c.is_ascii() && let Some(value) = replacement(c as u8) {
                    output.push_str(value);
                } else {
                    output.push(c);
                }
            }
            output
        }

        #[test]
        fn empty_and_repeated_escapes() {
            check("", "");
            check(&String::with_capacity(16), "");
            check(&std::borrow::Cow::Owned(ESCAPES.to_owned()), ESCAPED);
            for count in [1, 2, 3, 5, 13, 1024] {
                for (prefix, suffix) in [
                    ("", ""), ("", "foobar"), ("f", ""), ("f", "foobar"),
                    ("do", ""), ("do", "b"), ("do", "bar"), ("foobar", "bar"),
                    ("foobar", "foobar"), ("é🦀", "東京"),
                ] {
                    let input = [prefix, &ESCAPES.repeat(count), suffix].concat();
                    check(&input, &reference(&input));
                }
            }
        }

        #[test]
        fn every_ascii_byte() {
            for byte in 0..=127 {
                let input = char::from(byte).to_string();
                check(&input, replacement(byte).unwrap_or(&input));
            }
        }

        #[test]
        fn unicode_without_escapes() {
            let text: String = (char::MIN..=char::MAX)
                .filter(|c| !c.is_ascii() || replacement(*c as u8).is_none())
                .collect();
            check(&text, &text);
            check(
                &[ESCAPES, &text, ESCAPES, &text, ESCAPES].concat(),
                &[ESCAPED, &text, ESCAPED, &text, ESCAPED].concat(),
            );
        }

        #[test]
        fn long_sparse_escapes() {
            let plain = "foobar".repeat(1024);
            let expected = reference(&plain);
            check(&plain, &expected);
            check(
                &[&plain[..], &ESCAPES.repeat(13)].concat().repeat(1024),
                &[&expected[..], &ESCAPED.repeat(13)].concat().repeat(1024),
            );
        }

        #[test]
        fn single_escape_at_word_and_vector_boundaries() {
            let Some(padding) = (0..=127).find(|&byte| replacement(byte).is_none()) else {
                return;
            };
            let padding = char::from(padding).to_string();
            for width in [4, 8, 16, 32, 64, 128] {
                for len in [width - 1, width, width + 1, 2 * width + 1] {
                    for pos in [0, width - 1, width, width + 1, len - 1] {
                        if pos >= len {
                            continue;
                        }
                        let prefix = padding.repeat(pos);
                        let suffix = padding.repeat(len - pos - 1);
                        for byte in ESCAPES.bytes() {
                            let input = format!("{prefix}{}{suffix}", char::from(byte));
                            let expected = format!("{prefix}{}{suffix}", replacement(byte).unwrap());
                            check(&input, &expected);
                        }
                    }
                }
            }
        }

        #[cfg(feature = "bytes")]
        #[test]
        fn preserves_non_utf8_bytes() {
            let invalid = [0xff, 0xed, 0xa0, 0x80];
            check_bytes(&invalid, &invalid);
            let input: Vec<u8> = (0..=255).collect();
            let mut expected = Vec::new();
            for &byte in &input {
                match replacement(byte) {
                    Some(text) => expected.extend_from_slice(text.as_bytes()),
                    None => expected.push(byte),
                }
                check_bytes(&[byte], replacement(byte).map_or(&[byte][..], str::as_bytes));
            }
            check_bytes(&input, &expected);
            check_bytes(
                &[&invalid[..], ESCAPES.as_bytes(), &invalid, ESCAPES.as_bytes(), &invalid].concat(),
                &[&invalid[..], ESCAPED.as_bytes(), &invalid, ESCAPED.as_bytes(), &invalid].concat(),
            );
        }

        #html5
    })
}
