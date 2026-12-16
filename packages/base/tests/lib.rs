#![cfg(all(feature = "string", feature = "fmt", feature = "bytes"))]
use v_escape_base::{Escapes, EscapesBuilder, Vector, escape_builder, writer::WriterVec};

mod no_false_positive {
    use super::*;

    #[derive(Debug, Clone, Copy)]
    struct Equal<V: Vector> {
        a: V,
    }

    struct Builder;
    impl EscapesBuilder for Builder {
        type Escapes<V: Vector> = Equal<V>;

        fn new<V: Vector>() -> Self::Escapes<V> {
            Equal { a: V::splat(b'a') }
        }
    }

    impl<V: Vector> Escapes for Equal<V> {
        const ESCAPE_LEN: usize = 1;

        const FALSE_POSITIVE: bool = false;

        type Vector = V;

        #[inline(always)]
        fn masking(&self, vector2: V) -> V {
            self.a.cmpeq(vector2)
        }

        #[inline(always)]
        fn escape(_: usize) -> &'static str {
            "foo"
        }

        #[inline(always)]
        fn position(_: u8) -> usize {
            0
        }

        #[inline(always)]
        fn byte_byte_compare(c: u8) -> bool {
            c == b'a'
        }
    }

    escape_builder!(Builder);

    #[test]
    fn swar_matches_scalar_without_codegen_or_dispatch() {
        use std::cell::Cell;
        use v_escape_base::swar::{escape, key_mask};

        const W: usize = size_of::<usize>();
        let mut data = [b'x'; 5 * W];
        let mut scalar = Vec::new();
        let mut swar = Vec::new();
        let calls = Cell::new(0);
        let mut check = |input: &[u8]| {
            scalar.clear();
            swar.clear();
            calls.set(0);
            Equal::<()>::byte_byte_escape(input, WriterVec::new(&mut scalar)).unwrap();
            escape::<Equal<()>, _>(input, WriterVec::new(&mut swar), |word| {
                calls.set(calls.get() + 1);
                key_mask::<b'a'>(word)
            })
            .unwrap();
            assert_eq!(calls.get() > 0, input.len() >= W);
            assert_eq!(swar, scalar, "{input:?}");
        };

        for offset in 0..W {
            for len in 0..=4 * W {
                check(&data[offset..][..len]);
            }
        }
        for lane in 0..W {
            for byte in 0..=255 {
                data.fill(b'x');
                data[W + lane] = byte;
                check(&data);
            }
        }
        // XOR with 'a' gives 0 followed by 1s, so subtraction can
        // flag adjacent non-matches. Only the 'a' bytes may be replaced.
        for fill in [b'a', b'`', 0xff] {
            data.fill(fill);
            data[W - 1..=W].fill(b'a');
            data[2 * W + 1] = b'a';
            for offset in 0..W {
                for len in 0..=4 * W {
                    check(&data[offset..][..len]);
                }
            }
        }
    }

    #[test]
    fn test_escape_bytes() {
        let mut buffer = String::new();
        let haystack = "a".repeat(64);
        escape_string(&haystack, &mut buffer);
        assert_eq!(buffer, "foo".repeat(64));
    }

    #[test]
    fn test_escape_bytes_vec() {
        let mut buffer = Vec::new();
        let haystack = "a".repeat(64);
        escape_bytes(haystack.as_bytes(), &mut buffer);
        assert_eq!(buffer, "foo".repeat(64).as_bytes());
    }

    #[test]
    fn writer_appends_raw_bytes() {
        use v_escape_base::writer::Writer;
        let input = [0xff, 0, 0x80];
        let range = input.as_ptr_range();
        let mut out = vec![1];
        // Both pointers delimit the same nonempty, live array.
        unsafe {
            WriterVec::new(&mut out)
                .write_ptr(range.start, range.end)
                .unwrap()
        };
        assert_eq!(out, [1, 0xff, 0, 0x80]);
    }

    #[test]
    fn test_escape_arbitrary_bytes() {
        let mut buffer = Vec::new();
        let haystack = [0xff, b'a', 0xed, 0xa0, 0x80];
        escape_bytes(&haystack, &mut buffer);
        assert_eq!(buffer, [0xff, b'f', b'o', b'o', 0xed, 0xa0, 0x80]);
    }

    #[test]
    fn formatting_propagates_write_errors() {
        use std::fmt::{self, Write};
        struct Reject;
        impl Write for Reject {
            fn write_str(&mut self, _: &str) -> fmt::Result {
                Err(fmt::Error)
            }
        }
        for len in [1, 16, 32, 161] {
            for at in 0..len {
                let mut input = "x".repeat(len);
                input.replace_range(at..=at, "a");
                assert!(write!(Reject, "{}", escape_fmt(&input)).is_err());
            }
        }
    }

    #[test]
    fn test_escape_fmt() {
        let haystack = "a".repeat(64);
        let result = escape_fmt(&haystack).to_string();
        assert_eq!(result, "foo".repeat(64));
    }

    // Test empty string
    #[test]
    fn test_empty_string() {
        let mut buffer = String::new();
        escape_string("", &mut buffer);
        assert_eq!(buffer, "");

        let result = escape_fmt("").to_string();
        assert_eq!(result, "");
    }

    #[test]
    fn test_empty_bytes() {
        let mut buffer = Vec::new();
        escape_bytes(b"", &mut buffer);
        assert_eq!(buffer, b"");
    }

    // Test string with no escapes
    #[test]
    fn test_no_escapes() {
        let mut buffer = String::new();
        let haystack = "hello world";
        escape_string(haystack, &mut buffer);
        assert_eq!(buffer, haystack);

        let result = escape_fmt(haystack).to_string();
        assert_eq!(result, haystack);
    }

    #[test]
    fn test_no_escapes_bytes() {
        let mut buffer = Vec::new();
        let haystack = "hello world";
        escape_bytes(haystack.as_bytes(), &mut buffer);
        assert_eq!(buffer, haystack.as_bytes());
    }

    // Test single character
    #[test]
    fn test_single_character() {
        let mut buffer = String::new();
        escape_string("a", &mut buffer);
        assert_eq!(buffer, "foo");

        let result = escape_fmt("a").to_string();
        assert_eq!(result, "foo");
    }

    #[test]
    fn test_single_character_bytes() {
        let mut buffer = Vec::new();
        escape_bytes(b"a", &mut buffer);
        assert_eq!(buffer, b"foo");
    }

    // Test mixed content
    #[test]
    fn test_mixed_content() {
        let mut buffer = String::new();
        let haystack = "hello a world a test";
        escape_string(haystack, &mut buffer);
        assert_eq!(buffer, "hello foo world foo test");

        let result = escape_fmt(haystack).to_string();
        assert_eq!(result, "hello foo world foo test");
    }

    #[test]
    fn test_mixed_content_bytes() {
        let mut buffer = Vec::new();
        let haystack = "hello a world a test";
        escape_bytes(haystack.as_bytes(), &mut buffer);
        assert_eq!(buffer, "hello foo world foo test".as_bytes());
    }

    // Test consecutive escapes
    #[test]
    fn test_consecutive_escapes() {
        let mut buffer = String::new();
        let haystack = "aaa";
        escape_string(haystack, &mut buffer);
        assert_eq!(buffer, "foofoofoo");

        let result = escape_fmt(haystack).to_string();
        assert_eq!(result, "foofoofoo");
    }

    #[test]
    fn test_consecutive_escapes_bytes() {
        let mut buffer = Vec::new();
        let haystack = "aaa";
        escape_bytes(haystack.as_bytes(), &mut buffer);
        assert_eq!(buffer, b"foofoofoo");
    }

    // Test escape at beginning
    #[test]
    fn test_escape_at_beginning() {
        let mut buffer = String::new();
        let haystack = "ahello";
        escape_string(haystack, &mut buffer);
        assert_eq!(buffer, "foohello");

        let result = escape_fmt(haystack).to_string();
        assert_eq!(result, "foohello");
    }

    #[test]
    fn test_escape_at_beginning_bytes() {
        let mut buffer = Vec::new();
        let haystack = "ahello";
        escape_bytes(haystack.as_bytes(), &mut buffer);
        assert_eq!(buffer, b"foohello");
    }

    // Test escape at end
    #[test]
    fn test_escape_at_end() {
        let mut buffer = String::new();
        let haystack = "helloa";
        escape_string(haystack, &mut buffer);
        assert_eq!(buffer, "hellofoo");

        let result = escape_fmt(haystack).to_string();
        assert_eq!(result, "hellofoo");
    }

    #[test]
    fn test_escape_at_end_bytes() {
        let mut buffer = Vec::new();
        let haystack = "helloa";
        escape_bytes(haystack.as_bytes(), &mut buffer);
        assert_eq!(buffer, b"hellofoo");
    }

    // Test large string
    #[test]
    fn test_large_string() {
        let mut buffer = String::new();
        let haystack = "a".repeat(1000);
        escape_string(&haystack, &mut buffer);
        assert_eq!(buffer, "foo".repeat(1000));

        let result = escape_fmt(&haystack).to_string();
        assert_eq!(result, "foo".repeat(1000));
    }

    #[test]
    fn test_large_bytes() {
        let mut buffer = Vec::new();
        let haystack = "a".repeat(1000);
        escape_bytes(haystack.as_bytes(), &mut buffer);
        assert_eq!(buffer, "foo".repeat(1000).as_bytes());
    }

    // Test with Cow types
    #[test]
    fn test_cow_types() {
        use std::borrow::Cow;

        let mut buffer = String::new();
        let cow_owned: Cow<'_, str> = Cow::Owned("a".to_string());
        escape_string(&cow_owned, &mut buffer);
        assert_eq!(buffer, "foo");

        let result = escape_fmt(&cow_owned).to_string();
        assert_eq!(result, "foo");

        let cow_borrowed: Cow<'_, str> = Cow::Borrowed("a");
        let mut buffer2 = String::new();
        escape_string(&cow_borrowed, &mut buffer2);
        assert_eq!(buffer2, "foo");

        let result2 = escape_fmt(&cow_borrowed).to_string();
        assert_eq!(result2, "foo");
    }

    #[test]
    fn test_cow_types_bytes() {
        use std::borrow::Cow;

        let mut buffer = Vec::new();
        let cow_owned: Cow<'_, str> = Cow::Owned("a".to_string());
        escape_bytes(cow_owned.as_bytes(), &mut buffer);
        assert_eq!(buffer, b"foo");

        let cow_borrowed: Cow<'_, str> = Cow::Borrowed("a");
        let mut buffer2 = Vec::new();
        escape_bytes(cow_borrowed.as_bytes(), &mut buffer2);
        assert_eq!(buffer2, b"foo");
    }

    // Test byte-by-byte escape functionality
    #[test]
    fn test_byte_byte_escape() {
        let mut buffer = String::new();
        let writer = WriterVec::new(unsafe { buffer.as_mut_vec() });
        let result = Equal::<()>::byte_byte_escape(b"a", writer);
        assert!(result.is_ok());
        assert_eq!(buffer, "foo");
    }

    // Test position and escape functions
    #[test]
    fn test_position_and_escape() {
        assert_eq!(Equal::<()>::position(b'a'), 0);
        assert_eq!(Equal::<()>::escape(0), "foo");
    }

    // Test byte_byte_compare
    #[test]
    fn test_byte_byte_compare() {
        assert!(Equal::<()>::byte_byte_compare(b'a'));
        assert!(!Equal::<()>::byte_byte_compare(b'b'));
        assert!(!Equal::<()>::byte_byte_compare(b'z'));
    }

    // Test with different string types
    #[test]
    fn test_different_string_types() {
        let mut buffer = String::new();

        // String
        let string = String::from("a");
        escape_string(&string, &mut buffer);
        assert_eq!(buffer, "foo");

        // &str
        let mut buffer2 = String::new();
        let str_ref = "a";
        escape_string(str_ref, &mut buffer2);
        assert_eq!(buffer2, "foo");

        // Box<str>
        let mut buffer3 = String::new();
        let boxed_str = "a".to_string().into_boxed_str();
        escape_string(&boxed_str, &mut buffer3);
        assert_eq!(buffer3, "foo");
    }

    #[test]
    fn test_different_string_types_bytes() {
        // String
        let mut buffer = Vec::new();
        let string = String::from("a");
        escape_bytes(string.as_bytes(), &mut buffer);
        assert_eq!(buffer, b"foo");

        // &str
        let mut buffer2 = Vec::new();
        let str_ref = "a";
        escape_bytes(str_ref.as_bytes(), &mut buffer2);
        assert_eq!(buffer2, b"foo");

        // Box<str>
        let mut buffer3 = Vec::new();
        let boxed_str = "a".to_string().into_boxed_str();
        escape_bytes(boxed_str.as_bytes(), &mut buffer3);
        assert_eq!(buffer3, b"foo");
    }

    // Test Display trait implementation
    #[test]
    fn test_display_trait() {
        use std::fmt::Write;

        let haystack = "a";
        let display = escape_fmt(haystack);

        let mut buffer = String::new();
        write!(&mut buffer, "{}", display).unwrap();
        assert_eq!(buffer, "foo");
    }

    // Test with unicode characters (non-ASCII)
    #[test]
    fn test_unicode_characters() {
        let mut buffer = String::new();
        let haystack = "a🚀a";
        escape_string(haystack, &mut buffer);
        assert_eq!(buffer, "foo🚀foo");

        let result = escape_fmt(haystack).to_string();
        assert_eq!(result, "foo🚀foo");
    }

    #[test]
    fn test_unicode_characters_bytes() {
        let mut buffer = Vec::new();
        let haystack = "a🚀a";
        escape_bytes(haystack.as_bytes(), &mut buffer);
        assert_eq!(buffer, "foo🚀foo".as_bytes());
    }

    // Test with emoji and special characters
    #[test]
    fn test_emoji_and_special_chars() {
        let mut buffer = String::new();
        let haystack = "a🎉🌟a";
        escape_string(haystack, &mut buffer);
        assert_eq!(buffer, "foo🎉🌟foo");

        let result = escape_fmt(haystack).to_string();
        assert_eq!(result, "foo🎉🌟foo");
    }

    #[test]
    fn test_emoji_and_special_chars_bytes() {
        let mut buffer = Vec::new();
        let haystack = "a🎉🌟a";
        escape_bytes(haystack.as_bytes(), &mut buffer);
        assert_eq!(buffer, "foo🎉🌟foo".as_bytes());
    }

    // Test with very long strings to test vectorization
    #[test]
    fn test_very_long_strings() {
        let mut buffer = String::new();
        let haystack = "a".repeat(10000);
        escape_string(&haystack, &mut buffer);
        assert_eq!(buffer, "foo".repeat(10000));

        let result = escape_fmt(&haystack).to_string();
        assert_eq!(result, "foo".repeat(10000));
    }

    #[test]
    fn test_very_long_bytes() {
        let mut buffer = Vec::new();
        let haystack = "a".repeat(10000);
        escape_bytes(haystack.as_bytes(), &mut buffer);
        assert_eq!(buffer, "foo".repeat(10000).as_bytes());
    }

    // Test with strings that are exactly vector size
    #[test]
    fn test_vector_sized_strings() {
        // Test with different sizes that might trigger different vectorization paths
        for size in [16, 32, 64, 128].into_iter().flat_map(|n| n - 1..=n + 1) {
            let mut buffer = String::new();
            let haystack = "a".repeat(size);
            escape_string(&haystack, &mut buffer);
            assert_eq!(buffer, "foo".repeat(size));

            let result = escape_fmt(&haystack).to_string();
            assert_eq!(result, "foo".repeat(size));
        }
    }

    #[test]
    fn test_vector_sized_bytes() {
        // Test with different sizes that might trigger different vectorization paths
        for size in [16, 32, 64, 128].into_iter().flat_map(|n| n - 1..=n + 1) {
            let mut buffer = Vec::new();
            let haystack = "a".repeat(size);
            escape_bytes(haystack.as_bytes(), &mut buffer);
            assert_eq!(buffer, "foo".repeat(size).as_bytes());
        }
    }

    // Test with strings that are smaller than vector size
    #[test]
    fn test_small_strings() {
        for size in 1..16 {
            let mut buffer = String::new();
            let haystack = "a".repeat(size);
            escape_string(&haystack, &mut buffer);
            assert_eq!(buffer, "foo".repeat(size));

            let result = escape_fmt(&haystack).to_string();
            assert_eq!(result, "foo".repeat(size));
        }
    }

    #[test]
    fn test_small_bytes() {
        for size in 1..16 {
            let mut buffer = Vec::new();
            let haystack = "a".repeat(size);
            escape_bytes(haystack.as_bytes(), &mut buffer);
            assert_eq!(buffer, "foo".repeat(size).as_bytes());
        }
    }

    // Test with strings that have escapes at specific positions
    #[test]
    fn test_escapes_at_specific_positions() {
        let test_cases = vec![
            ("a", "foo"),
            ("aa", "foofoo"),
            ("aaa", "foofoofoo"),
            ("a a", "foo foo"),
            (" a ", " foo "),
            ("a\na", "foo\nfoo"),
            ("a\ta", "foo\tfoo"),
        ];

        for (input, expected) in test_cases {
            let mut buffer = String::new();
            escape_string(input, &mut buffer);
            assert_eq!(buffer, expected, "Failed for input: {:?}", input);

            let result = escape_fmt(input).to_string();
            assert_eq!(result, expected, "Failed for input: {:?}", input);
        }
    }

    #[test]
    fn test_escapes_at_specific_positions_bytes() {
        let test_cases = vec![
            ("a", "foo"),
            ("aa", "foofoo"),
            ("aaa", "foofoofoo"),
            ("a a", "foo foo"),
            (" a ", " foo "),
            ("a\na", "foo\nfoo"),
            ("a\ta", "foo\tfoo"),
        ];

        for (input, expected) in test_cases {
            let mut buffer = Vec::new();
            escape_bytes(input.as_bytes(), &mut buffer);
            assert_eq!(buffer, expected.as_bytes(), "Failed for input: {:?}", input);
        }
    }

    // Test with strings containing only non-escape characters
    #[test]
    fn test_only_non_escape_chars() {
        let test_strings = vec!["hello", "world", "test", "12345", "!@#$%", "🚀🌟🎉"];

        for test_str in test_strings {
            let mut buffer = String::new();
            escape_string(test_str, &mut buffer);
            assert_eq!(buffer, test_str, "Failed for input: {:?}", test_str);

            let result = escape_fmt(test_str).to_string();
            assert_eq!(result, test_str, "Failed for input: {:?}", test_str);
        }
    }

    #[test]
    fn test_only_non_escape_chars_bytes() {
        let test_strings = vec!["hello", "world", "test", "12345", "!@#$%", "🚀🌟🎉"];

        for test_str in test_strings {
            let mut buffer = Vec::new();
            escape_bytes(test_str.as_bytes(), &mut buffer);
            assert_eq!(
                buffer,
                test_str.as_bytes(),
                "Failed for input: {:?}",
                test_str
            );
        }
    }

    // Test with strings containing only escape characters
    #[test]
    fn test_only_escape_chars() {
        let mut buffer = String::new();
        let haystack = "a".repeat(10);
        escape_string(&haystack, &mut buffer);
        assert_eq!(buffer, "foo".repeat(10));

        let result = escape_fmt(&haystack).to_string();
        assert_eq!(result, "foo".repeat(10));
    }

    #[test]
    fn test_only_escape_chars_bytes() {
        let mut buffer = Vec::new();
        let haystack = "a".repeat(10);
        escape_bytes(haystack.as_bytes(), &mut buffer);
        assert_eq!(buffer, "foo".repeat(10).as_bytes());
    }

    // Test with strings that have escapes at the boundary of vector operations
    #[test]
    fn test_boundary_escapes() {
        // Test with strings that might trigger different vectorization paths
        let sizes = [15, 16, 17, 31, 32, 33, 63, 64, 65];

        for size in sizes {
            let mut buffer = String::new();
            let haystack = "a".repeat(size);
            escape_string(&haystack, &mut buffer);
            assert_eq!(buffer, "foo".repeat(size), "Failed for size: {}", size);

            let result = escape_fmt(&haystack).to_string();
            assert_eq!(result, "foo".repeat(size), "Failed for size: {}", size);
        }
    }

    #[test]
    fn test_boundary_escapes_bytes() {
        // Test with strings that might trigger different vectorization paths
        let sizes = [15, 16, 17, 31, 32, 33, 63, 64, 65];

        for size in sizes {
            let mut buffer = Vec::new();
            let haystack = "a".repeat(size);
            escape_bytes(haystack.as_bytes(), &mut buffer);
            assert_eq!(
                buffer,
                "foo".repeat(size).as_bytes(),
                "Failed for size: {}",
                size
            );
        }
    }

    // Test with strings that have escapes at the very end
    #[test]
    fn test_escapes_at_end() {
        let test_cases = vec![
            ("a", "foo"),
            ("sa", "sfoo"),
            ("cba", "cbfoo"),
            ("dcba", "dcbfoo"),
        ];

        for (input, expected) in test_cases {
            let mut buffer = String::new();
            escape_string(input, &mut buffer);
            assert_eq!(buffer, expected, "Failed for input: {:?}", input);

            let result = escape_fmt(input).to_string();
            assert_eq!(result, expected, "Failed for input: {:?}", input);
        }
    }

    #[test]
    fn test_escapes_at_end_bytes() {
        let test_cases = vec![
            ("a", "foo"),
            ("sa", "sfoo"),
            ("cba", "cbfoo"),
            ("dcba", "dcbfoo"),
        ];

        for (input, expected) in test_cases {
            let mut buffer = Vec::new();
            escape_bytes(input.as_bytes(), &mut buffer);
            assert_eq!(buffer, expected.as_bytes(), "Failed for input: {:?}", input);
        }
    }

    // Test with strings that have escapes at the very beginning
    #[test]
    fn test_escapes_at_beginning() {
        let test_cases = vec![
            ("a", "foo"),
            ("ab", "foob"),
            ("abc", "foobc"),
            ("abcd", "foobcd"),
        ];

        for (input, expected) in test_cases {
            let mut buffer = String::new();
            escape_string(input, &mut buffer);
            assert_eq!(buffer, expected, "Failed for input: {:?}", input);

            let result = escape_fmt(input).to_string();
            assert_eq!(result, expected, "Failed for input: {:?}", input);
        }
    }

    #[test]
    fn test_escapes_at_beginning_bytes() {
        let test_cases = vec![
            ("a", "foo"),
            ("ab", "foob"),
            ("abc", "foobc"),
            ("abcd", "foobcd"),
        ];

        for (input, expected) in test_cases {
            let mut buffer = Vec::new();
            escape_bytes(input.as_bytes(), &mut buffer);
            assert_eq!(buffer, expected.as_bytes(), "Failed for input: {:?}", input);
        }
    }

    // Test with strings that have escapes in the middle
    #[test]
    fn test_escapes_in_middle() {
        let test_cases = vec![
            ("sa", "sfoo"),
            ("cba", "cbfoo"),
            ("dcba", "dcbfoo"),
            ("edcba", "edcbfoo"),
        ];

        for (input, expected) in test_cases {
            let mut buffer = String::new();
            escape_string(input, &mut buffer);
            assert_eq!(buffer, expected, "Failed for input: {:?}", input);

            let result = escape_fmt(input).to_string();
            assert_eq!(result, expected, "Failed for input: {:?}", input);
        }
    }

    #[test]
    fn test_escapes_in_middle_bytes() {
        let test_cases = vec![
            ("sa", "sfoo"),
            ("cba", "cbfoo"),
            ("dcba", "dcbfoo"),
            ("edcba", "edcbfoo"),
        ];

        for (input, expected) in test_cases {
            let mut buffer = Vec::new();
            escape_bytes(input.as_bytes(), &mut buffer);
            assert_eq!(buffer, expected.as_bytes(), "Failed for input: {:?}", input);
        }
    }

    // Test with strings that have multiple escapes in various positions
    #[test]
    fn test_multiple_escapes_various_positions() {
        let test_cases = vec![
            ("aa", "foofoo"),
            ("aaa", "foofoofoo"),
            ("a a", "foo foo"),
            ("a a a", "foo foo foo"),
            (" a a ", " foo foo "),
            ("a\na\na", "foo\nfoo\nfoo"),
        ];

        for (input, expected) in test_cases {
            let mut buffer = String::new();
            escape_string(input, &mut buffer);
            assert_eq!(buffer, expected, "Failed for input: {:?}", input);

            let result = escape_fmt(input).to_string();
            assert_eq!(result, expected, "Failed for input: {:?}", input);
        }
    }

    #[test]
    fn test_multiple_escapes_various_positions_bytes() {
        let test_cases = vec![
            ("aa", "foofoo"),
            ("aaa", "foofoofoo"),
            ("a a", "foo foo"),
            ("a a a", "foo foo foo"),
            (" a a ", " foo foo "),
            ("a\na\na", "foo\nfoo\nfoo"),
        ];

        for (input, expected) in test_cases {
            let mut buffer = Vec::new();
            escape_bytes(input.as_bytes(), &mut buffer);
            assert_eq!(buffer, expected.as_bytes(), "Failed for input: {:?}", input);
        }
    }
}

