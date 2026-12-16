use v_escape::escape;

escape! {
    '"' -> "&quot;",
    '<' -> "&lt;"
}

#[test]
fn lookup() {
    assert!(Escape::<()>::byte_byte_compare(b'<'));
    assert!(!Escape::<()>::byte_byte_compare(0xff));
}

#[cfg(any(feature = "fmt", feature = "string"))]
#[test]
fn test() {
    let s = "Hello,< world!\"";
    #[cfg(feature = "fmt")]
    assert_eq!(escape_fmt(s).to_string(), "Hello,&lt; world!&quot;");
    #[cfg(feature = "string")]
    {
        let mut escaped = String::with_capacity(s.len());
        escape_string(s, &mut escaped);
        assert_eq!(escaped, "Hello,&lt; world!&quot;");
    }
}

#[cfg(feature = "bytes")]
mod single {
    v_escape::escape! { b'!' -> "bang" }

    #[test]
    fn all_bytes() {
        let input: Vec<_> = (0..=255).collect();
        let mut output = Vec::new();
        escape_bytes(&input, &mut output);
        let mut expected = input;
        expected.splice(33..34, b"bang".iter().copied());
        assert_eq!(output, expected);
    }
}

#[cfg(feature = "bytes")]
mod verified_mask {
    v_escape::escape! { 34 -> "A", 38 -> "B", 39 -> "C", 60 -> "D", 62 -> "E" }

    #[test]
    fn all_bytes() {
        let input: Vec<_> = (0..=255).collect();
        let mut output = Vec::new();
        escape_bytes(&input, &mut output);
        let mut expected = input;
        for (index, replacement) in [34, 38, 39, 60, 62].into_iter().zip(*b"ABCDE") {
            expected[index] = replacement;
        }
        assert_eq!(output, expected);
    }
}

#[cfg(feature = "bytes")]
mod ascii_boundaries {
    // Deliberately unordered so the lookup indices must follow the sorted
    // replacements. The high bytes of the input must pass through unchanged.
    v_escape::escape! { 127 -> "[DEL]", b'\0' -> "[NUL]", 126 -> "~!" }

    #[test]
    fn lookup_indices_and_sentinel_cover_all_bytes() {
        for byte in 0..=255 {
            let position = Escape::<()>::position(byte);
            let expected = match byte {
                0 => Some("[NUL]"),
                126 => Some("~!"),
                127 => Some("[DEL]"),
                _ => None,
            };
            assert_eq!(Escape::<()>::byte_byte_compare(byte), expected.is_some());
            match expected {
                Some(quote) => assert_eq!(Escape::<()>::escape(position), quote),
                None => assert_eq!(position, Escape::<()>::ESCAPE_LEN),
            }
        }
    }

    #[test]
    fn escapes_across_vector_and_unroll_boundaries() {
        let mut storage = vec![b'x'; 32];
        storage.extend(0..=255);
        for offset in 0..32 {
            let mut output = Vec::new();
            escape_bytes(&storage[offset..], &mut output);
            let mut expected = vec![b'x'; 32 - offset];
            expected.extend_from_slice(b"[NUL]");
            expected.extend(1..126);
            expected.extend_from_slice(b"~![DEL]");
            expected.extend(128..=255);
            assert_eq!(output, expected, "offset {offset}");
        }
    }
}

#[cfg(feature = "bytes")]
mod fallback {
    use v_escape_base::{arch::fallback::escape_fallback, writer::WriterVec};

    v_escape::escape! {
        0 -> "nul", 34 -> "&quot;", 38 -> "&amp;", 39 -> "'!",
        47 -> "", 60 -> "&lt;", 62 -> "&gt;", 127 -> "DEL"
    }

    #[cfg(feature = "string")]
    #[test]
    fn string_fallback_appends_complete_utf8_spans() {
        v_escape_base::builder_string!(
            append,
            v_escape_base::arch::fallback::escape_fallback,
            escape_fallback,
            Builder
        );
        let mut output = String::from("prefix");
        append("é<", &mut output);
        append("你好🛒<&>é/🙂", &mut output);
        assert_eq!(output, "prefixé&lt;你好🛒&lt;&amp;&gt;é🙂");
    }

    fn compare(input: &[u8]) {
        let mut expected = b"prefix".to_vec();
        let mut actual = expected.clone();
        Escape::<()>::byte_byte_escape(input, WriterVec::new(&mut expected)).unwrap();
        escape_fallback::<Builder, _>(input, WriterVec::new(&mut actual)).unwrap();
        assert_eq!(actual, expected, "{input:?}");
    }

    #[test]
    fn word_boundaries_and_tails() {
        const W: usize = size_of::<usize>();
        for input in [
            "",
            "abc",
            "<",
            "no specials here",
            "你好🛒<&>é",
            "<<&&//>>",
            "\0\x01\x01",
        ] {
            compare(input.as_bytes());
        }
        let mut data = vec![b'x'; 5 * W];
        for offset in 0..W {
            for at in 0..3 * W {
                data[offset + at..][..2].copy_from_slice(b"<&");
                for len in at..=at + W + 1 {
                    compare(&data[offset..][..len]);
                }
                data[offset + at..][..2].fill(b'x');
            }
        }
        data.extend(0..=255);
        data.extend(b"<&\xff\"/\x7f\x00\x01".repeat(W));
        for offset in 0..W {
            compare(&data[offset..]);
        }
    }
}
