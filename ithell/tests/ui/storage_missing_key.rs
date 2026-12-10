//! A conversion needs both functions, at the braces.
use facet::Facet;

#[derive(Facet)]
struct Language(String);

fn code(language: &Language) -> String {
    language.0.clone()
}

ithell::storage! {
    pub struct Tests;
    Language => String { write: code },
}

fn main() {}
