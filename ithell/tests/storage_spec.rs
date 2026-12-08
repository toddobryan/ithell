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
use surrealdb_types::{Value, array, object};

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
struct Inner {
    a: u32,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Flat {
    id: Ref<Flat>,
    #[facet(flatten)]
    inner: Inner,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Skipped {
    id: Ref<Skipped>,
    #[facet(skip)]
    cache: String,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct SkippedWriting {
    id: Ref<SkippedWriting>,
    #[facet(skip_serializing)]
    cache: String,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct SkippedReading {
    id: Ref<SkippedReading>,
    #[facet(skip_deserializing)]
    cache: String,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct SkippedIf {
    id: Ref<SkippedIf>,
    #[facet(skip_serializing_if = Option::is_none)]
    note: Option<String>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Cached {
    #[facet(skip)]
    cache: String,
}

/// The attribute deep inside a model, as `Deep`'s `u128` is.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Nested {
    id: Ref<Nested>,
    items: Vec<Cached>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Size {
    Small,
    Big { n: u128 },
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Parcel {
    id: Ref<Parcel>,
    size: Size,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Lookup {
    id: Ref<Lookup>,
    by_name: HashMap<String, Item>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct WithTuple {
    id: Ref<WithTuple>,
    point: (u32, u32),
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Point(u32, u32);

#[derive(Facet, Clone, Debug, PartialEq)]
struct WithTupleStruct {
    id: Ref<WithTupleStruct>,
    point: Point,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Shape {
    Dot,
    Line(u32, u32),
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct WithTupleVariant {
    id: Ref<WithTupleVariant>,
    shape: Shape,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(untagged)]
#[repr(u8)]
enum Loose {
    Nothing,
    Text(String),
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct WithUntagged {
    id: Ref<WithUntagged>,
    value: Loose,
}

/// An internal tag is a key beside the variant's fields, so a variant
/// holding one unnamed value has nowhere to put it.
#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(tag = "type")]
#[repr(u8)]
enum Tagged {
    Nothing,
    Text(String),
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct WithTaggedValue {
    id: Ref<WithTaggedValue>,
    value: Tagged,
}

/// Untagged with only unit variants is stored as each variant's name, as
/// with no attribute, so it is not refused.
#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(untagged)]
#[repr(u8)]
enum Answer {
    Yes,
    No,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct WithUntaggedUnits {
    id: Ref<WithUntaggedUnits>,
    answer: Answer,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Language {
    English,
    Unknown(String),
}

fn language_code(_: &Language) -> String {
    "en".to_string()
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a conversion's read must return a `Result`"
)]
fn language_from_code(_: String) -> Result<Language, String> {
    Ok(Language::English)
}

fn u128_to_text(n: &u128) -> String {
    n.to_string()
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "a conversion's read is given the stored value"
)]
fn u128_from_text(text: String) -> Result<u128, String> {
    text.parse().map_err(|_| format!("{text:?} is not a u128"))
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Speaker {
    id: Ref<Speaker>,
    language: Language,
}

/// A code of its own, which a test gives a conversion too.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Code(String);

fn language_to_code(_: &Language) -> Code {
    Code("en".to_string())
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a conversion's read must return a `Result`"
)]
fn language_from_code_type(_: Code) -> Result<Language, String> {
    Ok(Language::English)
}

fn code_to_text(code: &Code) -> String {
    code.0.clone()
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a conversion's read must return a `Result`"
)]
fn code_from_text(text: String) -> Result<Code, String> {
    Ok(Code(text))
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Codes {
    codes: Vec<Code>,
}

fn language_to_codes(_: &Language) -> Codes {
    Codes { codes: Vec::new() }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a conversion's read must return a `Result`"
)]
fn language_from_codes(_: Codes) -> Result<Language, String> {
    Ok(Language::English)
}

fn language_to_u128(_: &Language) -> u128 {
    0
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a conversion's read must return a `Result`"
)]
fn language_from_u128(_: u128) -> Result<Language, String> {
    Ok(Language::English)
}

fn language_itself(language: &Language) -> Language {
    language.clone()
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a conversion's read must return a `Result`"
)]
fn language_from_itself(language: Language) -> Result<Language, String> {
    Ok(language)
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
        .with_conversion::<u128, String>(u128_to_text, u128_from_text)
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

#[gtest]
fn an_untagged_enum_of_unit_variants_builds() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<WithUntaggedUnits>::new().build())
        .build();
    expect_that!(
        storage.to_value(&Answer::No),
        ok(eq(&Value::String("No".to_string())))
    );
}

// ----- What it refuses -----------------------------------------------------

#[test]
#[should_panic(
    expected = "`StorageSpec`: `Wide.big` has type `u128`, which ithell cannot convert; register \
                a conversion for it with `with_conversion::<u128, …>(…)`"
)]
fn a_field_the_walk_cannot_convert_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Wide>::new().build())
        .build();
}

#[test]
#[should_panic(
    expected = "`StorageSpec`: `Deep.items[].big` has type `u128`, which ithell cannot convert; \
                register a conversion for it with `with_conversion::<u128, …>(…)`"
)]
fn a_type_deep_inside_a_model_is_refused_at_its_path() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Deep>::new().build())
        .build();
}

/// A variant is a `$` segment, as in formoxus's paths.
#[test]
#[should_panic(
    expected = "`StorageSpec`: `Parcel.size.$Big.n` has type `u128`, which ithell cannot convert; \
                register a conversion for it with `with_conversion::<u128, …>(…)`"
)]
fn a_type_inside_a_variant_is_refused_at_its_path() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Parcel>::new().build())
        .build();
}

