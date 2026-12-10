//! One model declared in two calls for one set: rustc's conflicting impls.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
}

ithell::storage! {
    pub struct Tests;
}

ithell::tables! { in Tests; Question }
ithell::tables! { in Tests; Question }

fn main() {}
