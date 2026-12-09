//! `table!` needs an `IthellTables` in scope (AM): rustc's own error, at the
//! model.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
}

ithell::table! { Question }

fn main() {}
