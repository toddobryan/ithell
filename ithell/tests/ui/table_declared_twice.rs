//! One model declared twice for one set: rustc's conflicting impls.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
}

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::table! { Question }
ithell::table! { Question }

fn main() {}
