#[cfg(panic = "unwind")]
#[test]
fn scalar_placeholder_rejects_vector_operations() {
    use super::{MoveMask, Vector};

    // Scalar dispatch must never silently use the zero-width SIMD placeholder.
    macro_rules! rejects {
        ($($op:expr),+ $(,)?) => {
            $(assert!(std::panic::catch_unwind(|| $op).is_err(), "{}", stringify!($op));)+
        };
    }
    rejects!(
        <()>::splat(1),
        unsafe { <()>::load_aligned(&0) },
        unsafe { <()>::load_unaligned(&0) },
        unsafe { ().store(&mut 0) },
        ().movemask(),
        ().cmpeq(()),
        Vector::or((), ()),
        Vector::add((), ()),
        Vector::gt((), ()),
        ().has_non_zero(),
        ().shr(1),
        ().clear_least_significant_bit(),
        ().first_offset(),
    );
}

#[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
#[test]
fn vector_lanes_match_signed_wrapping_arithmetic() {
    use super::{SensibleMoveMask, Vector};
    use core::arch::x86_64::{__m128i, __m256i};

    fn check<V: Vector>() {
        for x in 0..=255u8 {
            let mask = V::splat(x).add(V::splat(127)).gt(V::splat(255));
            let mut out = [0; 32];
            // Both x86 vector widths fit and store accepts unaligned pointers.
            unsafe { mask.store(out.as_mut_ptr()) };
            let positive = x.wrapping_add(127) as i8 > -1;
            let expected = if positive { 255 } else { 0 };
            assert!(out[..V::BYTES].iter().all(|&y| y == expected));
        }
    }

    assert_eq!(std::format!("{:?}", SensibleMoveMask(5)), "101");
    if crate::arch::x86_64::sse::is_available() {
        check::<__m128i>();
    }
    if crate::arch::x86_64::avx::is_available() {
        check::<__m256i>();
    }
}
