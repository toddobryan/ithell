//! A key that takes SurrealQL, given something other than a string, at the
//! value.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
    number: u32,
}

ithell::storage! {
    pub struct Tests;
}

ithell::tables! {
    in Tests;
    Question {
        number => { type: int },
    }
}

fn main() {}
