//! `Storage::update` (`QUERY_PLAN.md` box 12; `ITHELL_DECISIONS.md` BL).
//!
//! - `update(&db, &T) -> T` writes `UPDATE ONLY $id CONTENT $value`, `$id`
//!   the model's own, without the `computed` fields, and gives back the
//!   stored record (BL 1). A `READONLY` `computed` field left out keeps
//!   its value; one that is not `READONLY` is recomputed.
//! - A missing record is `QueryError::NotFound { model_name, id }`, and
//!   nothing is created (BL 2).
//! - A changed `READONLY` field, or a `UNIQUE` value another record has,
//!   is `QueryError::Refused`, as for `create` (BL 1).
//! - A keyless id, or a type with no table, is the walk's `Write` error.
//! - An edge's own fields change; its ends never move (BL 4).

use std::sync::LazyLock;

use cet::Ref;
use chrono::{DateTime, Utc};
use facet::Facet;
use googletest::prelude::*;
use ithell::{QueryError, Refusal, Storage, StorageSpec, TableSpec};
use surrealdb::Surreal;
use surrealdb::engine::local::{Db, Mem};
use surrealdb_types::Value;

// ----- The models and the `Storage` -------------------------------------------

#[derive(Facet, Clone, Debug, PartialEq)]
struct Person {
    id: Ref<Person>,
    #[facet(cet_storage::unique)]
    username: String,
    name: String,
    /// Set once, never changed.
    #[facet(cet_storage::readonly)]
    joined: u32,
    /// `$value ?? 'database'`: the database's value only if none was sent,
    /// so a test can see whether `update` sent it.
    #[facet(cet_storage::computed)]
    origin: String,
    /// `time::now()`, as apcsp's `created_at`.
    #[facet(cet_storage::readonly, cet_storage::computed)]
    created_at: DateTime<Utc>,
    /// `time::now()`, as apcsp's `last_modified`.
    #[facet(cet_storage::computed)]
    last_modified: DateTime<Utc>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Teacher {
    id: Ref<Teacher>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Section {
    id: Ref<Section>,
}

/// An edge, its ends renamed `in` and `out` as apcsp's are.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Teaches {
    id: Ref<Teaches>,
    since: Option<u32>,
    #[facet(rename = "in")]
    teacher: Ref<Teacher>,
    #[facet(rename = "out")]
    section: Ref<Section>,
}

/// A model with no table in [`STORAGE`].
#[derive(Facet, Clone, Debug, PartialEq)]
struct Untabled {
    id: Ref<Untabled>,
}

static STORAGE: LazyLock<Storage> = LazyLock::new(|| {
    StorageSpec::new()
        .with_table(
            TableSpec::<Person>::new()
                .with_computed("origin", "$value ?? 'database'")
                .with_computed("created_at", "time::now()")
                .with_computed("last_modified", "time::now()")
                .build(),
        )
        .with_table(TableSpec::<Teacher>::new().build())
        .with_table(TableSpec::<Section>::new().build())
        .with_table(TableSpec::<Teaches>::new().relation().build())
        .build()
});

/// The records to update, written raw so these tests need only the call
/// under test and `get`.
const ROWS: &str = "
    CREATE person:ada CONTENT { username: 'ada', name: 'Ada', joined: 2020 };
    CREATE person:bob CONTENT { username: 'bob', name: 'Bob', joined: 2021 };
    CREATE teacher:t1;
    CREATE section:s1;
    CREATE section:s2;
    INSERT RELATION INTO teaches { id: teaches:k1, in: teacher:t1, out: section:s1, since: 2024 };
";

fn person_id(key: &str) -> Ref<Person> {
    Ref::new(key)
}

/// A person who was never stored: `key` empty for a keyless id.
fn unstored(key: &str) -> Person {
    Person {
        id: Ref::new(key),
        username: "nobody".to_string(),
        name: "Nobody".to_string(),
        joined: 2026,
        origin: "rust".to_string(),
        created_at: DateTime::<Utc>::default(),
        last_modified: DateTime::<Utc>::default(),
    }
}

// ----- The database ----------------------------------------------------------

/// The embedded engine's stack, in a debug build, outgrows the 2 MiB a test
/// thread has (as in `tests/query.rs`).
const STACK: usize = 64 * 1024 * 1024;

/// Runs `work` on a thread with the stack SurrealDB needs, and gives back
/// what it returned. The test asserts on its own thread, since googletest
/// counts an `expect_that!` only on the thread that runs the test.
fn on_big_stack<R, F>(work: F) -> R
where
    R: Send + 'static,
    F: AsyncFnOnce() -> R + Send + 'static,
{
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("a runtime")
                .block_on(work())
        })
        .expect("a thread")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// Runs `sql`, panicking if SurrealDB refuses any statement of it.
