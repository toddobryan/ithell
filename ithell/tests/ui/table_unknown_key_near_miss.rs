//! An unknown key on a field, at the key, with the key it is near.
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
        number => { indx },
    }
}

fn main() {}
