use syn::{
    Ident, Lit, LitStr, Token, parenthesized,
    parse::{Parse, ParseStream},
    punctuated::Punctuated,
};

pub(crate) struct Pair {
    pub ch: u8,
    pub quote: String,
}

impl Parse for Pair {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let lit: Lit = input.parse()?;
        // Validate the full code point before narrowing. Truncating a Unicode
        // scalar to its low byte can silently turn it into a different mapping.
        let byte = match &lit {
            Lit::Byte(v) => Some(v.value()),
            Lit::Char(v) => u8::try_from(v.value()).ok(),
            Lit::Int(v) => v.base10_parse::<u8>().ok(),
            _ => None,
        };
        let ch = byte
            .filter(u8::is_ascii)
            .ok_or_else(|| syn::Error::new(lit.span(), "Only accept ASCII characters"))?;
        input.parse::<Token![->]>()?;
        let quote = input.parse::<LitStr>()?.value();
        Ok(Self { ch, quote })
    }
}

/// Parse a nonempty `new!(b'<' -> "&lt;", 38 -> "&amp;");` template.
pub(crate) fn parse_template(input: ParseStream) -> syn::Result<Vec<Pair>> {
    input.parse::<Ident>()?;
    input.parse::<Token![!]>()?;
    let content;
    parenthesized!(content in input);
    let entries = Punctuated::<Pair, Token![,]>::parse_separated_nonempty(&content)?;
    input.parse::<Token![;]>()?;

    // Stable lookup indices must be independent of input order and literal form.
    let mut pairs: Vec<_> = entries.into_iter().collect();
    pairs.sort_by_key(|p| p.ch);
    if pairs.windows(2).any(|pair| pair[0].ch == pair[1].ch) {
        return Err(input.error("Repeated character"));
    }
    Ok(pairs)
}
