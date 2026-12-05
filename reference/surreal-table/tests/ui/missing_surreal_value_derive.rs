//! Forgetting `#[derive(SurrealValue)]` — an easy mistake, since it's a separate
//! derive. The unsatisfied supertrait bound should point at the struct name.
use surreal_table::SurrealTable;
use surrealdb_types::RecordId;

#[derive(Clone, SurrealTable)]
struct Question {
    id: RecordId,
}

fn main() {}
