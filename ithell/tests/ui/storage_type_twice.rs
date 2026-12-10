//! One type converted twice, at the second.
use facet::Facet;

#[derive(Facet)]
struct Language(String);

fn code(language: &Language) -> String {
    language.0.clone()
}

fn language(code: String) -> Result<Language, String> {
    Ok(Language(code))
}

ithell::storage! {
    pub struct Tests;
    Language => String { write: code, read: language },
    Language => String { write: code, read: language },
}

fn main() {}
