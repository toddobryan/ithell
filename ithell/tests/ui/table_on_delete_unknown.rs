//! An `on_delete` that is not one of SurrealDB's, at it, with the one it is
//! near.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Source {
    id: Ref<Source>,
}

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
    source: Ref<Source>,
}

ithell::storage! {
    pub struct Tests;
}

ithell::tables! { in Tests; Source }
ithell::tables! {
    in Tests;
    Question {
        source => { on_delete: rejct },
    }
}

fn main() {}
