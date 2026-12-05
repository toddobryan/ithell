//! TARGET (deliberately red) tests for multi-column index generation.
//!
//! These are a spec to build toward, not a passing suite — every one fails today
//! because struct-level `index(...)` / `unique_together(...)` attributes are
//! parsed into `TableMeta` but not yet rendered. Run them with:
//!
//!   cargo test -p surreal-table --test index_targets
//!
//! The settled design they encode:
//!   - `unique_together(fields(a, b))` → a composite UNIQUE index; never has a
//!     `unique` flag (the attribute name says it).
//!   - `index(fields(a, b))` → a composite NON-unique index.
//!   - Both take an optional `name = "…"`; when omitted the name is
//!     `{uq|idx}_{table}_{col1}_{col2}…` — the `uq_`/`idx_` prefix makes it easy
//!     to see at a glance that a name is an index, not a table.
//!   - `fields(...)` names Rust *fields*; each resolves through
//!     `#[surreal(rename)]` to its DB column — so on a relation, `fields(user,
//!     role)` emits `COLUMNS in, out`. (`FieldInfo::name` already carries the
//!     rename, so the resolution is a lookup, not new plumbing.)
//!   - A single-column `index`/`unique_together` on the struct is an ERROR —
//!     people use field-level `#[surreal_table(index)]` / `unique` for those.
//!     (That's a compile-fail case for the trybuild suite, not asserted here.)
//!   - No auto-generated indexes: relations get `in`/`out` indexes only when a
//!     field-level `#[surreal_table(index)]` is put on the endpoint field, which
//!     means `define_relation_ddl` needs a field-level index pass too.

use surreal_table::{Ref, SurrealTable};
use surrealdb_types::{RecordId, SurrealValue};

// --- non-relation composites ------------------------------------------------

/// `question COLUMNS name, source UNIQUE` from create_tables.surql.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(schema_mode(schemafull), unique_together(fields(name, source)))]
struct Question {
    id: RecordId,
    name: String,
    source: String,
}

#[test]
fn composite_unique_index_matches_schema() {
    let ddl = Question::sql_for_define();
    assert!(
        ddl.contains(
            "DEFINE INDEX uq_question_name_source \
             ON TABLE question COLUMNS name, source UNIQUE;"
        ),
        "expected a composite UNIQUE index:\n{ddl}"
    );
}

/// A composite *non*-unique index — no real example in the schema (all its
/// composites are unique), so this pins the `idx_` prefix and the absent UNIQUE.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(schema_mode(schemafull), index(fields(name, source)))]
struct Article {
    id: RecordId,
    name: String,
    source: String,
}

#[test]
fn composite_nonunique_index_has_idx_prefix_and_no_unique() {
    let ddl = Article::sql_for_define();
    assert!(
        ddl.contains(
            "DEFINE INDEX idx_article_name_source \
             ON TABLE article COLUMNS name, source;"
        ),
        "expected a composite non-unique index named idx_… with no UNIQUE:\n{ddl}"
    );
}

/// An explicit `name = "…"` overrides the generated one.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(
    schema_mode(schemafull),
    unique_together(name = "q_natural_key", fields(name, source))
)]
struct Named {
    id: RecordId,
    name: String,
    source: String,
}

#[test]
fn explicit_index_name_is_used_verbatim() {
    let ddl = Named::sql_for_define();
    assert!(
        ddl.contains("DEFINE INDEX q_natural_key ON TABLE named COLUMNS name, source UNIQUE;"),
        "explicit name should be used as-is:\n{ddl}"
    );
}

// --- relation composites: columns resolve through the rename ----------------

#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
struct User {
    id: RecordId,
}
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
struct Sysadmin {
    id: RecordId,
}

/// `has_role COLUMNS in, out UNIQUE` — but the fields are `user`/`role`, so the
/// composite must resolve each named field to its renamed column.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(
    schema_mode(schemafull),
    type(relation(enforced)),
    unique_together(fields(user, role))
)]
struct HasRole {
    id: RecordId,
    #[surreal(rename = "in")]
    user: Ref<User>,
    #[surreal(rename = "out")]
    role: Ref<Sysadmin>,
}

#[test]
fn composite_over_renamed_fields_resolves_to_db_columns() {
    let ddl = HasRole::sql_for_define();
    assert!(
        ddl.contains(
            "DEFINE INDEX uq_has_role_in_out \
             ON TABLE has_role COLUMNS in, out UNIQUE;"
        ),
        "columns(user, role) should resolve to the renamed columns in, out:\n{ddl}"
    );
}

// --- relation single-column in/out indexes, via field-level attrs -----------

#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
struct Teacher {
    id: RecordId,
}
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
struct Section {
    id: RecordId,
}

/// `idx_teaches_in COLUMNS in` / `idx_teaches_out COLUMNS out` — the separate
/// endpoint indexes come from field-level `#[surreal_table(index)]` on the
/// endpoints, so `define_relation_ddl` needs the same field-level index pass
/// tables get, and it must use the renamed column for both COLUMNS and the name.
#[derive(Clone, SurrealValue, SurrealTable)]
#[surreal(crate = "surrealdb_types")]
#[surreal_table(type(relation(enforced)))]
struct Teaches {
    id: RecordId,
    #[surreal(rename = "in")]
    #[surreal_table(index)]
    teacher: Ref<Teacher>,
    #[surreal(rename = "out")]
    #[surreal_table(index)]
    section: Ref<Section>,
}

#[test]
fn field_level_index_on_endpoints_indexes_the_renamed_columns() {
    let ddl = Teaches::sql_for_define();
    assert!(
        ddl.contains("DEFINE INDEX idx_teaches_in ON TABLE teaches COLUMNS in;"),
        "field-level index on the `in` endpoint should index column `in`:\n{ddl}"
    );
    assert!(
        ddl.contains("DEFINE INDEX idx_teaches_out ON TABLE teaches COLUMNS out;"),
        "field-level index on the `out` endpoint should index column `out`:\n{ddl}"
    );
}
