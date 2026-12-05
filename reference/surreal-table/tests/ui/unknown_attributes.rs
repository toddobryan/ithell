//! Both bad attributes must report in one build — that's darling's error
//! accumulator. Bailing on the first would hide the second until the next run.
use surreal_table::SurrealTable;
use surrealdb_types::{RecordId, SurrealValue};

#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
struct Question {
    id: RecordId,
    #[surreal_table(bogus)]
    name: String,
    #[surreal_table(alsobogus)]
    other: String,
}

fn main() {}
