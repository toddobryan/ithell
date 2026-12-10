//! `on_delete` on a field that holds no `Ref`, at the key.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
    number: Option<u32>,
}

ithell::storage! {
    pub struct Tests;
}

ithell::tables! {
    in Tests;
    Question {
        number => { on_delete: reject },
    }
}

fn main() {}
