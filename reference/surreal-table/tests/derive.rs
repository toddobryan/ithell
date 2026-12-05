//! End-to-end tests for `#[derive(SurrealTable)]`.
//!
//! These live in `tests/` (a separate crate) on purpose: the derive expands to
//! `impl ::surreal_table::SurrealTable`, and a crate can't refer to itself by
//! name — so an inner `#[cfg(test)] mod` would fail to resolve that path. Here
//! we exercise the derive exactly as a real consumer would.
//!
//! Run with:  cargo test -p surreal-table --features derive
//!
//! The fixtures below are deliberately a small representative set (not a copy of
//! the app's `models`), chosen to span the derive's input space:
//!   - `Department`  — the minimal case: id + one field
//!   - `Question`    — record link, Vec, Option (kind mapping), `unique`/`index`
//!   - `Credentials` — DB-set fields (`value` / `readonly`)

use googletest::{
    expect_that, gtest,
    matchers::{contains_substring, eq, none, some},
};
use surreal_table::{OnDelete, Ref, SurrealTable};
use surrealdb_types::{RecordId, RecordIdKey, SurrealValue};

// --- fixtures ---------------------------------------------------------------

/// Minimal: struct name should snake_case into the table name.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(schema_mode(schemafull))]
struct Department {
    id: RecordId,
    #[surreal_table(unique)]
    name: String,
}

/// Link + collection + optional field, plus index/unique flags.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(schema_mode(schemafull))]
struct Question {
    id: RecordId,
    #[surreal_table(unique)]
    name: String,
    /// A record link — should map to a `record` kind, not an object.
    #[surreal_table(index)]
    source: RecordId,
    tags: Vec<String>,
    /// Exercises `as_type`'s `Either([None, x]) -> option<x>` branch.
    note: Option<String>,
}

/// DB-set fields: the DB supplies these, so they should be marked accordingly.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(schema_mode(schemafull))]
struct Credentials {
    id: RecordId,
    #[surreal_table(unique)]
    username: String,
    #[surreal_table(readonly)]
    last_changed: String,
}

/// A `Ref<T>` field, the typed counterpart to `Question::source` above: same
/// link, but the target table is part of the Rust type.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(schema_mode(schemafull))]
struct Enrollment {
    id: RecordId,
    student: Ref<Department>,
    /// A link may be absent — `Option<Ref<T>>` should still name the table.
    advisor: Option<Ref<Department>>,
}

/// `reference` in each spelling the attribute accepts, `on_delete` or not.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(schema_mode(schemafull))]
struct Linked {
    id: RecordId,
    #[surreal_table(reference)]
    bare: Ref<Department>,
    #[surreal_table(reference())]
    empty: Ref<Department>,
    #[surreal_table(reference(on_delete = "reject"))]
    rejected: Ref<Department>,
    #[surreal_table(reference(on_delete = "cascade"))]
    cascaded: Ref<Department>,
}

// --- table() / table_name() / id() ------------------------------------------

#[test]
fn table_name_is_snake_cased_struct_ident() {
    assert_eq!(Department::table_name(), "department");
    assert_eq!(Question::table_name(), "question");
    // Multi-word idents are the real test of the snake_case step.
    assert_eq!(Credentials::table_name(), "credentials");
}

#[test]
fn table_matches_table_name() {
    assert_eq!(Department::table().to_string(), Department::table_name());
}

#[test]
fn id_returns_the_records_own_id() {
    let id = RecordId::new("department", "math");
    let dept = Department {
        id: id.clone(),
        name: "Mathematics".to_string(),
    };
    assert_eq!(dept.id(), id);
}

// --- field_infos() ----------------------------------------------------------

#[test]
fn field_infos_lists_every_field_in_declaration_order() {
    let infos = Question::field_infos();
    let names: Vec<String> = infos.into_iter().map(|fi| fi.name).collect();
    assert_eq!(
        names,
        vec!["id", "name", "source", "tags", "note"]
            .into_iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
    );
}