mod false_positive {
    use super::*;

    static V_ESCAPE_CHARS: [u8; 256] = {
        let mut chars = [6u8; 256];
        chars[b'\"' as usize] = 0;
        chars[b'&' as usize] = 1;
        chars[b'\'' as usize] = 2;
        chars[b'/' as usize] = 3;
        chars[b'<' as usize] = 4;
        chars[b'>' as usize] = 5;
        chars
    };
    static V_ESCAPE_QUOTES: [&str; 6usize] =
        ["&quot;", "&amp;", "&#x27;", "&#x2f;", "&lt;", "&gt;"];
    const V_ESCAPE_LEN: usize = 6usize;

    #[derive(Debug, Clone, Copy)]
    struct Escape<V: Vector> {
        translation_a: V,
        below_a: V,
        translation_b: V,
        below_b: V,
        c: V,
    }
    struct Builder;
    impl EscapesBuilder for Builder {
        type Escapes<V: Vector> = Escape<V>;
        fn new<V: Vector>() -> Self::Escapes<V> {
            Self::Escapes {
                translation_a: V::splat(88i8 as u8),
                below_a: V::splat(121i8 as u8),
                translation_b: V::splat(65i8 as u8),
                below_b: V::splat(124i8 as u8),
                c: V::splat(47i8 as u8),
            }
        }
    }
    impl<V: Vector> Escapes for Escape<V> {
        const ESCAPE_LEN: usize = 6usize;
        const FALSE_POSITIVE: bool = true;
        type Vector = V;
        fn masking(&self, vector2: V) -> V {
            vector2
                .add(self.translation_a)
                .gt(self.below_a)
                .or(vector2.add(self.translation_b).gt(self.below_b))
                .or(vector2.cmpeq(self.c))
        }
        fn escape(i: usize) -> &'static str {
            V_ESCAPE_QUOTES[i]
        }
        fn position(i: u8) -> usize {
            V_ESCAPE_CHARS[i as usize] as usize
        }
        fn byte_byte_compare(c: u8) -> bool {
            (V_ESCAPE_CHARS[c as usize] as usize) < V_ESCAPE_LEN
        }
    }
    escape_builder!(Builder);

    #[test]
    fn scalar_and_simd_agree_at_every_alignment() {
        use v_escape_base::arch::fallback::escape_fallback;

        // '#' and '=' are mask hits that must survive scalar verification.
        let mut data = b"#<&=\xff".repeat(40);
        data.extend(0..=255);
        for offset in 0..32 {
            let full = data.len() - offset;
            for len in [
                0, 1, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 129, full,
            ] {
                let input = &data[offset..offset + len];
                let mut expected = Vec::new();
                escape_fallback::<Builder, _>(input, WriterVec::new(&mut expected)).unwrap();
                let mut out = Vec::new();
                escape_bytes(input, &mut out);
                assert_eq!(out, expected);
                #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
                {
                    out.clear();
                    v_escape_base::arch::x86_64::sse::escape::<Builder, _>(
                        input,
                        WriterVec::new(&mut out),
                    )
                    .unwrap();
                    assert_eq!(out, expected);
                }
            }
        }
    }

    #[test]
    fn test_false_positive() {
        let mut buffer = String::new();
        let haystack = ">".to_string() + &"foobar".repeat(100) + "<";
        escape_string(&haystack, &mut buffer);
        assert_eq!(buffer, "&gt;".to_string() + &"foobar".repeat(100) + "&lt;");
    }

    #[test]
    fn test_false_positive_bytes() {
        let mut buffer = Vec::new();
        let haystack = ">".to_string() + &"foobar".repeat(100) + "<";
        escape_bytes(haystack.as_bytes(), &mut buffer);
        assert_eq!(
            buffer,
            ("&gt;".to_string() + &"foobar".repeat(100) + "&lt;").as_bytes()
        );
    }

    #[test]
    fn test_html_escape_mapping() {
        // Test that each character maps to the correct HTML escape sequence
        let test_cases = vec![
            ('"', "&quot;"),
            ('&', "&amp;"),
            ('\'', "&#x27;"),
            ('/', "&#x2f;"),
            ('<', "&lt;"),
            ('>', "&gt;"),
        ];

        for (input_char, expected_escape) in test_cases {
            let input = input_char.to_string();
            let mut buffer = String::new();
            escape_string(&input, &mut buffer);
            assert_eq!(
                buffer, expected_escape,
                "Failed for character: {:?}",
                input_char
            );

            let mut buffer_bytes = Vec::new();
            escape_bytes(input.as_bytes(), &mut buffer_bytes);
            assert_eq!(
                buffer_bytes,
                expected_escape.as_bytes(),
                "Failed for character: {:?}",
                input_char
            );
        }
    }

    #[test]
    fn test_html_escape_mapping_verify_indices() {
        // Verify that the V_ESCAPE_CHARS indices correctly map to V_ESCAPE_QUOTES
        assert_eq!(V_ESCAPE_CHARS[b'"' as usize], 0);
        assert_eq!(V_ESCAPE_CHARS[b'&' as usize], 1);
        assert_eq!(V_ESCAPE_CHARS[b'\'' as usize], 2);
        assert_eq!(V_ESCAPE_CHARS[b'/' as usize], 3);
        assert_eq!(V_ESCAPE_CHARS[b'<' as usize], 4);
        assert_eq!(V_ESCAPE_CHARS[b'>' as usize], 5);

        // Verify that the escape function returns the correct strings
        assert_eq!(Escape::<()>::escape(0), "&quot;");
        assert_eq!(Escape::<()>::escape(1), "&amp;");
        assert_eq!(Escape::<()>::escape(2), "&#x27;");
        assert_eq!(Escape::<()>::escape(3), "&#x2f;");
        assert_eq!(Escape::<()>::escape(4), "&lt;");
        assert_eq!(Escape::<()>::escape(5), "&gt;");
    }

    #[test]
    fn test_complete_html_escaping() {
        // Test a string containing all HTML special characters
        let input = r#"<script>alert("Hello & 'World'")</script>"#;
        let expected =
            r#"&lt;script&gt;alert(&quot;Hello &amp; &#x27;World&#x27;&quot;)&lt;&#x2f;script&gt;"#;

        let mut buffer = String::new();
        escape_string(input, &mut buffer);
        assert_eq!(buffer, expected);

        let mut buffer_bytes = Vec::new();
        escape_bytes(input.as_bytes(), &mut buffer_bytes);
        assert_eq!(buffer_bytes, expected.as_bytes());
    }
}
