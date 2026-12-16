use core::arch::x86_64::__m128i;

use crate::{
    EscapesBuilder, Vector,
    arch::fallback::escape_fallback,
    generic::Generic,
    writer::{Result, Writer},
};

/// Returns true if SSE2 is available in the current environment.
#[inline(always)]
pub fn is_available() -> bool {
    #[cfg(target_feature = "sse2")]
    {
        true
    }
    #[cfg(not(target_feature = "sse2"))]
    {
        false
    }
}

type SseVector = __m128i;

/// A function that performs escape operations using SSE vectorization.
///
/// # Parameters
/// - `haystack`: The input string to be escaped.
/// - `writer`: The writer function.
///
/// # Returns
/// A result indicating success or failure of the escape operation.
#[inline(always)]
pub fn escape<E: EscapesBuilder, W: Writer>(haystack: &[u8], writer: W) -> Result<W::Error> {
    let len = haystack.len();
    if len < SseVector::BYTES {
        return escape_fallback::<E, W>(haystack, writer);
    }

    Generic::new(E::new::<SseVector>()).escape(haystack, writer)
}
