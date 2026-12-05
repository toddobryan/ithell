//! A link-time registry of every `#[derive(SurrealTable)]` type, so schema
//! generation never depends on a hand-maintained list. The derive emits an
//! `inventory::submit!` for each struct; [`registered_tables`] gathers them.
//!
//! Caveat: only types whose crate is *linked into the running binary* register.
//! In this workspace every table lives in `models`, which the schema generator
//! links, so the set is complete. A consumer that defines a table in a crate the
//! generator doesn't link would silently miss it.

use crate::SurrealTable;

/// One registered table (or relation). Both fields are pointers to the type's
/// `SurrealTable` static methods, so registration needs no string literals and
/// stays in sync with the impl.
pub struct SchemaTable {
    pub table_name: fn() -> String,
    pub sql_for_define: fn() -> String,
}

impl SchemaTable {
    /// Build a registration entry for `T`. The derive calls this so the emitted
    /// `submit!` body stays a single expression that can't drift from the trait.
    pub const fn of<T: SurrealTable>() -> Self {
        SchemaTable {
            table_name: T::table_name,
            sql_for_define: T::sql_for_define,
        }
    }
}

inventory::collect!(SchemaTable);

/// Every registered table, sorted by table name for deterministic output (the
/// iteration order of `inventory` is otherwise link-order, which is unspecified;
/// schema DDL order doesn't matter to SurrealDB, but a stable file and a stable
/// drift-check test do).
pub fn registered_tables() -> Vec<&'static SchemaTable> {
    let mut tables: Vec<&'static SchemaTable> = inventory::iter::<SchemaTable>().collect();
    tables.sort_by_key(|t| (t.table_name)());
    tables
}
