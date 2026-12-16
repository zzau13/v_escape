use crate::{
    Escapes, EscapesBuilder,
    writer::{Result, Writer},
};

/// A function that performs escape operations using fallback implementation.
///
/// # Parameters
/// - `haystack`: The input bytes to be escaped.
/// - `writer`: The writer function.
///
/// # Returns
/// A result indicating success or failure of the escape operation.
#[inline(always)]
pub fn escape_fallback<E: EscapesBuilder, W: Writer>(
    haystack: &[u8],
    writer: W,
) -> Result<W::Error> {
    E::Escapes::<()>::escape_fallback(haystack, writer)
}
