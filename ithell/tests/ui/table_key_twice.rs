//! A key written twice, at the second, for a field and for the table.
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
        name: "a",
        name: "b",
        number => { index, index },
    }
}

fn main() {}