async fn run(db: &Surreal<Db>, sql: &str) {
    let mut response = db.query(sql).await.expect("it parses");
    for index in 0..response.num_statements() {
        if let Err(error) = response.take::<Value>(index) {
            panic!("SurrealDB refused statement {index} of:\n{sql}\n{error}");
        }
    }
}

/// A new in-memory database with [`STORAGE`]'s schema and [`ROWS`].
async fn new_db() -> Surreal<Db> {
    let db = Surreal::new::<Mem>(())
        .await
        .expect("an in-memory database");
    db.use_ns("test").use_db("test").await.expect("a database");
    run(&db, &STORAGE.schema()).await;
    run(&db, ROWS).await;
    db
}

/// The stored person `key`, which the test then changes and updates.
async fn stored(db: &Surreal<Db>, key: &str) -> Person {
    STORAGE
        .get(db, &person_id(key))
        .await
        .expect("it is read")
        .expect("it is there")
}

// ----- Matchers for `QueryError`'s variants ---------------------------------

fn is_write<'a>() -> impl Matcher<&'a QueryError> {
    predicate(|error: &QueryError| matches!(error, QueryError::Write(_)))
        .with_description("is a `QueryError::Write`", "isn't a `QueryError::Write`")
}

/// A `QueryError::NotFound` naming `wanted_model` and `wanted_id`.
fn is_not_found<'a>(
    wanted_model: &'static str,
    wanted_id: &'static str,
) -> impl Matcher<&'a QueryError> {
    predicate(move |error: &QueryError| {
        matches!(
            error,
            QueryError::NotFound { model_name, id }
                if model_name == wanted_model && id == wanted_id
        )
    })
    .with_description(
        format!("is a `QueryError::NotFound` for `{wanted_model}` `{wanted_id}`"),
        format!("isn't a `QueryError::NotFound` for `{wanted_model}` `{wanted_id}`"),
    )
}

/// A `QueryError::Refused` whose refusal `kind` accepts, `name` naming the
/// kind in a failure message.
fn is_refused<'a>(name: &'static str, kind: fn(&Refusal) -> bool) -> impl Matcher<&'a QueryError> {
    predicate(move |error: &QueryError| {
        matches!(error, QueryError::Refused { refusal, .. } if kind(refusal))
    })
    .with_description(
        format!("is a `QueryError::Refused` of kind `{name}`"),
        format!("isn't a `QueryError::Refused` of kind `{name}`"),
    )
}

// ----- What is written, and what comes back (BL 1) ----------------------------

/// The change is stored, and the record given back is the stored one.
#[gtest]
fn update_stores_the_change_and_gives_back_the_stored_record() {
    let (updated, after) = on_big_stack(async || {
        let db = new_db().await;
        let mut ada = stored(&db, "ada").await;
        ada.name = "Ada Lovelace".to_string();
        let updated = STORAGE.update(&db, &ada).await;
        let after = STORAGE.get(&db, &person_id("ada")).await;
        (updated, after)
    });
    expect_that!(
        updated,
        ok(all!(
            field!(Person.id, eq(&person_id("ada"))),
            field!(Person.name, eq("Ada Lovelace")),
            field!(Person.username, eq("ada")),
        ))
    );
    expect_that!(after, ok(some(field!(Person.name, eq("Ada Lovelace")))));
    if let (Ok(updated), Ok(Some(after))) = (&updated, &after) {
        expect_that!(updated, eq(after));
    }
}

/// Only the record updated changes.
#[gtest]
fn update_changes_no_other_record() {
    let (bob_before, bob_after) = on_big_stack(async || {
        let db = new_db().await;
        let bob_before = stored(&db, "bob").await;
        let mut ada = stored(&db, "ada").await;
        ada.name = "Ada Lovelace".to_string();
        STORAGE.update(&db, &ada).await.expect("it is updated");
        (bob_before, stored(&db, "bob").await)
    });
    expect_that!(bob_after, eq(&bob_before));
}

/// H trap 1, as for `create`: a `computed` field is not sent, so the
/// database's `$value ?? 'database'` sees none, though the model says
/// "rust".
#[gtest]
fn update_leaves_out_computed_fields() {
    let updated = on_big_stack(async || {
        let db = new_db().await;
        let mut ada = stored(&db, "ada").await;
        ada.origin = "rust".to_string();
        STORAGE.update(&db, &ada).await
    });
    expect_that!(updated, ok(field!(Person.origin, eq("database"))));
}

/// BL row 1: a `READONLY` `computed` field left out keeps what it had,
/// whatever the model holds, as apcsp's `created_at` must.
#[gtest]
fn a_readonly_computed_field_keeps_its_stored_value() {
    let (before, updated) = on_big_stack(async || {
        let db = new_db().await;
        let before = stored(&db, "ada").await;
        let mut ada = before.clone();
        ada.name = "Ada Lovelace".to_string();
        ada.created_at = DateTime::<Utc>::default();
        (before, STORAGE.update(&db, &ada).await)
    });
    expect_that!(
        updated,
        ok(field!(Person.created_at, eq(&before.created_at)))
    );
}

