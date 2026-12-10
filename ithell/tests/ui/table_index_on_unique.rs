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

ithell::storage! {
    pub struct Tests;
}

ithell::tables! {
    in Tests;
    Question {
        slug => { index },
    }
}

fn main() {}
