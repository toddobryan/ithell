//! `table!`: parsing (decision AJ), what the parser refuses (AL 1), and the
//! expansion into the builder, with the borrows (AL 2), the `const` checks
//! (AL 3), the `HasTable` impl (AN) and the registration (AO).

use proc_macro2::{Span, TokenStream, TokenTree};
use quote::{ToTokens, quote, quote_spanned};
use syn::ext::IdentExt;
use syn::parse::{ParseStream, Parser};
use syn::spanned::Spanned;
use syn::{Ident, LitStr, Token, Type, braced, parenthesized};

use crate::suggest::{listed, nearest};

const TABLE_KEYS: &[&str] = &["name", "schemaless"];
const FIELD_KEYS: &[&str] = &[
    "type",
    "flexible",
    "computed",
    "assert",
    "index",
    "on_delete",
];
const ON_DELETE: &[&str] = &["reject", "cascade", "ignore", "unset", "then"];

pub(crate) fn expand(input: TokenStream) -> TokenStream {
    match parse.parse2(input) {
        Ok(Parsed {
            table,
            errors: None,
        }) => table.expand(),
        // Nothing of the table, which could only add errors that follow
        // from these; but its set is still named, so the dev's `use … as
        // IthellTables` is not reported as unused as well.
        Ok(Parsed {
            table,
            errors: Some(errors),
        }) => {
            let tables = quote_spanned!(table.model.span()=> IthellTables);
            let errors = errors.to_compile_error();
            quote! {
                #errors
                const _: ::core::marker::PhantomData<#tables> = ::core::marker::PhantomData;
            }
        }
        Err(error) => error.to_compile_error(),
    }
}

/// What the dev wrote, and every mistake found in it, so they are reported
/// together rather than one per build.
struct Parsed {
    table: Table,
    errors: Option<syn::Error>,
}

struct Table {
    model: Type,
    name: Option<LitStr>,
    schemaless: bool,
    fields: Vec<Field>,
}

struct Field {
    /// As written, with its span, for the borrow.
    ident: Ident,
    /// Without `r#`, as facet names a field before any rename.
    rust_name: String,
    keys: Vec<FieldKey>,
}

enum FieldKey {
    Type(LitStr),
    Flexible,
    Computed(Ident, LitStr),
    Assert(LitStr),
    Index(Ident),
    OnDelete(Ident, OnDelete),
}

enum OnDelete {
    Reject,
    Cascade,
    Ignore,
    Unset,
    Then(LitStr),
}

/// A key as written: its name, and the tokens of its value up to the next
/// comma, if it has one.
struct RawKey {
    key: Ident,
    value: Option<TokenStream>,
}

#[derive(Default)]
struct Errors(Option<syn::Error>);

impl Errors {
    fn add(&mut self, span: Span, message: impl std::fmt::Display) {
        let error = syn::Error::new(span, message);
        match &mut self.0 {
            Some(errors) => errors.combine(error),
            None => self.0 = Some(error),
        }
    }
}

fn parse(input: ParseStream<'_>) -> syn::Result<Parsed> {
    let model: Type = input.parse()?;
    let mut table = Table {
        model,
        name: None,
        schemaless: false,
        fields: Vec::new(),
    };
    let mut errors = Errors::default();
    if input.is_empty() {
        return Ok(Parsed {
            table,
            errors: None,
        });
    }
    let content;
    braced!(content in input);
    if !input.is_empty() {
        return Err(input.error("nothing comes after the table's `{ … }`"));
    }
    let mut table_keys_seen: Vec<String> = Vec::new();
    while !content.is_empty() {
        let ident = Ident::parse_any(&content)?;
        if content.peek(Token![=>]) {
            content.parse::<Token![=>]>()?;
            let body;
            braced!(body in content);
            let raw = parse_keys(&body)?;
            parse_field(&mut table, ident, raw, &mut errors);
        } else {
            let value = parse_value(&content)?;
            let raw = RawKey { key: ident, value };
            parse_table_key(&mut table, &mut table_keys_seen, &raw, &mut errors);
        }
        if content.is_empty() {
            break;
        }
        content.parse::<Token![,]>()?;
    }
    Ok(Parsed {
        table,
        errors: errors.0,
    })
}

/// `key` or `key: value`, comma-separated, up to the end of `input`.
fn parse_keys(input: ParseStream<'_>) -> syn::Result<Vec<RawKey>> {
    let mut keys = Vec::new();
    while !input.is_empty() {
        let key = Ident::parse_any(input)?;
        let value = parse_value(input)?;
        keys.push(RawKey { key, value });
        if input.is_empty() {
            break;
        }
        input.parse::<Token![,]>()?;
    }
    Ok(keys)
}

