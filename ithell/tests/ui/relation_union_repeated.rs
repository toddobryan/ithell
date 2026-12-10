//! One model twice in a union, at the second.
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
        out: Section | Section,
    }
}

fn main() {}
