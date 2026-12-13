//! `Storage::delete` (`QUERY_PLAN.md` box 12; `ITHELL_DECISIONS.md` BL).
//!
//! - `delete(&db, &Ref<T>) -> Option<T>` writes `DELETE ONLY $id RETURN
//!   BEFORE` and gives back the record as it was, or `None` if there was
//!   no such record, which is not an error (BL 3).
//! - A deletion an `ON DELETE REJECT` reference refuses is
//!   `QueryError::Refused`, and nothing is deleted (BL 3).
//! - A keyless id, or a type with no table, is the walk's `Write` error.
//! - The record is read into the model after it is deleted, so a record
//!   that no longer reads is a `Read` error although it is gone; inside
//!   `in_transaction`, that error cancels the transaction, which undoes
//!   the delete (BL 3).

use std::sync::LazyLock;

use cet::Ref;
use facet::Facet;
use googletest::prelude::*;
use ithell::{OnDelete, QueryError, Refusal, Storage, StorageSpec, TableSpec};
use surrealdb::Surreal;
use surrealdb::engine::local::{Db, Mem};
use surrealdb_types::Value;

// ----- The models and the `Storage` -------------------------------------------

#[derive(Facet, Clone, Debug, PartialEq)]
struct Person {
    id: Ref<Person>,
    name: String,
}

/// Refers to a `Person`, whose deletion it rejects.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Pet {
    id: Ref<Pet>,
    name: String,
    owner: Ref<Person>,
}

/// Its `text` is redefined in [`ROWS`] to take anything, so `note:odd`
/// can hold a number, which no longer reads into a `Note`.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Note {
    id: Ref<Note>,
    text: String,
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
        .with_table(TableSpec::<Person>::new().build())
        .with_table(
            TableSpec::<Pet>::new()
                .with_on_delete("owner", OnDelete::Reject)
                .build(),
        )
        .with_table(TableSpec::<Note>::new().build())
        .with_table(TableSpec::<Teacher>::new().build())
        .with_table(TableSpec::<Section>::new().build())
        .with_table(TableSpec::<Teaches>::new().relation().build())
        .build()
});

/// The records to delete, written raw so these tests need only the call
/// under test and `get`. `bob` has a pet, so his deletion is rejected.
const ROWS: &str = "
    CREATE person:ada CONTENT { name: 'Ada' };
    CREATE person:bob CONTENT { name: 'Bob' };
    CREATE pet:rex CONTENT { name: 'Rex', owner: person:bob };
    DEFINE FIELD OVERWRITE text ON TABLE note TYPE any;
    CREATE note:odd CONTENT { text: 5 };
    CREATE teacher:t1;
    CREATE section:s1;
    INSERT RELATION INTO teaches { id: teaches:k1, in: teacher:t1, out: section:s1, since: 2024 };
";

fn person_id(key: &str) -> Ref<Person> {
    Ref::new(key)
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

/// Whether `note:odd` is still there, asked without reading it into a
/// `Note`, which it no longer fits.
async fn odd_note_is_there(db: &Surreal<Db>) -> bool {
    let ids = STORAGE
        .query(db, "SELECT VALUE id FROM note:odd")
        .await
        .expect("it runs")
        .take::<Vec<Ref<Note>>>(0)
        .expect("ids are read");
    !ids.is_empty()
}

// ----- Matchers for `QueryError`'s variants ---------------------------------

fn is_write<'a>() -> impl Matcher<&'a QueryError> {
    predicate(|error: &QueryError| matches!(error, QueryError::Write(_)))
        .with_description("is a `QueryError::Write`", "isn't a `QueryError::Write`")
}

fn is_read<'a>() -> impl Matcher<&'a QueryError> {
    predicate(|error: &QueryError| matches!(error, QueryError::Read(_)))
        .with_description("is a `QueryError::Read`", "isn't a `QueryError::Read`")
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

// ----- What comes back (BL 3) ---------------------------------------------------

/// BL row 9: the record as it was, and then it is gone.
#[gtest]
fn delete_gives_back_the_record_as_it_was() {
    let (deleted, after) = on_big_stack(async || {
        let db = new_db().await;
        let deleted = STORAGE.delete(&db, &person_id("ada")).await;
        let after = STORAGE.get(&db, &person_id("ada")).await;
        (deleted, after)
    });
    expect_that!(
        deleted,
        ok(some(eq(&Person {
            id: person_id("ada"),
            name: "Ada".to_string(),
        })))
    );
    expect_that!(after, ok(none()));
}

/// Only the record deleted is gone.
#[gtest]
fn delete_leaves_other_records() {
    let bob = on_big_stack(async || {
        let db = new_db().await;
        STORAGE
            .delete(&db, &person_id("ada"))
            .await
            .expect("it is deleted");
        STORAGE.get(&db, &person_id("bob")).await
    });
    expect_that!(bob, ok(some(field!(Person.name, eq("Bob")))));
}

/// BL row 10: nothing to delete is not an error, since what was asked,
/// that the record be gone, is true.
#[gtest]
fn delete_of_a_missing_record_is_none() {
    let deleted = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.delete(&db, &person_id("nobody")).await
    });
    expect_that!(deleted, ok(none()));
}