/// After a key, `: value` up to the next comma, or nothing.
fn parse_value(input: ParseStream<'_>) -> syn::Result<Option<TokenStream>> {
    if !input.peek(Token![:]) {
        return Ok(None);
    }
    input.parse::<Token![:]>()?;
    let mut value = TokenStream::new();
    while !input.is_empty() && !input.peek(Token![,]) {
        value.extend([input.parse::<TokenTree>()?]);
    }
    if value.is_empty() {
        return Err(input.error("a value comes after the `:`"));
    }
    Ok(Some(value))
}

fn parse_table_key(table: &mut Table, seen: &mut Vec<String>, raw: &RawKey, errors: &mut Errors) {
    let name = raw.key.unraw().to_string();
    if !TABLE_KEYS.contains(&name.as_str()) {
        errors.add(raw.key.span(), unknown_table_key(&name));
        return;
    }
    if seen.contains(&name) {
        errors.add(raw.key.span(), format!("`{name}` is written twice"));
        return;
    }
    seen.push(name.clone());
    match name.as_str() {
        "name" => table.name = string_value(raw, "the table's name", errors),
        _ => {
            if flag(raw, errors) {
                table.schemaless = true;
            }
        }
    }
}

fn parse_field(table: &mut Table, ident: Ident, raw: Vec<RawKey>, errors: &mut Errors) {
    let rust_name = ident.unraw().to_string();
    if rust_name == "id" {
        errors.add(
            ident.span(),
            format!(
                "`id` is `{}`'s record id, and nothing is declared on it",
                type_name(&table.model)
            ),
        );
        return;
    }
    if table
        .fields
        .iter()
        .any(|field| field.rust_name == rust_name)
    {
        errors.add(
            ident.span(),
            format!("`{rust_name}` is written twice; put all its keys in one `{{ … }}`"),
        );
        return;
    }
    let mut keys = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut flexible_at = None;
    let mut object_type = false;
    for raw in raw {
        let name = raw.key.unraw().to_string();
        if !FIELD_KEYS.contains(&name.as_str()) {
            errors.add(raw.key.span(), unknown_field_key(&name));
            continue;
        }
        if seen.contains(&name) {
            errors.add(raw.key.span(), format!("`{name}` is written twice"));
            continue;
        }
        seen.push(name.clone());
        let key = match name.as_str() {
            "type" => string_value(&raw, "SurrealQL", errors).map(|ty| {
                object_type = ty.value() == "object";
                FieldKey::Type(ty)
            }),
            "flexible" => flag(&raw, errors).then(|| {
                flexible_at = Some(raw.key.span());
                FieldKey::Flexible
            }),
            "computed" => string_value(&raw, "SurrealQL", errors)
                .map(|expression| FieldKey::Computed(raw.key.clone(), expression)),
            "assert" => string_value(&raw, "SurrealQL", errors).map(FieldKey::Assert),
            "index" => flag(&raw, errors).then(|| FieldKey::Index(raw.key.clone())),
            _ => on_delete(&raw, errors).map(|choice| FieldKey::OnDelete(raw.key.clone(), choice)),
        };
        keys.extend(key);
    }
    if let Some(span) = flexible_at
        && !object_type
    {
        errors.add(
            span,
            "`flexible` needs `type: \"object\"`, since only an object can be flexible",
        );
    }
    table.fields.push(Field {
        ident,
        rust_name,
        keys,
    });
}

/// The string a key takes, or `None` with the mistake recorded.
fn string_value(raw: &RawKey, what: &str, errors: &mut Errors) -> Option<LitStr> {
    let key = raw.key.unraw();
    let Some(value) = &raw.value else {
        errors.add(
            raw.key.span(),
            format!("`{key}` takes a value: `{key}: \"…\"`"),
        );
        return None;
    };
    let string = syn::parse2::<LitStr>(value.clone()).ok();
    if string.is_none() {
        errors.add(
            spanned(value),
            format!("`{key}` takes a string of {what}: `{key}: \"…\"`"),
        );
    }
    string
}

/// Whether a key that takes no value was written bare, as it must be.
fn flag(raw: &RawKey, errors: &mut Errors) -> bool {
    let Some(value) = &raw.value else {
        return true;
    };
    let key = raw.key.unraw();
    errors.add(
        spanned(value),
        format!("`{key}` takes no value: write `{key}` alone"),
    );
    false
}

