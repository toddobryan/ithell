//! A model without `id`, at the model.
use facet::Facet;

#[derive(Facet)]
struct Question {
    number: u32,
}

ithell::storage! {
    pub struct Tests;
}

ithell::tables! { in Tests; Question }

fn main() {}
