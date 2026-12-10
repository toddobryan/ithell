//! `Storage::get` and `Storage::get_many`, with `QueryError` and the
//! `Connection` trait (`ITHELL_DECISIONS.md` AX to AZ, and BB for the
//! details, numbered here as Todd decided them, E1 to E6):
//!
//! - E1. Both are async methods on `Storage`, given the connection, needing
//!   only `T: Facet<'static>`: binding the `Ref` goes through the write
//!   walk, which finds `T`'s table in the `Storage`.
//! - E2. The connection is anything that implements `ithell::Connection`:
//!   `Surreal<C>` and the SDK's `Transaction<C>`. The SDK's own
//!   `Connection`, the engine (the `C` in `Surreal<C>`), is not one a dev
//!   using Ithell needs to name; only these tests' setup does, in full.
//! - E3. `get_many` does what `SELECT * FROM $ids` does: the ids' order,
//!   a missing id skipped, a repeated one read twice.
//! - E4. `QueryError` is a public enum, `Database`, `Write` and `Read` (and
//!   `Refused`, box 8's); its message is the inner error's, unchanged; `?`
//!   converts each inner error into it.
//! - E5. The errors pinned below.
//!
//! Every row is made with raw SurrealQL, so these tests need nothing but
//! `get` and `get_many` (`create` is box 8's).

use std::sync::LazyLock;

use cet::Ref;
use facet::Facet;
use googletest::prelude::*;
use ithell::{Connection, QueryError, Storage, StorageSpec, TableSpec};
use surrealdb::Surreal;
use surrealdb::engine::local::{Db, Mem};
use surrealdb_types::Value;

// ----- The models, the `Storage` and the rows -------------------------------

#[derive(Facet, Clone, Debug, PartialEq)]
struct Department {
    id: Ref<Department>,
    name: String,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Course {
    id: Ref<Course>,
    name: String,
    department: Ref<Department>,
}

/// A model with no table in [`STORAGE`].
#[derive(Facet, Clone, Debug, PartialEq)]
struct Untabled {
    id: Ref<Untabled>,
}

static STORAGE: LazyLock<Storage> = LazyLock::new(|| {
    StorageSpec::new()
        .with_table(TableSpec::<Department>::new().build())
        .with_table(TableSpec::<Course>::new().build())
        .build()
});

const ROWS: &str = "
    CREATE department:cs SET name = 'Computer Science';
    CREATE course:csp SET name = 'AP CSP', department = department:cs;
    CREATE course:csa SET name = 'AP CSA', department = department:cs;
    CREATE course:web SET name = 'Web Design', department = department:cs;
";

/// A row whose `name` is a number, which only a database without the
/// schema would take.
const BAD_ROW: &str = "CREATE course:bad SET name = 5, department = department:cs;";

fn course(key: &str, name: &str) -> Course {
    Course {
        id: Ref::new(key),
        name: name.to_string(),
        department: Ref::new("cs"),
    }
}

fn csp() -> Course {
    course("csp", "AP CSP")
}

fn csa() -> Course {
    course("csa", "AP CSA")
}

fn web() -> Course {
    course("web", "Web Design")
}

fn refs(keys: &[&str]) -> Vec<Ref<Course>> {
    keys.iter().map(|key| Ref::new(*key)).collect()
}

/// A caller generic over the connection, as apcsp's stores are: Ithell's
/// `Connection` can be named, and taken as `&impl Connection`.
async fn course_by_key(db: &impl Connection, key: &str) -> Result<Option<Course>, QueryError> {
    STORAGE.get(db, &Ref::new(key)).await
}

// ----- The database ----------------------------------------------------------

/// The embedded engine's stack, in a debug build, outgrows the 2 MiB a test
/// thread has (as in `tests/schema.rs`).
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
async fn run<C: surrealdb::Connection>(db: &Surreal<C>, sql: &str) {
    let mut response = db.query(sql).await.expect("it parses");
    for index in 0..response.num_statements() {
        if let Err(error) = response.take::<Value>(index) {
            panic!("SurrealDB refused statement {index} of:\n{sql}\n{error}");
        }
    }
}

/// `db`, in namespace and database `test`, with [`STORAGE`]'s schema and
/// [`ROWS`].
async fn prepared<C: surrealdb::Connection>(db: Surreal<C>) -> Surreal<C> {
    db.use_ns("test").use_db("test").await.expect("a database");
    run(&db, &STORAGE.schema()).await;
    run(&db, ROWS).await;
    db
}

/// A new in-memory database with the schema and [`ROWS`].
async fn new_db() -> Surreal<Db> {
    prepared(
        Surreal::new::<Mem>(())
            .await
            .expect("an in-memory database"),
    )
    .await
}

/// A new in-memory database with [`ROWS`] and [`BAD_ROW`], but no schema,
/// so nothing stops a row the walk cannot read.
async fn new_db_without_schema() -> Surreal<Db> {
    let db = Surreal::new::<Mem>(())
        .await
        .expect("an in-memory database");
    db.use_ns("test").use_db("test").await.expect("a database");
    run(&db, ROWS).await;
    run(&db, BAD_ROW).await;
    db
}

// ----- Matchers for `QueryError`'s variants ---------------------------------

fn is_database<'a>() -> impl Matcher<&'a QueryError> {
    predicate(|error: &QueryError| matches!(error, QueryError::Database(_))).with_description(
        "is a `QueryError::Database`",
        "isn't a `QueryError::Database`",
    )
}

fn is_write<'a>() -> impl Matcher<&'a QueryError> {
    predicate(|error: &QueryError| matches!(error, QueryError::Write(_)))
        .with_description("is a `QueryError::Write`", "isn't a `QueryError::Write`")
}

fn is_read<'a>() -> impl Matcher<&'a QueryError> {
    predicate(|error: &QueryError| matches!(error, QueryError::Read(_)))
        .with_description("is a `QueryError::Read`", "isn't a `QueryError::Read`")
}

// ----- `get` -----------------------------------------------------------------

#[gtest]
fn get_reads_a_stored_model() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.get(&db, &Ref::<Course>::new("csp")).await
    });
    expect_that!(got, ok(some(eq(&csp()))));
}

