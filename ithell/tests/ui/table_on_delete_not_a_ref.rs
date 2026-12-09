//! `on_delete` on a field that holds no `Ref`, at the key.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
    number: Option<u32>,
}

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::table! {
    Question {
        number => { on_delete: reject },
    }
}

fn main() {}
