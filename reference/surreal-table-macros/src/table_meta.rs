// darling's derive expands each `#[darling(multiple)]` field below into
// `unique_together: unique_together` under OUR span, so clippy blames this file
// for code we never wrote. Module-wide because the expansion is a separate impl
// item, which an `#[allow]` on the struct would not reach.
#![allow(clippy::redundant_field_names)]

use darling::{
    self, FromDeriveInput, FromMeta, ast,
    error::Accumulator,
    util::{self, Flag, Override},
};
use heck::ToSnakeCase;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

use crate::{field_meta::FieldMeta, index_meta::IndexMeta};

#[derive(Debug, FromDeriveInput)]
#[darling(
    attributes(surreal_table),
    forward_attrs(surreal),
    and_then = "Self::validate"
)]
pub(crate) struct TableMeta {
    pub attrs: Vec<syn::Attribute>,
    pub ident: syn::Ident,
    pub data: ast::Data<util::Ignored, FieldMeta>,

    #[darling(default)]
    pub write_mode: Option<WriteMode>,

    #[darling(default)]
    pub table_name: Option<String>,

    #[darling(default)]
    pub schema_mode: Option<SchemaMode>,

    #[darling(default, rename = "type")]
    pub table_type: Option<TableType>,

    #[darling(multiple)]
    pub unique_together: Vec<IndexMeta>,
    #[darling(multiple)]
    pub index: Vec<IndexMeta>,

    /// Derive `serde::{Serialize, Deserialize}` on the generated `…ForCreate`
    /// struct, so it can be used as a Dioxus server-fn (wire) argument. Opt-in
    /// because not every field type implements serde (e.g. `Either2`).
    #[darling(default)]
    pub create_serde: Flag,
}

impl TableMeta {
    fn validate(self) -> darling::Result<Self> {
        let mut errors = Accumulator::default();

        for ut in &self.unique_together {
            // Only Some gets pushed
            errors.extend(check_index_meta(ut, "unique_together"));
        }

        for idx in &self.index {
            errors.extend(check_index_meta(idx, "index"));
        }

        errors.finish()?;

        Ok(self)
    }

    pub(crate) fn table_name_info(&self) -> (&syn::Ident, String, TokenStream2) {
        let table_ident = &self.ident;

        let table_name = self
            .table_name
            .clone()
            .unwrap_or(self.ident.to_string().to_snake_case());

        let table_constructor: TokenStream2 = quote! {
            ::surreal_table::__private::surrealdb_types::Table::new(#table_name)
        };

        (table_ident, table_name.to_owned(), table_constructor)
    }
}

#[derive(Debug, FromMeta)]
#[darling(rename_all = "snake_case")]
pub enum WriteMode {
    Overwrite,
    IfNotExists,
}

#[derive(Debug, FromMeta)]
#[darling(rename_all = "snake_case")]
pub enum SchemaMode {
    Schemafull,
    Schemaless,
}

#[derive(Clone, Debug, FromMeta)]
#[darling(rename_all = "snake_case")]
pub enum TableType {
    Any,
    Normal,
    Relation(Option<Override<RelationOpts>>),
}

#[derive(Clone, Debug, Default, FromMeta)]
#[darling(rename_all = "snake_case")]
pub struct RelationOpts {
    #[darling(default)]
    pub enforced: Flag,
}

fn check_index_meta(im: &IndexMeta, kind: &str) -> Option<darling::Error> {
    if im.fields.is_empty() {
        Some(
            darling::Error::custom(format!("{} must have at least two columns", kind))
                .with_span(&im.fields.span()),
        )
    } else if im.fields.len() == 1 {
        Some(
            darling::Error::custom(format!(
                "{} for a single column should be marked on the field",
                kind
            ))
            .with_span(&im.fields.span()),
        )
    } else {
        None
    }
}
