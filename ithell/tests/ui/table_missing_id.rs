//! A model without `id`, at the model.
use facet::Facet;

#[derive(Facet)]
struct Question {
    number: u32,
}

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::table! { Question }

fn main() {}