#[gtest]
fn get_of_a_missing_id_is_none() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.get(&db, &Ref::<Course>::new("nope")).await
    });
    expect_that!(got, ok(none()));
}

/// E5: the write walk's own refusal, with its message unchanged (E4).
#[gtest]
fn get_with_a_ref_with_no_key_is_a_write_error() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.get(&db, &Ref::<Course>::default()).await
    });
    expect_that!(
        got,
        err(is_write().and(displays_as(eq(
            "`Ref<Course>`: a `Ref<Course>` with no key; only a model's own id may have none, \
             before it is saved"
        ))))
    );
}

/// E5: E1's bound is only `Facet`, so a type with no table compiles, and
/// the write walk refuses it.
#[gtest]
fn get_of_a_type_with_no_table_is_a_write_error() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.get(&db, &Ref::<Untabled>::new("u1")).await
    });
    expect_that!(
        got,
        err(is_write().and(displays_as(eq(
            "`Ref<Untabled>` refers to `Untabled`, which has no table; add one with \
             `with_table(…)`"
        ))))
    );
}

/// E5: the read walk's refusal names the field, with its message unchanged.
#[gtest]
fn get_of_a_row_the_walk_cannot_read_is_a_read_error() {
    let got = on_big_stack(async || {
        let db = new_db_without_schema().await;
        STORAGE.get(&db, &Ref::<Course>::new("bad")).await
    });
    expect_that!(
        got,
        err(is_read().and(displays_as(eq(
            "`Course.name`: expected a string, found a number"
        ))))
    );
}

/// What SurrealDB itself refuses: here, a query with no namespace chosen.
#[gtest]
fn get_without_a_namespace_is_a_database_error() {
    let got = on_big_stack(async || {
        let db = Surreal::new::<Mem>(())
            .await
            .expect("an in-memory database");
        STORAGE.get(&db, &Ref::<Course>::new("csp")).await
    });
    expect_that!(got, err(is_database()));
}

/// E2: apcsp's connection is a `Surreal<Any>`.
#[gtest]
fn get_through_the_any_engine() {
    let got = on_big_stack(async || {
        let db = surrealdb::engine::any::connect("mem://")
            .await
            .expect("an in-memory database");
        let db = prepared(db).await;
        course_by_key(&db, "csa").await
    });
    expect_that!(got, ok(some(eq(&csa()))));
}

