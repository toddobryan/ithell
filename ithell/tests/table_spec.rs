//! `TableSpec`, the declaration builder (`ITHELL_PLAN.md` box 4, decisions N to S
//! in `ITHELL_DECISIONS.md`): what it accepts, and every mistake it refuses,
//! with the message a dev reads.
//!
//! Written ahead of the builder, so these say what a dev should see. A
//! panic's text is checked whole (`should_panic`'s `expected` matches a
//! substring, and each one here is the entire message). That the panic
//! points at the dev's own line is `table_spec_caller.rs`.
//!
//! What a declaration then generates (`DEFINE TABLE`, `DEFINE FIELD`, the
//! `REFERENCE` every `Ref` gets) is box 6's, so these tests only build.

use std::collections::{BTreeSet, HashSet};

use cet::Ref;
use facet::Facet;
use googletest::prelude::*;
use ithell::{OnDelete, TableSpec};

// ----- Models ----------------------------------------------------------------

/// A stand-in for chrono's `DateTime<Utc>`, which apcsp's computed fields
/// are. `cet_storage::computed` needs a `Default` to stand in until the database
/// sets the value.
#[derive(Facet, Clone, Debug, Default, PartialEq)]
struct Timestamp(i64);

#[derive(Facet, Clone, Debug, PartialEq)]
struct Source {
    id: Ref<Source>,
    #[facet(cet_storage::unique)]
    name: String,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Course {
    id: Ref<Course>,
    name: String,
}

/// Stored as an object, which is why apcsp declares such a field
/// `type = "object", flexible`.
#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(tag = "type", rename_all = "snake_case")]
#[repr(u8)]
enum QuestionData {
    MultipleChoice { choices: Vec<String> },
    FreeResponse,
}

/// apcsp's `Question`, roughly: something of every kind a declaration
/// names.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Question {
    id: Ref<Question>,
    #[facet(cet_storage::unique)]
    slug: String,
    name: String,
    source: Ref<Source>,
    data: QuestionData,
    #[facet(cet_storage::readonly, cet_storage::computed)]
    created_at: Timestamp,
}