/// BL row 1: one that is not `READONLY` is recomputed, as apcsp's
/// `last_modified` must be.
#[gtest]
fn a_computed_field_that_is_not_readonly_is_recomputed() {
    let (before, updated) = on_big_stack(async || {
        let db = new_db().await;
        let before = stored(&db, "ada").await;
        let mut ada = before.clone();
        ada.name = "Ada Lovelace".to_string();
        (before, STORAGE.update(&db, &ada).await)
    });
    expect_that!(
        updated,
        ok(field!(Person.last_modified, gt(&before.last_modified)))
    );
}

// ----- A missing record (BL 2) -------------------------------------------------

/// BL row 5: SurrealDB says `NONE`, and Ithell says which record.
#[gtest]
fn update_of_a_missing_record_is_not_found() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.update(&db, &unstored("nobody")).await
    });
    expect_that!(
        got,
        err(is_not_found("Person", "person:nobody")
            .and(displays_as(eq("`Person` `person:nobody` does not exist"))))
    );
}

/// `UPDATE ONLY` never makes a record.
#[gtest]
fn update_of_a_missing_record_creates_nothing() {
    let after = on_big_stack(async || {
        let db = new_db().await;
        let _ = STORAGE.update(&db, &unstored("nobody")).await;
        STORAGE.get(&db, &person_id("nobody")).await
    });
    expect_that!(after, ok(none()));
}

// ----- Refusals (BL 1) ---------------------------------------------------------

/// BL row 3: `joined` is read-only.
#[gtest]
fn a_changed_readonly_field_is_refused() {
    let (got, after) = on_big_stack(async || {
        let db = new_db().await;
        let mut ada = stored(&db, "ada").await;
        ada.joined = 1999;
        let got = STORAGE.update(&db, &ada).await;
        (got, stored(&db, "ada").await)
    });
    expect_that!(
        got,
        err(
            is_refused("Readonly", |r| matches!(r, Refusal::Readonly { .. })).and(displays_as(eq(
                "Field `Person.joined` is read-only, but the value sent differs from the one \
                 stored"
            )))
        )
    );
    expect_that!(after.joined, eq(2020));
}

/// Bob takes Ada's username.
#[gtest]
fn a_unique_value_another_record_has_is_refused() {
    let (got, after) = on_big_stack(async || {
        let db = new_db().await;
        let mut bob = stored(&db, "bob").await;
        bob.username = "ada".to_string();
        let got = STORAGE.update(&db, &bob).await;
        (got, stored(&db, "bob").await)
    });
    expect_that!(
        got,
        err(
            is_refused("Unique", |r| matches!(r, Refusal::Unique { .. })).and(displays_as(eq(
                "Another `Person` (`person:ada`) already has this value in field `Person.username`"
            )))
        )
    );
    expect_that!(after.username, eq("bob"));
}

// ----- What the walk refuses ---------------------------------------------------

/// A model with no key cannot name the record to update.
#[gtest]
fn update_of_a_keyless_id_is_a_write_error() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.update(&db, &unstored("")).await
    });
    expect_that!(got, err(is_write()));
}

/// BE 2, as for `create`.
#[gtest]
fn update_of_a_type_with_no_table_is_a_write_error() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.update(&db, &Untabled { id: Ref::new("u1") }).await
    });
    expect_that!(got, err(is_write()));
}

// ----- Edges (BL 4) ------------------------------------------------------------

async fn stored_edge(db: &Surreal<Db>) -> Teaches {
    STORAGE
        .get(db, &Ref::<Teaches>::new("k1"))
        .await
        .expect("it is read")
        .expect("it is there")
}

/// An edge's own fields change like any record's.
#[gtest]
fn update_changes_an_edges_own_fields() {
    let (updated, after) = on_big_stack(async || {
        let db = new_db().await;
        let mut edge = stored_edge(&db).await;
        edge.since = Some(2025);
        let updated = STORAGE.update(&db, &edge).await;
        (updated, stored_edge(&db).await)
    });
    expect_that!(updated, ok(field!(Teaches.since, some(eq(&2025)))));
    expect_that!(after.since, some(eq(2025)));
}

/// BL row 8: SurrealDB ignores a new end without an error, so the edge
/// given back, and the one stored, still points where it did. Moving an
/// edge is `delete` and a new `relate`.
#[gtest]
fn an_edges_ends_never_move() {
    let (updated, after) = on_big_stack(async || {
        let db = new_db().await;
        let mut edge = stored_edge(&db).await;
        edge.since = Some(2025);
        edge.section = Ref::new("s2");
        let updated = STORAGE.update(&db, &edge).await;
        (updated, stored_edge(&db).await)
    });
    expect_that!(
        updated,
        ok(all!(
            field!(Teaches.since, some(eq(&2025))),
            field!(Teaches.section, eq(&Ref::new("s1"))),
        ))
    );
    expect_that!(after.section, eq(&Ref::new("s1")));
}