fn on_delete(raw: &RawKey, errors: &mut Errors) -> Option<OnDelete> {
    let choices = "`on_delete` is `reject`, `cascade`, `ignore`, `unset` or `then(\"…\")`";
    let Some(value) = &raw.value else {
        errors.add(raw.key.span(), format!("{choices}: `on_delete: reject`"));
        return None;
    };
    let parsed = (|input: ParseStream<'_>| {
        let choice = Ident::parse_any(input)?;
        if choice != "then" {
            return Ok((choice, None));
        }
        let inside;
        parenthesized!(inside in input);
        let expression: LitStr = inside.parse()?;
        Ok((choice, Some(expression)))
    })
    .parse2(value.clone());
    let Ok((choice, then)) = parsed else {
        errors.add(spanned(value), choices);
        return None;
    };
    let name = choice.to_string();
    Some(match (name.as_str(), then) {
        ("reject", None) => OnDelete::Reject,
        ("cascade", None) => OnDelete::Cascade,
        ("ignore", None) => OnDelete::Ignore,
        ("unset", None) => OnDelete::Unset,
        ("then", Some(expression)) => OnDelete::Then(expression),
        _ => {
            let message = match nearest(&name, ON_DELETE) {
                Some(near) => format!("unknown `on_delete` `{name}`. Did you mean `{near}`?"),
                None => format!("unknown `on_delete` `{name}`: {choices}"),
            };
            errors.add(choice.span(), message);
            return None;
        }
    })
}

fn unknown_table_key(name: &str) -> String {
    match nearest(name, TABLE_KEYS) {
        Some(near) => format!("unknown key `{name}`. Did you mean `{near}`?"),
        None => format!(
            "unknown key `{name}`: a table's keys are {}, and a field is written \
             `field => {{ … }}`",
            listed(TABLE_KEYS, "and")
        ),
    }
}

fn unknown_field_key(name: &str) -> String {
    match nearest(name, FIELD_KEYS) {
        Some(near) => format!("unknown key `{name}`. Did you mean `{near}`?"),
        None => format!(
            "unknown key `{name}`: a field's keys are {}",
            listed(FIELD_KEYS, "and")
        ),
    }
}

/// The span of a value's first token: where an error about it points.
fn spanned(tokens: &TokenStream) -> Span {
    tokens
        .clone()
        .into_iter()
        .next()
        .map_or_else(Span::call_site, |token| token.span())
}

/// The model as the dev wrote it, without the spaces `to_string` adds:
/// `Page<String>`, `models::Question`.
fn type_name(model: &Type) -> String {
    model.to_token_stream().to_string().replace(' ', "")
}