#[test]
fn field_level_unique_and_index_become_index_infos() {
    let indexes = Question::info().indexes;

    let name = indexes
        .iter()
        .find(|ix| ix.fields == vec!["name".to_string()])
        .expect("#[surreal_table(unique)] on `name` should produce an index");
    assert!(name.is_unique, "a `unique` field should be a UNIQUE index");
    assert_eq!(name.name, "uq_question_name");

    let source = indexes
        .iter()
        .find(|ix| ix.fields == vec!["source".to_string()])
        .expect("#[surreal_table(index)] on `source` should produce an index");
    assert!(!source.is_unique, "a plain `index` field is not UNIQUE");
    assert_eq!(source.name, "idx_question_source");

    assert!(
        !indexes
            .iter()
            .any(|ix| ix.fields == vec!["tags".to_string()]),
        "unflagged fields should not be indexed"
    );
}

/// A field-level index/unique can override the generated name — useful for
/// matching an index that already exists in a live schema.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(schema_mode(schemafull))]
struct Account {
    id: RecordId,
    #[surreal_table(unique(name = "account_email_key"))]
    email: String,
    #[surreal_table(index(name = "account_handle_lookup"))]
    handle: String,
}

#[test]
fn field_level_custom_index_name_overrides_the_generated_one() {
    let indexes = Account::info().indexes;

    let email = indexes
        .iter()
        .find(|ix| ix.fields == vec!["email".to_string()])
        .expect("`unique(name = …)` should still produce an index");
    assert_eq!(email.name, "account_email_key", "custom name should win");
    assert!(email.is_unique);

    let handle = indexes
        .iter()
        .find(|ix| ix.fields == vec!["handle".to_string()])
        .expect("`index(name = …)` should still produce an index");
    assert_eq!(handle.name, "account_handle_lookup");
    assert!(!handle.is_unique);
}

/// Empty parens carry no `name`, so they behave exactly like the bare word:
/// a default-named index, not a panic.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(schema_mode(schemafull))]
struct Empty {
    id: RecordId,
    #[surreal_table(unique())]
    email: String,
    #[surreal_table(index())]
    handle: String,
}

#[test]
fn empty_parens_index_falls_back_to_the_generated_name() {
    let indexes = Empty::info().indexes;

    let email = indexes
        .iter()
        .find(|ix| ix.fields == vec!["email".to_string()])
        .expect("`unique()` should still produce an index");
    assert_eq!(email.name, "uq_empty_email");
    assert!(email.is_unique);

    let handle = indexes
        .iter()
        .find(|ix| ix.fields == vec!["handle".to_string()])
        .expect("`index()` should still produce an index");
    assert_eq!(handle.name, "idx_empty_handle");
    assert!(!handle.is_unique);
}

// --- info(): the macro -> TableInfo conversion, tested on its own -----------
// (TableInfo -> SurQL is covered exhaustively by the in-crate unit tests.)

#[test]
fn table_info_captures_the_whole_normal_table() {
    use surreal_table::{FieldInfo, FieldInfos, IndexInfo, SchemaMode, TableInfo};
    use surrealdb_types::Table;

    let field = |name: &str, kind| FieldInfo {
        name: name.to_string(),
        surreal_name: None,
        kind,
        db_type: None,
        is_flexible: false,
        is_reference: false,
        on_delete: None,
        default: None,
        value: None,
        assertion: None,
        readonly: false,
    };

    assert_eq!(
        Department::info(),
        TableInfo {
            table: Table::new("department"),
            write_mode: None,
            is_drop: false,
            schema_mode: Some(SchemaMode::Schemafull),
            table_type: None,
            field_infos: FieldInfos(vec![
                field("id", RecordId::kind_of()),
                field("name", String::kind_of()),
            ]),
            indexes: vec![IndexInfo {
                name: "uq_department_name".to_string(),
                fields: vec!["name".to_string()],
                is_unique: true,
            }],
        }
    );
}

#[test]
fn write_and_schema_mode_reach_table_info() {
    use surreal_table::{SchemaMode, WriteMode};

    assert_eq!(Department::info().write_mode, None);
    assert_eq!(Department::info().schema_mode, Some(SchemaMode::Schemafull));
    assert_eq!(Idempotent::info().write_mode, Some(WriteMode::IfNotExists));
    assert_eq!(Forced::info().write_mode, Some(WriteMode::Overwrite));
}

// --- generated DDL: a few end-to-end seam tests (macro -> SurQL) ------------
// Tier 1 covers TableInfo -> SurQL exhaustively and tier 2 covers macro ->
// TableInfo; these just prove the two conversions connect.

/// The chosen write mode applies uniformly — table, fields, *and* indexes — so a
/// generated block can't end up with a bare table but `IF NOT EXISTS` fields.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(write_mode(if_not_exists), schema_mode(schemafull))]
struct Idempotent {
    id: RecordId,
    #[surreal_table(unique)]
    slug: String,
}

