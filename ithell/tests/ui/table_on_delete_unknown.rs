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

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::table! { Source }
ithell::table! {
    Question {
        source => { on_delete: rejct },
    }
}

fn main() {}