/// `Question`'s table with its one computed field given an expression, which
/// `.build()` needs, so a test can add the one call it is about.
fn question() -> TableSpec<Question> {
    TableSpec::new().with_computed("created_at", "time::now()")
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct QuestionNumber {
    id: Ref<QuestionNumber>,
    question: Ref<Question>,
    #[facet(cet::min = 1)]
    number: u32,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[allow(clippy::upper_case_acronyms)]
struct HTMLPage {
    id: Ref<HTMLPage>,
}

/// A field renamed through facet, and one written as a raw identifier.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Renamed {
    id: Ref<Renamed>,
    #[facet(rename = "label")]
    title: String,
    r#type: String,
}

/// What replaces `surrealdb_types::Either2<Ref<Course>, Ref<Source>>` on a
/// plain model (decision S).
#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Parent {
    Course(Ref<Course>),
    Source(Ref<Source>),
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum NotAllRefs {
    Course(Ref<Course>),
    Named(String),
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum WithUnit {
    Course(Ref<Course>),
    Nothing,
}

/// Every kind of field `on_delete` accepts (decision S), and some it does
/// not.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Links {
    id: Ref<Links>,
    one: Ref<Source>,
    maybe: Option<Ref<Source>>,
    many: Vec<Ref<Source>>,
    ordered: BTreeSet<Ref<Source>>,
    hashed: HashSet<Ref<Source>>,
    parent: Parent,
    text: String,
    maybe_text: Option<String>,
    texts: Vec<String>,
    mixed: NotAllRefs,
    with_unit: WithUnit,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct NoId {
    name: String,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct StringId {
    id: String,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct OtherId {
    id: Ref<Source>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct OptionalId {
    id: Option<Ref<OptionalId>>,
}

/// Not a struct with named fields, so nothing can be named in it.
#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Kind {
    Topic,
    Unit,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Pair(Ref<Pair>, String);

// ----- What builds -------------------------------------------------------

#[gtest]
fn a_table_is_named_for_its_model_in_snake_case() {
    expect_that!(
        TableSpec::<QuestionNumber>::new().build().name(),
        eq("question_number")
    );
}

/// surreal-table's rule (heck's `to_snake_case`), which decision K makes the
/// oracle: an acronym is one word.
#[gtest]
fn an_acronym_in_the_model_name_is_one_word() {
    expect_that!(TableSpec::<HTMLPage>::new().build().name(), eq("html_page"));
}

#[gtest]
fn with_name_replaces_the_table_name() {
    expect_that!(
        TableSpec::<QuestionNumber>::new()
            .with_name("numbering")
            .build()
            .name(),
        eq("numbering")
    );
}

#[gtest]
fn a_model_with_nothing_to_declare_builds() {
    expect_that!(TableSpec::<Source>::new().build().name(), eq("source"));
}

#[gtest]
fn every_setting_builds_on_a_model_that_allows_it() {
    let table = question()
        .schemaless()
        .with_type("data", "object")
        .with_flexible("data")
        .with_index("name")
        .with_assert("name", "$value != $this.slug")
        .with_on_delete("source", OnDelete::Reject)
        .build();
    expect_that!(table.name(), eq("question"));
}

/// The name a dev gives is the column's: the facet name, after a rename,
/// and without a raw identifier's `r#`.
#[gtest]
fn a_field_is_named_by_its_facet_name() {
    let table = TableSpec::<Renamed>::new()
        .with_index("label")
        .with_index("type")
        .build();
    expect_that!(table.name(), eq("renamed"));
}

#[gtest]
fn on_delete_takes_a_ref_and_what_holds_only_refs() {
    let table = TableSpec::<Links>::new()
        .with_on_delete("one", OnDelete::Reject)
        .with_on_delete("maybe", OnDelete::Unset)
        .with_on_delete("many", OnDelete::Cascade)
        .with_on_delete("ordered", OnDelete::Ignore)
        .with_on_delete("hashed", OnDelete::Then("THROW 'in use'".to_string()))
        .with_on_delete("parent", OnDelete::Reject)
        .build();
    expect_that!(table.name(), eq("links"));
}

// ----- The model and its id (`new`) ------------------------------------------

#[test]
#[should_panic(
    expected = "`TableSpec<Kind>`: a table's model must be a struct with named fields, and `Kind` is an enum"
)]
fn an_enum_is_refused_as_a_model() {
    let _ = TableSpec::<Kind>::new();
}

/// Its fields are named `0` and `1`, which no column should be.
#[test]
#[should_panic(
    expected = "`TableSpec<Pair>`: a table's model must be a struct with named fields, and `Pair` is a tuple struct"
)]
fn a_tuple_struct_is_refused_as_a_model() {
    let _ = TableSpec::<Pair>::new();
}

#[test]
#[should_panic(
    expected = "`TableSpec<NoId>`: a table's model needs `id: Ref<NoId>`, and `NoId` has no field `id`"
)]
fn a_model_with_no_id_is_refused() {
    let _ = TableSpec::<NoId>::new();
}

#[test]
#[should_panic(
    expected = "`TableSpec<StringId>`: a table's model needs `id: Ref<StringId>`, and `StringId`'s `id` has type `String`"
)]
fn an_id_that_is_not_a_ref_is_refused() {
    let _ = TableSpec::<StringId>::new();
}

#[test]
#[should_panic(
    expected = "`TableSpec<OtherId>`: a table's model needs `id: Ref<OtherId>`, and `OtherId`'s `id` has type `Ref<Source>`"
)]
fn an_id_that_refers_to_another_model_is_refused() {
    let _ = TableSpec::<OtherId>::new();
}

/// Decision B: never an `Option`, so a saved record always has its id.
#[test]
#[should_panic(
    expected = "`TableSpec<OptionalId>`: a table's model needs `id: Ref<OptionalId>`, and `OptionalId`'s `id` has type `Option<Ref<OptionalId>>`"
)]
fn an_optional_id_is_refused() {
    let _ = TableSpec::<OptionalId>::new();
}

