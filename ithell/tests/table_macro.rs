//! `tables!` and `storage!` (`ITHELL_PLAN.md` box 7, decisions AJ to AQ in
//! `ITHELL_DECISIONS.md`, and BA for their names and several tables a call): what they declare, at run time. Their compile
//! errors are `compile_fail.rs`'s goldens.
//!
//! Written ahead of the macros. A `tables!` stands for builder calls (AJ),
//! so most tests here declare a table both ways and compare the schemas
//! the two give: that is the whole of what a key means.

use std::collections::HashMap;
use std::panic;

use cet::Ref;
use facet::Facet;
use googletest::prelude::*;
use ithell::{HasTable, OnDelete, StorageSpec, Table, TableSpec, storage, tables};
use surrealdb_types::Value;

// ----- Models ----------------------------------------------------------------

/// A stand-in for chrono's `DateTime<Utc>`; `cet_storage::computed` needs a
/// `Default` to stand in until the database sets the value.
#[derive(Facet, Clone, Debug, Default, PartialEq)]
struct Timestamp(i64);

/// Nothing to declare.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Plain {
    id: Ref<Plain>,
    name: String,
}

/// Every key but `on_delete`, which needs a `Ref`.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Keyed {
    id: Ref<Keyed>,
    data: HashMap<String, String>,
    #[facet(cet_storage::computed)]
    stamp: Timestamp,
    start: u32,
    end: u32,
    number: u32,
}

/// Every `on_delete` choice, one field each.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Linked {
    id: Ref<Linked>,
    a: Ref<Plain>,
    b: Option<Ref<Plain>>,
    c: Vec<Ref<Plain>>,
    d: Ref<Plain>,
    e: Ref<Plain>,
}

/// A field named with a raw identifier, and one renamed (AK).
#[derive(Facet, Clone, Debug, PartialEq)]
struct Edge {
    id: Ref<Edge>,
    r#in: String,
    #[facet(rename = "label")]
    title: String,
}

/// A generic model, written with its arguments.
#[derive(Facet)]
struct Page<T> {
    id: Ref<Page<T>>,
    body: T,
}

/// Stored as a `Point`, by a conversion `storage!` holds (AQ).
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
    reason = "a conversion's read takes its `R` and gives a `Result`"
)]
fn point_to_pair(point: Point) -> Result<Pair, String> {
    Ok(Pair(point.x, point.y))
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Segment {
    id: Ref<Segment>,
    start: Pair,
}

// ----- The declarations --------------------------------------------------------

storage! {
    /// The tables these tests declare.
    #[derive(Debug)]
    pub struct Tests;
    Pair => Point { write: pair_to_point, read: point_to_pair },
}

tables! {
    in Tests;
    Plain,
    Keyed {
        name: "keyed_elsewhere",
        schemaless,
        data => { type: "object", flexible },
        stamp => { computed: "time::now()" },
        end => { assert: "$value >= $this.start" },
        number => { index },
    },
    Linked {
        a => { on_delete: reject },
        b => { on_delete: cascade },
        c => { on_delete: ignore },
        d => { on_delete: unset },
        e => { on_delete: then("UPDATE $this SET name = 'gone'") },
    },
    Edge {
        r#in => { index },
        title => { index },
    },
}

// A second call for the same set, without a trailing comma: a module may
// have as many as it likes (BA).
tables! { in Tests; Page<String>, Segment }

/// A second set in the same binary, which `Tests`' must not include (AO).
/// Its two tables refer to a model with no table, so building it panics,
/// naming whichever table it checks first.
mod broken {
    use cet::Ref;
    use facet::Facet;
    use ithell::{storage, tables};

    #[derive(Facet, Clone, Debug, PartialEq)]
    pub(crate) struct Orphan {
        id: Ref<Orphan>,
    }

    #[derive(Facet, Clone, Debug, PartialEq)]
    pub(crate) struct Bbb {
        id: Ref<Bbb>,
        orphan: Ref<Orphan>,
    }

    #[derive(Facet, Clone, Debug, PartialEq)]
    pub(crate) struct Aaa {
        id: Ref<Aaa>,
        orphan: Ref<Orphan>,
    }

    storage! {
        /// Two tables that cannot be stored.
        #[derive(Debug)]
        pub(crate) struct Broken;
    }

    // In the reverse of their names' order, so the order they are added in
    // is not the order they were written in.
    tables! { in Broken; Bbb, Aaa }
}

// ----- Helpers ---------------------------------------------------------------

/// The schema of a `Storage` holding `tables`.
fn schema(tables: StorageSpec) -> String {
    tables.build().schema()
}

/// The schema of `table` alone, or with `Plain`'s, which `Linked` refers to.
fn schema_of<M>(table: Table<M>) -> String {
    schema(StorageSpec::new().with_table(table))
}

fn schema_with_plain<M>(table: Table<M>) -> String {
    schema(
        StorageSpec::new()
            .with_table(TableSpec::<Plain>::new().build())
            .with_table(table),
    )
}

/// A helper generic over the tables of one set, as apcsp's are (AN).
fn name_of<T: HasTable<Tests>>() -> &'static str {
    T::table().name()
}

