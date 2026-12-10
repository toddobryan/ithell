//! An unknown key in a conversion, at the key, with the key it is near.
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
    Language => String { writ: code, read: language },
}

fn main() {}
