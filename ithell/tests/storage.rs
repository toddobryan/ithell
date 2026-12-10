//! `Storage::to_value` and `Storage::from_value`, the walk between a model
//! and a SurrealDB `Value` (`ITHELL_PLAN.md` box 5, decisions T to AA in
//! `ITHELL_DECISIONS.md`).
//!
//! Written ahead of the walk, so these say what a dev should see. Where a
//! model can derive `SurrealValue` too, the walk is checked against what
//! that derive writes, which is what surreal-table stored (decision K, the
//! oracle); a difference is stated in the test that expects it. Models
//! holding a `Ref` or an `Email`, which are not `SurrealValue`s, are checked
//! against a `Value` written out by hand.
//!
//! The panics of `StorageSpec::build` are `storage_spec.rs`.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Debug;
use std::rc::Rc;
use std::sync::Arc;

use cet::{Email, Password, Ref};
use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use facet::Facet;
use googletest::prelude::*;
use ithell::{Storage, StorageSpec, TableSpec};
use surrealdb_types::{RecordId, SurrealValue, Value, array, object};

// ----- The oracle: models that derive both `Facet` and `SurrealValue` -------

#[derive(Facet, SurrealValue, Clone, Debug, PartialEq)]
struct Scalars {
    flag: bool,
    tiny: i8,
    small: i16,
    medium: i32,
    large: i64,
    pointer: isize,
    byte: u8,
    short: u16,
    unsigned: u32,
    long: u64,
    count: usize,
    single: f32,
    double: f64,
    text: String,
}

fn scalars() -> Scalars {
    Scalars {
        flag: true,
        tiny: -8,
        small: -16,
        medium: -32,
        large: i64::MIN,
        pointer: -1,
        byte: 8,
        short: 16,
        unsigned: 32,
        long: 64,
        count: 7,
        single: 1.5,
        double: 2.25,
        text: "hi".to_string(),
    }
}

/// Small enough to hash in one order whichever map or set is asked. No
/// field is named `map`: the `SurrealValue` derive uses that name itself.
#[derive(Facet, SurrealValue, Clone, Debug, PartialEq)]
struct Collections {
    list: Vec<String>,
    fixed: [u8; 3],
    ordered: BTreeSet<String>,
    hashed: HashSet<u32>,
    dict: BTreeMap<String, u32>,
    hash_map: HashMap<String, u32>,
    maybe: Option<String>,
    nothing: Option<String>,
}

fn collections() -> Collections {
    Collections {
        list: vec!["a".to_string(), "b".to_string()],
        fixed: [5, 6, 7],
        ordered: BTreeSet::from(["y".to_string(), "x".to_string()]),
        hashed: HashSet::from([8]),
        dict: BTreeMap::from([("k".to_string(), 9), ("j".to_string(), 10)]),
        hash_map: HashMap::from([("h".to_string(), 11)]),
        maybe: Some("m".to_string()),
        nothing: None,
    }
}

#[derive(Facet, SurrealValue, Clone, Debug, PartialEq)]
struct Wrappers {
    #[expect(clippy::box_collection, reason = "a `Box` is what is being tested")]
    boxed: Box<String>,
    shared: Arc<String>,
    counted: Rc<String>,
    borrowed: Cow<'static, str>,
}

/// apcsp's `Markdown`: stored as the text it holds.
#[derive(Facet, SurrealValue, Clone, Debug, PartialEq)]
struct Markdown(String);

#[derive(Facet, SurrealValue, Clone, Debug, PartialEq)]
struct Newtypes {
    markdown: Markdown,
}

#[derive(Facet, SurrealValue, Clone, Debug, PartialEq)]
struct Times {
    at: DateTime<Utc>,
    day: NaiveDate,
    time: NaiveTime,
    stamp: NaiveDateTime,
}

fn times() -> Times {
    let day = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
    let time = NaiveTime::from_hms_opt(9, 30, 0).unwrap();
    Times {
        at: DateTime::from_timestamp(1_800_000_000, 0).unwrap(),
        day,
        time,
        stamp: day.and_time(time),
    }
}

/// apcsp's `Magnet`: only unit variants and no attribute, so facet's name
/// for the variant is what is stored (finding 4). apcsp gets the same from
/// `SurrealValue` with `#[surreal(untagged)]`, which is the oracle's spelling
/// of it.
#[derive(Facet, SurrealValue, Clone, Debug, PartialEq)]
#[surreal(untagged)]
#[repr(u8)]
enum Magnet {
    Hsu,
    Jc,
}