/// Any entry of a map is `[]`, as any item of a list is.
#[test]
#[should_panic(
    expected = "`StorageSpec`: `Lookup.by_name[].big` has type `u128`, which ithell cannot \
                convert; register a conversion for it with `with_conversion::<u128, …>(…)`"
)]
fn a_type_inside_a_map_is_refused_at_its_path() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Lookup>::new().build())
        .build();
}

/// The path names a field as the dev wrote it in Rust, not as `rename`
/// stores it.
#[test]
#[should_panic(
    expected = "`StorageSpec`: `Renamed.title` has type `u128`, which ithell cannot convert; \
                register a conversion for it with `with_conversion::<u128, …>(…)`"
)]
fn a_path_names_a_renamed_field_by_its_rust_name() {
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

/// Not handled yet (the list after decision AA), so refused rather than
/// written as a nested object.
#[test]
#[should_panic(
    expected = "`StorageSpec`: `Flat.inner` is `#[facet(flatten)]`, which ithell does not handle \
                yet; without it, `inner` is stored as an object of its own"
)]
fn a_flattened_field_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Flat>::new().build())
        .build();
}

/// Ithell writes and reads every field, so a skipped one would be stored
/// anyway, or read back from nothing.
#[test]
#[should_panic(
    expected = "`StorageSpec`: `Skipped.cache` is `#[facet(skip)]`, which ithell does not handle \
                yet; it stores every field of a model"
)]
fn a_skipped_field_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Skipped>::new().build())
        .build();
}

#[test]
#[should_panic(
    expected = "`StorageSpec`: `SkippedWriting.cache` is `#[facet(skip_serializing)]`, which \
                ithell does not handle yet; it stores every field of a model"
)]
fn a_field_skipped_when_written_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<SkippedWriting>::new().build())
        .build();
}

#[test]
#[should_panic(
    expected = "`StorageSpec`: `SkippedReading.cache` is `#[facet(skip_deserializing)]`, which \
                ithell does not handle yet; it stores every field of a model"
)]
fn a_field_skipped_when_read_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<SkippedReading>::new().build())
        .build();
}

/// `None` is written as `NONE` with its key (decision V), not left out.
#[test]
#[should_panic(
    expected = "`StorageSpec`: `SkippedIf.note` is `#[facet(skip_serializing_if = …)]`, which \
                ithell does not handle yet; it stores every field of a model"
)]
fn a_field_skipped_by_a_condition_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<SkippedIf>::new().build())
        .build();
}

#[test]
#[should_panic(
    expected = "`StorageSpec`: `Nested.items[].cache` is `#[facet(skip)]`, which ithell does not \
                handle yet; it stores every field of a model"
)]
fn a_skipped_field_deep_inside_a_model_is_refused_at_its_path() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Nested>::new().build())
        .build();
}

/// Anything written as a tuple is clearer as a struct with named fields
/// (Todd, 2026-12-07).
#[test]
#[should_panic(
    expected = "`StorageSpec`: `WithTuple.point` has type `(u32, u32)`, a tuple, which ithell \
                does not store; use a struct with named fields instead"
)]
fn a_tuple_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<WithTuple>::new().build())
        .build();
}

