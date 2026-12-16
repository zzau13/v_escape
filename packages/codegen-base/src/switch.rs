use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::{
    optimizer::Strategy,
    predicate::{Comparison, Transform},
};

pub(crate) struct Masking {
    pub struct_body: TokenStream,
    pub build: TokenStream,
    pub mask_body: TokenStream,
    pub false_positive: bool,
}

impl From<Strategy> for Masking {
    fn from(mut strategy: Strategy) -> Self {
        // Start the longer dependency chains before direct comparisons.
        strategy.predicates.sort_by_key(|p| p.lower().0.is_none());
        let field = |x: u8| format_ident!("c{}", x);
        // Key fields by byte value so a comparison and a transform can
        // share a splat even when it serves different roles.
        let values: Vec<_> = (0..=255)
            .filter(|&x| strategy.usage.constants.contains(x))
            .collect();
        let fields: Vec<_> = values.iter().copied().map(field).collect();
        let mut bindings = TokenStream::new();
        let masks = strategy.predicates.iter().enumerate().map(|(index, p)| {
            let (transform, cmp) = p.lower();
            let input = match &transform {
                None => quote!(vector2),
                Some(t) => {
                    let constant = field(t.constant());
                    let method = match t {
                        Transform::Add(_) => quote!(add),
                        Transform::Or(_) => quote!(or),
                    };
                    let expr = quote!(vector2.#method(self.#constant));
                    // Inline single uses. For a shared transform, emit one
                    // binding at its first use, matching Usage::extend.
                    let mut uses = strategy
                        .predicates
                        .iter()
                        .enumerate()
                        .filter(|(_, other)| other.lower().0 == transform);
                    let (first, _) = uses.next().unwrap();
                    if uses.next().is_some() {
                        let name = format_ident!("input{}", first);
                        if first == index {
                            bindings.extend(quote!(let #name = #expr;));
                        }
                        quote!(#name)
                    } else {
                        expr
                    }
                }
            };
            let key = field(cmp.constant());
            match cmp {
                Comparison::Equal(_) => quote!(#input.cmpeq(self.#key)),
                Comparison::Greater(_) => quote!(#input.gt(self.#key)),
            }
        });
        let result = masks
            .reduce(|a, b| quote!(#a.or(#b)))
            .expect("nonempty escape table");
        Self {
            struct_body: quote!({ #(#fields: V,)* }),
            build: quote!(Self::Escapes { #(#fields: V::splat(#values),)* }),
            mask_body: quote!(#bindings #result),
            false_positive: strategy.usage.false_positives != 0,
        }
    }
}