/// No attribute: each variant is an object with its name as the one key.
#[derive(Facet, SurrealValue, Clone, Debug, PartialEq)]
#[repr(u8)]
enum External {
    Unit,
    New(String),
    Named { x: u32 },
}

#[derive(Facet, SurrealValue, Clone, Debug, PartialEq)]
#[facet(tag = "t", content = "c")]
#[surreal(tag = "t", content = "c")]
#[repr(u8)]
enum Adjacent {
    Unit,
    New(String),
    Named { x: u32 },
}

/// Untagged with only unit variants: as `Magnet`, each is its name. With
/// data, untagged is refused (`storage_spec.rs`).
#[derive(Facet, SurrealValue, Clone, Debug, PartialEq)]
#[facet(untagged)]
#[surreal(untagged)]
#[repr(u8)]
enum Untagged {
    Yes,
    No,
}

/// apcsp's `AssignmentLatePolicy`.
#[derive(Facet, SurrealValue, Clone, Debug, PartialEq)]
#[facet(tag = "type", rename_all = "snake_case")]
#[surreal(tag = "type", rename_all = "snake_case")]
#[repr(u8)]
enum Internal {
    DontAccept,
    AcceptWithPenalty { deduction_percent: f64 },
}

#[derive(Facet, SurrealValue, Clone, Debug, PartialEq)]
struct Enums {
    magnet: Magnet,
    external: External,
    adjacent: Adjacent,
    untagged: Untagged,
    internal: Internal,
}

#[derive(Facet, SurrealValue, Clone, Debug, PartialEq)]
struct Renamed {
    #[facet(rename = "label")]
    #[surreal(rename = "label")]
    title: String,
    r#type: String,
}

// ----- Models with a `Ref`, an `Email` or a registered type --------------

#[derive(Facet, Clone, Debug, PartialEq)]
struct Source {
    id: Ref<Source>,
    name: String,
}

/// Its table is named `class`, so a `Ref<Course>` is a `class:…` record.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Course {
    id: Ref<Course>,
    name: String,
}

/// What replaces `Either2<Ref<Course>, Ref<Source>>` (decision S): stored as
/// the bare record, and read back by its table.
#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Parent {
    Course(Ref<Course>),
    Source(Ref<Source>),
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Question {
    id: Ref<Question>,
    name: String,
    source: Ref<Source>,
    sources: Vec<Ref<Source>>,
    maybe: Option<Ref<Source>>,
    parent: Parent,
    author: Email,
}

fn question(id: &str) -> Question {
    Question {
        id: if id.is_empty() {
            Ref::default()
        } else {
            Ref::new(id)
        },
        name: "Loops".to_string(),
        source: Ref::new("s1"),
        sources: vec![Ref::new("s1"), Ref::new("s2")],
        maybe: None,
        parent: Parent::Course(Ref::new("c1")),
        author: "ada@example.org".parse().unwrap(),
    }
}

/// The `Value` `question(id)` is written as, without its `id`.
fn question_object() -> surrealdb_types::Object {
    object! {
        name: "Loops".to_string(),
        source: RecordId::new("source", "s1"),
        sources: array![RecordId::new("source", "s1"), RecordId::new("source", "s2")],
        maybe: Value::None,
        parent: RecordId::new("class", "c1"),
        author: "ada@example.org".to_string(),
    }
}

/// apcsp's `Language`, stored by its code, not as facet would write it
/// (finding 5), through a registered conversion to a `String`.
#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Language {
    English,
    Spanish,
    Unknown(String),
}

fn language_code(language: &Language) -> String {
    match language {
        Language::English => "en".to_string(),
        Language::Spanish => "es".to_string(),
        Language::Unknown(code) => code.clone(),
    }
}

/// A code is two or more lowercase letters.
fn language_from_code(code: String) -> Result<Language, String> {
    match code.as_str() {
        "en" => Ok(Language::English),
        "es" => Ok(Language::Spanish),
        _ if code.len() >= 2 && code.chars().all(|c| c.is_ascii_lowercase()) => {
            Ok(Language::Unknown(code))
        }
        _ => Err(format!("{code:?} is not a language code")),
    }
}

/// Two unnamed values, which the walk refuses (decision G), stored as a
/// struct with named fields through a conversion.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Pair(i32, i32);

#[derive(Facet, Clone, Debug, PartialEq)]
struct Point {
    x: i32,
    y: i32,
}

