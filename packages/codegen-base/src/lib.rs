#![deny(missing_docs)]

//! Code generation base library for v_escape
//!
//! This crate provides the core functionality for generating SIMD-optimized escape functions
//! from character mappings. It parses template files and generates the necessary code
//! for efficient string escaping operations.

use generator::Generator;
use pairs::parse_template;
use proc_macro2::TokenStream;
use syn::parse::Parser;

pub use cost::{Costs, Limits};
mod cost;
mod generator;
mod optimizer;
mod pairs;
mod predicate;
mod switch;

/// Generate escape functions from a token stream template
///
/// This function takes a token stream representing character mappings and generates
/// the corresponding escape function implementations. It returns both the generated
/// code and metadata about the escape mappings.
///
/// # Arguments
///
/// * `tokens` - A token stream containing the character mappings in the format `new!(char -> "escape", ...)`
/// * `crate_name` - The name of the crate where the generated code will be used
///
/// # Returns
///
/// Returns a tuple containing:
/// * The generated code as a `TokenStream`
/// * A `Vec<(u8, String)>` of `(char_byte, replacement)` pairs, sorted by `char_byte`
///   ascending. Callers can derive convenience strings (such as the concatenation of
///   all source bytes or replacements) from this list as needed.
///
/// # Errors
///
/// Returns a `syn::Error` if the token stream cannot be parsed or if the character
/// mappings are invalid.
pub fn generate(
    tokens: TokenStream,
    crate_name: &str,
) -> syn::Result<(TokenStream, Vec<(u8, String)>)> {
    generate_with_config(tokens, crate_name, Limits::default(), Costs::default())
}

/// Like [`generate`], with configurable SIMD resource limits and scoring.
/// Returns an error if no covering mask fits the limits.
pub fn generate_with_config(
    tokens: TokenStream,
    crate_name: &str,
    limits: Limits,
    costs: Costs,
) -> syn::Result<(TokenStream, Vec<(u8, String)>)> {
    let pairs = parse_template.parse2(tokens)?;
    let strategy = optimizer::optimize(pairs.iter().map(|p| p.ch).collect(), limits, costs)
        .ok_or_else(|| {
            syn::Error::new(
                proc_macro2::Span::call_site(),
                "no covering SIMD strategy fits the configured limits",
            )
        })?;
    let generator = Generator::new(&pairs, crate_name);
    let generated = generator.build(strategy);
    let mappings: Vec<(u8, String)> = pairs.into_iter().map(|p| (p.ch, p.quote)).collect();

    Ok((generated, mappings))
}