#[test]
fn write_mode_threads_to_table_fields_and_indexes() {
    let ddl = Idempotent::sql_for_define();
    for expected in [
        "DEFINE TABLE IF NOT EXISTS idempotent SCHEMAFULL;",
        "DEFINE FIELD IF NOT EXISTS slug ON TABLE idempotent TYPE string;",
        "DEFINE INDEX IF NOT EXISTS uq_idempotent_slug ON TABLE idempotent COLUMNS slug UNIQUE;",
    ] {
        assert!(ddl.contains(expected), "missing `{expected}` in:\n{ddl}");
    }
}

/// Only referenced by `write_and_schema_mode_reach_table_info` (tier 2) — its
/// `overwrite` write mode balancing `Idempotent`'s `if_not_exists`.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(write_mode(overwrite), schema_mode(schemafull))]
struct Forced {
    id: RecordId,
    #[surreal_table(unique)]
    slug: String,
}

/// The `question.content: QuestionKind` shape: a tagged enum whose `kind_of()`
/// is a bogus literal union, so `type = "object"` forces bare `object` and
/// `flexible` allows arbitrary nested keys. Proves both the type override and
/// the `flexible` flag reach the DDL end to end.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(schema_mode(schemafull))]
struct Document {
    id: RecordId,
    // A stand-in for a tagged enum; the derived kind is discarded by the override.
    #[surreal_table(type = "object", flexible)]
    content: Vec<String>,
}

#[test]
fn type_override_with_flexible_reaches_the_ddl() {
    let ddl = Document::sql_for_define();
    assert!(
        ddl.contains("DEFINE FIELD content ON TABLE document TYPE object FLEXIBLE;"),
        "`type = \"object\"` + `flexible` should emit `TYPE object FLEXIBLE`:\n{ddl}"
    );
}

/// A `#[surreal(rename)]` on an ordinary (non-endpoint) field: the DEFINE FIELD
/// must name the renamed DB column, not the Rust field — the whole reason the
/// field definition resolves through `sql_name()`.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(schema_mode(schemafull))]
struct Renamed {
    id: RecordId,
    #[surreal(rename = "given_name")]
    first_name: String,
}

#[test]
fn renamed_field_defines_the_db_column() {
    let ddl = Renamed::sql_for_define();
    assert!(
        ddl.contains("DEFINE FIELD given_name ON TABLE renamed TYPE string;"),
        "the renamed column should be defined:\n{ddl}"
    );
    assert!(
        !ddl.contains("first_name"),
        "the Rust field name should not leak into the DDL:\n{ddl}"
    );
}

#[test]
fn optional_fields_become_option_kinds() {
    let ddl = Question::sql_for_define();
    assert!(
        ddl.contains("note ON TABLE question TYPE option<string>"),
        "Option<String> should render as option<string>:\n{ddl}"
    );
}

#[test]
fn required_string_is_not_optional() {
    let ddl = Question::sql_for_define();
    assert!(
        ddl.contains("name ON TABLE question TYPE string"),
        "missing plain string field:\n{ddl}"
    );
}

#[test]
fn record_links_render_as_record_kind() {
    let ddl = Question::sql_for_define();
    assert!(
        ddl.contains("source ON TABLE question TYPE record"),
        "a RecordId field should render as a record kind:\n{ddl}"
    );
}

// --- Ref<T>: typed links ----------------------------------------------------

#[test]
fn untyped_record_id_renders_as_bare_record() {
    // The baseline `Ref<T>` improves on: the DB accepts a link to *any* table.
    let ddl = Question::sql_for_define();
    assert!(
        ddl.contains("source ON TABLE question TYPE record;"),
        "a plain RecordId can't name its target table:\n{ddl}"
    );
}

#[test]
fn ref_renders_as_record_of_the_target_table() {
    let ddl = Enrollment::sql_for_define();
    assert!(
        ddl.contains("student ON TABLE enrollment TYPE record<department>;"),
        "Ref<Department> should constrain the link to `department`:\n{ddl}"
    );
}

#[test]
fn optional_ref_keeps_the_target_table() {
    let ddl = Enrollment::sql_for_define();
    assert!(
        ddl.contains("advisor ON TABLE enrollment TYPE option<record<department>>;"),
        "the option<…> wrapper shouldn't erase the table:\n{ddl}"
    );
}

