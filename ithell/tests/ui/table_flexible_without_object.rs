//! `flexible` needs `type: "object"`, at `flexible`.
use std::collections::HashMap;

use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
    data: HashMap<String, String>,
}

ithell::tables! {
    pub struct Tests;
}
use Tests as IthellTables;

ithell::table! {
    Question {
        data => { flexible },
    }
}

fn main() {}
