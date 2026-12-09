//! A key that takes SurrealQL, given something other than a string, at the
//! value.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
    number: u32,
}

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::table! {
    Question {
        number => { type: int },
    }
}

fn main() {}
