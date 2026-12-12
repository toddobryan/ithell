//! `Storage::in_transaction` (`QUERY_PLAN.md` box 10b; `ITHELL_DECISIONS.md`
//! BK).
//!
//! - On a `Surreal`, it begins a transaction, runs `work` with it, commits
//!   on `Ok` and cancels on `Err` (BK 1). A panic in `work` drops the
//!   transaction, which SurrealDB rolls back.
//! - On a transaction, Ithell's or SurrealDB's, it joins: it runs `work`
//!   inside it and neither commits nor cancels, on `Ok` or `Err` (BK 2).
//!   Whoever began the transaction decides.
//! - The error is the caller's `E: From<QueryError>`, and `work`'s error
//!   comes back unchanged (BK 3, 4).
//!
//! Each test makes its own in-memory database, so the writes of one never
//! reach another. A write not kept is checked from outside the
//! transaction, with `get` on the database itself.

use std::sync::LazyLock;

use cet::Ref;
use facet::Facet;
use googletest::prelude::*;
use ithell::{QueryError, Refusal, Storage, StorageSpec, TableSpec};
use surrealdb::Surreal;
use surrealdb::engine::local::{Db, Mem};
use surrealdb_types::Value;

// ----- The model and the `Storage` ----------------------------------------------

#[derive(Facet, Clone, Debug, PartialEq)]
struct Person {
    id: Ref<Person>,
    /// Unique, so a second `ada` is refused: an error from inside `work`.
    #[facet(cet_storage::unique)]
    username: String,
}

static STORAGE: LazyLock<Storage> = LazyLock::new(|| {
    StorageSpec::new()
        .with_table(TableSpec::<Person>::new().build())
        .build()
});

const ROWS: &str = "CREATE person:ada CONTENT { username: 'ada' };";

fn person(key: &str) -> Person {
    Person {
        id: Ref::new(key),
        username: key.to_string(),
    }
}

fn id(key: &str) -> Ref<Person> {
    Ref::new(key)
}

/// An error of the caller's own, as apcsp's is `anyhow::Error`: `work` can
/// return it, and a `QueryError` turns into it (BK 3).
#[derive(Debug, PartialEq)]
enum CallerError {
    Query,
    Stopped,
}

impl From<QueryError> for CallerError {
    fn from(_: QueryError) -> Self {
        CallerError::Query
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

/// A new in-memory database with [`STORAGE`]'s schema and [`ROWS`].
async fn new_db() -> Surreal<Db> {
    let db = Surreal::new::<Mem>(())
        .await
        .expect("an in-memory database");
    db.use_ns("test").use_db("test").await.expect("a database");
    let schema = STORAGE.schema();
    for sql in [schema.as_str(), ROWS] {
        let mut response = db.query(sql).await.expect("it parses");
        for index in 0..response.num_statements() {
            if let Err(error) = response.take::<Value>(index) {
                panic!("SurrealDB refused statement {index} of:\n{sql}\n{error}");
            }
        }
    }
    db
}

/// Whether each of `keys` is a stored person, read from outside any
/// transaction.
async fn are_stored(db: &Surreal<Db>, keys: &[&str]) -> Vec<bool> {
    let mut found = Vec::new();
    for key in keys {
        let person = STORAGE.get(db, &id(key)).await.expect("it reads");
        found.push(person.is_some());
    }
    found
}

// ----- On a `Surreal`: begin, then commit or cancel (BK 1) ------------------

#[gtest]
fn ok_commits_every_write() {
    let (got, stored) = on_big_stack(async || {
        let db = new_db().await;
        let got = STORAGE
            .in_transaction(&db, async |tx| {
                STORAGE.create(tx, &person("cy")).await?;
                let dee = STORAGE.create(tx, &person("dee")).await?;
                Ok::<_, QueryError>(dee.username)
            })
            .await;
        (got, are_stored(&db, &["cy", "dee"]).await)
    });
    expect_that!(got, ok(eq("dee")));
    expect_that!(stored, elements_are![eq(&true), eq(&true)]);
}

/// `work` reads its own writes before they are committed.
#[gtest]
fn work_sees_its_own_writes() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE
            .in_transaction(&db, async |tx| {
                STORAGE.create(tx, &person("cy")).await?;
                STORAGE.get(tx, &id("cy")).await
            })
            .await
    });
    expect_that!(got, ok(some(eq(&person("cy")))));
}

#[gtest]
fn an_err_from_work_keeps_none_of_its_writes_and_comes_back_unchanged() {
    let (got, stored) = on_big_stack(async || {
        let db = new_db().await;
        let got = STORAGE
            .in_transaction(&db, async |tx| {
                STORAGE.create(tx, &person("cy")).await?;
                Err::<(), _>(CallerError::Stopped)
            })
            .await;
        (got, are_stored(&db, &["cy"]).await)
    });
    expect_that!(got, err(eq(&CallerError::Stopped)));
    expect_that!(stored, elements_are![eq(&false)]);
}

