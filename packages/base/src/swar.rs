//! Word-at-a-time fallback for generated ASCII escape tables.
//! Based on [Sailfish](https://github.com/rust-sailfish/sailfish/blob/main/sailfish/src/runtime/escape/fallback.rs).

pub use crate::writer::Writer;
use crate::{Escapes, writer::Result};

const WIDTH: usize = size_of::<usize>();
const LO: usize = usize::from_ne_bytes([1; WIDTH]);
const HI: usize = LO << 7;

// Retain the high bits of the zero-byte test instead of reducing to a
// boolean. ORing these masks lets us skip clean bytes in dirty words too.
#[inline(always)]
pub fn key_mask<const KEY: u8>(word: usize) -> usize {
    let repeated = const { KEY as usize * LO };
    let x = word ^ repeated;
    x.wrapping_sub(LO) & !x & HI
}

#[inline(always)]
pub fn escape<E: Escapes, W: Writer>(
    input: &[u8],
    mut writer: W,
    mask: impl Fn(usize) -> usize,
) -> Result<W::Error> {
    if input.len() < WIDTH {
        return E::byte_byte_escape(input, writer);
    }
    let mut written = 0;
    // Keep spans open across words, including UTF-8 split by a word boundary.
    let mut check = |at: usize| {
        let byte = input[at];
        if E::byte_byte_compare(byte) {
            if written < at {
                writer.write_slice(&input[written..at])?;
            }
            writer.write_str(E::escape(E::position(byte)))?;
            written = at + 1;
        }
        Ok(())
    };

    let ptr = input.as_ptr();
    // SAFETY: the length check guarantees a full, possibly unaligned word.
    let first = unsafe { ptr.cast::<usize>().read_unaligned() };
    // When only one full word fits, consume it completely. There is no
    // need to align the tail or test overlapping words on short inputs.
    let prefix = if input.len() < 2 * WIDTH {
        WIDTH
    } else {
        WIDTH - (ptr.addr() & (WIDTH - 1))
    };
    // The aligned loop revisits the overlap. Emit only the prefix here.
    let mut candidates = mask(first).to_le() & (usize::MAX >> ((WIDTH - prefix) * 8));
    let mut pos = 0;
    let mut next = prefix;
    loop {
        // A nonzero mask means at least one key matched. Subtraction can
        // borrow into neighboring lanes, so verify candidates in byte order.
        while candidates != 0 {
            check(pos + candidates.trailing_zeros() as usize / 8)?;
            candidates &= candidates - 1;
        }
        pos = next;
        if pos > input.len() - WIDTH {
            break;
        }
        // SAFETY: pos starts at the next word boundary, advances by WIDTH,
        // and the length check guarantees a complete word remains.
        let word = unsafe { ptr.add(pos).cast::<usize>().read() };
        candidates = mask(word).to_le();
        next += WIDTH;
    }
    for at in pos..input.len() {
        check(at)?;
    }
    if written < input.len() {
        writer.write_slice(&input[written..])?;
    }
    Ok(())
}

#[cfg(feature = "string")]
#[inline(always)]
pub fn escape_string<E: crate::EscapesBuilder>(input: &str, out: &mut alloc::string::String) {
    // All byte slices are spans of the original input. Use the original str
    // to check their boundaries without revalidating the bytes in each span.
    struct Text<'a> {
        input: &'a str,
        out: &'a mut alloc::string::String,
    }
    impl Writer for Text<'_> {
        type Error = core::convert::Infallible;

        #[inline(always)]
        fn write_slice(&mut self, src: &[u8]) -> Result<Self::Error> {
            let start = src.as_ptr().addr() - self.input.as_ptr().addr();
            self.out.push_str(&self.input[start..start + src.len()]);
            Ok(())
        }

        #[inline(always)]
        fn write_str(&mut self, src: &str) -> Result<Self::Error> {
            self.out.push_str(src);
            Ok(())
        }
    }
    let Ok(()) = E::Escapes::<()>::escape_fallback(input.as_bytes(), Text { input, out });
}
