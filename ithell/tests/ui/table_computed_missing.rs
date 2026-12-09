//! A `cet_storage::computed` field needs its expression, at the model, naming
//! the field.
use cet::Ref;
use facet::Facet;

#[derive(Facet, Default)]
struct Timestamp(i64);

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
    #[facet(cet_storage::computed)]
    created_at: Timestamp,
}

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::table! { Question }

fn main() {}
