//! `relation!` (`ITHELL_PLAN.md` box 8, decisions AR to AW in
//! `ITHELL_DECISIONS.md`): what it declares, at run time. Its compile
//! errors are `compile_fail.rs`'s goldens.
//!
//! Written ahead of the macro. A `relation!` stands for builder calls, as a
//! `table!` does, so most tests declare an edge both ways and compare the
//! schemas the two give.

use std::panic;

use cet::Ref;
use facet::Facet;
use googletest::prelude::*;
use ithell::{HasTable, StorageSpec, TableSpec, relation, table, tables};

// ----- Models ----------------------------------------------------------------

#[derive(Facet, Clone, Debug, PartialEq)]
struct Teacher {
    id: Ref<Teacher>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Section {
    id: Ref<Section>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Student {
    id: Ref<Student>,
}

/// Ends renamed `in` and `out`, as apcsp's are, so each is named in
/// `relation!` by its Rust name.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Teaches {
    id: Ref<Teaches>,
    since: Option<u32>,
    #[facet(rename = "in")]
    teacher: Ref<Teacher>,
    #[facet(rename = "out")]
    section: Ref<Section>,
}

/// Ends written as raw identifiers.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Mentors {
    id: Ref<Mentors>,
    r#in: Ref<Teacher>,
    out: Ref<Student>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Assignee {
    Section(Ref<Section>),
    Student(Ref<Student>),
}

/// A union end (AS).
#[derive(Facet, Clone, Debug, PartialEq)]
struct Assigned {
    id: Ref<Assigned>,
    #[facet(rename = "in")]
    teacher: Ref<Teacher>,
    #[facet(rename = "out")]
    assignee: Assignee,
}

// ----- The declarations --------------------------------------------------------

tables! {
    /// The tables these tests declare.
    #[derive(Debug)]
    pub struct Tests;
}

use Tests as IthellTables;

table! { Teacher }
table! { Section }
table! { Student }

relation! {
    Teaches {
        in: Teacher,
        out: Section,
        enforced,
        teacher => { index, assert: "$value != NONE" },
        section => { index },
        since => { assert: "$value > 1900" },
    }
}

relation! {
    Mentors {
        name: "mentoring",
        in: Teacher,
        out: Student,
        r#in => { index },
    }
}

// The union written in another order than the enum's variants: compared
// as sets.
relation! {
    Assigned {
        in: Teacher,
        out: Student | Section,
        enforced,
    }
}

/// Edges whose ends are not what their keys say. A field's type is behind
/// a function pointer, which a `const` cannot call, so `relation!` can only
/// check these when the table is built (AS). They are in a set of their
/// own, which no test links, so each panics only when a test builds it.
mod mismatched {
    use cet::Ref;
    use facet::Facet;
    use ithell::{relation, table, tables};

    use super::{Section, Student, Teacher};

    #[derive(Facet)]
    pub(crate) struct Page<T> {
        id: Ref<Page<T>>,
        body: T,
    }

    #[derive(Facet, Clone, Debug, PartialEq)]
    #[repr(u8)]
    pub(crate) enum Assignee {
        Section(Ref<Section>),
        Student(Ref<Student>),
    }

    #[derive(Facet, Clone, Debug, PartialEq)]
    pub(crate) struct WrongModel {
        id: Ref<WrongModel>,
        r#in: Ref<Student>,
        out: Ref<Section>,
    }

    #[derive(Facet, Clone, Debug, PartialEq)]
    pub(crate) struct WrongUnion {
        id: Ref<WrongUnion>,
        r#in: Ref<Teacher>,
        out: Assignee,
    }

    #[derive(Facet)]
    pub(crate) struct WrongArguments {
        id: Ref<WrongArguments>,
        r#in: Ref<Page<u8>>,
        out: Ref<Teacher>,
    }

    #[derive(Facet, Clone, Debug, PartialEq)]
    pub(crate) struct OptionalEnd {
        id: Ref<OptionalEnd>,
        r#in: Option<Ref<Teacher>>,
        out: Ref<Section>,
    }

    tables! {
        #[derive(Debug)]
        pub(crate) struct Mismatched;
    }
    use Mismatched as IthellTables;

    table! { Page<String> }

    relation! {
        WrongModel {
            in: Teacher,
            out: Section,
        }
    }

    relation! {
        WrongUnion {
            in: Teacher,
            out: Teacher | Section,
        }
    }

    relation! {
        WrongArguments {
            in: Page<String>,
            out: Teacher,
        }
    }

