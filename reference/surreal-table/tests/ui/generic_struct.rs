//! A generic struct has no single table, and the emitted `impl ... for #ident`
//! wouldn't even name the type correctly.
use surreal_table::SurrealTable;
use surrealdb_types::RecordId;

#[derive(Clone, SurrealTable)]
struct Question<T> {
    id: RecordId,
    payload: T,
}

fn main() {}