// ----- Field names (every `with_*`) ------------------------------------------

#[test]
#[should_panic(
    expected = "`with_type(\"nmae\", …)`: `Question` has no field `nmae`; its fields are `id`, `slug`, `name`, `source`, `data` and `created_at`"
)]
fn with_type_refuses_a_misspelled_field() {
    let _ = question().with_type("nmae", "string");
}

#[test]
#[should_panic(
    expected = "`with_flexible(\"nmae\")`: `Question` has no field `nmae`; its fields are `id`, `slug`, `name`, `source`, `data` and `created_at`"
)]
fn with_flexible_refuses_a_misspelled_field() {
    let _ = question().with_flexible("nmae");
}

#[test]
#[should_panic(
    expected = "`with_computed(\"nmae\", …)`: `Question` has no field `nmae`; its fields are `id`, `slug`, `name`, `source`, `data` and `created_at`"
)]
fn with_computed_refuses_a_misspelled_field() {
    let _ = question().with_computed("nmae", "time::now()");
}

#[test]
#[should_panic(
    expected = "`with_assert(\"nmae\", …)`: `Question` has no field `nmae`; its fields are `id`, `slug`, `name`, `source`, `data` and `created_at`"
)]
fn with_assert_refuses_a_misspelled_field() {
    let _ = question().with_assert("nmae", "$value != ''");
}

#[test]
#[should_panic(
    expected = "`with_index(\"nmae\")`: `Question` has no field `nmae`; its fields are `id`, `slug`, `name`, `source`, `data` and `created_at`"
)]
fn with_index_refuses_a_misspelled_field() {
    let _ = question().with_index("nmae");
}

#[test]
#[should_panic(
    expected = "`with_on_delete(\"sorce\", …)`: `Question` has no field `sorce`; its fields are `id`, `slug`, `name`, `source`, `data` and `created_at`"
)]
fn with_on_delete_refuses_a_misspelled_field() {
    let _ = question().with_on_delete("sorce", OnDelete::Reject);
}

/// The Rust name of a renamed field is not the column's, so it is not a
/// field here; the list shows the name to use.
#[test]
#[should_panic(
    expected = "`with_index(\"title\")`: `Renamed` has no field `title`; its fields are `id`, `label` and `type`"
)]
fn a_renamed_field_is_not_found_by_its_rust_name() {
    let _ = TableSpec::<Renamed>::new().with_index("title");
}

#[test]
#[should_panic(
    expected = "`with_index(\"r#type\")`: `Renamed` has no field `r#type`; its fields are `id`, `label` and `type`"
)]
fn a_raw_identifier_is_named_without_its_prefix() {
    let _ = TableSpec::<Renamed>::new().with_index("r#type");
}

/// SurrealQL names a nested field with a dot (`DEFINE FIELD data.choices`),
/// so a dev may try it here (decision O).
#[test]
#[should_panic(
    expected = "`with_type(\"data.choices\", …)`: only a field of `Question` itself can be named, not one inside it"
)]
fn a_nested_field_cannot_be_named() {
    let _ = question().with_type("data.choices", "array<string>");
}

#[test]
#[should_panic(
    expected = "`with_index(\"id\")`: `id` is `Question`'s record id, and nothing is declared on it"
)]
fn nothing_is_declared_on_the_id() {
    let _ = question().with_index("id");
}

/// The id is a `Ref`, so without the check above `on_delete` would accept
/// it.
#[test]
#[should_panic(
    expected = "`with_on_delete(\"id\", …)`: `id` is `Question`'s record id, and nothing is declared on it"
)]
fn on_delete_is_not_declared_on_the_id() {
    let _ = question().with_on_delete("id", OnDelete::Cascade);
}

// ----- `on_delete` on what is not a `Ref` (decision S) -----------------------

