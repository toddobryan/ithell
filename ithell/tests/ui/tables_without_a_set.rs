//! `tables!` starts with the set its tables are in (BA), at the first
//! token after the brace.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
}

ithell::tables! { Question }

fn main() {}
