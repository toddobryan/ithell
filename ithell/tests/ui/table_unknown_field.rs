//! A misspelled field is rustc's own error, with its suggestion.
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
        numbr => { index },
    }
}

fn main() {}
