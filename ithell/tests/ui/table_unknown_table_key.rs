//! An unknown key for the table, at the key, with the key it is near.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
}

ithell::storage! {
    pub struct Tests;
}

ithell::tables! {
    in Tests;
    Question {
        nmae: "questions",
    }
}

fn main() {}