#[test]
fn ref_new_builds_an_id_on_the_target_table() {
    let r: Ref<Department> = Ref::new("math");
    assert_eq!(r.id().table.as_str(), "department");
    assert_eq!(r.key(), &RecordIdKey::from("math"));
}

#[test]
fn ref_accepts_a_record_id_from_the_right_table() {
    let id = RecordId::new("department", "math");
    let r: Ref<Department> = id.clone().try_into().expect("same table should convert");
    assert_eq!(r.id(), &id);
    // Widening back is lossless.
    assert_eq!(RecordId::from(r), id);
}

#[test]
fn ref_rejects_a_record_id_from_the_wrong_table() {
    // The whole point: a link to the wrong table fails to *become* a Ref, so it
    // can never be stored in one.
    let wrong = RecordId::new("question", "q1");
    let result: Result<Ref<Department>, _> = wrong.try_into();
    assert!(result.is_err(), "cross-table link should be rejected");
}

#[test]
fn ref_round_trips_through_value() {
    let r: Ref<Department> = Ref::new("math");
    let back = Ref::<Department>::from_value(r.clone().into_value()).expect("round trip");
    assert_eq!(r, back);
}

#[test]
fn ref_from_value_rejects_the_wrong_table() {
    let wrong = RecordId::new("question", "q1").into_value();
    assert!(
        Ref::<Department>::from_value(wrong).is_err(),
        "deserializing a mismatched link should fail, not silently mistype"
    );
}

// --- REFERENCE and ON DELETE ------------------------------------------------

#[gtest]
fn bare_reference_has_no_on_delete() {
    let info = Linked::info();
    let bare = info.field_infos.get("bare").expect("bare is a field");
    expect_that!(bare.is_reference, eq(true));
    expect_that!(bare.on_delete, none());
    expect_that!(
        Linked::sql_for_define(),
        contains_substring("bare ON TABLE linked TYPE record<department> REFERENCE;")
    );
}

#[gtest]
fn empty_reference_parens_mean_the_same_as_bare() {
    let info = Linked::info();
    let empty = info.field_infos.get("empty").expect("empty is a field");
    expect_that!(empty.is_reference, eq(true));
    expect_that!(empty.on_delete, none());
}

#[gtest]
fn on_delete_reaches_field_info_and_the_ddl() {
    let info = Linked::info();
    let rejected = info
        .field_infos
        .get("rejected")
        .expect("rejected is a field");
    expect_that!(rejected.is_reference, eq(true));
    expect_that!(rejected.on_delete, some(eq(OnDelete::Reject)));
    expect_that!(
        Linked::sql_for_define(),
        contains_substring(
            "rejected ON TABLE linked TYPE record<department> REFERENCE ON DELETE REJECT;"
        )
    );
}

#[gtest]
fn on_delete_values_are_snake_case_variant_names() {
    // darling's default for an enum: `Cascade` is spelled "cascade".
    let info = Linked::info();
    let cascaded = info
        .field_infos
        .get("cascaded")
        .expect("cascaded is a field");
    expect_that!(cascaded.on_delete, some(eq(OnDelete::Cascade)));
}

// --- hermetic expansion -----------------------------------------------------

/// Proves the derive's expansion never reaches for a bare crate name in the
/// consumer's namespace. `surrealdb_types` is shadowed here by an empty local
/// module, so an emitted `surrealdb_types::Table` (rather than
/// `::surreal_table::__private::surrealdb_types::Table`) would fail to resolve.
///
/// This is what lets a consumer survive renaming surrealdb-types in their
/// Cargo.toml, or having a local module of the same name.
mod hermetic {
    mod surrealdb_types {}

    use ::surreal_table::SurrealTable;
    use ::surrealdb_types::{RecordId, SurrealValue};

    #[derive(Clone, SurrealValue, SurrealTable)]
    #[surreal(crate = "::surrealdb_types")]
    struct Shadowed {
        id: RecordId,
        name: String,
    }

    #[test]
    fn expansion_survives_shadowed_crate_names() {
        assert_eq!(Shadowed::table_name(), "shadowed");
        assert_eq!(Shadowed::field_infos().len(), 2);
    }
}

