#![deny(missing_docs)]
#![doc = include_str!("../README.md")]

pub use v_escape_base::{Escapes, EscapesBuilder, Vector, escape_builder};
pub use v_escape_proc_macro::escape;

#[doc(hidden)]
pub use v_escape_base::swar;
