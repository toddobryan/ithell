use darling::{
    self, FromField, FromMeta,
    util::{Flag, Override, SpannedValue},
};
use proc_macro2::TokenStream as TokenStream2;
use quote::{ToTokens, quote};
use syn::{Type, ext::IdentExt};

use crate::error::MacroError;

#[derive(Debug, FromField)]
#[darling(
    attributes(surreal_table),
    forward_attrs(surreal),
    and_then = "Self::validate"
)]
pub struct FieldMeta {
    pub ident: Option<syn::Ident>,
    pub ty: Type,

    /// `#[surreal_table(type = "…")]` — a raw SurQL type overriding the one
    /// derived from `ty`, for when `kind_of()` is wrong (tagged enums).
    #[darling(rename = "type")]
    pub db_type: Option<SpannedValue<String>>,
    pub flexible: Flag,
    /// `SpannedValue` keeps the span of the string *literal* inside the
    /// attribute, so when these eventually get validated as SurrealQL the error
    /// can point inside `#[surreal_table(value = "…")]` rather than at the field.
    pub default: Option<SpannedValue<String>>,
    pub readonly: Flag,
    pub value: Option<SpannedValue<String>>,
    pub assertion: Option<SpannedValue<String>>,
    pub reference: Option<Override<ReferenceOpts>>,
    pub unique: Option<Override<IndexOpts>>,
    pub index: Option<Override<IndexOpts>>,
    pub attrs: Vec<syn::Attribute>,
}

impl FieldMeta {
    fn validate(self) -> darling::Result<Self> {
        if self.index.is_some() && self.unique.is_some() {
            return Err(darling::Error::custom(
                "`index` and `unique` are mutually exclusive; `unique` implies `index`",
            )
            .with_span(&self.ident.expect("all fields have idents")));
        }
        Ok(self)
    }

