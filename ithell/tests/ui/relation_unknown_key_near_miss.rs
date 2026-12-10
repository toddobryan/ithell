//! An unknown key on a relation, at the key, with the key it is near.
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

ithell::storage! {
    pub struct Tests;
}

ithell::relations! {
    in Tests;
    Teaches {
        in: Teacher,
        out: Section,
        enforce,
    }
}

fn main() {}