// --- the real thing: models::User ------------------------------------------
//
// Ported from `crates/models/src/users/user.rs`. The goal is for
// `User::sql_for_define()` to reproduce the hand-written `user` block in
// `crates/fixtures/src/assets/surql/create_tables.surql`, so the macro can
// eventually own that file.

/// Embedded object, not a table of its own — derives `SurrealValue` only, so it
/// shows up as an inline `{ … }` kind on `User::name`.
#[derive(Clone, Debug, SurrealValue)]
#[surreal(crate = "surrealdb_types")]
struct Name {
    family_name: String,
    given_name: String,
    middle_names: Option<String>,
    suffix: Option<String>,
    preferred_name: Option<String>,
}

#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(schema_mode(schemafull))]
struct User {
    id: RecordId,
    #[surreal_table(unique)]
    username: String,
    name: Option<Name>,
    #[surreal_table(unique, assertion = "string::is_email($value)")]
    email: String,
    is_active: bool,
    must_change_password: bool,
    #[surreal_table(value = "time::now()", readonly)]
    created_at: chrono::DateTime<chrono::Utc>,
    #[surreal_table(value = "time::now()")]
    last_modified: chrono::DateTime<chrono::Utc>,
    last_login: Option<chrono::DateTime<chrono::Utc>>,
}

/// The target, transcribed from `create_tables.surql` with two normalisations,
/// both cosmetic rather than semantic:
///
/// 1. One statement per line (the hand-written file pretty-prints the `name`
///    object across several lines).
/// 2. **Object-literal fields are alphabetical**, not declaration order.
///    `SurrealValue::kind_of()` yields a sorted map, so declaration order simply
///    isn't recoverable from a `Kind` — alphabetical is what the generator can
///    produce, and object field order is structural anyway. The `.surql` is being
///    updated to match.
///
/// Assumed canonical clause order within a field: TYPE, VALUE, ASSERT, READONLY.
/// Index naming follows the existing convention: `{table}_{field}_unique`.
const EXPECTED_USER_DDL: &str = "\
DEFINE TABLE user SCHEMAFULL;
DEFINE FIELD username ON TABLE user TYPE string;
DEFINE FIELD name ON TABLE user TYPE option<{family_name: string, given_name: string, middle_names: option<string>, preferred_name: option<string>, suffix: option<string>}>;
DEFINE FIELD email ON TABLE user TYPE string ASSERT string::is_email($value);
DEFINE FIELD is_active ON TABLE user TYPE bool;
DEFINE FIELD must_change_password ON TABLE user TYPE bool;
DEFINE FIELD created_at ON TABLE user TYPE datetime READONLY VALUE time::now();
DEFINE FIELD last_modified ON TABLE user TYPE datetime VALUE time::now();
DEFINE FIELD last_login ON TABLE user TYPE option<datetime>;
DEFINE INDEX uq_user_username ON TABLE user COLUMNS username UNIQUE;
DEFINE INDEX uq_user_email ON TABLE user COLUMNS email UNIQUE;";

#[test]
fn user_sql_matches_create_tables_surql() {
    let actual = User::sql_for_define();

    // Collect every divergence rather than stopping at the first, so one run
    // shows the whole remaining gap.
    let want: Vec<&str> = EXPECTED_USER_DDL.lines().collect();
    let got: Vec<&str> = actual.lines().collect();

    let mut diffs = Vec::new();
    for i in 0..want.len().max(got.len()) {
        match (want.get(i), got.get(i)) {
            (Some(w), Some(g)) if w == g => {}
            (w, g) => diffs.push(format!(
                "line {}:\n    want: {}\n     got: {}",
                i + 1,
                w.unwrap_or(&"<missing>"),
                g.unwrap_or(&"<missing>")
            )),
        }
    }

    assert!(
        diffs.is_empty(),
        "{} of {} lines differ:\n\n{}",
        diffs.len(),
        want.len(),
        diffs.join("\n")
    );
}

// --- circular links ---------------------------------------------------------

/// Two tables that link to each other, in separate modules, each declared
/// before the other is known.
///
/// This is safe for a reason worth stating: `Ref<T>` stores a `RecordId` and a
/// `PhantomData<fn() -> T>`, so it never contains a `T` — no infinitely-sized
/// type. And because the derive emits *unconditional* impls (`impl SurrealTable
/// for Author`, no where-clause), proving `Ref<Book>: SurrealValue` bottoms out
/// immediately instead of recursing back through `Author`. Rust name resolution
/// is order-independent within a crate, so "defined later" doesn't matter either.
mod circular {
    mod author {
        use surreal_table::{Ref, SurrealTable};
        use surrealdb_types::{RecordId, SurrealValue};

