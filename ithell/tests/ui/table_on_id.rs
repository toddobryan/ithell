//! Nothing is declared on `id`, at `id`.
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
        id => { index },
    }
}

fn main() {}
