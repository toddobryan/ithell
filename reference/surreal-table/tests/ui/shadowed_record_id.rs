//! `is_record_id` is a purely *syntactic* check — it only looks at whether the
//! last path segment is spelled `RecordId`. A local alias sails through it, and
//! the failure then surfaces in the generated `id()` body. Unlike the other
//! cases, that body is literal tokens rather than interpolated user tokens, so
//! its span really does come from `quote_spanned!`.
use surreal_table::SurrealTable;
use surrealdb_types::SurrealValue;

type RecordId = String;

#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
struct Question {
    id: RecordId,
}

fn main() {}