        #[derive(Clone, SurrealValue, SurrealTable)]
        #[surreal(crate = "surrealdb_types")]
        pub struct Author {
            pub id: RecordId,
            pub best_known_for: Ref<super::book::Book>,
        }
    }

    mod book {
        use surreal_table::{Ref, SurrealTable};
        use surrealdb_types::{RecordId, SurrealValue};

        #[derive(Clone, SurrealValue, SurrealTable)]
        #[surreal(crate = "surrealdb_types")]
        pub struct Book {
            pub id: RecordId,
            pub written_by: Ref<super::author::Author>,
        }
    }

    use surreal_table::SurrealTable;

    #[test]
    fn mutually_linked_tables_generate_both_schemas() {
        assert!(
            author::Author::sql_for_define()
                .contains("best_known_for ON TABLE author TYPE record<book>;"),
            "{}",
            author::Author::sql_for_define()
        );
        assert!(
            book::Book::sql_for_define().contains("written_by ON TABLE book TYPE record<author>;"),
            "{}",
            book::Book::sql_for_define()
        );
    }
}

// --- relations --------------------------------------------------------------
//
// `#[surreal_table(relation)]` emits `impl SurrealRelation` alongside the table
// impl, and `sql_for_define()` switches to `TYPE RELATION IN … OUT …`. Endpoints
// are typed via `Ref<T>` (single) or `Either<..>` (union), so `type In`/`type
// Out` reject anything that isn't a real endpoint at compile time.
//
// These match only the parts generated *today*: the TABLE line and the non-
// endpoint fields. The `DEFINE INDEX … COLUMNS in`/`out` statements that the
// hand-written schema also carries are the next increment (see the index tests).
mod relations {
    use chrono::{DateTime, Utc};
    use surreal_table::{Ref, RelationEndpoint, SurrealRelation, SurrealTable};
    use surrealdb_types::{Either5, RecordId, SurrealValue};

    macro_rules! endpoint_table {
        ($name:ident) => {
            #[derive(Clone, SurrealValue, SurrealTable)]
            #[surreal(crate = "surrealdb_types")]
            struct $name {
                id: RecordId,
            }
        };
    }
    endpoint_table!(Teacher);
    endpoint_table!(Section);
    endpoint_table!(Student);
    endpoint_table!(User);
    endpoint_table!(Sysadmin);
    endpoint_table!(Admin);
    endpoint_table!(Guardian);

    /// A single-endpoint relation with ordinary fields — the `teaches` shape.
    #[derive(Clone, SurrealValue, SurrealTable)]
    #[surreal(crate = "surrealdb_types")]
    #[surreal_table(schema_mode(schemafull), type(relation(enforced)))]
    struct Teaches {
        id: RecordId,
        #[surreal(rename = "in")]
        teacher: Ref<Teacher>,
        #[surreal_table]
        #[surreal(rename = "out")]
        section: Ref<Section>,
        start_date: Option<DateTime<Utc>>,
        end_date: Option<DateTime<Utc>>,
    }

    /// A union-endpoint relation — the `has_role` shape, whose OUT is any of five
    /// role tables. Declared in the same order as `create_tables.surql`.
    #[derive(Clone, SurrealValue, SurrealTable)]
    #[surreal(crate = "surrealdb_types")]
    #[surreal_table(schema_mode(schemafull), type(relation(enforced)))]
    struct HasRole {
        id: RecordId,
        #[surreal(rename = "in")]
        user: Ref<User>,
        #[surreal(rename = "out")]
        #[allow(clippy::type_complexity)]
        // the union endpoint is the point of this fixture
        role: Either5<Ref<Sysadmin>, Ref<Teacher>, Ref<Student>, Ref<Admin>, Ref<Guardian>>,
    }

    /// Reproduces the `teaches` block from `create_tables.surql`, minus the
    /// in/out indexes (not generated yet).
    const EXPECTED_TEACHES_DDL: &str = "\
DEFINE TABLE teaches SCHEMAFULL TYPE RELATION IN teacher OUT section ENFORCED;
DEFINE FIELD start_date ON TABLE teaches TYPE option<datetime>;
DEFINE FIELD end_date ON TABLE teaches TYPE option<datetime>;";