#[test]
#[should_panic(
    expected = "`with_on_delete(\"text\", …)`: `Links`'s `text` has type `String`, but `on_delete` applies only to a `Ref`, an `Option`, `Vec` or set of one, or an enum whose every variant holds only a `Ref`"
)]
fn on_delete_refuses_text() {
    let _ = TableSpec::<Links>::new().with_on_delete("text", OnDelete::Reject);
}

#[test]
#[should_panic(
    expected = "`with_on_delete(\"maybe_text\", …)`: `Links`'s `maybe_text` has type `Option<String>`, but `on_delete` applies only to a `Ref`, an `Option`, `Vec` or set of one, or an enum whose every variant holds only a `Ref`"
)]
fn on_delete_refuses_an_option_of_text() {
    let _ = TableSpec::<Links>::new().with_on_delete("maybe_text", OnDelete::Reject);
}

#[test]
#[should_panic(
    expected = "`with_on_delete(\"texts\", …)`: `Links`'s `texts` has type `Vec<String>`, but `on_delete` applies only to a `Ref`, an `Option`, `Vec` or set of one, or an enum whose every variant holds only a `Ref`"
)]
fn on_delete_refuses_a_list_of_text() {
    let _ = TableSpec::<Links>::new().with_on_delete("texts", OnDelete::Reject);
}

/// An enum is refused by the variant that breaks the rule, so the dev
/// knows which one to change.
#[test]
#[should_panic(
    expected = "`with_on_delete(\"mixed\", …)`: `Links`'s `mixed` has type `NotAllRefs`, whose variant `Named` holds a `String`, but `on_delete` applies only to a `Ref`, an `Option`, `Vec` or set of one, or an enum whose every variant holds only a `Ref`"
)]
fn on_delete_refuses_an_enum_with_a_variant_that_is_not_a_ref() {
    let _ = TableSpec::<Links>::new().with_on_delete("mixed", OnDelete::Reject);
}

#[test]
#[should_panic(
    expected = "`with_on_delete(\"with_unit\", …)`: `Links`'s `with_unit` has type `WithUnit`, whose variant `Nothing` holds nothing, but `on_delete` applies only to a `Ref`, an `Option`, `Vec` or set of one, or an enum whose every variant holds only a `Ref`"
)]
fn on_delete_refuses_an_enum_with_a_unit_variant() {
    let _ = TableSpec::<Links>::new().with_on_delete("with_unit", OnDelete::Reject);
}

// ----- `computed` (cet-storage's flag, the declaration's expression) ---------

/// Decision H's first trap: a field the database sets, such as apcsp's
/// `time::now()` ones, is `computed` in cet-storage's terms, and has to say
/// so on the model.
#[test]
#[should_panic(
    expected = "`with_computed(\"name\", …)`: `Question`'s `name` is not `cet_storage::computed`. A field the database sets must say so on the model: add `#[facet(cet_storage::computed)]` to it"
)]
fn an_expression_on_a_field_that_is_not_computed_is_refused() {
    let _ = question().with_computed("name", "string::lowercase($this.slug)");
}

/// Only `.build()` can tell: the expression may come in any later call.
#[test]
#[should_panic(
    expected = "`TableSpec<Question>`: `created_at` is `cet_storage::computed`, so the database sets it, but no expression says how; add `with_computed(\"created_at\", …)`"
)]
fn a_computed_field_with_no_expression_is_refused_at_build() {
    let _ = TableSpec::<Question>::new().build();
}

// ----- `index` and `flexible` --------------------------------------------

/// surreal-table refused `index` and `unique` on one field too.
#[test]
#[should_panic(
    expected = "`with_index(\"slug\")`: `Question`'s `slug` is `cet_storage::unique`, which indexes it already"
)]
fn an_index_on_a_unique_field_is_refused() {
    let _ = question().with_index("slug");
}

