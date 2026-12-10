//! `flexible` needs `type: "object"`, at `flexible`.
use std::collections::HashMap;

use cet::Ref;
use facet::Facet;

#[derive(Facet)]
struct Question {
    id: Ref<Question>,
    data: HashMap<String, String>,
}

ithell::storage! {
    pub struct Tests;
}

ithell::tables! {
    in Tests;
    Question {
        data => { flexible },
    }
}

fn main() {}
