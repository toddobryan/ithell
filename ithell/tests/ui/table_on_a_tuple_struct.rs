//! A tuple struct has no `id`, at the model.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Pair(Ref<Pair>, u32);

ithell::storage! {
    pub struct Tests;
}

ithell::tables! { in Tests; Pair }

fn main() {}