/// E2: inside a transaction, `get` sees what the transaction wrote, and
/// once it is cancelled, nothing else does: the query ran IN the
/// transaction, not beside it.
#[gtest]
fn get_runs_inside_a_transaction() {
    let (inside, after) = on_big_stack(async || {
        let db = new_db().await;
        let transaction = db.clone().begin().await.expect("a transaction");
        transaction
            .query("CREATE course:ai SET name = 'AI', department = department:cs")
            .await
            .expect("it parses")
            .take::<Value>(0)
            .expect("created");
        let inside = course_by_key(&transaction, "ai").await;
        transaction.cancel().await.expect("cancelled");
        let after = course_by_key(&db, "ai").await;
        (inside, after)
    });
    expect_that!(inside, ok(some(eq(&course("ai", "AI")))));
    expect_that!(after, ok(none()));
}

// ----- `get_many` ------------------------------------------------------------

/// E3.
#[gtest]
fn get_many_reads_in_the_order_given() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.get_many(&db, &refs(&["web", "csp", "csa"])).await
    });
    expect_that!(got, ok(elements_are![eq(&web()), eq(&csp()), eq(&csa())]));
}

/// E3.
#[gtest]
fn get_many_skips_a_missing_id() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.get_many(&db, &refs(&["csp", "nope", "csa"])).await
    });
    expect_that!(got, ok(elements_are![eq(&csp()), eq(&csa())]));
}

/// E3.
#[gtest]
fn get_many_reads_a_repeated_id_twice() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.get_many(&db, &refs(&["csp", "csa", "csp"])).await
    });
    expect_that!(got, ok(elements_are![eq(&csp()), eq(&csa()), eq(&csp())]));
}

/// E3.
#[gtest]
fn get_many_of_no_ids_is_empty() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.get_many::<Course>(&db, &[]).await
    });
    expect_that!(got, ok(is_empty()));
}

/// E5. Where the walk says the empty `Ref` is depends on how the ids are
/// bound, so only the refusal itself is pinned.
#[gtest]
fn get_many_with_a_ref_with_no_key_is_a_write_error() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE
            .get_many(&db, &[Ref::<Course>::new("csp"), Ref::default()])
            .await
    });
    expect_that!(
        got,
        err(is_write().and(displays_as(contains_substring(
            "a `Ref<Course>` with no key; only a model's own id may have none, before it is saved"
        ))))
    );
}

/// E5.
#[gtest]
fn get_many_of_a_type_with_no_table_is_a_write_error() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.get_many(&db, &[Ref::<Untabled>::new("u1")]).await
    });
    expect_that!(
        got,
        err(is_write().and(displays_as(contains_substring(
            "refers to `Untabled`, which has no table; add one with `with_table(…)`"
        ))))
    );
}

/// E5: each row is read as its own `Course`, so the message names the
/// model's field, as `get`'s does, and not a place in a list.
#[gtest]
fn get_many_of_a_row_the_walk_cannot_read_is_a_read_error() {
    let got = on_big_stack(async || {
        let db = new_db_without_schema().await;
        STORAGE.get_many(&db, &refs(&["csp", "bad"])).await
    });
    expect_that!(
        got,
        err(is_read().and(displays_as(eq(
            "`Course.name`: expected a string, found a number"
        ))))
    );
}

// ----- `QueryError` ------------------------------------------------------------

/// E4: `?` converts each inner error, keeping its message.
#[gtest]
fn the_question_mark_converts_each_error() {
    fn write() -> Result<Value, QueryError> {
        Ok(STORAGE.to_value(&Ref::<Course>::default())?)
    }
    fn read() -> Result<Course, QueryError> {
        Ok(STORAGE.from_value::<Course>(Value::Bool(true))?)
    }
    fn database(error: surrealdb::Error) -> QueryError {
        error.into()
    }
    let _ = database;

    expect_that!(
        write(),
        err(is_write().and(displays_as(eq(
            "`Ref<Course>`: a `Ref<Course>` with no key; only a model's own id may have none, \
             before it is saved"
        ))))
    );
    expect_that!(
        read(),
        err(is_read().and(displays_as(eq(
            "`Course`: expected an object, found a bool"
        ))))
    );
}

/// E4: a `QueryError` is a `std::error::Error` that can cross threads, so
/// apcsp's `anyhow` and an async server can carry it.
#[gtest]
fn a_query_error_is_a_std_error() {
    fn takes<E: std::error::Error + Send + Sync + 'static>() {}
    takes::<QueryError>();
}
