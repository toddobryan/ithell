//! A field whose type isn't `SurrealValue`. The error must land on the field's
//! type, not on the derive — this is what `quote_spanned!` on `kind_of()` buys.
//!
//! `SurrealValue` is implemented by hand rather than derived, purely to isolate
//! the case: deriving it would *also* fail (its own generated `into_value` needs
//! the field to be `SurrealValue`), burying our error under an unrelated one
//! whose text depends on what else is in the dependency graph.
use surreal_table::SurrealTable;
use surrealdb_types::{Error, Kind, RecordId, SurrealValue, Value};

#[derive(Clone)]
struct NotAValue;

#[derive(Clone, SurrealTable)]
struct Question {
    id: RecordId,
    bad: NotAValue,
}

impl SurrealValue for Question {
    fn kind_of() -> Kind {
        Kind::Any
    }
    fn into_value(self) -> Value {
        Value::None
    }
    fn from_value(_: Value) -> Result<Self, Error> {
        unimplemented!()
    }
}

fn main() {}
