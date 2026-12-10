//! A function of the wrong type is rustc's mismatch, at the function.
use facet::Facet;

#[derive(Facet)]
struct Language(String);

fn code(language: &Language) -> u32 {
    language.0.len() as u32
}

fn language(code: String) -> Result<Language, String> {
    Ok(Language(code))
}

ithell::storage! {
    pub struct Tests;
    Language => String { write: code, read: language },
}

fn main() {}
