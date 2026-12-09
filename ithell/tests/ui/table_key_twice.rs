//! A key written twice, at the second, for a field and for the table.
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
        name: "a",
        name: "b",
        number => { index, index },
    }
}

fn main() {}
