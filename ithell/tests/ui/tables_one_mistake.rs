//! A mistake in one table leaves it out, and only it (BA 5): `Source` is
//! still declared, so `Source::table()` compiles, and the only error is the
//! misspelt key, at the key.
use cet::Ref;
use facet::Facet;
use ithell::HasTable;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
}

#[derive(Facet)]
struct Source {
    id: Ref<Source>,
}

ithell::storage! {
    pub struct Tests;
}

ithell::tables! {
    in Tests;
    Question { nmae: "q" },
    Source,
}

fn main() {
    let _ = <Source as HasTable<Tests>>::table();
}