    relation! {
        OptionalEnd {
            in: Teacher,
            out: Section,
        }
    }
}

// ----- Helpers ---------------------------------------------------------------

fn schema(tables: StorageSpec) -> String {
    tables.build().schema()
}

/// The ends' tables, with the edge `table` adds.
fn with_ends(table: StorageSpec) -> String {
    schema(
        table
            .with_table(Teacher::table().clone())
            .with_table(Section::table().clone())
            .with_table(Student::table().clone()),
    )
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

// ----- What a key stands for (AR, AU) ---------------------------------------------

/// An end is named by its Rust name, and reaches the builder as `in` or
/// `out`.
#[gtest]
fn each_relation_key_is_its_builder_call() {
    let built = TableSpec::<Teaches>::new()
        .relation()
        .enforced()
        .with_index("in")
        .with_assert("in", "$value != NONE")
        .with_index("out")
        .with_assert("since", "$value > 1900")
        .build();
    expect_that!(
        with_ends(StorageSpec::new().with_table(Teaches::table().clone())),
        eq(&with_ends(StorageSpec::new().with_table(built)))
    );
}

/// `table!`'s keys for the whole table work here too, and an end written
/// `r#in` is named so.
#[gtest]
fn a_tables_keys_and_a_raw_end_work_too() {
    let built = TableSpec::<Mentors>::new()
        .with_name("mentoring")
        .relation()
        .with_index("in")
        .build();
    expect_that!(
        with_ends(StorageSpec::new().with_table(Mentors::table().clone())),
        eq(&with_ends(StorageSpec::new().with_table(built)))
    );
    expect_that!(Mentors::table().name(), eq("mentoring"));
}

#[gtest]
fn a_union_end_may_be_written_in_any_order() {
    let built = TableSpec::<Assigned>::new().relation().enforced().build();
    expect_that!(
        with_ends(StorageSpec::new().with_table(Assigned::table().clone())),
        eq(&with_ends(StorageSpec::new().with_table(built)))
    );
}

// ----- Registration (AT) ----------------------------------------------------

/// Relations and tables are gathered together.
#[gtest]
fn relations_are_linked_with_the_tables() {
    let linked = schema(StorageSpec::new().with_linked_tables::<Tests>());
    let built = with_ends(
        StorageSpec::new()
            .with_table(Teaches::table().clone())
            .with_table(Mentors::table().clone())
            .with_table(Assigned::table().clone()),
    );
    expect_that!(linked, eq(&built));
}

#[gtest]
fn a_helper_generic_over_a_sets_tables_takes_a_relation() {
    fn name_of<T: HasTable<Tests>>() -> &'static str {
        T::table().name()
    }
    expect_that!(name_of::<Teaches>(), eq("teaches"));
}

// ----- What only startup can check (AS) -------------------------------------

/// The table built for `M` in the set `Mismatched`, which panics; its
/// message.
fn built_panics<M: HasTable<mismatched::Mismatched>>() -> String {
    panic_message(|| {
        let _ = M::table();
    })
}

#[gtest]
fn an_end_referring_to_another_model_panics_when_built() {
    expect_that!(
        built_panics::<mismatched::WrongModel>(),
        eq("`WrongModel`'s `in` refers to `Student`, but `relation!` says `in: Teacher`")
    );
}

#[gtest]
fn a_union_naming_other_models_panics_when_built() {
    expect_that!(
        built_panics::<mismatched::WrongUnion>(),
        eq(
            "`WrongUnion`'s `out` refers to `Section` or `Student`, but `relation!` says \
            `out: Teacher | Section`"
        )
    );
}

/// Told apart by `Shape.id`, which tells `Page<u8>` from `Page<String>`.
#[gtest]
fn an_end_of_the_same_generic_type_with_other_arguments_panics_when_built() {
    expect_that!(
        built_panics::<mismatched::WrongArguments>(),
        eq(
            "`WrongArguments`'s `in` refers to `Page<u8>`, but `relation!` says \
            `in: Page<String>`"
        )
    );
}

/// The builder's own refusal, which the startup check leaves to it.
#[gtest]
fn an_optional_end_panics_when_built() {
    expect_that!(
        built_panics::<mismatched::OptionalEnd>(),
        eq(
            "`TableSpec<OptionalEnd>`: `OptionalEnd`'s `in` has type `Option<Ref<Teacher>>`, \
            but an end of an edge is a `Ref`, or an enum whose every variant holds one, since \
            an edge has exactly one record at each end"
        )
    );
}
