//! `on_delete`, `type` and `computed` on an end: one error each, at the
//! key, each saying why (decision AW).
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
#[repr(u8)]
enum Place {
    Section(Ref<Section>),
    Teacher(Ref<Teacher>),
}

impl Default for Place {
    fn default() -> Self {
        Self::Section(Ref::new("none"))
    }
}

#[derive(Facet)]
struct Teaches {
    id: Ref<Teaches>,
    #[facet(rename = "in")]
    teacher: Ref<Teacher>,
    #[facet(rename = "out", cet_storage::computed)]
    place: Place,
}

ithell::storage! {
    pub struct Tests;
}

ithell::relations! {
    in Tests;
    Teaches {
        in: Teacher,
        out: Section | Teacher,
        teacher => { on_delete: cascade, type: "record<teacher>" },
        place => { computed: "section:none" },
    }
}

fn main() {}
