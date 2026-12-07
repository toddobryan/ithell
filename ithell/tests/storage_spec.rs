//! `StorageSpec::build`, which checks every table's model once, at startup
//! (decision U in `ITHELL_DECISIONS.md`): what it refuses, with the message
//! a dev reads, and what it does not.
//!
//! A panic names a path from the model down, with `[]` for any item of a
//! list, since it names a type and not a value.

use std::collections::HashMap;

use cet::{Password, Ref};
use facet::Facet;
use googletest::prelude::*;
use ithell::{StorageSpec, TableSpec};
use surrealdb_types::Value;

#[derive(Facet, Clone, Debug, PartialEq)]
struct Source {
    id: Ref<Source>,
    name: String,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Question {
    id: Ref<Question>,
    source: Ref<Source>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Wide {
    id: Ref<Wide>,
    big: u128,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Item {
    big: u128,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Deep {
    id: Ref<Deep>,
    items: Vec<Option<Item>>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Renamed {
    id: Ref<Renamed>,
    #[facet(rename = "label")]
    title: u128,
}

#[derive(Facet, Clone, Debug)]
struct Login {
    id: Ref<Login>,
    password: Password,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Holder {
    id: Ref<Holder>,
    maybe: Option<Ref<Source>>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Counts {
    id: Ref<Counts>,
    by_id: HashMap<u32, u32>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Twins {
    A(Ref<Source>),
    B(Ref<Source>),
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Twin {
    id: Ref<Twin>,
    parent: Twins,
}

/// Another model whose table is named `source`.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Origin {
    id: Ref<Origin>,
}

/// Recursive through a list, not a `Ref`: the check must still end.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Node {
    label: String,
    children: Vec<Node>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Tree {
    id: Ref<Tree>,
    root: Node,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Language {
    English,
    Unknown(String),
}

fn language_to_value(_: &Language) -> Value {
    Value::String("en".to_string())
}

fn language_from_value(_: Value) -> Result<Language, String> {
    Ok(Language::English)
}

fn u128_to_value(n: &u128) -> Value {
    Value::String(n.to_string())
}

fn u128_from_value(value: Value) -> Result<u128, String> {
    match value {
        Value::String(text) => text.parse().map_err(|_| "not a u128".to_string()),
        _ => Err("not a u128".to_string()),
    }
}

// ----- What builds -------------------------------------------------------

/// A `Ref`'s table may be given after the table that refers to it.
#[gtest]
fn tables_may_come_in_any_order() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Question>::new().build())
        .with_table(TableSpec::<Source>::new().build())
        .build();
    expect_that!(
        storage.to_value(&Ref::<Source>::new("s1")).is_ok(),
        eq(true)
    );
}

/// A conversion makes any type storable, and may come after the table
/// that needs it.
#[gtest]
fn a_conversion_covers_a_type_the_walk_cannot_convert() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Wide>::new().build())
        .with_conversion::<u128>(u128_to_value, u128_from_value)
        .build();
    let wide = Wide {
        id: Ref::new("w1"),
        big: u128::MAX,
    };
    let value = storage.to_value(&wide).unwrap();
    expect_that!(storage.from_value::<Wide>(value), ok(eq(&wide)));
}

#[gtest]
fn a_recursive_model_is_checked_and_builds() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Tree>::new().build())
        .build();
    let tree = Tree {
        id: Ref::new("t1"),
        root: Node {
            label: "a".to_string(),
            children: vec![Node {
                label: "b".to_string(),
                children: Vec::new(),
            }],
        },
    };
    let value = storage.to_value(&tree).unwrap();
    expect_that!(storage.from_value::<Tree>(value), ok(eq(&tree)));
}

// ----- What it refuses -----------------------------------------------------

#[test]
#[should_panic(
    expected = "`StorageSpec`: `Wide.big` has type `u128`, which ithell cannot convert; register \
                a conversion for it with `with_conversion::<u128>(…)`"
)]
fn a_field_the_walk_cannot_convert_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Wide>::new().build())
        .build();
}

#[test]
#[should_panic(
    expected = "`StorageSpec`: `Deep.items[].big` has type `u128`, which ithell cannot convert; \
                register a conversion for it with `with_conversion::<u128>(…)`"
)]
fn a_type_deep_inside_a_model_is_refused_at_its_path() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Deep>::new().build())
        .build();
}

/// The path is in facet's names, the stored ones.
#[test]
#[should_panic(
    expected = "`StorageSpec`: `Renamed.label` has type `u128`, which ithell cannot convert; \
                register a conversion for it with `with_conversion::<u128>(…)`"
)]
fn a_path_names_a_renamed_field_by_its_rename() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Renamed>::new().build())
        .build();
}

/// Decision W.
#[test]
#[should_panic(
    expected = "`StorageSpec`: `Login.password` has type `Password`, which is never stored; store \
                a hash of it in a `String` field, in a table of its own"
)]
fn a_password_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Login>::new().build())
        .build();
}

#[test]
#[should_panic(
    expected = "`StorageSpec`: `Question.source` refers to `Source`, which has no table; add one \
                with `with_table(…)`"
)]
fn a_ref_to_a_model_with_no_table_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Question>::new().build())
        .build();
}

#[test]
#[should_panic(
    expected = "`StorageSpec`: `Holder.maybe` refers to `Source`, which has no table; add one \
                with `with_table(…)`"
)]
fn a_ref_inside_an_option_is_checked_too() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Holder>::new().build())
        .build();
}

#[test]
#[should_panic(
    expected = "`StorageSpec`: `Counts.by_id` is a map with keys of type `u32`, but a SurrealDB \
                object's keys are strings"
)]
fn a_map_whose_keys_are_not_strings_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Counts>::new().build())
        .build();
}

/// An enum of `Ref`s is stored as the bare record and read back by its
/// table, so two variants with one table could not be told apart.
#[test]
#[should_panic(
    expected = "`StorageSpec`: `Twin.parent`: `Twins`'s variants `A` and `B` both refer to \
                `Source`, so a record cannot say which it is"
)]
fn an_enum_of_refs_with_two_variants_to_one_table_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Twin>::new().build())
        .with_table(TableSpec::<Source>::new().build())
        .build();
}

#[test]
#[should_panic(expected = "`StorageSpec`: `Source` and `Origin` both have the table `source`")]
fn two_tables_with_one_name_are_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Source>::new().build())
        .with_table(TableSpec::<Origin>::new().with_name("source").build())
        .build();
}

#[test]
#[should_panic(expected = "`StorageSpec`: `Source`'s table is given twice")]
fn one_model_with_two_tables_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Source>::new().build())
        .with_table(TableSpec::<Source>::new().with_name("other").build())
        .build();
}

#[test]
#[should_panic(expected = "`with_conversion::<Language>(…)` is written twice")]
fn a_conversion_given_twice_is_refused() {
    let _ = StorageSpec::new()
        .with_conversion::<Language>(language_to_value, language_from_value)
        .with_conversion::<Language>(language_to_value, language_from_value);
}