/// A refusal inside `work` reaches the caller as itself, through `?`, and
/// the write before it is not kept.
#[gtest]
fn a_refusal_inside_work_is_the_calls_error_and_undoes_the_writes_before_it() {
    let (got, stored) = on_big_stack(async || {
        let db = new_db().await;
        let got = STORAGE
            .in_transaction(&db, async |tx| {
                STORAGE.create(tx, &person("cy")).await?;
                // `ada` is taken.
                STORAGE
                    .create(
                        tx,
                        &Person {
                            id: id("ada2"),
                            username: "ada".to_string(),
                        },
                    )
                    .await?;
                Ok::<_, QueryError>(())
            })
            .await;
        (got, are_stored(&db, &["cy", "ada2"]).await)
    });
    expect_that!(
        got,
        err(predicate(|error: &QueryError| matches!(
            error,
            QueryError::Refused { refusal, .. } if matches!(**refusal, Refusal::Unique { .. })
        )))
    );
    expect_that!(stored, elements_are![eq(&false), eq(&false)]);
}

/// A panic drops the transaction, and SurrealDB rolls a dropped one back.
/// The call runs as its own task, so the panic ends the task, not the test.
#[gtest]
fn a_panic_in_work_keeps_none_of_its_writes() {
    let (panicked, stored) = on_big_stack(async || {
        let db = new_db().await;
        let task = tokio::spawn({
            let db = db.clone();
            async move {
                STORAGE
                    .in_transaction(&db, async |tx| {
                        STORAGE.create(tx, &person("cy")).await?;
                        panic!("work panics after a write");
                        #[allow(unreachable_code)]
                        Ok::<(), QueryError>(())
                    })
                    .await
            }
        });
        let panicked = task.await.is_err_and(|error| error.is_panic());
        (panicked, are_stored(&db, &["cy"]).await)
    });
    expect_that!(panicked, eq(true));
    expect_that!(stored, elements_are![eq(&false)]);
}

// ----- On a transaction: join, never commit or cancel (BK 2) -----------------

#[gtest]
fn joined_the_outer_commit_keeps_the_inner_writes() {
    let (got, stored) = on_big_stack(async || {
        let db = new_db().await;
        let got = STORAGE
            .in_transaction(&db, async |outer| {
                STORAGE
                    .in_transaction(outer, async |inner| {
                        STORAGE.create(inner, &person("cy")).await?;
                        Ok::<_, QueryError>(())
                    })
                    .await?;
                // Had the inner call committed, the transaction would be
                // over, and this write would fail.
                STORAGE.create(outer, &person("dee")).await?;
                Ok::<_, QueryError>(())
            })
            .await;
        (got, are_stored(&db, &["cy", "dee"]).await)
    });
    expect_that!(got, ok(eq(&())));
    expect_that!(stored, elements_are![eq(&true), eq(&true)]);
}

/// The inner call's `Ok` commits nothing: the outer `Err` undoes it.
#[gtest]
fn joined_the_outer_cancel_drops_the_inner_writes() {
    let (got, stored) = on_big_stack(async || {
        let db = new_db().await;
        let got = STORAGE
            .in_transaction(&db, async |outer| {
                STORAGE
                    .in_transaction(outer, async |inner| {
                        STORAGE.create(inner, &person("cy")).await?;
                        Ok::<_, CallerError>(())
                    })
                    .await?;
                Err::<(), _>(CallerError::Stopped)
            })
            .await;
        (got, are_stored(&db, &["cy"]).await)
    });
    expect_that!(got, err(eq(&CallerError::Stopped)));
    expect_that!(stored, elements_are![eq(&false)]);
}

/// BK 2's warning, pinned: joined, an `Err` cancels nothing, so an outer
/// `work` that carries on and returns `Ok` keeps the inner writes.
#[gtest]
fn joined_an_err_cancels_nothing_so_an_outer_that_carries_on_keeps_the_inner_writes() {
    let (inner_got, stored) = on_big_stack(async || {
        let db = new_db().await;
        let mut inner_got = None;
        STORAGE
            .in_transaction(&db, async |outer| {
                let got = STORAGE
                    .in_transaction(outer, async |inner| {
                        STORAGE.create(inner, &person("cy")).await?;
                        Err::<(), _>(CallerError::Stopped)
                    })
                    .await;
                inner_got = Some(got);
                STORAGE.create(outer, &person("dee")).await?;
                Ok::<_, CallerError>(())
            })
            .await
            .expect("the outer call commits");
        (inner_got, are_stored(&db, &["cy", "dee"]).await)
    });
    expect_that!(inner_got, some(err(eq(&CallerError::Stopped))));
    expect_that!(stored, elements_are![eq(&true), eq(&true)]);
}

/// SurrealDB's own transaction is joined too (BK 5): whoever began it
/// commits or cancels.
#[gtest]
fn a_surrealdb_transaction_is_joined_and_its_owner_decides() {
    let stored = on_big_stack(async || {
        let db = new_db().await;

        let kept = db.clone().begin().await.expect("a transaction");
        STORAGE
            .in_transaction(&kept, async |tx| {
                STORAGE.create(tx, &person("cy")).await?;
                Ok::<_, QueryError>(())
            })
            .await
            .expect("cy is created");
        kept.commit().await.expect("committed");

        let dropped = db.clone().begin().await.expect("a transaction");
        STORAGE
            .in_transaction(&dropped, async |tx| {
                STORAGE.create(tx, &person("dee")).await?;
                Ok::<_, QueryError>(())
            })
            .await
            .expect("dee is created");
        dropped.cancel().await.expect("cancelled");

        are_stored(&db, &["cy", "dee"]).await
    });
    expect_that!(stored, elements_are![eq(&true), eq(&false)]);
}
