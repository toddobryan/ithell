//! `index` on a `cet_storage::unique` field, which is indexed already, at the
//! key.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
    #[facet(cet_storage::unique)]
    slug: String,
}

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::table! {
    Question {
        slug => { index },
    }
}

fn main() {}
