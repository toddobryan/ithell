//! `computed` only on a field the model marks `cet_storage::computed`, at the
//! key.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
    created_at: String,
}

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::table! {
    Question {
        created_at => { computed: "time::now()" },
    }
}

fn main() {}
