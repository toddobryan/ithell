//! A field the storage crate cannot see is rustc's own error, at the field.
mod models {
    use cet::Ref;
    use facet::Facet;

    #[derive(Facet)]
    pub struct Question {
        pub id: Ref<Question>,
        number: u32,
    }
}

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::table! {
    models::Question {
        number => { index },
    }
}

fn main() {}
