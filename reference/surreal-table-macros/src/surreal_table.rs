use darling::{FromDeriveInput, ast, error::Accumulator, util::Override};
use proc_macro2::TokenStream as TokenStream2;
use quote::{quote, quote_spanned};
use syn::{Data, DeriveInput, Fields, parse2, spanned::Spanned};

use crate::{
    error::MacroError,
    field_meta::{FieldMeta, get_id_field, index_name_for},
    index_meta::IndexMeta,
    table_meta::{SchemaMode, TableMeta, TableType, WriteMode},
};

pub fn derive_surreal_table(tokens: TokenStream2) -> TokenStream2 {
    match derive_inner(tokens) {
        Ok(tokens) => tokens,
        Err(err) => err.into_tokens(),
    }
}

fn derive_inner(tokens: TokenStream2) -> Result<TokenStream2, MacroError> {
    let input: DeriveInput = parse2(tokens)?;

    let Data::Struct(data) = &input.data else {
        return Err(MacroError::Syn(syn::Error::new_spanned(
            input.ident,
            "SurrealTable can only be derived for structs",
        )));
    };

    // A generic struct has no single table, and the emitted `impl … for #ident`
    // wouldn't even name the type correctly. Say so plainly.
    if !input.generics.params.is_empty() {
        return Err(MacroError::Syn(syn::Error::new_spanned(
            &input.generics,
            "SurrealTable cannot be derived for generic structs",
        )));
    }

    let Fields::Named(_) = &data.fields else {
        return Err(MacroError::Syn(syn::Error::new_spanned(
            &data.fields,
            "Deriving SurrealTable requires a struct with named fields",
        )));
    };

    let table_meta: TableMeta = TableMeta::from_derive_input(&input)?;
    let field_metas: &[FieldMeta] = match &table_meta.data {
        ast::Data::Struct(fields) => &fields.fields,
        ast::Data::Enum(_) => unreachable!("shape checked above: input is a struct"),
    };

    // Split "no `id` field" from "`id` has the wrong type": different mistakes,
    // different messages, and the second can point at the offending type.
    let id_field = get_id_field(field_metas, &input.ident)?;

    let id_ident = id_field
        .ident
        .as_ref()
        .expect("if the line above succeeded, we should have an ident");
    let id_type = &id_field.ty;

    if !is_record_id(&id_field.ty) {
        return Err(MacroError::Syn(syn::Error::new_spanned(
            quote!(#id_ident: #id_type),
            "Deriving SurrealTable requires `id` to be a `RecordId`",
        )));
    }

    let table_impl = surreal_table_impl(&table_meta, field_metas)?;

    let relation_impl: Option<TokenStream2> = match table_meta.table_type.clone() {
        Some(TableType::Relation(_)) => Some(surreal_relation_impl(&table_meta, field_metas)?),
        _ => None,
    };

    let table_for_create = table_for_create(&table_meta, field_metas)?;
    //let table_for_update = table_for_update(&table_meta, field_metas)?;

    // Register the table in the link-time inventory so schema generation can
    // enumerate every derived table without a hand-maintained list.
    let ident = &input.ident;
    let register = quote! {
        ::surreal_table::__private::inventory::submit! {
            ::surreal_table::SchemaTable::of::<#ident>()
        }
    };

    Ok(quote! {
        #table_impl
        #relation_impl

        #table_for_create
        //#table_for_update

        #register
    })
}

fn surreal_table_impl(
    table_meta: &TableMeta,
    field_metas: &[FieldMeta],
) -> Result<TokenStream2, MacroError> {
    let field_info_entries: Vec<TokenStream2> = field_metas
        .iter()
        .map(|fm| fm.field_meta_to_field_info())
        .collect();

    let index_info_entries: Vec<TokenStream2> = index_infos_from(table_meta, field_metas)?;

    let id_field = get_id_field(field_metas, &table_meta.ident)
        .expect("already verified the existence of id field; this should not error");

    // Concretely this catches a shadowed `RecordId` (say `type RecordId = String`),
    // which `is_record_id`'s purely syntactic check waves through; the E0308 then
    // points at the `id` field. Pinned by `tests/ui/shadowed_record_id.rs`
    let id_body = quote_spanned!(id_field.ty.span() => self.id.clone());

    let id_fn = quote_spanned! { id_field.ty.span() =>
        fn id(&self) -> ::surreal_table::__private::surrealdb_types::RecordId {
            #id_body
        }
    };

    let (table_ident, _, table_tokens) = table_meta.table_name_info();

    let write_mode_tokens = match table_meta.write_mode {
        Some(WriteMode::Overwrite) => quote! { Some(::surreal_table::WriteMode::Overwrite) },
        Some(WriteMode::IfNotExists) => quote! { Some(::surreal_table::WriteMode::IfNotExists) },
        None => quote! { None },
    };

    let schema_mode_tokens = match table_meta.schema_mode {
        Some(SchemaMode::Schemafull) => quote! { Some(::surreal_table::SchemaMode::Schemafull) },
        Some(SchemaMode::Schemaless) => quote! { Some(::surreal_table::SchemaMode::Schemaless) },
        None => quote! { None },
    };

    let table_type_tokens: TokenStream2 = match &table_meta.table_type {
        Some(TableType::Any) => quote! { Some(::surreal_table::TableType::Any) },
        Some(TableType::Normal) => quote! { Some(::surreal_table::TableType::Normal) },
        Some(TableType::Relation(relation_opts)) => {
            let in_field: &FieldMeta = match field_metas
                .iter()
                .find(|fm| fm.edge_column().is_some_and(|rename| rename == "in"))
            {
                Some(fm) => fm,
                None => {
                    return Err(MacroError::Syn(syn::Error::new_spanned(
                        table_ident,
                        "A SurrealTable marked relation needs a field named `r#in` or renamed to `in` \
                        with #[surreal(rename = \"in\")]",
                    )));
                }
            };

            let out_field: &FieldMeta = match field_metas
                .iter()
                .find(|fm| fm.edge_column().is_some_and(|rename| rename == "out"))
            {
                Some(fm) => fm,
                None => {
                    return Err(MacroError::Syn(syn::Error::new_spanned(
                        table_ident,
                        "A SurrealTable marked relation needs a field name out or renamed to it \
                        with #[surreal(rename = \"out\")]",
                    )));
                }
            };

            let in_type = &in_field.ty;
            let out_type = &out_field.ty;

            let is_enforced = match relation_opts {
                Some(Override::Explicit(rel_opts)) => rel_opts.enforced.is_present(),
                _ => false,
            };
            let enforced_tokens = if is_enforced {
                quote! { true}
            } else {
                quote! { false }
            };
            quote! {
                Some(::surreal_table::TableType::Relation {
                    from: <#in_type as ::surreal_table::RelationEndpoint>::tables(),
                    to: <#out_type as ::surreal_table::RelationEndpoint>::tables(),
                    enforced: #enforced_tokens,
                })
            }
        }
        None => quote! { None },
    };

    Ok(quote! {
        impl ::surreal_table::SurrealTable for #table_ident {
            #id_fn

            fn table() -> ::surreal_table::__private::surrealdb_types::Table {
                #table_tokens
            }

            fn info() -> ::surreal_table::TableInfo {
                ::surreal_table::TableInfo {
                    table: #table_tokens,
                    write_mode: #write_mode_tokens,
                    is_drop: false,
                    schema_mode: #schema_mode_tokens,
                    table_type: #table_type_tokens,
                    field_infos: ::surreal_table::FieldInfos(vec![ #(#field_info_entries),* ]),
                    indexes: vec![ #(#index_info_entries),* ],
                }
            }
        }
    })
}

fn surreal_relation_impl(
    table_meta: &TableMeta,
    field_metas: &[FieldMeta],
) -> Result<TokenStream2, MacroError> {
    let (table_ident, _, _) = table_meta.table_name_info();

    let in_field: &FieldMeta = match field_metas
        .iter()
        .find(|fm| fm.edge_column().is_some_and(|rename| rename == "in"))
    {
        Some(fm) => fm,
        None => {
            return Err(MacroError::Syn(syn::Error::new_spanned(
                table_ident,
                "A SurrealTable marked relation needs a field named `r#in` or renamed to `in` \
                with #[surreal(rename = \"in\")]",
            )));
        }
    };

    let out_field: &FieldMeta = match field_metas
        .iter()
        .find(|fm| fm.edge_column().is_some_and(|rename| rename == "out"))
    {
        Some(fm) => fm,
        None => {
            return Err(MacroError::Syn(syn::Error::new_spanned(
                table_ident,
                "A SurrealTable marked relation needs a field name out or renamed to it \
                with #[surreal(rename = \"out\")]",
            )));
        }
    };

    let in_type = &in_field.ty;
    let out_type = &out_field.ty;

    Ok(quote! {
        impl ::surreal_table::SurrealRelation for #table_ident {
            type In = #in_type;
            type Out = #out_type;
        }
    })
}

fn table_for_create(
    table_meta: &TableMeta,
    field_metas: &[FieldMeta],
) -> Result<TokenStream2, MacroError> {
    let attrs: &[syn::Attribute] = &table_meta.attrs;
    let for_create_struct_name = syn::Ident::new(
        &format!("{}ForCreate", table_meta.ident),
        table_meta.ident.span(),
    );
    let fields_for_create_tokens: Vec<TokenStream2> = fields_for_create(field_metas);

    let serde_derives = if table_meta.create_serde.is_present() {
        quote! { ::serde::Serialize, ::serde::Deserialize, }
    } else {
        quote! {}
    };
    Ok(quote! {
        #[derive(Clone, Debug, #serde_derives ::surrealdb_types::SurrealValue)]
        #( #attrs )*
        pub struct #for_create_struct_name {
            #(#fields_for_create_tokens),*
        }
    })
}

/*fn table_for_update(table_meta: &TableMeta, field_metas: &[FieldMeta]) -> Result<TokenStream2, MacroError> {
    todo!();
}*/

fn fields_for_create(field_metas: &[FieldMeta]) -> Vec<TokenStream2> {
    let mut fields: Vec<TokenStream2> = Vec::new();

    for fm in field_metas.iter().filter(|fm| !fm.is_auto_set()) {
        let attrs = &fm.attrs;
        let name = &fm.ident.clone().expect("should have ident");
        let ty = &fm.ty;

        let tokens = quote! {
            #( #attrs )*
            pub #name: #ty
        };
        fields.push(tokens);
    }
    fields
}

fn is_record_id(ty: &syn::Type) -> bool {
    match ty {
        syn::Type::Path(type_path) => type_path
            .path
            .segments
            .last()
            .is_some_and(|seg| seg.ident == "RecordId"),
        _ => false,
    }
}

fn index_infos_from(
    table_meta: &TableMeta,
    field_metas: &[FieldMeta],
) -> Result<Vec<TokenStream2>, MacroError> {
    let multi_col = multi_col_indexes(table_meta, field_metas)?;
    let single_col = single_col_indexes(table_meta, field_metas)?;

    Ok(multi_col.into_iter().chain(single_col).collect())
}

fn multi_col_indexes(
    table_meta: &TableMeta,
    field_metas: &[FieldMeta],
) -> Result<Vec<TokenStream2>, MacroError> {
    let (_, table_name, _) = table_meta.table_name_info();
    let mut tokens: Vec<TokenStream2> = Vec::new();

    // TODO: check for duplicate index names

    for ut in &table_meta.unique_together {
        tokens.push(validated_index_info(
            &table_name,
            ut,
            field_metas,
            /* is_unique */ true,
        )?);
    }

    for idx in &table_meta.index {
        tokens.push(validated_index_info(
            &table_name,
            idx,
            field_metas,
            /* is_unique */ false,
        )?);
    }

    Ok(tokens)
}

fn single_col_indexes(
    table_meta: &TableMeta,
    field_metas: &[FieldMeta],
) -> Result<Vec<TokenStream2>, MacroError> {
    let (_, table_name, _) = table_meta.table_name_info();

    let mut index_infos: Vec<TokenStream2> = Vec::new();
    for fm in field_metas {
        let field_as_vec: Vec<String> = vec![
            fm.ident
                .as_ref()
                .expect("all fields should have names")
                .to_string(),
        ];
        let Some((name, is_unique)) = (match (fm.index.clone(), fm.unique.clone()) {
            (Some(idx), None) => Some((
                fm.resolve_index_name(idx, &table_name, /* is_unique */ false),
                false,
            )),
            (None, Some(uq)) => Some((
                fm.resolve_index_name(uq, &table_name, /* is_unique */ true),
                true,
            )),
            _ => None,
        }) else {
            continue;
        };
        index_infos.push(quote! {
            ::surreal_table::IndexInfo {
                name: #name.to_string(),
                fields: vec![ #(#field_as_vec.to_string()),* ],
                is_unique: #is_unique,
            }
        });
    }

    Ok(index_infos)
}

fn validated_index_info(
    table_name: &str,
    index_meta: &IndexMeta,
    field_metas: &[FieldMeta],
    is_unique: bool,
) -> Result<TokenStream2, darling::Error> {
    let mut errors: Accumulator = Accumulator::default();

    let mut seen: Vec<&syn::Ident> = Vec::new();
    let mut fields: Vec<(String, &FieldMeta)> = Vec::new();
    for field in index_meta.fields.iter() {
        let Some(field_name) = field.get_ident() else {
            errors.push(
                syn::Error::new_spanned(field, "index columns must be simple field names").into(),
            );
            continue;
        };
        let column: String = match field_metas
            .iter()
            .find(|f| f.ident.as_ref() == Some(field_name))
        {
            Some(fm) => fm
                .ident
                .clone()
                .expect("all fields have already been checked for idents")
                .to_string(),
            None => {
                errors.push(
                    syn::Error::new_spanned(field, "could not find field matching column").into(),
                );
                continue;
            }
        };
        if seen.contains(&field_name) {
            errors.push(
                syn::Error::new_spanned(
                    field,
                    format!("column `{field_name}` is listed more than once"),
                )
                .into(),
            );
        } else {
            seen.push(field_name);
        }
        fields.push((
            column.clone(),
            field_metas
                .iter()
                .find(|fm| fm.ident.clone().expect("all fields have idents") == column)
                .expect("the column should match a field"),
        ))
    }

    errors.finish()?;

    let col_names: Vec<String> = fields.iter().map(|(_, fm)| fm.sql_name()).collect();

    let index_name = index_meta
        .name
        .clone()
        .unwrap_or_else(|| index_name_for(table_name, &col_names, is_unique));
    let fields: Vec<String> = fields.iter().map(|(name, _)| name.to_string()).collect();

    Ok(quote! {
        ::surreal_table::IndexInfo {
            name: #index_name.to_string(),
            fields: vec![ #(#fields.to_string()),* ],
            is_unique: #is_unique,
        }
    })
}
