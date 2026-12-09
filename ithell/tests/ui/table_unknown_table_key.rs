//! An unknown key for the table, at the key, with the key it is near.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
}

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::table! {
    Question {
        nmae: "questions",
    }
}

fn main() {}