fn pair_to_point(pair: &Pair) -> Point {
    Point {
        x: pair.0,
        y: pair.1,
    }
}

#[expect(
    clippy::unnecessary_wraps,
    clippy::needless_pass_by_value,
    reason = "a conversion's read is given the stored value, and returns a `Result`"
)]
fn pair_from_point(point: Point) -> Result<Pair, String> {
    Ok(Pair(point.x, point.y))
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Person {
    language: Language,
    others: Vec<Language>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Segment {
    start: Pair,
    end: Option<Pair>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Inner {
    a: u32,
}

/// A schemaless table may hold fields its model does not have.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Loose {
    id: Ref<Loose>,
    inner: Inner,
}

fn storage() -> Storage {
    StorageSpec::new()
        .with_table(TableSpec::<Question>::new().build())
        .with_table(TableSpec::<Source>::new().build())
        .with_table(TableSpec::<Course>::new().with_name("class").build())
        .with_table(TableSpec::<Loose>::new().schemaless().build())
        .with_conversion::<Language, String>(language_code, language_from_code)
        .with_conversion::<Pair, Point>(pair_to_point, pair_from_point)
        .build()
}

/// The walk writes `model` as the oracle does, and reads the oracle's
/// `Value` back as `model`.
#[expect(clippy::needless_pass_by_value, reason = "reads better at the call")]
fn agrees_with_the_oracle<T>(model: T)
where
    T: Facet<'static> + SurrealValue + Clone + Debug + PartialEq,
{
    let storage = storage();
    let oracle = model.clone().into_value();
    expect_that!(storage.to_value(&model), ok(eq(&oracle)));
    expect_that!(storage.from_value::<T>(oracle), ok(eq(&model)));
}

// ----- What the oracle writes ----------------------------------------------

#[gtest]
fn scalars_are_written_as_the_oracle_writes_them() {
    agrees_with_the_oracle(scalars());
}

/// The oracle writes a `u64` that does not fit an `i64` as a decimal.
#[gtest]
fn a_u64_past_i64_is_written_as_the_oracle_writes_it() {
    agrees_with_the_oracle(Scalars {
        long: u64::MAX,
        count: usize::MAX,
        ..scalars()
    });
}

#[gtest]
fn collections_and_options_are_written_as_the_oracle_writes_them() {
    agrees_with_the_oracle(collections());
}

#[gtest]
fn pointers_are_written_as_what_they_hold() {
    agrees_with_the_oracle(Wrappers {
        boxed: Box::new("b".to_string()),
        shared: Arc::new("s".to_string()),
        counted: Rc::new("c".to_string()),
        borrowed: Cow::Borrowed("w"),
    });
}

/// A struct with one unnamed field. With two or more, or a tuple, it is
/// refused (`storage_spec.rs`).
#[gtest]
fn a_newtype_is_written_as_the_oracle_writes_it() {
    agrees_with_the_oracle(Newtypes {
        markdown: Markdown("**hi**".to_string()),
    });
}

/// A datetime must be a SurrealDB datetime, not text (decision J's finding
/// 5), and each of chrono's types its own SurrealDB type.
#[gtest]
fn chrono_types_are_written_as_the_oracle_writes_them() {
    agrees_with_the_oracle(times());
}

#[gtest]
fn a_unit_only_enum_is_written_as_its_variants_name() {
    let storage = storage();
    expect_that!(
        storage.to_value(&Magnet::Jc),
        ok(eq(&Value::String("Jc".to_string())))
    );
    agrees_with_the_oracle(Magnet::Hsu);
}

#[gtest]
fn every_enum_representation_is_written_as_the_oracle_writes_it() {
    let enums = [
        (External::Unit, Adjacent::Unit, Untagged::Yes),
        (
            External::New("n".to_string()),
            Adjacent::New("n".to_string()),
            Untagged::No,
        ),
        (
            External::Named { x: 1 },
            Adjacent::Named { x: 1 },
            Untagged::Yes,
        ),
    ];
    let internals = [
        Internal::DontAccept,
        Internal::AcceptWithPenalty {
            deduction_percent: 10.0,
        },
        Internal::DontAccept,
    ];
    for ((external, adjacent, untagged), internal) in enums.into_iter().zip(internals) {
        agrees_with_the_oracle(Enums {
            magnet: Magnet::Jc,
            external,
            adjacent,
            untagged,
            internal,
        });
    }
}

/// The names come from facet: `rename_all` on the variants, `rename` on a
/// field, and no `r#` on a raw identifier.
#[gtest]
fn facets_names_are_the_stored_names() {
    let storage = storage();
    let renamed = Renamed {
        title: "t".to_string(),
        r#type: "y".to_string(),
    };
    expect_that!(
        storage.to_value(&renamed),
        ok(eq(&Value::Object(object! {
            label: "t".to_string(),
            "type": "y".to_string(),
        })))
    );
    agrees_with_the_oracle(renamed);
    expect_that!(
        storage.to_value(&Internal::AcceptWithPenalty {
            deduction_percent: 5.0
        }),
        ok(eq(&Value::Object(object! {
            "type": "accept_with_penalty".to_string(),
            deduction_percent: 5.0,
        })))
    );
}

// ----- `Ref`, `Email` and the model's own id ---------------------------------

#[gtest]
fn a_saved_model_is_written_with_its_id() {
    let mut expected = question_object();
    expected.insert(
        "id".to_string(),
        Value::RecordId(RecordId::new("question", "q1")),
    );
    expect_that!(
        storage().to_value(&question("q1")),
        ok(eq(&Value::Object(expected)))
    );
}

/// Decision B: a new model's id has no key, and the database makes one.
#[gtest]
fn a_new_models_id_is_left_out() {
    expect_that!(
        storage().to_value(&question("")),
        ok(eq(&Value::Object(question_object())))
    );
}

#[gtest]
fn a_saved_model_is_read_back() {
    let storage = storage();
    let value = storage.to_value(&question("q1")).unwrap();
    expect_that!(
        storage.from_value::<Question>(value),
        ok(eq(&question("q1")))
    );
}

/// The table is the one `Course`'s declaration names, not `course`.
#[gtest]
fn a_ref_is_a_record_in_its_targets_declared_table() {
    expect_that!(
        storage().to_value(&Ref::<Course>::new("c1")),
        ok(eq(&Value::RecordId(RecordId::new("class", "c1"))))
    );
}

#[gtest]
fn an_enum_of_refs_is_read_back_by_the_records_table() {
    let storage = storage();
    let source = Value::RecordId(RecordId::new("source", "s9"));
    expect_that!(
        storage.from_value::<Parent>(source),
        ok(eq(&Parent::Source(Ref::new("s9"))))
    );
}

#[gtest]
fn an_empty_key_outside_the_models_id_is_refused() {
    let question = Question {
        source: Ref::default(),
        ..question("q1")
    };
    expect_that!(
        storage().to_value(&question),
        err(displays_as(eq(
            "`Question.source`: a `Ref<Source>` with no key; only a model's own id may have none, \
             before it is saved"
        )))
    );
}

#[gtest]
fn an_empty_key_in_a_list_is_refused_at_its_index() {
    let question = Question {
        sources: vec![Ref::new("s1"), Ref::default()],
        ..question("q1")
    };
    expect_that!(
        storage().to_value(&question),
        err(displays_as(eq(
            "`Question.sources[1]`: a `Ref<Source>` with no key; only a model's own id may have \
             none, before it is saved"
        )))
    );
}

/// Only a table model's own id may be empty, so a lone `Ref` may not.
#[gtest]
fn an_empty_ref_on_its_own_is_refused() {
    expect_that!(
        storage().to_value(&Ref::<Source>::default()),
        err(displays_as(eq(
            "`Ref<Source>`: a `Ref<Source>` with no key; only a model's own id may have none, \
             before it is saved"
        )))
    );
}

// ----- A registered conversion ---------------------------------------------

#[gtest]
fn a_registered_type_is_written_by_its_conversion_wherever_it_is() {
    let person = Person {
        language: Language::Spanish,
        others: vec![Language::English, Language::Unknown("haw".to_string())],
    };
    let storage = storage();
    let value = storage.to_value(&person).unwrap();
    expect_that!(
        value,
        eq(&Value::Object(object! {
            language: "es".to_string(),
            others: array!["en".to_string(), "haw".to_string()],
        }))
    );
    expect_that!(storage.from_value::<Person>(value), ok(eq(&person)));
}

#[gtest]
fn a_conversions_refusal_is_a_read_error_at_its_path() {
    let value = Value::Object(object! {
        language: "es".to_string(),
        others: array!["en".to_string(), "EN".to_string()],
    });
    expect_that!(
        storage().from_value::<Person>(value),
        err(displays_as(eq(
            r#"`Person.others[1]`: "EN" is not a language code"#
        )))
    );
}

/// The stored value is read as the conversion's type first, so a value of
/// the wrong kind gets the walk's own message, and the conversion never
/// sees it (decision AD).
#[gtest]
fn a_stored_value_of_the_wrong_kind_is_refused_before_the_conversion() {
    let value = Value::Object(object! {
        language: "es".to_string(),
        others: array!["en".to_string(), 3],
    });
    expect_that!(
        storage().from_value::<Person>(value),
        err(displays_as(eq(
            "`Person.others[1]`: expected a string, found a number"
        )))
    );
}

/// A conversion's type is stored as the walk stores that type: here a
/// struct, as an object.
#[gtest]
fn a_conversion_to_a_struct_is_written_as_the_struct() {
    let segment = Segment {
        start: Pair(1, 2),
        end: Some(Pair(3, 4)),
    };
    let storage = storage();
    let value = storage.to_value(&segment).unwrap();
    expect_that!(
        value,
        eq(&Value::Object(object! {
            start: object! { x: 1, y: 2 },
            end: object! { x: 3, y: 4 },
        }))
    );
    expect_that!(storage.from_value::<Segment>(value), ok(eq(&segment)));
}

/// A path goes on into the conversion's type, by its field names.
#[gtest]
fn a_problem_inside_a_conversions_type_is_at_its_path() {
    let value = Value::Object(object! {
        start: object! { x: 1 },
    });
    expect_that!(
        storage().from_value::<Segment>(value),
        err(displays_as(eq(
            "`Segment.start.y`: missing, and only an `Option` field or one with a `#[facet(default)]` may be"
        )))
    );
}

// ----- Reading is strict (decision Y) ------------------------------------

fn source_object() -> surrealdb_types::Object {
    object! {
        id: RecordId::new("source", "s1"),
        name: "AP Classroom".to_string(),
    }
}

#[gtest]
fn a_missing_field_is_refused_unless_it_is_an_option() {
    let mut value = source_object();
    value.remove("name");
    expect_that!(
        storage().from_value::<Source>(Value::Object(value)),
        err(displays_as(eq(
            "`Source.name`: missing, and only an `Option` field or one with a `#[facet(default)]` may be"
        )))
    );
}

#[gtest]
fn a_missing_option_reads_as_none() {
    let mut value = question_object();
    value.insert(
        "id".to_string(),
        Value::RecordId(RecordId::new("question", "q1")),
    );
    value.remove("maybe");
    expect_that!(
        storage().from_value::<Question>(Value::Object(value)),
        ok(eq(&question("q1")))
    );
}

#[gtest]
fn null_reads_as_none() {
    let mut value = question_object();
    value.insert(
        "id".to_string(),
        Value::RecordId(RecordId::new("question", "q1")),
    );
    value.insert("maybe".to_string(), Value::Null);
    expect_that!(
        storage().from_value::<Question>(Value::Object(value)),
        ok(eq(&question("q1")))
    );
}

#[gtest]
fn an_unknown_field_is_refused() {
    let mut value = source_object();
    value.insert("nmae".to_string(), Value::String("x".to_string()));
    expect_that!(
        storage().from_value::<Source>(Value::Object(value)),
        err(displays_as(eq(
            "`Source.nmae`: `Source` has no field `nmae`"
        )))
    );
}

#[gtest]
fn a_schemaless_table_may_hold_fields_its_model_does_not() {
    let value = Value::Object(object! {
        id: RecordId::new("loose", "l1"),
        inner: object! { a: 1 },
        extra: "kept by the database, not by the model".to_string(),
    });
    expect_that!(
        storage().from_value::<Loose>(value),
        ok(eq(&Loose {
            id: Ref::new("l1"),
            inner: Inner { a: 1 }
        }))
    );
}

/// Only the table's own fields: what is inside them is still the model's.
#[gtest]
fn a_schemaless_tables_nested_object_is_still_strict() {
    let value = Value::Object(object! {
        id: RecordId::new("loose", "l1"),
        inner: object! { a: 1, b: 2 },
    });
    expect_that!(
        storage().from_value::<Loose>(value),
        err(displays_as(eq("`Loose.inner.b`: `Inner` has no field `b`")))
    );
}

#[gtest]
fn a_value_of_the_wrong_kind_is_refused() {
    let mut value = source_object();
    value.insert("name".to_string(), Value::from_t(3));
    expect_that!(
        storage().from_value::<Source>(Value::Object(value)),
        err(displays_as(eq(
            "`Source.name`: expected a string, found a number"
        )))
    );
}

#[gtest]
fn a_wrong_kind_in_a_list_is_refused_at_its_index() {
    let Value::Object(mut whole) = collections().into_value() else {
        panic!("not an object")
    };
    whole.insert("list".to_string(), Value::Array(array!["a".to_string(), 2]));
    expect_that!(
        storage().from_value::<Collections>(Value::Object(whole)),
        err(displays_as(eq(
            "`Collections.list[1]`: expected a string, found a number"
        )))
    );
}

/// A map entry is `["key"]`, the key quoted as Rust would.
#[gtest]
fn a_wrong_kind_in_a_map_is_refused_at_its_key() {
    let Value::Object(mut whole) = collections().into_value() else {
        panic!("not an object")
    };
    whole.insert(
        "dict".to_string(),
        Value::Object(object! { k: "x".to_string() }),
    );
    expect_that!(
        storage().from_value::<Collections>(Value::Object(whole)),
        err(displays_as(eq(
            "`Collections.dict[\"k\"]`: expected a number, found a string"
        )))
    );
}

/// A variant is a `$` segment, as in formoxus's paths, named as the dev
/// wrote it in Rust, not as `rename_all` stores it.
#[gtest]
fn a_wrong_kind_inside_a_variant_is_refused_at_its_path() {
    let value = Value::Object(object! {
        "type": "accept_with_penalty".to_string(),
        deduction_percent: "ten".to_string(),
    });
    expect_that!(
        storage().from_value::<Internal>(value),
        err(displays_as(eq(
            "`Internal.$AcceptWithPenalty.deduction_percent`: expected a number, found a string"
        )))
    );
}

#[gtest]
fn a_number_too_big_for_its_field_is_refused() {
    let Value::Object(mut whole) = scalars().into_value() else {
        panic!("not an object")
    };
    whole.insert("byte".to_string(), Value::from_t(300));
    expect_that!(
        storage().from_value::<Scalars>(Value::Object(whole)),
        err(displays_as(eq(
            "`Scalars.byte`: 300 does not fit in a `u8`"
        )))
    );
}

#[gtest]
fn a_datetime_read_from_text_is_refused() {
    let Value::Object(mut whole) = times().into_value() else {
        panic!("not an object")
    };
    whole.insert(
        "at".to_string(),
        Value::String("2026-12-06T09:30:00Z".to_string()),
    );
    expect_that!(
        storage().from_value::<Times>(Value::Object(whole)),
        err(displays_as(eq(
            "`Times.at`: expected a datetime, found a string"
        )))
    );
}

#[gtest]
fn an_array_of_the_wrong_length_is_refused() {
    let Value::Object(mut whole) = collections().into_value() else {
        panic!("not an object")
    };
    whole.insert("fixed".to_string(), Value::Array(array![5, 6]));
    expect_that!(
        storage().from_value::<Collections>(Value::Object(whole)),
        err(displays_as(eq(
            "`Collections.fixed`: expected 3 items, found 2"
        )))
    );
}

#[gtest]
fn a_record_in_another_table_is_refused() {
    let mut value = question_object();
    value.insert(
        "id".to_string(),
        Value::RecordId(RecordId::new("question", "q1")),
    );
    value.insert(
        "source".to_string(),
        Value::RecordId(RecordId::new("class", "c1")),
    );
    expect_that!(
        storage().from_value::<Question>(Value::Object(value)),
        err(displays_as(eq(
            "`Question.source`: expected a record in `source`, found `class:c1`"
        )))
    );
}

/// `Ref`'s key is a `String`, and the database's random keys are strings.
#[gtest]
fn a_record_whose_key_is_not_text_is_refused() {
    expect_that!(
        storage().from_value::<Ref<Source>>(Value::RecordId(RecordId::new("source", 7))),
        err(displays_as(eq(
            "`Ref<Source>`: expected a record with a string key, found `source:7`"
        )))
    );
}

#[gtest]
fn a_record_in_no_table_of_an_enum_of_refs_is_refused() {
    expect_that!(
        storage().from_value::<Parent>(Value::RecordId(RecordId::new("department", "d1"))),
        err(displays_as(eq(
            "`Parent`: expected a record in `class` or `source`, found `department:d1`"
        )))
    );
}

#[gtest]
fn an_unknown_variant_name_is_refused() {
    expect_that!(
        storage().from_value::<Magnet>(Value::String("Xyz".to_string())),
        err(displays_as(eq(
            "`Magnet`: \"Xyz\" is not a variant of `Magnet`; its variants are `Hsu` and `Jc`"
        )))
    );
}

/// An externally tagged variant is an object whose one key is its name, so
/// two keys could be two variants.
#[gtest]
fn an_external_enums_object_needs_exactly_one_key() {
    let value = Value::Object(object! {
        New: "a".to_string(),
        Named: Value::Object(object! { x: 1 }),
    });
    expect_that!(
        storage().from_value::<External>(value),
        err(displays_as(eq(
            "`External`: expected an object with one key, the variant's name, found an object"
        )))
    );
}

#[gtest]
fn an_internally_tagged_enum_needs_its_tag() {
    let value = Value::Object(object! { deduction_percent: 5.0 });
    expect_that!(
        storage().from_value::<Internal>(value),
        err(displays_as(eq(
            "`Internal`: no `type`, which says which variant of `Internal` it is"
        )))
    );
}

#[gtest]
fn text_that_is_not_an_email_address_is_refused() {
    let mut value = question_object();
    value.insert(
        "id".to_string(),
        Value::RecordId(RecordId::new("question", "q1")),
    );
    value.insert("author".to_string(), Value::String("bogus".to_string()));
    expect_that!(
        storage().from_value::<Question>(Value::Object(value)),
        err(displays_as(eq(
            "`Question.author`: \"bogus\" is not an email address"
        )))
    );
}

// ----- A facet `default` fills in a missing field --------------------------

/// `rounds`' type's `Default` is 0; `bonus`'s expression is 3.
#[derive(Facet, Clone, Debug, PartialEq)]
struct FieldDefaults {
    name: String,
    #[facet(default)]
    rounds: u32,
    #[facet(default = 3)]
    bonus: u8,
}

/// Every field's type has a `Default` but `kind`'s. The struct's own
/// `Default` (which `#[facet(default)]` on it requires) gives `rounds` 5,
/// a value a missing field does NOT get: facet takes the field's TYPE's
/// `Default`. (`#[cet::serde]` refuses this hand-written `Default`, cet's
/// L; the read walk still has to handle a model without that macro.)
#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(default)]
struct StructDefault {
    rounds: u32,
    name: String,
    kind: Kind,
}

impl Default for StructDefault {
    fn default() -> Self {
        Self {
            rounds: 5,
            name: "five".to_string(),
            kind: Kind::Quiz,
        }
    }
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Kind {
    Quiz,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Solid {
    Square {
        side: u32,
        #[facet(default = 1)]
        depth: u32,
    },
}

#[gtest]
fn a_missing_field_with_a_default_gets_it() {
    let value = Value::Object(object! { name: "n".to_string() });
    expect_that!(
        storage().from_value::<FieldDefaults>(value),
        ok(eq(&FieldDefaults {
            name: "n".to_string(),
            rounds: 0,
            bonus: 3,
        }))
    );
}

/// NONE is how SurrealDB holds a field a row never had.
#[gtest]
fn a_field_with_a_default_stored_as_none_gets_it() {
    let value = Value::Object(object! {
        name: "n".to_string(),
        rounds: Value::None,
        bonus: Value::None,
    });
    expect_that!(
        storage().from_value::<FieldDefaults>(value),
        ok(eq(&FieldDefaults {
            name: "n".to_string(),
            rounds: 0,
            bonus: 3,
        }))
    );
}

#[gtest]
fn a_field_with_a_default_that_is_there_is_read() {
    let value = Value::Object(object! { name: "n".to_string(), rounds: 7, bonus: 9 });
    expect_that!(
        storage().from_value::<FieldDefaults>(value),
        ok(eq(&FieldDefaults {
            name: "n".to_string(),
            rounds: 7,
            bonus: 9,
        }))
    );
}

/// A default does not make a field take NULL, which is a value.
#[gtest]
fn a_field_with_a_default_refuses_null() {
    let value = Value::Object(object! { name: "n".to_string(), rounds: Value::Null });
    expect_that!(
        storage().from_value::<FieldDefaults>(value),
        err(displays_as(eq(
            "`FieldDefaults.rounds`: expected a number, found null"
        )))
    );
}

#[gtest]
fn a_structs_default_gives_each_missing_field_its_types_default() {
    let value = Value::Object(object! { kind: "Quiz".to_string() });
    expect_that!(
        storage().from_value::<StructDefault>(value),
        ok(eq(&StructDefault {
            rounds: 0,
            name: String::new(),
            kind: Kind::Quiz,
        }))
    );
}

#[gtest]
fn a_structs_default_leaves_a_field_whose_type_has_none_required() {
    let value = Value::Object(object! { rounds: 2 });
    expect_that!(
        storage().from_value::<StructDefault>(value),
        err(displays_as(eq(
            "`StructDefault.kind`: missing, and only an `Option` field or one with a \
             `#[facet(default)]` may be"
        )))
    );
}

#[gtest]
fn a_variants_field_with_a_default_gets_it() {
    let value = Value::Object(object! { Square: object! { side: 2 } });
    expect_that!(
        storage().from_value::<Solid>(value),
        ok(eq(&Solid::Square { side: 2, depth: 1 }))
    );
}

/// An enum's `#[facet(default)]` fills none of its variants' fields, as in
/// facet-json. (`#[cet::serde]` refuses it, cet's L.)
#[derive(Facet, Clone, Debug, PartialEq, Default)]
#[facet(default)]
#[repr(u8)]
enum Dot {
    #[default]
    Plain,
    Sized {
        side: u32,
    },
}

#[gtest]
fn an_enums_default_leaves_its_variants_fields_required() {
    let value = Value::Object(object! { Sized: object! {} });
    expect_that!(
        storage().from_value::<Dot>(value),
        err(displays_as(eq(
            "`Dot.$Sized.side`: missing, and only an `Option` field or one with a \
             `#[facet(default)]` may be"
        )))
    );
}

/// facet's own readers fill in a missing list; Ithell does not.
#[gtest]
fn a_missing_list_is_still_refused() {
    let mut value = collections().into_value();
    let Value::Object(object) = &mut value else {
        panic!("`Collections` is written as an object");
    };
    object.remove("list");
    expect_that!(
        storage().from_value::<Collections>(value),
        err(displays_as(eq(
            "`Collections.list`: missing, and only an `Option` field or one with a \
             `#[facet(default)]` may be"
        )))
    );
}

// ----- A type that is no table's model (decision U) -----------------------

#[derive(Facet, Clone, Debug, PartialEq)]
struct Wide {
    big: u128,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Lonely {
    id: Ref<Lonely>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Orphan {
    target: Ref<Lonely>,
}

#[derive(Facet, Clone, Debug)]
struct Login {
    password: Password,
}

/// `.build()` checks only the tables' models, so another type is checked
/// when it is converted.
#[gtest]
fn a_type_the_walk_cannot_convert_is_a_write_error() {
    expect_that!(
        storage().to_value(&Wide { big: 1 }),
        err(displays_as(eq(
            "`Wide.big` has type `u128`, which ithell cannot convert; register a conversion for \
             it with `with_conversion::<u128, …>(…)`"
        )))
    );
}

#[gtest]
fn a_type_the_walk_cannot_convert_is_a_read_error() {
    let value = Value::Object(object! { big: 1 });
    expect_that!(
        storage().from_value::<Wide>(value),
        err(displays_as(eq(
            "`Wide.big` has type `u128`, which ithell cannot convert; register a conversion for \
             it with `with_conversion::<u128, …>(…)`"
        )))
    );
}

#[gtest]
fn a_ref_to_a_model_with_no_table_is_a_write_error() {
    let orphan = Orphan {
        target: Ref::new("l1"),
    };
    expect_that!(
        storage().to_value(&orphan),
        err(displays_as(eq(
            "`Orphan.target` refers to `Lonely`, which has no table; add one with \
             `with_table(…)`"
        )))
    );
}

#[gtest]
fn a_password_is_never_written() {
    let login = Login {
        password: Password::new("correct horse".to_string()),
    };
    expect_that!(
        storage().to_value(&login),
        err(displays_as(eq(
            "`Login.password` has type `Password`, which is never stored; store a hash of it in a \
             `String` field, in a table of its own"
        )))
    );
}

/// So `?` carries them into any error type.
#[gtest]
fn both_errors_are_std_errors() {
    let write = storage().to_value(&Wide { big: 1 }).unwrap_err();
    let read = storage()
        .from_value::<Source>(Value::from_t(1))
        .unwrap_err();
    let errors: [&dyn std::error::Error; 2] = [&write, &read];
    expect_that!(errors.len(), eq(2));
}
