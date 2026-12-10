//! A set that does not exist is rustc's own error, at the set, once
//! however many tables the call declares.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
}

#[derive(Facet)]
struct Source {
    id: Ref<Source>,
}

ithell::tables! {
    in Missing;
    Question,
    Source,
}

fn main() {}
