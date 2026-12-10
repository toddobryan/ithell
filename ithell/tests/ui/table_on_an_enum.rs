//! A table's model is a struct with an `id`: an enum has none, at the model.
use facet::Facet;

#[derive(Facet)]
#[repr(u8)]
enum Status {
    Open,
    Closed,
}

ithell::storage! {
    pub struct Tests;
}

ithell::tables! { in Tests; Status }

fn main() {}
