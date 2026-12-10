//! `in` and `enforced` each written twice: one error each, at the second.
use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Teacher {
    id: Ref<Teacher>,
}

#[derive(Facet)]
struct Section {
    id: Ref<Section>,
}

#[derive(Facet)]
struct Teaches {
    id: Ref<Teaches>,
    #[facet(rename = "in")]
    teacher: Ref<Teacher>,
    #[facet(rename = "out")]
    section: Ref<Section>,
}

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::relation! {
    Teaches {
        in: Teacher,
        in: Teacher,
        out: Section,
        enforced,
        enforced,
    }
}

fn main() {}
