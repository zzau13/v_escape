pub mod corpora;

#[cfg(test)]
mod tests {
    use super::corpora::*;

    #[test]
    fn realistic_inputs_match_scalar_escaping() {
        let log = access_log();
        for (cases, escape, url_escaped) in [
            (
                HTML,
                v_htmlescape::escape_string as fn(&str, &mut String),
                true,
            ),
            (HTML, v_html5escape::escape_string, true),
            (JSON, v_jsonescape::escape_string, false),
            (LATEX, v_latexescape::escape_string, true),
        ] {
            for (name, input) in inputs(cases, &log) {
                let mut expected = String::new();
                for ch in input.chars() {
                    escape(ch.encode_utf8(&mut [0; 4]), &mut expected);
                }
                let mut out = String::new();
                escape(input, &mut out);
                assert_eq!(out, expected, "{name}");
                match name {
                    "plain" | "identifier" | "unicode" => assert_eq!(out, input, "{name}"),
                    "url" => assert_eq!(out != input, url_escaped),
                    _ => assert!(out.len() > input.len(), "{name}"),
                }
            }
        }
    }

    #[test]
    fn generated_byte_escapers_match_single_byte_calls() {
        for escape in [
            v_htmlescape::escape_bytes as fn(&[u8], &mut Vec<u8>),
            v_html5escape::escape_bytes,
            v_jsonescape::escape_bytes,
            v_latexescape::escape_bytes,
        ] {
            let mut data = vec![b'x'; 32];
            data.extend(b"<&\"\\".repeat(40));
            data.extend(0..=255);
            let mut expected = Vec::new();
            for &byte in &data {
                escape(&[byte], &mut expected);
            }
            for offset in 0..=32 {
                let mut out = Vec::new();
                escape(&data[offset..], &mut out);
                assert_eq!(out, expected[offset..], "offset {offset}");
            }
        }
    }
}
