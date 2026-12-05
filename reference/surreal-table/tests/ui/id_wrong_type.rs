//! An `id` of the wrong type reports separately from a missing one, and points
//! at the offending type rather than the struct.
use surreal_table::SurrealTable;
use surrealdb_types::SurrealValue;

#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
struct Question {
    id: String,
}

fn main() {}