    pub fn field_meta_to_field_info(&self) -> TokenStream2 {
        // `unraw` matters for relations: the Rust field must be `r#in`, but the
        // column is `in` — without this the `r#` leaks into the generated DDL.
        let rename: Option<String> = surreal_rename(&self.attrs);

        let surreal_name_tokens: TokenStream2 = match &rename {
            Some(s) => quote! { Some(#s.to_string()) },
            None => quote! { None },
        };

        let name: String = self
            .ident
            .as_ref()
            .expect("named fields are enforced above")
            .unraw()
            .to_string();

        let field_type: Type = self.ty.clone();
        let db_type_tokens: TokenStream2 = optional_string(&self.db_type);
        let is_flexible_tokens = flag_to_bool_tokens(&self.flexible);
        let is_reference = self.reference.is_some();
        let on_delete_tokens: TokenStream2 = match self.on_delete() {
            Some(on_delete) => quote! { Some(#on_delete) },
            None => quote! { None },
        };
        let default_tokens: TokenStream2 = optional_string(&self.default);
        let readonly_tokens = flag_to_bool_tokens(&self.readonly);
        let value_tokens: TokenStream2 = optional_string(&self.value);
        let assertion_tokens: TokenStream2 = optional_string(&self.assertion);

        quote! {
            ::surreal_table::FieldInfo {
                name: #name.to_string(),
                surreal_name: #surreal_name_tokens,
                // No `quote_spanned!` needed: `#field_type` is interpolated, so it
                // keeps the user's span and E0277 already points at the field's type.
                kind: <#field_type as ::surreal_table::__private::surrealdb_types::SurrealValue>::kind_of(),
                db_type: #db_type_tokens,
                is_flexible: #is_flexible_tokens,
                default: #default_tokens,
                readonly: #readonly_tokens,
                value: #value_tokens,
                assertion: #assertion_tokens,
                is_reference: #is_reference,
                on_delete: #on_delete_tokens,
            }
        }
    }

    /// The `on_delete` from `reference(on_delete = "…")`, if there is one. Bare
    /// `reference` (`Override::Inherit`) has none, so SurrealDB's default applies.
    fn on_delete(&self) -> Option<&OnDelete> {
        match &self.reference {
            Some(Override::Explicit(ReferenceOpts { on_delete })) => on_delete.as_ref(),
            _ => None,
        }
    }

    /// The index name for a single-column field-level `index`/`unique` attribute.
    /// `Explicit(name = "…")` wins; the bare word and the empty `index()`/`unique()`
    /// form both fall back to the generated `{uq|idx}_{table}_{column}` name.
    pub(crate) fn resolve_index_name(
        &self,
        ov: Override<IndexOpts>,
        table_name: &str,
        is_unique: bool,
    ) -> String {
        match ov {
            Override::Explicit(opts) => opts.name,
            Override::Inherit => None,
        }
        .unwrap_or_else(|| index_name_for(table_name, &[self.sql_name()], is_unique))
    }

    pub fn sql_name(&self) -> String {
        let renamed = surreal_rename(&self.attrs);
        let field_name = self
            .ident
            .as_ref()
            .map(|id| id.unraw().to_string())
            .expect("all fields were checked to have idents");
        renamed.unwrap_or(field_name)
    }

    pub fn edge_column(&self) -> Option<&'static str> {
        match self.sql_name().as_str() {
            "in" => Some("in"),
            "out" => Some("out"),
            _ => None,
        }
    }

    pub fn is_auto_set(&self) -> bool {
        self.sql_name().as_str() == "id" || self.value.is_some() || self.readonly.is_present()
    }
}

fn flag_to_bool_tokens(flag: &Flag) -> TokenStream2 {
    match flag.is_present() {
        true => quote! { true },
        false => quote! { false },
    }
}

pub fn index_name_for(table_name: &str, field_names: &[String], is_unique: bool) -> String {
    let prefix = if is_unique { "uq" } else { "idx" };
    format!("{}_{}_{}", prefix, table_name, field_names.join("_"))
}

fn surreal_rename(attrs: &[syn::Attribute]) -> Option<String> {
    let mut out = None;
    for attr in attrs {
        if attr.path().is_ident("surreal") {
            let _ = attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("rename") {
                    let s: syn::LitStr = meta.value()?.parse()?;
                    out = Some(s.value());
                }
                Ok(())
            });
        }
    }
    out
}

pub fn get_id_field(
    field_metas: &[FieldMeta],
    error_span: impl ToTokens,
) -> Result<&FieldMeta, MacroError> {
    if let Some(id_field) = field_metas
        .iter()
        .find(|f| f.ident.as_ref().is_some_and(|name| name == "id"))
    {
        Ok(id_field)
    } else {
        Err(MacroError::Syn(syn::Error::new_spanned(
            error_span,
            "Deriving SurrealTable requires an `id: RecordId` field",
        )))
    }
}

#[derive(Clone, Debug, Default, FromMeta)]
pub struct IndexOpts {
    #[darling(default)]
    pub name: Option<String>,
}

/// `reference(on_delete = "reject")`. A string, like every other value this
/// derive takes: darling only accepts a literal after `=`, so a bare `reject`
/// would need a custom `from_expr`.
#[derive(Clone, Debug, Default, FromMeta)]
pub struct ReferenceOpts {
    #[darling(default)]
    pub on_delete: Option<OnDelete>,
}

/// Parsed from the attribute; darling spells each variant in snake_case, so
/// `Reject` is `"reject"`. Emitted as the runtime `::surreal_table::OnDelete`,
/// since a proc-macro crate can't export types for the generated code to use.
#[derive(Clone, Debug, FromMeta)]
pub enum OnDelete {
    Reject,
    Cascade,
    Ignore,
    Unset,
    // TODO: Then(String) once we have a way to express an expression
}

impl ToTokens for OnDelete {
    fn to_tokens(&self, tokens: &mut TokenStream2) {
        let variant = match self {
            OnDelete::Reject => quote! { Reject },
            OnDelete::Cascade => quote! { Cascade },
            OnDelete::Ignore => quote! { Ignore },
            OnDelete::Unset => quote! { Unset },
        };
        tokens.extend(quote! { ::surreal_table::OnDelete::#variant });
    }
}

/// `quote`'s `ToTokens for Option` emits *nothing* for `None`, which would
/// silently produce `default: ,` — so the match has to be explicit.
fn optional_string(v: &Option<SpannedValue<String>>) -> TokenStream2 {
    match v {
        Some(s) => {
            let s: &str = s.as_str();
            quote! { Some(#s.to_string()) }
        }
        None => quote! { None },
    }
}
