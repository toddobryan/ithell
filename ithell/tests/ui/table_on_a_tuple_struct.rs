//! A tuple struct has no `id`, at the model.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Pair(Ref<Pair>, u32);

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::table! { Pair }

fn main() {}
