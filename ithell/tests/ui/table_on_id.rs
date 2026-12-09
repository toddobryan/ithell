//! Nothing is declared on `id`, at `id`.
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
        id => { index },
    }
}

fn main() {}
