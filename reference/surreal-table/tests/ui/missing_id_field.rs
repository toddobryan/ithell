//! No `id` field at all — distinct from having one of the wrong type.
use surreal_table::SurrealTable;
use surrealdb_types::{RecordId, SurrealValue};

#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
struct Question {
    name: String,
}

fn main() {
    let _ = RecordId::new("question", "q1");
}