    #[test]
    fn single_endpoint_relation_matches_the_schema() {
        assert_eq!(Teaches::sql_for_define(), EXPECTED_TEACHES_DDL);
    }

    // The macro's real work on a relation is resolving the endpoint *types* to
    // their table lists and picking up `enforced` — assert that on `info()`,
    // independent of how it later renders.
    #[test]
    fn relation_info_resolves_endpoints_and_enforced() {
        use surreal_table::TableType;
        use surrealdb_types::Table;

        assert_eq!(
            Teaches::info().table_type,
            Some(TableType::Relation {
                from: vec![Table::new("teacher")],
                to: vec![Table::new("section")],
                enforced: true,
            })
        );
    }

    #[test]
    fn union_endpoint_resolves_to_every_member_table() {
        use surreal_table::TableType;
        use surrealdb_types::Table;

        let Some(TableType::Relation { from, to, .. }) = HasRole::info().table_type else {
            panic!("has_role should be a relation");
        };
        assert_eq!(from, vec![Table::new("user")]);
        assert_eq!(
            to,
            vec![
                Table::new("sysadmin"),
                Table::new("teacher"),
                Table::new("student"),
                Table::new("admin"),
                Table::new("guardian"),
            ]
        );
    }

    #[test]
    fn union_endpoint_renders_as_a_pipe_separated_table_list() {
        let ddl = HasRole::sql_for_define();
        assert!(
            ddl.contains(
                "DEFINE TABLE has_role SCHEMAFULL TYPE RELATION \
                 IN user OUT sysadmin | teacher | student | admin | guardian ENFORCED;"
            ),
            "union endpoint should render as bare `a | b | …`, not `record<…>`:\n{ddl}"
        );
    }

    #[test]
    fn associated_endpoint_types_resolve() {
        // A pure compile-time check: the derive wired up `type In`/`type Out`.
        fn assert_relation<R: SurrealRelation>() {}
        assert_relation::<Teaches>();
        assert_relation::<HasRole>();
    }

    #[test]
    fn relation_endpoint_extracts_bare_table_names() {
        assert_eq!(<Ref<Teacher> as RelationEndpoint>::to_sql(), "teacher");
        // Nested Either flattens.
        assert_eq!(
            <Either5<Ref<Sysadmin>, Ref<Teacher>, Ref<Student>, Ref<Admin>, Ref<Guardian>>
                as RelationEndpoint>::to_sql(),
            "sysadmin | teacher | student | admin | guardian"
        );
    }
}

// --- schema mode: SCHEMAFULL | SCHEMALESS | absent ---------------------------
//
// `DEFINE TABLE` allows all three; the derive mirrors that faithfully rather
// than forcing a default, so an unannotated table emits a bare
// `DEFINE TABLE …;` (SurrealDB's own no-keyword default), not SCHEMAFULL.
mod schema_mode {
    use surreal_table::{SchemaMode, SurrealTable};
    use surrealdb_types::{RecordId, SurrealValue};

    #[derive(Clone, SurrealValue, SurrealTable)]
    #[surreal(crate = "surrealdb_types")]
    #[surreal_table(schema_mode(schemafull))]
    struct Full {
        id: RecordId,
    }

    #[derive(Clone, SurrealValue, SurrealTable)]
    #[surreal(crate = "surrealdb_types")]
    #[surreal_table(schema_mode(schemaless))]
    struct Less {
        id: RecordId,
    }

    /// No schema attribute at all.
    #[derive(Clone, SurrealValue, SurrealTable)]
    #[surreal(crate = "surrealdb_types")]
    struct Bare {
        id: RecordId,
    }

    // Tier 2: the macro maps the attribute to the right `Option<SchemaMode>`.
    // How each renders is tier 1's job (`schema_mode_appends_the_keyword_or_nothing`).

    #[test]
    fn schemafull_attribute_sets_schemafull() {
        assert_eq!(Full::info().schema_mode, Some(SchemaMode::Schemafull));
    }

    #[test]
    fn schemaless_attribute_sets_schemaless() {
        assert_eq!(Less::info().schema_mode, Some(SchemaMode::Schemaless));
    }

    #[test]
    fn absent_attribute_is_none() {
        // "unspecified" is a real, distinct state, not an alias for SCHEMAFULL.
        assert_eq!(Bare::info().schema_mode, None);
    }
}
