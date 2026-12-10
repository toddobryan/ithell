//! One model written twice in one call (BA 5), at the second. The first is
//! still declared, so rustc adds nothing of its own.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
}

ithell::storage! {
    pub struct Tests;
}

ithell::tables! {
    in Tests;
    Question,
    Question { schemaless },
}

fn main() {}
