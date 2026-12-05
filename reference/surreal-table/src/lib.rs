mod table_info;
pub use table_info::{
    FieldInfo, FieldInfos, IndexInfo, OnDelete, RelationEndpoint, SchemaMode, TableInfo, TableType,
    WriteMode,
};

mod reference;
pub use reference::Ref;

mod table;
// `FieldInfo` must be nameable by consumers: the derive expands `FieldInfo { .. }`
// into *their* crate, so it can't stay private. The DDL helpers are exported for
// the same reason (and so tests can assert on generated schema).
pub use table::{SurrealRelation, SurrealTable};

mod registry;
pub use registry::{SchemaTable, registered_tables};

/// `#[derive(SurrealTable)]`. The trait and the derive share a name but live in
/// different namespaces (type vs. macro), so a single `use surreal_table::SurrealTable;`
/// brings both into scope — again like `serde::Serialize`.
#[cfg(feature = "derive")]
pub use surreal_table_macros::SurrealTable;

/// Not public API — no stability guarantees; do not reference this directly.
///
/// The derive expands into the *consumer's* crate, so every path it emits has to
/// resolve there. Emitting a bare `surrealdb_types::…` would force every consumer
/// to depend on that crate under exactly that name, and would break if they
/// renamed it in `Cargo.toml` or shadowed it with a local module. Re-exporting
/// through here lets the derive emit fully-qualified
/// `::surreal_table::__private::…` paths, making the expansion hermetic.
#[doc(hidden)]
pub mod __private {
    pub use inventory;
    pub use surrealdb_types;
}
