/// A module for AVX escape functions
pub mod avx;

/// A module for SSE escape functions
pub mod sse;

/// A macro for creating a escape functions
///
/// # Parameters
/// - `$name`: The name of the function.
/// - `$writer_builder`: The macro to use for the builder. Signature:
/// `writer_builder!(Function Name, Function Path, Function External Name, Builder Struct Type, ...Attributes)`.
/// - `$builder`: The type of the builder.
/// - `$buffer`: The type of the buffer.
#[doc(hidden)]
#[macro_export]
macro_rules! ifun {
    (
        $name:ident,
        $writer_builder:path,
        $builder:ty,
        $input:ty,
        $buffer:ty
        $(,$retty:ty)?
    ) => {
        /// Escape `haystack` into `buffer`, dispatching to the best SIMD backend
        /// available on the current CPU.
        ///
        /// The first call performs a one-time CPU-feature check (AVX2, SSE2 or a
        /// scalar fallback) and caches the chosen implementation in an atomic
        /// pointer; subsequent calls jump directly to the selected backend.
        ///
        /// See the crate-level documentation for the table of characters that
        /// get rewritten and their replacements.
        pub fn $name(haystack: $input, buffer: &mut $buffer) $(-> $retty)? {
            use core::sync::atomic::{AtomicPtr, Ordering};

            type Fn = *mut ();
            type RealFn = unsafe fn(haystack: $input, buffer: &mut $buffer) $(-> $retty)?;
            static FN: AtomicPtr<()> = AtomicPtr::new(detect as Fn);

            $writer_builder!(
                escape_avx2,
                $crate::arch::x86_64::avx::escape,
                escape,
                $builder,
                #[cfg(target_feature = "sse2")]
                #[target_feature(enable = "sse2", enable = "avx2")]
            );

            #[cfg(target_feature = "sse2")]
            #[target_feature(enable = "sse2")]
            $writer_builder!(
                escape_sse2,
                $crate::arch::x86_64::sse::escape,
                escape,
                $builder,
                #[cfg(target_feature = "sse2")]
                #[target_feature(enable = "sse2")]
            );

            $writer_builder!(
                escape_fallback,
                $crate::arch::fallback::escape_fallback,
                escape_fallback,
                $builder
            );

            unsafe fn detect(haystack: $input, buffer: &mut $buffer) $(-> $retty)? {
                // Before Rust 1.93, mixing target-feature and safe function items
                // needs explicit casts (https://github.com/rust-lang/rust/pull/148602).
                let fun = {
                    #[cfg(not(target_feature = "sse2"))]
                    {
                        escape_fallback as RealFn
                    }
                    #[cfg(target_feature = "sse2")]
                    {
                        if $crate::arch::x86_64::avx::is_available() {
                            escape_avx2 as RealFn
                        } else if $crate::arch::x86_64::sse::is_available() {
                            escape_sse2 as RealFn
                        } else {
                            escape_fallback as RealFn
                        }
                    }
                };
                FN.store(fun as Fn, Ordering::Relaxed);
                // SAFETY: The only thing we need to uphold here is the
                // `#[target_feature]` requirements. Since we check is_available
                // above before using the corresponding implementation, we are
                // guaranteed to only call code that is supported on the current
                // CPU.
                unsafe { fun(haystack, buffer) }
            }

            // SAFETY: FN holds either detect or a backend whose target features
            // detect verified. All have the RealFn signature.
            unsafe {
                let fun = FN.load(Ordering::Relaxed);
                core::mem::transmute::<Fn, RealFn>(fun)(
                    haystack,
                    buffer
                )
            }
        }
    };
}

/// A macro for creating a escape functions
///
/// # Parameters
/// - `$builder`: The type [`crate::EscapesBuilder`] of the builder
#[macro_export]
macro_rules! escape_builder {
    ($builder:ty) => {
        $crate::struct_display!(
            escape_fmt,
            escape_fmt_internal,
            $crate::ifun!(
                escape_fmt_internal,
                $crate::builder_fmt,
                $builder,
                &str,
                core::fmt::Formatter<'_>,
                core::fmt::Result
            ),
            $builder
        );

        $crate::struct_string!($crate::ifun!(
            escape_string,
            $crate::builder_string,
            $builder,
            &str,
            String
        ));

        $crate::struct_bytes!($crate::ifun!(
            escape_bytes,
            $crate::builder_bytes,
            $builder,
            &[u8],
            Vec<u8>
        ));
    };
}
