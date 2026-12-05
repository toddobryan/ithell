//! Proc-macro crate for the `surreal-table` effort (GH #2). Consumers depend on
//! the `surreal-table` facade crate (with its `derive` feature), which
//! re-exports the derive from here — they don't depend on this crate directly.
//!
//! Phase A: `#[derive(SurrealTable)]` should generate the `SurrealTable` impl
//! that today is hand-written in `crates/models/**` — `table()`, `id()`, and
//! `fields_set_by_db()` (the trait's `table_name()` / `for_creation()` are
//! provided defaults, so the derive doesn't emit them).
//!
//! Right now this is a SKELETON: it parses the struct and emits an impl whose
//! bodies are `todo!()`, so it compiles but panics if actually called. Fill in
//! the real codegen incrementally, then swap the hand-written impls over one
//! type at a time.
//!
//! The emitted impl references the trait by its fully-qualified path
//! (`::surreal_table::SurrealTable`) so the derive works from any crate.
//!
//! Open decisions left for the real implementation:
//! - **`table()`** — derive the table name from the struct ident (snake_case?),
//!   or take it from a `#[surreal(table = "...")]` attribute?
//! - **`id()`** — assume an `id: RecordId` field, or find it by attribute?
//! - **`fields_set_by_db()`** — collect fields marked with an attribute
//!   (`#[db_set]` / `#[readonly]` / `#[value(...)]`), per the issue's Phase D.

use proc_macro::TokenStream;

mod error;
mod field_meta;
mod index_meta;
mod surreal_table;
mod table_meta;

/// Derive `SurrealTable`. See the module docs — this is a compiling skeleton
/// with `todo!()` bodies, ready for the real codegen.
#[proc_macro_derive(SurrealTable, attributes(surreal_table))]
pub fn derive_surreal_table(input: TokenStream) -> TokenStream {
    surreal_table::derive_surreal_table(input.into()).into()
}
