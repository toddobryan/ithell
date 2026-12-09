//! A field written twice, at the second: its keys go in one `{ … }`.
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
        number => { index },
        number => { assert: "$value > 0" },
    }
}

fn main() {}
