//! `tables!` and `relations!`: parsing (decisions AJ, AR and BA), what the
//! parser refuses (AL 1), and the expansion into the builder, with the
//! borrows (AL 2), the `const` checks (AL 3, AS, AW), the `HasTable` impl
//! (AN, AT) and the registration (AO). The two macros are one parser, which
//! takes the keys `in`, `out` and `enforced` only for `relations!`.

use proc_macro2::{Span, TokenStream, TokenTree};
use quote::{ToTokens, quote, quote_spanned};
use syn::ext::IdentExt;
use syn::parse::{ParseStream, Parser};
use syn::spanned::Spanned;
use syn::{Ident, LitStr, Path, Token, Type, braced, parenthesized};

use crate::suggest::{listed, nearest};

const TABLE_KEYS: &[&str] = &["name", "schemaless"];
const RELATION_KEYS: &[&str] = &["name", "schemaless", "in", "out", "enforced"];
const FIELD_KEYS: &[&str] = &[
    "type",
    "flexible",
    "computed",
    "assert",
    "index",
    "on_delete",
];
const ON_DELETE: &[&str] = &["reject", "cascade", "ignore", "unset", "then"];

/// Which macro is being expanded.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Macro {
    Table,
    Relation,
}

impl Macro {
    fn table_keys(self) -> &'static [&'static str] {
        match self {
            Self::Table => TABLE_KEYS,
            Self::Relation => RELATION_KEYS,
        }
    }

    /// The macro's name, as the dev writes it.
    fn name(self) -> &'static str {
        match self {
            Self::Table => "tables",
            Self::Relation => "relations",
        }
    }
}

pub(crate) fn expand(input: TokenStream, kind: Macro) -> TokenStream {
    match (|input: ParseStream<'_>| parse_call(input, kind)).parse2(input) {
        Ok(call) => call.expand(),
        Err(error) => error.to_compile_error(),
    }
}

/// One call: the set its tables are in (BA), and each table, with the
/// mistakes found in the call itself rather than in one table.
struct Call {
    set: Path,
    entries: Vec<Parsed>,
    errors: Errors,
}

/// `in Set;`, then the tables, comma-separated, a trailing comma allowed.
fn parse_call(input: ParseStream<'_>, kind: Macro) -> syn::Result<Call> {
    let name = kind.name();
    if !input.peek(Token![in]) {
        return Err(input.error(format!(
            "`{name}!` starts with the set its tables are in: `{name}! {{ in Apcsp; … }}`"
        )));
    }
    input.parse::<Token![in]>()?;
    let set: Path = input.parse()?;
    if !input.peek(Token![;]) {
        return Err(input.error(format!(
            "expected `;` after the set: `{name}! {{ in Apcsp; … }}`"
        )));
    }
    input.parse::<Token![;]>()?;
    let mut call = Call {
        set,
        entries: Vec::new(),
        errors: Errors::default(),
    };
    let mut names: Vec<String> = Vec::new();
    while !input.is_empty() {
        let mut parsed = parse_entry(input, kind)?;
        let model_name = type_name(&parsed.table.model);
        if names.contains(&model_name) {
            // Not expanded, or rustc would add its conflicting impls.
            let error = syn::Error::new(
                parsed.table.model.span(),
                format!("`{model_name}` is written twice; put all its keys in one `{{ … }}`"),
            );
            match &mut parsed.errors {
                Some(errors) => errors.combine(error),
                None => parsed.errors = Some(error),
            }
        } else {
            names.push(model_name);
        }
        call.entries.push(parsed);
        if input.is_empty() {
            break;
        }
        if !input.peek(Token![,]) {
            return Err(input.error("expected `,` before the next table"));
        }
        input.parse::<Token![,]>()?;
    }
    if call.entries.is_empty() {
        call.errors.add(
            call.set.span(),
            format!("`{name}!` declares at least one table after the set: `in Apcsp; Model`"),
        );
    }
    Ok(call)
}

