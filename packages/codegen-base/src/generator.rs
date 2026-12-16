use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::Ident;

use crate::{optimizer::Strategy, pairs::Pair, switch::Masking};

/// Code generator that creates Rust code for character escaping functionality.
///
/// This struct takes a slice of character-escape sequence pairs and generates
/// the corresponding Rust code including static lookup tables and trait implementations
/// for efficient character escaping at runtime.
pub(crate) struct Generator<'a> {
    pairs: &'a [Pair],
    crate_name: Ident,
}

impl Generator<'_> {
    pub fn new<'a>(pairs: &'a [Pair], crate_name: &str) -> Generator<'a> {
        Generator {
            pairs,
            crate_name: Ident::new(crate_name, Span::call_site()),
        }
    }

    /// Emit exact scalar lookup tables and the SIMD filter for the same mappings.
    pub fn build(&self, strategy: Strategy) -> TokenStream {
        let mut buf = TokenStream::new();

        self.write_static_table(&mut buf);
        self.write_impl(&mut buf, strategy);

        buf
    }

    fn write_static_table(&self, buf: &mut TokenStream) {
        let len = self.pairs.len();
        // The runtime uses len as the sentinel for unmapped bytes. ASCII
        // keys cap len at 128, so both indices and the sentinel fit in u8.
        // Keep all 256 entries because escape_bytes accepts arbitrary input.
        let mut chs = Vec::with_capacity(256);
        for i in 0..=255_u8 {
            let n = self.pairs.binary_search_by(|s| s.ch.cmp(&i)).unwrap_or(len);
            chs.push(n as u8)
        }
        let quotes: Vec<&str> = self.pairs.iter().map(|s| s.quote.as_str()).collect();
        buf.extend(quote! {
            static V_ESCAPE_CHARS: [u8; 256] = [#(#chs),*];
            static V_ESCAPE_QUOTES: [&str; #len] = [#(#quotes),*];
            const V_ESCAPE_LEN: usize = #len;
        });
    }

    fn swar_fallback(&self) -> TokenStream {
        // parse_template guarantees distinct, literal ASCII bytes with
        // unconditional replacements. Use the same keys as byte_byte_compare,
        // never the potentially approximate SIMD mask.
        if self.pairs.len() > 8 {
            return TokenStream::new();
        }
        let name = &self.crate_name;
        let keys = self.pairs.iter().map(|pair| pair.ch);
        quote! {
            const SWAR: bool = true;

            #[inline(always)]
            fn escape_fallback<W: #name::swar::Writer>(
                input: &[u8], writer: W,
            ) -> ::core::result::Result<(), W::Error> {
                #name::swar::escape::<Self, W>(input, writer, |word| {
                    #(#name::swar::key_mask::<#keys>(word))|*
                })
            }
        }
    }

    fn write_impl(&self, buf: &mut TokenStream, strategy: Strategy) {
        let escape_len = self.pairs.len();
        // An approximate mask can return a sentinel index. FALSE_POSITIVE
        // tells the runtime to check the index before reading V_ESCAPE_QUOTES.
        let Masking {
            struct_body,
            build,
            mask_body,
            false_positive,
        } = strategy.into();
        let crate_name = &self.crate_name;
        let swar = self.swar_fallback();
        let q = quote! {
        use #crate_name::{escape_builder, Escapes, EscapesBuilder, Vector};

        #[derive(Debug, Clone, Copy)]
        struct Escape<V: Vector> #struct_body

        #[allow(dead_code)]
        struct Builder;
        impl EscapesBuilder for Builder {
            type Escapes<V: Vector> = Escape<V>;

            #[inline(always)]
            fn new<V: Vector>() -> Self::Escapes<V> {
                #build
            }
        }

        impl<V: Vector> Escapes for Escape<V> {
            const ESCAPE_LEN: usize = #escape_len;

            const FALSE_POSITIVE: bool = #false_positive;

            type Vector = V;

            #[inline(always)]
            fn masking(&self, vector2: V) -> V {
                #mask_body
            }

            #[inline(always)]
            fn escape(i: usize) -> &'static str {
                V_ESCAPE_QUOTES[i]
            }

            #[inline(always)]
            fn position(i: u8) -> usize {
                V_ESCAPE_CHARS[i as usize] as usize
            }

            #[inline(always)]
            fn byte_byte_compare(c: u8) -> bool {
                (V_ESCAPE_CHARS[c as usize] as usize) < V_ESCAPE_LEN
            }

            #swar
        }

        escape_builder!(Builder);
        };
        buf.extend(q);
    }
}
