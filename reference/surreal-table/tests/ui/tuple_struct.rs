//! Named fields are required; a tuple struct used to reach a `.expect()` and
//! surface as an unlocated "proc macro panicked".
use surreal_table::SurrealTable;
use surrealdb_types::RecordId;

#[derive(Clone, SurrealTable)]
struct Question(RecordId);

fn main() {}
