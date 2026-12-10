//! A relation with no `in`, at the model: `in` names the model each edge
//! starts from, and is required.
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
        out: Section,
    }
}

fn main() {}