impl Call {
    /// Every table with no mistake, and every mistake, so one wrong table
    /// does not leave the others undeclared as well (BA 5).
    fn expand(self) -> TokenStream {
        let set = &self.set;
        let mut out = TokenStream::new();
        let mut errors = self.errors.0;
        for parsed in self.entries {
            match parsed.errors {
                None => out.extend(parsed.table.expand(set)),
                Some(error) => match &mut errors {
                    Some(errors) => errors.combine(error),
                    None => errors = Some(error),
                },
            }
        }
        if let Some(errors) = errors {
            // The set is still named, so the dev's `use` of it is not
            // reported as unused when no table expanded.
            out.extend(errors.to_compile_error());
            out.extend(quote! {
                const _: ::core::marker::PhantomData<#set> = ::core::marker::PhantomData;
            });
        }
        out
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
    /// `Some` for `relations!`.
    ends: Option<Ends>,
    fields: Vec<Field>,
}

/// A relation's own keys (decision AR).
#[derive(Default)]
struct Ends {
    r#in: Option<End>,
    out: Option<End>,
    enforced: bool,
}

/// `in: …` or `out: …`: the key, and the models it names.
struct End {
    key: Ident,
    models: Vec<Type>,
}

struct Field {
    /// As written, with its span, for the borrow.
    ident: Ident,
    /// Without `r#`, as facet names a field before any rename.
    rust_name: String,
    keys: Vec<FieldKey>,
}

enum FieldKey {
    Type(Ident, LitStr),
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

/// One table: the model, and its `{ … }` if it has one, up to the comma
/// before the next.
fn parse_entry(input: ParseStream<'_>, kind: Macro) -> syn::Result<Parsed> {
    let model: Type = input.parse()?;
    let mut table = Table {
        model,
        name: None,
        schemaless: false,
        ends: (kind == Macro::Relation).then(Ends::default),
        fields: Vec::new(),
    };
    let mut errors = Errors::default();
    if !input.peek(syn::token::Brace) {
        both_ends(&table, &mut errors);
        return Ok(Parsed {
            table,
            errors: errors.0,
        });
    }
    let content;
    braced!(content in input);
    let mut table_keys_seen: Vec<String> = Vec::new();
    while !content.is_empty() {
        let ident = Ident::parse_any(&content)?;
        if content.peek(Token![=>]) {
            content.parse::<Token![=>]>()?;
            let body;
            braced!(body in content);
            let raw = parse_keys(&body)?;
            parse_field(&mut table, ident, raw, &mut errors);
        } else if (ident == "in" || ident == "out") && content.peek(Token![:]) {
            content.parse::<Token![:]>()?;
            let models = parse_models(&content, &ident, &mut errors)?;
            parse_end(&mut table, &mut table_keys_seen, ident, models, &mut errors);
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
    both_ends(&table, &mut errors);
    Ok(Parsed {
        table,
        errors: errors.0,
    })
}

/// What an end is, in a sentence: "starts from", "ends at".
fn edge(end: &str) -> &'static str {
    if end == "in" {
        "starts from"
    } else {
        "ends at"
    }
}

/// After `in:` or `out:`, the models, separated by `|`, up to the next
/// comma. A model is parsed as a type straight from the stream, not
/// collected up to a comma first, since `Page<u8, String>` has one inside
/// it. `None` if one is not a type, with the mistake recorded.
fn parse_models(
    input: ParseStream<'_>,
    key: &Ident,
    errors: &mut Errors,
) -> syn::Result<Option<Vec<Type>>> {
    let mut models = Vec::new();
    loop {
        if input.fork().parse::<Type>().is_ok() {
            models.push(input.parse::<Type>()?);
        } else {
            let at = if input.is_empty() || input.peek(Token![,]) {
                key.span()
            } else {
                input.span()
            };
            while !input.is_empty() && !input.peek(Token![,]) {
                input.parse::<TokenTree>()?;
            }
            errors.add(
                at,
                format!(
                    "`{key}` takes the model each edge {}: `{key}: Teacher`, or several as \
                     `{key}: Teacher | Student`",
                    edge(&key.to_string())
                ),
            );
            return Ok(None);
        }
        if !input.peek(Token![|]) {
            break;
        }
        input.parse::<Token![|]>()?;
    }
    if !input.is_empty() && !input.peek(Token![,]) {
        return Err(input.error("expected `|` and another model, or `,`"));
    }
    Ok(Some(models))
}

fn parse_end(
    table: &mut Table,
    seen: &mut Vec<String>,
    key: Ident,
    models: Option<Vec<Type>>,
    errors: &mut Errors,
) {
    let name = key.to_string();
    let Some(ends) = &mut table.ends else {
        errors.add(key.span(), relation_only(&name));
        return;
    };
    if seen.contains(&name) {
        errors.add(key.span(), format!("`{name}` is written twice"));
        return;
    }
    seen.push(name.clone());
    // A malformed end is still written, so `both_ends` does not report it
    // missing as well; the expansion never runs with an error recorded.
    let models = models.unwrap_or_default();
    let mut names: Vec<String> = Vec::new();
    for model in &models {
        let model_name = type_name(model);
        if names.contains(&model_name) {
            errors.add(model.span(), format!("`{model_name}` is written twice"));
        }
        names.push(model_name);
    }
    let end = Some(End { key, models });
    if name == "in" {
        ends.r#in = end;
    } else {
        ends.out = end;
    }
}

/// For `relations!`: an error at the model for each end not written.
fn both_ends(table: &Table, errors: &mut Errors) {
    let Some(ends) = &table.ends else {
        return;
    };
    for (end, written) in [("in", ends.r#in.is_some()), ("out", ends.out.is_some())] {
        if !written {
            errors.add(
                table.model.span(),
                format!(
                    "`relations!` needs `{end}: …`, the model each edge {}",
                    edge(end)
                ),
            );
        }
    }
}

/// The message for a key of `relations!` written in `tables!`.
fn relation_only(name: &str) -> String {
    format!(
        "`{name}` is a key of `relations!`: an edge table is declared in \
         `ithell::relations! {{ in …; … }}`"
    )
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
    let kind = if table.ends.is_some() {
        Macro::Relation
    } else {
        Macro::Table
    };
    if !kind.table_keys().contains(&name.as_str()) {
        let message = if RELATION_KEYS.contains(&name.as_str()) {
            relation_only(&name)
        } else {
            unknown_table_key(&name, kind)
        };
        errors.add(raw.key.span(), message);
        return;
    }
    if seen.contains(&name) {
        errors.add(raw.key.span(), format!("`{name}` is written twice"));
        return;
    }
    seen.push(name.clone());
    match name.as_str() {
        "name" => table.name = string_value(raw, "the table's name", errors),
        // Written with no `:`, or the `:` would have taken it to `parse_end`.
        "in" | "out" => errors.add(
            raw.key.span(),
            format!(
                "`{name}` takes the model each edge {}: `{name}: Teacher`",
                edge(&name)
            ),
        ),
        "enforced" => {
            if flag(raw, errors)
                && let Some(ends) = &mut table.ends
            {
                ends.enforced = true;
            }
        }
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
                FieldKey::Type(raw.key.clone(), ty)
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

fn unknown_table_key(name: &str, kind: Macro) -> String {
    let keys = kind.table_keys();
    let whose = match kind {
        Macro::Table => "a table's",
        Macro::Relation => "a relation's",
    };
    match nearest(name, keys) {
        Some(near) => format!("unknown key `{name}`. Did you mean `{near}`?"),
        None => format!(
            "unknown key `{name}`: {whose} keys are {}, and a field is written \
             `field => {{ … }}`",
            listed(keys, "and")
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
    /// The builder calls for the whole table, `relations!`'s included, with
    /// `relations!`'s `const` checks added to `checks`; and the checks that run
    /// when the table is built, before the builder (AS).
    fn table_calls(&self, checks: &mut Vec<TokenStream>) -> (Vec<TokenStream>, Vec<TokenStream>) {
        let mut calls = Vec::new();
        let mut end_checks = Vec::new();
        if let Some(name) = &self.name {
            calls.push(quote!(.with_name(#name)));
        }
        if self.schemaless {
            calls.push(quote!(.schemaless()));
        }
        let Some(ends) = &self.ends else {
            return (calls, end_checks);
        };
        calls.push(quote!(.relation()));
        if ends.enforced {
            calls.push(quote!(.enforced()));
        }
        for (name, end) in [("in", &ends.r#in), ("out", &ends.out)] {
            let Some(end) = end else { continue };
            checks.push(self.end_exists(name, &end.key));
            end_checks.push(self.end_refers_to(name, end));
        }
        (calls, end_checks)
    }

    /// AS, at compile time: `M` has a field whose facet name is the end's.
    /// Its type cannot be read in a `const` (it is behind a function
    /// pointer), so that is [`end_refers_to`](Self::end_refers_to)'s, at
    /// startup.
    fn end_exists(&self, end: &str, key: &Ident) -> TokenStream {
        let model = &self.model;
        let written = if end == "in" { "r#in" } else { end };
        let message = format!(
            "`{}` has no field named `{end}`, for the record each edge {}: write it \
             `{written}`, or rename a field with `#[facet(rename = \"{end}\")]`",
            type_name(model),
            edge(end)
        );
        quote_spanned! {key.span()=>
            const _: () = if !::ithell::__private::has_facet_field(
                <#model as ::ithell::__private::Facet<'static>>::SHAPE,
                #end,
            ) {
                ::core::panic!(#message)
            };
        }
    }

    /// AS, at startup, before the builder runs: the end refers to exactly
    /// the models its key names, compared by `Shape.id`.
    fn end_refers_to(&self, end: &str, written: &End) -> TokenStream {
        let model = &self.model;
        let models = &written.models;
        let names: Vec<String> = models.iter().map(type_name).collect();
        let names = names.join(" | ");
        quote! {
            ::ithell::__private::check_end(
                <#model as ::ithell::__private::Facet<'static>>::SHAPE,
                #end,
                &[#(<#models as ::ithell::__private::Facet<'static>>::SHAPE),*],
                #names,
            );
        }
    }

    /// AW: for `relations!`, a key an end cannot take, refused at the key if
    /// the field it is on is an end.
    fn not_on_an_end(&self, key: &FieldKey, rust_name: &str) -> Option<TokenStream> {
        self.ends.as_ref()?;
        let model = &self.model;
        let field = format!(
            "`{}`'s `{rust_name}` is an end of the edge",
            type_name(model)
        );
        let (key, message) = match key {
            FieldKey::OnDelete(key, _) => (
                key,
                format!(
                    "{field}, and SurrealDB deletes the edge when either end is deleted, so \
                     `on_delete` has nothing to choose"
                ),
            ),
            FieldKey::Type(key, _) => (
                key,
                format!("{field}, whose type is the relation's, from the field's own type"),
            ),
            FieldKey::Computed(key, _) => (
                key,
                format!("{field}, which `RELATE` sets, so it cannot be `computed`"),
            ),
            _ => return None,
        };
        Some(quote_spanned! {key.span()=>
            const _: () = if ::ithell::__private::is_end(
                <#model as ::ithell::__private::Facet<'static>>::SHAPE,
                #rust_name,
            ) {
                ::core::panic!(#message)
            };
        })
    }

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

    /// The table's checks, its `HasTable<set>` impl and its registration in
    /// `set`.
    fn expand(&self, set: &Path) -> TokenStream {
        let model = &self.model;
        let at_model = model.span();
        let model_name = type_name(model);
        let shape = quote!(<#model as ::ithell::__private::Facet<'static>>::SHAPE);
        let tables = set;

        // AL 2: the model is a struct whose `id` is a `Ref` to itself.
        let id = Ident::new("id", at_model);
        let mut checks = vec![quote_spanned! {at_model=>
            const _: fn(&#model) -> &::ithell::__private::Ref<#model> = |__m| &__m.#id;
        }];

        let (mut calls, end_checks) = self.table_calls(&mut checks);
        let mut computed = Vec::new();
        for field in &self.fields {
            let ident = &field.ident;
            let rust_name = &field.rust_name;
            let facet_name = quote!(::ithell::__private::facet_name(#shape, #rust_name));
            // AL 2: the field exists and the storage crate can see it; its
            // shape is for the `on_delete` check below.
            let mut in_borrow = Vec::new();
            for key in &field.keys {
                if let Some(check) = self.not_on_an_end(key, rust_name) {
                    checks.push(check);
                }
                match key {
                    FieldKey::Type(_, ty) => calls.push(quote!(.with_type(#facet_name, #ty))),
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
                        #(#end_checks)*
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

    fn parse_table(input: ParseStream<'_>) -> syn::Result<Parsed> {
        parse_entry(input, Macro::Table)
    }

    fn parse_tables(input: ParseStream<'_>) -> syn::Result<Call> {
        parse_call(input, Macro::Table)
    }

    /// Every mistake in a call, the call's own and each table's.
    fn call_errors_of(input: TokenStream) -> String {
        match parse_tables.parse2(input) {
            Ok(call) => {
                let mut errors = call.errors.0;
                for error in call.entries.into_iter().filter_map(|parsed| parsed.errors) {
                    match &mut errors {
                        Some(errors) => errors.combine(error),
                        None => errors = Some(error),
                    }
                }
                errors.map_or_else(String::new, |errors| {
                    errors
                        .into_iter()
                        .map(|error| error.to_string())
                        .collect::<Vec<_>>()
                        .join("\n")
                })
            }
            Err(error) => error.to_string(),
        }
    }

    fn errors_of(input: TokenStream) -> String {
        match parse_table.parse2(input) {
            Ok(Parsed { errors, .. }) => errors.map_or_else(String::new, |e| e.to_string()),
            Err(error) => error.to_string(),
        }
    }

    #[gtest]
    fn a_model_alone_parses() {
        let parsed = parse_table.parse2(quote!(AcademicYear)).expect("it parses");
        expect_that!(parsed.errors.is_none(), eq(true));
        expect_that!(parsed.table.fields.len(), eq(0));
    }

    #[gtest]
    fn every_key_parses() {
        let parsed = parse_table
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

    /// A model is parsed as a type, so a comma inside its arguments does
    /// not end the key.
    #[gtest]
    fn an_end_with_a_comma_inside_its_model_parses() {
        let parsed = (|input: ParseStream<'_>| parse_entry(input, Macro::Relation))
            .parse2(quote!(Edge { in: Pair<u8, String>, out: A | B, enforced }))
            .expect("it parses");
        expect_that!(parsed.errors.is_none(), eq(true));
        let ends = parsed.table.ends.expect("a relation");
        expect_that!(ends.r#in.map(|end| end.models.len()), some(eq(1)));
        expect_that!(ends.out.map(|end| end.models.len()), some(eq(2)));
        expect_that!(ends.enforced, eq(true));
    }

    #[gtest]
    fn a_raw_field_is_named_without_its_prefix() {
        let parsed = parse_table
            .parse2(quote!(Edge { r#in => { index } }))
            .expect("it parses");
        expect_that!(parsed.table.fields[0].rust_name, eq("in"));
    }

    // ----- a call: the set, then several tables (BA) ---------------------

    #[gtest]
    fn several_tables_parse_with_and_without_bodies() {
        let call = parse_tables
            .parse2(quote! {
                in crate::Apcsp;
                AcademicYear,
                User { created_at => { computed: "time::now()" } },
                Page<u8, String>,
            })
            .expect("it parses");
        expect_that!(call.set.to_token_stream().to_string(), eq("crate :: Apcsp"));
        let models: Vec<String> = call
            .entries
            .iter()
            .map(|parsed| type_name(&parsed.table.model))
            .collect();
        expect_that!(
            models,
            elements_are![eq("AcademicYear"), eq("User"), eq("Page<u8,String>")]
        );
        expect_that!(
            call.entries.iter().all(|parsed| parsed.errors.is_none()),
            eq(true)
        );
        expect_that!(call.errors.0.is_none(), eq(true));
    }

    #[gtest]
    fn the_trailing_comma_is_optional() {
        let call = parse_tables
            .parse2(quote!(in Apcsp; AcademicYear, Term))
            .expect("it parses");
        expect_that!(call.entries.len(), eq(2));
    }

    #[gtest]
    fn the_set_comes_first() {
        expect_that!(
            call_errors_of(quote!(AcademicYear)),
            eq("`tables!` starts with the set its tables are in: `tables! { in Apcsp; … }`")
        );
    }

    #[gtest]
    fn the_set_ends_with_a_semicolon() {
        expect_that!(
            call_errors_of(quote!(in Apcsp AcademicYear)),
            eq("expected `;` after the set: `tables! { in Apcsp; … }`")
        );
    }

    #[gtest]
    fn tables_are_separated_by_commas() {
        expect_that!(
            call_errors_of(quote!(in Apcsp; Room { schemaless } Term)),
            eq("expected `,` before the next table")
        );
    }

    #[gtest]
    fn a_call_with_no_tables_is_refused() {
        expect_that!(
            call_errors_of(quote!(in Apcsp;)),
            eq("`tables!` declares at least one table after the set: `in Apcsp; Model`")
        );
    }

    #[gtest]
    fn a_model_written_twice_is_refused_at_the_second() {
        let call = parse_tables
            .parse2(quote!(in Apcsp; Room, Term, Room { schemaless }))
            .expect("it parses");
        let refused: Vec<bool> = call
            .entries
            .iter()
            .map(|parsed| parsed.errors.is_some())
            .collect();
        expect_that!(refused, eq(&[false, false, true]));
    }

    /// One table's mistake is that table's: the others still expand.
    #[gtest]
    fn a_mistake_stays_with_its_table() {
        let call = parse_tables
            .parse2(quote!(in Apcsp; Room { nmae: "x" }, Term))
            .expect("it parses");
        let refused: Vec<bool> = call
            .entries
            .iter()
            .map(|parsed| parsed.errors.is_some())
            .collect();
        expect_that!(refused, eq(&[true, false]));
    }
}
