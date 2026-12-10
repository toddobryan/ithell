//! `id` must be `Ref<Self>`, never an `Option`: rustc's mismatch, at the
//! model.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Option<Ref<Question>>,
}

ithell::storage! {
    pub struct Tests;
}

ithell::tables! { in Tests; Question }

fn main() {}