/// Deleting twice: the second finds nothing.
#[gtest]
fn a_second_delete_of_the_same_record_is_none() {
    let (first, second) = on_big_stack(async || {
        let db = new_db().await;
        let first = STORAGE.delete(&db, &person_id("ada")).await;
        let second = STORAGE.delete(&db, &person_id("ada")).await;
        (first, second)
    });
    expect_that!(first, ok(some(anything())));
    expect_that!(second, ok(none()));
}

/// An edge is a record like any other.
#[gtest]
fn delete_of_an_edge_gives_it_back() {
    let (deleted, after) = on_big_stack(async || {
        let db = new_db().await;
        let id = Ref::<Teaches>::new("k1");
        let deleted = STORAGE.delete(&db, &id).await;
        let after = STORAGE.get(&db, &id).await;
        (deleted, after)
    });
    expect_that!(
        deleted,
        ok(some(all!(
            field!(Teaches.since, some(eq(&2024))),
            field!(Teaches.teacher, eq(&Ref::new("t1"))),
            field!(Teaches.section, eq(&Ref::new("s1"))),
        )))
    );
    expect_that!(after, ok(none()));
}

// ----- Refusals (BL 3) ---------------------------------------------------------

/// BL row 11: `pet:rex`'s `owner` rejects the deletion, and Bob stays.
#[gtest]
fn a_rejected_deletion_is_refused_and_deletes_nothing() {
    let (got, after) = on_big_stack(async || {
        let db = new_db().await;
        let got = STORAGE.delete(&db, &person_id("bob")).await;
        let after = STORAGE.get(&db, &person_id("bob")).await;
        (got, after)
    });
    expect_that!(
        got,
        err(
            is_refused("Referenced", |r| matches!(r, Refusal::Referenced { .. })).and(displays_as(
                eq(
                    "Cannot delete `person:bob`: `pet:rex` refers to it, and its reference \
                     rejects the deletion"
                )
            ))
        )
    );
    expect_that!(after, ok(some(anything())));
}

// ----- What the walk refuses ---------------------------------------------------

#[gtest]
fn delete_of_a_keyless_id_is_a_write_error() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.delete(&db, &Ref::<Person>::default()).await
    });
    expect_that!(got, err(is_write()));
}

/// BE 2, as for `create`.
#[gtest]
fn delete_of_a_type_with_no_table_is_a_write_error() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.delete(&db, &Ref::<Untabled>::new("u1")).await
    });
    expect_that!(got, err(is_write()));
}

// ----- A record that no longer reads (BL 3's cost) -----------------------------

/// The delete is done before the record is read, so the error does not
/// mean it failed.
#[gtest]
fn a_deleted_record_that_no_longer_reads_is_a_read_error_but_is_gone() {
    let (got, there) = on_big_stack(async || {
        let db = new_db().await;
        let got = STORAGE.delete(&db, &Ref::<Note>::new("odd")).await;
        (got, odd_note_is_there(&db).await)
    });
    expect_that!(got, err(is_read()));
    expect_that!(there, eq(false));
}

/// Inside `in_transaction`, the `Read` error cancels the transaction, and
/// the cancel undoes the delete.
#[gtest]
fn in_a_transaction_that_read_error_undoes_the_delete() {
    let (got, there) = on_big_stack(async || {
        let db = new_db().await;
        let got: Result<Option<Note>, QueryError> = STORAGE
            .in_transaction(&db, async |tx| {
                STORAGE.delete(tx, &Ref::<Note>::new("odd")).await
            })
            .await;
        (got, odd_note_is_there(&db).await)
    });
    expect_that!(got, err(is_read()));
    expect_that!(there, eq(true));
}
