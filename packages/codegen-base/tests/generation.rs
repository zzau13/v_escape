//! Exercise the public entry points used by both the CLI and the procedural macro.
use quote::quote;
use v_escape_codegen_base::{Costs, Limits, generate, generate_with_config};

#[test]
fn equivalent_templates_produce_identical_code_and_sorted_mappings() {
    let (a, mappings) = generate(
        quote!(new!(b'<' -> "&lt;", 0x00 -> "", '&' -> "&amp;");),
        "runtime",
    )
    .unwrap();
    let (b, _) = generate(
        quote!(new!(0 -> "", 38 -> "&amp;", 60 -> "&lt;");),
        "runtime",
    )
    .unwrap();
    assert_eq!(
        mappings,
        [
            (0, String::new()),
            (38, "&amp;".into()),
            (60, "&lt;".into())
        ]
    );
    assert_eq!(a.to_string(), b.to_string());
}

#[test]
fn duplicate_bytes_are_rejected_across_literal_forms() {
    for key in [quote!('A'), quote!(b'A'), quote!(65)] {
        let error = generate(
            quote!(new!(#key -> "one", 0 -> "zero", 0x41 -> "two");),
            "runtime",
        )
        .unwrap_err();
        assert!(error.to_string().contains("Repeated character"));
    }
}

#[test]
fn empty_and_malformed_templates_are_rejected() {
    for input in [
        quote!(new!();),
        quote!(new!("A" -> "one");),
        quote!(new!(true -> "one");),
        quote!(new!(b"A" -> "one");),
        quote!(new!(1 -> "one"); extra),
        quote!(new!(1 => "one");),
        quote!(new!(1 -> 2);),
        quote!(new!(1 -> "one")),
    ] {
        assert!(generate(input, "runtime").is_err());
    }
}

#[test]
fn ascii_includes_del() {
    let (_, mappings) = generate(quote!(new!(127 -> "DEL");), "runtime").unwrap();
    assert_eq!(mappings, [(127, "DEL".to_owned())]);
}

#[test]
fn non_ascii_literals_cannot_alias_ascii_bytes() {
    // U+0141 has the same low byte as ASCII 'A'.
    for input in [
        quote!(new!('Ł' -> "letter");),
        quote!(new!(b'\x80' -> "byte");),
        quote!(new!(321 -> "overflow");),
        quote!(new!(128 -> "number");),
    ] {
        let error = generate(input, "runtime").unwrap_err();
        assert!(error.to_string().contains("ASCII"));
    }
}

#[test]
fn generation_reports_an_infeasible_budget() {
    let input = quote!(new!(0 -> "zero", 1 -> "one"););
    let limits = Limits::default();
    for budget in [
        Limits {
            max_operations: 1,
            ..limits
        },
        Limits {
            max_predicates: 0,
            ..limits
        },
        Limits {
            max_constants: 0,
            ..limits
        },
    ] {
        let error =
            generate_with_config(input.clone(), "runtime", budget, Costs::default()).unwrap_err();
        assert!(error.to_string().contains("no covering SIMD strategy"));
    }
    generate_with_config(
        input,
        "runtime",
        Limits {
            max_operations: 2,
            ..limits
        },
        Costs::default(),
    )
    .unwrap();
}

#[test]
fn only_small_literal_tables_override_the_scalar_fallback() {
    for count in 1u8..=9 {
        let keys = 0..count;
        let (code, _) = generate(quote!(new!(#(#keys -> "x"),*);), "runtime").unwrap();
        let code = code.to_string();
        assert_eq!(code.contains("escape_fallback"), count <= 8);
        assert_eq!(
            code.matches("key_mask").count(),
            if count <= 8 { count as usize } else { 0 }
        );
    }
}
