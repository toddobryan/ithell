//! A table's model is a struct with an `id`: an enum has none, at the model.
use facet::Facet;

#[derive(Facet)]
#[repr(u8)]
enum Status {
    Open,
    Closed,
}

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::table! { Status }

fn main() {}