/// One unnamed field (`Markdown(String)`) is stored as what it holds; two
/// or more are refused.
#[test]
#[should_panic(
    expected = "`StorageSpec`: `WithTupleStruct.point` has type `Point`, a struct with unnamed \
                fields, which ithell does not store; name its fields instead"
)]
fn a_tuple_struct_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<WithTupleStruct>::new().build())
        .build();
}

#[test]
#[should_panic(
    expected = "`StorageSpec`: `WithTupleVariant.shape.$Line` holds 2 unnamed values, which \
                ithell does not store; name them instead, as `Line { … }`"
)]
fn a_tuple_variant_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<WithTupleVariant>::new().build())
        .build();
}

#[test]
#[should_panic(
    expected = "`StorageSpec`: `WithTaggedValue.value` has type `Tagged`, which ithell cannot \
                convert; register a conversion for it with `with_conversion::<Tagged, …>(…)`"
)]
fn an_internally_tagged_variant_holding_one_value_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<WithTaggedValue>::new().build())
        .build();
}

/// An untagged value says nothing of which variant it is, so reading one
/// back would mean guessing.
#[test]
#[should_panic(
    expected = "`StorageSpec`: `WithUntagged.value` has type `Loose`, which is \
                `#[facet(untagged)]` and has a variant holding data, `Text`, so ithell could not \
                tell its variants apart when reading; use `#[facet(tag = \"…\")]` instead"
)]
fn an_untagged_enum_with_data_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<WithUntagged>::new().build())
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
#[should_panic(expected = "`with_conversion::<Language, …>(…)` is written twice")]
fn a_conversion_given_twice_is_refused() {
    let _ = StorageSpec::new()
        .with_conversion::<Language, String>(language_code, language_from_code)
        .with_conversion::<Language, String>(language_code, language_from_code);
}

// ----- A conversion's own type (decision AD) ---------------------------------

/// A conversion's type is checked as a model's is.
#[test]
#[should_panic(
    expected = "`StorageSpec`: `Speaker.language` has type `u128`, which ithell cannot convert, \
                inside what `Language`'s conversion stores; a conversion must store a type \
                ithell converts itself"
)]
fn a_conversion_to_a_type_the_walk_cannot_convert_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Speaker>::new().build())
        .with_conversion::<Language, u128>(language_to_u128, language_from_u128)
        .build();
}

/// Even when that type has a conversion of its own: one conversion never
/// leads to another.
#[test]
#[should_panic(
    expected = "`StorageSpec`: `Speaker.language` has type `Code`, which has a conversion of its \
                own, inside what `Language`'s conversion stores; a conversion must store a type \
                ithell converts itself"
)]
fn a_conversion_to_a_type_with_a_conversion_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Speaker>::new().build())
        .with_conversion::<Language, Code>(language_to_code, language_from_code_type)
        .with_conversion::<Code, String>(code_to_text, code_from_text)
        .build();
}

#[test]
#[should_panic(
    expected = "`StorageSpec`: `Speaker.language.codes[]` has type `Code`, which has a \
                conversion of its own, inside what `Language`'s conversion stores; a conversion \
                must store a type ithell converts itself"
)]
fn a_conversion_to_a_type_holding_a_converted_type_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Speaker>::new().build())
        .with_conversion::<Language, Codes>(language_to_codes, language_from_codes)
        .with_conversion::<Code, String>(code_to_text, code_from_text)
        .build();
}

#[test]
#[should_panic(
    expected = "`StorageSpec`: `Speaker.language` has type `Language`, which has a conversion of \
                its own, inside what `Language`'s conversion stores; a conversion must store a \
                type ithell converts itself"
)]
fn a_conversion_to_its_own_type_is_refused() {
    let _ = StorageSpec::new()
        .with_table(TableSpec::<Speaker>::new().build())
        .with_conversion::<Language, Language>(language_itself, language_from_itself)
        .build();
}

/// Outside a conversion's type, a type holding a converted type is stored
/// as usual: the refusal above is about conversions, not about `Codes`.
#[gtest]
fn a_converted_type_outside_a_conversions_type_is_stored_by_its_conversion() {
    let storage = StorageSpec::new()
        .with_conversion::<Code, String>(code_to_text, code_from_text)
        .build();
    expect_that!(
        storage.to_value(&Codes {
            codes: vec![Code("en".to_string())]
        }),
        ok(eq(&Value::Object(object! {
            codes: array!["en".to_string()],
        })))
    );
}
