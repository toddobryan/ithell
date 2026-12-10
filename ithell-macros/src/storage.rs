//! `storage!`: the storage crate's set (decision AM, named by BA) and its
//! conversions (AQ).

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote};
use syn::ext::IdentExt;
use syn::parse::{ParseStream, Parser};
use syn::{Expr, Fields, Ident, ItemStruct, Token, Type, braced};

use crate::suggest::nearest;

const KEYS: &[&str] = &["write", "read"];

pub(crate) fn expand(input: TokenStream) -> TokenStream {
    match parse.parse2(input) {
        Ok(set) => set.expand(),
        Err(error) => error.to_compile_error(),
    }
}

struct Set {
    item: ItemStruct,
    conversions: Vec<Conversion>,
    errors: Option<syn::Error>,
}

struct Conversion {
    ty: Type,
    stored: Type,
    write: Expr,
    read: Expr,
}

fn parse(input: ParseStream<'_>) -> syn::Result<Set> {
    let item: ItemStruct = input.parse()?;
    if !matches!(item.fields, Fields::Unit) || !item.generics.params.is_empty() {
        return Err(syn::Error::new(
            item.ident.span(),
            format!(
                "`storage!` declares a unit struct: `pub struct {};`",
                item.ident
            ),
        ));
    }
    let mut set = Set {
        item,
        conversions: Vec::new(),
        errors: None,
    };
    let mut seen: Vec<String> = Vec::new();
    while !input.is_empty() {
        let ty: Type = input.parse()?;
        input.parse::<Token![=>]>()?;
        let stored: Type = input.parse()?;
        let body;
        let braces = braced!(body in input);
        let mut write = None;
        let mut read = None;
        // A misspelled key is reported as one; the key it misses is not
        // reported again as missing.
        let mut misspelled = false;
        while !body.is_empty() {
            let key = Ident::parse_any(&body)?;
            body.parse::<Token![:]>()?;
            let value: Expr = body.parse()?;
            let name = key.to_string();
            let slot = match name.as_str() {
                "write" => &mut write,
                "read" => &mut read,
                _ => {
                    let message = match nearest(&name, KEYS) {
                        Some(near) => format!("unknown key `{name}`. Did you mean `{near}`?"),
                        None => format!(
                            "unknown key `{name}`: a conversion is `T => R {{ write: …, read: … }}`"
                        ),
                    };
                    set.error(key.span(), message);
                    misspelled = true;
                    if body.is_empty() {
                        break;
                    }
                    body.parse::<Token![,]>()?;
                    continue;
                }
            };
            if slot.is_some() {
                set.error(key.span(), format!("`{name}` is written twice"));
            } else {
                *slot = Some(value);
            }
            if body.is_empty() {
                break;
            }
            body.parse::<Token![,]>()?;
        }
        let name = ty.to_token_stream().to_string().replace(' ', "");
        let missing: Vec<&str> = [("write", write.is_none()), ("read", read.is_none())]
            .into_iter()
            .filter_map(|(key, missing)| missing.then_some(key))
            .collect();
        if !missing.is_empty() && !misspelled {
            set.error(
                braces.span.join(),
                format!(
                    "`{name}`'s conversion has no `{}`: a conversion is \
                     `T => R {{ write: …, read: … }}`",
                    missing.join("` or `")
                ),
            );
        }
        if seen.contains(&name) {
            set.error(first_span(&ty), format!("`{name}` is converted twice"));
        } else {
            seen.push(name);
        }
        if let (Some(write), Some(read)) = (write, read) {
            set.conversions.push(Conversion {
                ty,
                stored,
                write,
                read,
            });
        }
        if input.is_empty() {
            break;
        }
        input.parse::<Token![,]>()?;
    }
    Ok(set)
}

fn first_span(ty: &Type) -> Span {
    ty.to_token_stream()
        .into_iter()
        .next()
        .map_or_else(Span::call_site, |token| token.span())
}

impl Set {
    fn error(&mut self, span: Span, message: impl std::fmt::Display) {
        let error = syn::Error::new(span, message);
        match &mut self.errors {
            Some(errors) => errors.combine(error),
            None => self.errors = Some(error),
        }
    }

    /// The struct, and its `Tables` impl, even when a conversion is wrong,
    /// so the modules that use the set are not refused as well.
    fn expand(&self) -> TokenStream {
        let item = &self.item;
        let name = &item.ident;
        let conversions = self.conversions.iter().map(|conversion| {
            let Conversion {
                ty,
                stored,
                write,
                read,
            } = conversion;
            quote!(.with_conversion::<#ty, #stored>(#write, #read))
        });
        let errors = self.errors.as_ref().map(syn::Error::to_compile_error);
        quote! {
            #item

            impl ::ithell::Tables for #name {
                fn __with_conversions(spec: ::ithell::StorageSpec) -> ::ithell::StorageSpec {
                    spec #(#conversions)*
                }
            }

            #errors
        }
    }
}