impl OnDelete {
    /// The `ithell::OnDelete` variant, as an expression after `OnDelete::`.
    fn variant(&self) -> TokenStream {
        match self {
            Self::Reject => quote!(Reject),
            Self::Cascade => quote!(Cascade),
            Self::Ignore => quote!(Ignore),
            Self::Unset => quote!(Unset),
            Self::Then(expression) => quote!(Then(::std::string::String::from(#expression))),
        }
    }
}

impl Table {
    /// AL 3: every `computed` field has its expression. The field is found
    /// in the shape, so its name is put into the message as the `const` is
    /// evaluated.
    fn every_computed_field_has_its_expression(&self, computed: &[String]) -> TokenStream {
        let model = &self.model;
        let prefix = format!("`{}`'s `", type_name(model));
        quote_spanned! {model.span()=>
            const _: () = if let ::core::option::Option::Some(__field) =
                ::ithell::__private::computed_without_expression(
                    <#model as ::ithell::__private::Facet<'static>>::SHAPE,
                    &[#(#computed),*],
                )
            {
                ::core::panic!(
                    "{}",
                    ::ithell::__private::Message::new()
                        .push(#prefix)
                        .push(__field)
                        .push("` is `cet_storage::computed`, so the database sets it, but no \
                               expression says how; add `")
                        .push(__field)
                        .push(" => { computed: \"…\" }`")
                        .as_str()
                )
            };
        }
    }

    fn expand(&self) -> TokenStream {
        let model = &self.model;
        let at_model = model.span();
        let model_name = type_name(model);
        let shape = quote!(<#model as ::ithell::__private::Facet<'static>>::SHAPE);
        let tables = quote_spanned!(at_model=> IthellTables);

        // AL 2: the model is a struct whose `id` is a `Ref` to itself.
        let id = Ident::new("id", at_model);
        let mut checks = vec![quote_spanned! {at_model=>
            const _: fn(&#model) -> &::ithell::__private::Ref<#model> = |__m| &__m.#id;
        }];

        let mut calls = Vec::new();
        if let Some(name) = &self.name {
            calls.push(quote!(.with_name(#name)));
        }
        if self.schemaless {
            calls.push(quote!(.schemaless()));
        }
        let mut computed = Vec::new();
        for field in &self.fields {
            let ident = &field.ident;
            let rust_name = &field.rust_name;
            let facet_name = quote!(::ithell::__private::facet_name(#shape, #rust_name));
            // AL 2: the field exists and the storage crate can see it; its
            // shape is for the `on_delete` check below.
            let mut in_borrow = Vec::new();
            for key in &field.keys {
                match key {
                    FieldKey::Type(ty) => calls.push(quote!(.with_type(#facet_name, #ty))),
                    FieldKey::Flexible => calls.push(quote!(.with_flexible(#facet_name))),
                    FieldKey::Computed(key, expression) => {
                        computed.push(rust_name.clone());
                        let message = format!(
                            "`{model_name}`'s `{rust_name}` is not `cet_storage::computed`. A \
                             field the database sets must say so on the model: add \
                             `#[facet(cet_storage::computed)]` to it"
                        );
                        checks.push(quote_spanned! {key.span()=>
                            const _: () = if ::ithell::__private::has_field(#shape, #rust_name)
                                && !::ithell::__private::has_storage_key(#shape, #rust_name, "computed")
                            {
                                ::core::panic!(#message)
                            };
                        });
                        calls.push(quote!(.with_computed(#facet_name, #expression)));
                    }
                    FieldKey::Assert(condition) => {
                        calls.push(quote!(.with_assert(#facet_name, #condition)));
                    }
                    FieldKey::Index(key) => {
                        let message = format!(
                            "`{model_name}`'s `{rust_name}` is `cet_storage::unique`, which \
                             indexes it already"
                        );
                        checks.push(quote_spanned! {key.span()=>
                            const _: () = if ::ithell::__private::has_storage_key(#shape, #rust_name, "unique") {
                                ::core::panic!(#message)
                            };
                        });
                        calls.push(quote!(.with_index(#facet_name)));
                    }
                    FieldKey::OnDelete(key, choice) => {
                        let message = format!(
                            "`{model_name}`'s `{rust_name}` holds no `Ref`, and `on_delete` \
                             applies only to a `Ref`, an `Option`, `Vec` or set of one, or an \
                             enum whose every variant holds only a `Ref`"
                        );
                        in_borrow.push(quote_spanned! {key.span()=>
                            if !::ithell::__private::takes_on_delete(__shape) {
                                ::core::panic!(#message)
                            }
                        });
                        let choice = choice.variant();
                        calls.push(
                            quote!(.with_on_delete(#facet_name, ::ithell::OnDelete::#choice)),
                        );
                    }
                }
            }
            checks.push(quote! {
                const _: () = {
                    let __shape = ::ithell::__private::shape_of(|__m: &#model| &__m.#ident);
                    #(#in_borrow)*
                };
            });
        }

        checks.push(self.every_computed_field_has_its_expression(&computed));

        quote! {
            #(#checks)*

            impl ::ithell::HasTable<#tables> for #model {
                fn table() -> &'static ::ithell::Table<Self> {
                    static TABLE: ::std::sync::OnceLock<::ithell::Table<#model>> =
                        ::std::sync::OnceLock::new();
                    TABLE.get_or_init(|| {
                        ::ithell::TableSpec::<#model>::new() #(#calls)* .build()
                    })
                }
            }

            ::ithell::__private::inventory::submit! {
                ::ithell::__private::Registration::new::<#tables, #model>()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use googletest::prelude::*;

    use super::*;

    fn errors_of(input: TokenStream) -> String {
        match parse.parse2(input) {
            Ok(Parsed { errors, .. }) => errors.map_or_else(String::new, |e| e.to_string()),
            Err(error) => error.to_string(),
        }
    }

    #[gtest]
    fn a_model_alone_parses() {
        let parsed = parse.parse2(quote!(AcademicYear)).expect("it parses");
        expect_that!(parsed.errors.is_none(), eq(true));
        expect_that!(parsed.table.fields.len(), eq(0));
    }

    #[gtest]
    fn every_key_parses() {
        let parsed = parse
            .parse2(quote! {
                Keyed {
                    name: "k",
                    schemaless,
                    data => { type: "object", flexible },
                    stamp => { computed: "time::now()" },
                    end => { assert: "$value > 0", index },
                    source => { on_delete: then("x") },
                }
            })
            .expect("it parses");
        expect_that!(parsed.errors.is_none(), eq(true));
        expect_that!(parsed.table.fields.len(), eq(4));
    }

    #[gtest]
    fn every_mistake_is_reported() {
        let errors = errors_of(quote! {
            Question { nmae: "x", number => { indx, index: true } }
        });
        expect_that!(errors, contains_substring("Did you mean `name`?"));
    }

    #[gtest]
    fn a_raw_field_is_named_without_its_prefix() {
        let parsed = parse
            .parse2(quote!(Edge { r#in => { index } }))
            .expect("it parses");
        expect_that!(parsed.table.fields[0].rust_name, eq("in"));
    }
}
