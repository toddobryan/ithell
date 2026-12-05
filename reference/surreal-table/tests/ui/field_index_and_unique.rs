//! `unique` already implies an index, so asking for both on one field is a
//! contradiction, not two indexes — the derive rejects it rather than silently
//! emitting one.
use surreal_table::SurrealTable;
use surrealdb_types::{RecordId, SurrealValue};

#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
struct Question {
    id: RecordId,
    #[surreal_table(index, unique)]
    name: String,
}

fn main() {}