/// The panic `f` raises, as text.
fn panic_message(f: impl FnOnce() + panic::UnwindSafe) -> String {
    let payload = panic::catch_unwind(f).expect_err("it panics");
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
        .unwrap_or_default()
}

// ----- What a key stands for (AJ) -------------------------------------------------

#[gtest]
fn a_table_with_nothing_declared_is_the_builders_with_nothing_called() {
    expect_that!(
        schema_of(Plain::table().clone()),
        eq(&schema_of(TableSpec::<Plain>::new().build()))
    );
}

#[gtest]
fn each_key_is_its_builder_call() {
    let built = TableSpec::<Keyed>::new()
        .with_name("keyed_elsewhere")
        .schemaless()
        .with_type("data", "object")
        .with_flexible("data")
        .with_computed("stamp", "time::now()")
        .with_assert("end", "$value >= $this.start")
        .with_index("number")
        .build();
    expect_that!(schema_of(Keyed::table().clone()), eq(&schema_of(built)));
}

#[gtest]
fn each_on_delete_choice_is_its_builder_call() {
    let built = TableSpec::<Linked>::new()
        .with_on_delete("a", OnDelete::Reject)
        .with_on_delete("b", OnDelete::Cascade)
        .with_on_delete("c", OnDelete::Ignore)
        .with_on_delete("d", OnDelete::Unset)
        .with_on_delete(
            "e",
            OnDelete::Then("UPDATE $this SET name = 'gone'".to_string()),
        )
        .build();
    expect_that!(
        schema_with_plain(Linked::table().clone()),
        eq(&schema_with_plain(built))
    );
}

/// `tables!` names a field as Rust does, and the builder by its facet name.
#[gtest]
fn a_field_is_named_as_rust_names_it() {
    let built = TableSpec::<Edge>::new()
        .with_index("in")
        .with_index("label")
        .build();
    expect_that!(schema_of(Edge::table().clone()), eq(&schema_of(built)));
}

#[gtest]
fn a_generic_model_is_written_with_its_arguments() {
    expect_that!(
        schema_of(<Page<String>>::table().clone()),
        eq(&schema_of(TableSpec::<Page<String>>::new().build()))
    );
}

// ----- `HasTable` (AN) --------------------------------------------------------

#[gtest]
fn a_model_gives_its_table() {
    expect_that!(Plain::table().name(), eq("plain"));
    expect_that!(Keyed::table().name(), eq("keyed_elsewhere"));
}

#[gtest]
fn a_helper_generic_over_a_sets_tables_gives_each_ones() {
    expect_that!(name_of::<Plain>(), eq("plain"));
    expect_that!(name_of::<Edge>(), eq("edge"));
}

#[gtest]
fn a_model_gives_its_table_name_owned() {
    expect_that!(Plain::table_name(), eq("plain"));
    expect_that!(Keyed::table_name(), eq("keyed_elsewhere"));
    expect_that!(Edge::table_name(), eq("edge"));
}

#[gtest]
fn a_table_is_built_once() {
    expect_that!(std::ptr::eq(Plain::table(), Plain::table()), eq(true));
}

// ----- `with_linked_tables` (AO, AQ) ---------------------------------------------

/// Every table of the set, and no other set's.
#[gtest]
fn the_linked_tables_are_the_sets() {
    let linked = schema(StorageSpec::new().with_linked_tables::<Tests>());
    let built = schema(
        StorageSpec::new()
            .with_table(Plain::table().clone())
            .with_table(Keyed::table().clone())
            .with_table(Linked::table().clone())
            .with_table(Edge::table().clone())
            .with_table(<Page<String>>::table().clone())
            .with_table(Segment::table().clone())
            .with_conversion::<Pair, Point>(pair_to_point, point_to_pair),
    );
    expect_that!(linked, eq(&built));
    expect_that!(linked, not(contains_substring("-- aaa")));
}

/// Sorted by table name, so the first problem `.build()` reports is the
/// same every run, whatever order the linker gave.
#[gtest]
fn the_linked_tables_are_checked_in_their_names_order() {
    let message = panic_message(|| {
        drop(
            StorageSpec::new()
                .with_linked_tables::<broken::Broken>()
                .build(),
        );
    });
    expect_that!(message, starts_with("`StorageSpec`: `Aaa.orphan`"));
}

#[gtest]
fn a_sets_conversions_come_with_its_tables() {
    let storage = StorageSpec::new().with_linked_tables::<Tests>().build();
    let value = storage
        .to_value(&Pair(1, 2))
        .expect("a `Pair` is stored as a `Point`");
    expect_that!(
        value,
        eq(&Value::Object(
            surrealdb_types::object! { x: 1i64, y: 2i64 }
        ))
    );
}