/// SurrealDB's `FLEXIBLE` applies only to an `object`, and the type a field
/// would get from its Rust type is box 6's, so the type has to be declared.
#[test]
#[should_panic(
    expected = "`TableSpec<Question>`: `with_flexible(\"data\")` needs `with_type(\"data\", \"object\")`, since only an object can be flexible"
)]
fn flexible_with_no_declared_type_is_refused_at_build() {
    let _ = question().with_flexible("data").build();
}

#[test]
#[should_panic(
    expected = "`TableSpec<Question>`: `with_flexible(\"data\")` needs `with_type(\"data\", \"object\")`, since only an object can be flexible"
)]
fn flexible_with_another_type_is_refused_at_build() {
    let _ = question()
        .with_type("data", "string")
        .with_flexible("data")
        .build();
}

/// The order of the calls does not matter.
#[gtest]
fn flexible_may_come_before_its_type() {
    let table = question()
        .with_flexible("data")
        .with_type("data", "object")
        .build();
    expect_that!(table.name(), eq("question"));
}

// ----- Keys on the model that cannot all hold ----------------------------

#[derive(Facet, Clone, Debug, PartialEq)]
struct Crossed {
    id: Ref<Crossed>,
    #[facet(cet::min = 9, cet::max = 1)]
    seats: u8,
}

#[expect(
    clippy::duplicated_attributes,
    reason = "a key written twice is what `TableSpec` must refuse"
)]
#[derive(Facet, Clone, Debug, PartialEq)]
struct Repeated {
    id: Ref<Repeated>,
    #[facet(cet_storage::unique, cet_storage::unique)]
    slug: String,
}

/// `TableSpec` reads every field's `cet` keys, and passes on `cet`'s reason.
#[test]
#[should_panic(
    expected = "`TableSpec<Crossed>`: `seats`: `cet::min = 9` is above `cet::max = 1`, so no value can satisfy both"
)]
fn cet_keys_that_cannot_all_hold_are_refused() {
    let _ = TableSpec::<Crossed>::new();
}

/// And its `cet_storage` keys, with `cet-storage`'s reason.
#[test]
#[should_panic(expected = "`TableSpec<Repeated>`: `slug`: `cet_storage::unique` is written twice")]
fn a_storage_key_written_twice_is_refused() {
    let _ = TableSpec::<Repeated>::new();
}

// ----- Saying a thing twice ----------------------------------------------

#[test]
#[should_panic(expected = "`with_type(\"data\", …)` is written twice")]
fn with_type_twice_is_refused() {
    let _ = question()
        .with_type("data", "object")
        .with_type("data", "any");
}

#[test]
#[should_panic(expected = "`with_flexible(\"data\")` is written twice")]
fn with_flexible_twice_is_refused() {
    let _ = question().with_flexible("data").with_flexible("data");
}

#[test]
#[should_panic(expected = "`with_computed(\"created_at\", …)` is written twice")]
fn with_computed_twice_is_refused() {
    let _ = question().with_computed("created_at", "time::now()");
}

#[test]
#[should_panic(expected = "`with_assert(\"name\", …)` is written twice")]
fn with_assert_twice_is_refused() {
    let _ = question()
        .with_assert("name", "$value != ''")
        .with_assert("name", "$value != 'x'");
}

#[test]
#[should_panic(expected = "`with_index(\"name\")` is written twice")]
fn with_index_twice_is_refused() {
    let _ = question().with_index("name").with_index("name");
}

#[test]
#[should_panic(expected = "`with_on_delete(\"source\", …)` is written twice")]
fn with_on_delete_twice_is_refused() {
    let _ = question()
        .with_on_delete("source", OnDelete::Reject)
        .with_on_delete("source", OnDelete::Cascade);
}

#[test]
/// The message shows the second call, the one refused.
#[should_panic(expected = "`with_name(\"b\")` is written twice")]
fn with_name_twice_is_refused() {
    let _ = question().with_name("a").with_name("b");
}

#[test]
#[should_panic(expected = "`schemaless()` is written twice")]
fn schemaless_twice_is_refused() {
    let _ = question().schemaless().schemaless();
}
