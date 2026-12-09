//! A misspelled field is rustc's own error, with its suggestion.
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
        numbr => { index },
    }
}

fn main() {}
