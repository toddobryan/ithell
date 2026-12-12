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
//! And `Storage::query`, any SurrealQL through Ithell (BF, `QUERY_PLAN` box
//! 14):
//!
//! - BF 1. `query` returns a builder: `.bind(…)` each value, then `.await`
//!   it for a `Response`, and `take::<T>(index)` each statement's result.
//! - BF 2. A bind the walk refuses is kept, the first one only, and given
//!   back by `.await` as `QueryError::Write`, without sending anything.
//! - BF 3. `take` reads with the walk into any `T: Facet`: a `Vec` for a
//!   `SELECT`, an `Option` for `… FROM ONLY`, a plain value for `RETURN`. A
//!   statement that failed is `Database` (`Refused`, BD, is box 7's).
//! - BF 4. Generic over the connection, as `get` is.
//! - BF 5. The future is `Send`, so an axum handler can hold it.
//!
//! And `Query::bind_table::<M>()` (BH, `QUERY_PLAN` box 14a):
//!
//! - BH 1. It binds `$<name>` to the name of `M`'s table, for
//!   `type::table(…)`.
//! - BH 2. The parameter is the table's name, not the model's.
//! - BH 3. A model with no table is a refused bind, as BF 2's are.
//! - BH 4. It needs only `M: Facet<'static>`.
//!
//! Every row is made with raw SurrealQL, so these tests need nothing but
//! `get`, `get_many` and `query` (`create` is box 8's).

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

/// A model whose table has a name of its own, `classroom` (BH 2).
#[derive(Facet, Clone, Debug, PartialEq)]
struct Room {
    id: Ref<Room>,
    name: String,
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
        .with_table(TableSpec::<Room>::new().with_name("classroom").build())
        .build()
});

const ROWS: &str = "
    CREATE department:cs SET name = 'Computer Science';
    CREATE course:csp SET name = 'AP CSP', department = department:cs;
    CREATE course:csa SET name = 'AP CSA', department = department:cs;
    CREATE course:web SET name = 'Web Design', department = department:cs;
    CREATE classroom:r101 SET name = 'Room 101';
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

// ----- `query` -----------------------------------------------------------------

/// A caller generic over the connection, as apcsp's raw stores will be.
async fn courses_in(db: &impl Connection, department: &str) -> Result<Vec<Course>, QueryError> {
    STORAGE
        .query(
            db,
            "SELECT * FROM course WHERE department = $department ORDER BY name",
        )
        .bind("department", &Ref::<Department>::new(department))
        .await?
        .take(0)
}

/// BF 1 and 3: a bound `Ref` is written by the walk, and a `SELECT`'s rows
/// are read into a `Vec`.
#[gtest]
fn query_takes_a_select_as_a_vec() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        courses_in(&db, "cs").await
    });
    expect_that!(got, ok(elements_are![eq(&csa()), eq(&csp()), eq(&web())]));
}

/// BF 3: `… FROM ONLY` is one record or none, read into an `Option`.
#[gtest]
fn query_takes_from_only_as_an_option() {
    let (found, missing) = on_big_stack(async || {
        let db = new_db().await;
        let mut found = STORAGE
            .query(&db, "SELECT * FROM ONLY $id")
            .bind("id", &Ref::<Course>::new("csp"))
            .await
            .expect("it runs");
        let mut missing = STORAGE
            .query(&db, "SELECT * FROM ONLY $id")
            .bind("id", &Ref::<Course>::new("nope"))
            .await
            .expect("it runs");
        (
            found.take::<Option<Course>>(0),
            missing.take::<Option<Course>>(0),
        )
    });
    expect_that!(found, ok(some(eq(&csp()))));
    expect_that!(missing, ok(none()));
}

/// BF 3: what is not a record is read as what it is.
#[gtest]
fn query_takes_plain_values() {
    let (names, sum) = on_big_stack(async || {
        let db = new_db().await;
        let mut response = STORAGE
            .query(
                &db,
                "SELECT VALUE name FROM course ORDER BY name; RETURN $n + 1",
            )
            .bind("n", &41_i64)
            .await
            .expect("it runs");
        (response.take::<Vec<String>>(0), response.take::<i64>(1))
    });
    expect_that!(
        names,
        ok(elements_are![eq("AP CSA"), eq("AP CSP"), eq("Web Design")])
    );
    expect_that!(sum, ok(eq(&42)));
}

/// BF 1 and 3: a bound model goes through the write walk, and comes back
/// through the read walk unchanged.
#[gtest]
fn a_bound_model_round_trips() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE
            .query(&db, "RETURN $course")
            .bind("course", &course("ai", "AI"))
            .await?
            .take::<Course>(0)
    });
    expect_that!(got, ok(eq(&course("ai", "AI"))));
}

/// BF 3: each statement is taken by its index, in any order.
#[gtest]
fn each_statement_is_taken_by_its_index() {
    let (count, second, first) = on_big_stack(async || {
        let db = new_db().await;
        let mut response = STORAGE
            .query(&db, "SELECT * FROM ONLY $first; SELECT * FROM ONLY $second")
            .bind("first", &Ref::<Course>::new("csp"))
            .bind("second", &Ref::<Course>::new("csa"))
            .await
            .expect("it runs");
        let count = response.num_statements();
        let second = response.take::<Course>(1);
        let first = response.take::<Course>(0);
        (count, second, first)
    });
    expect_that!(count, eq(2));
    expect_that!(second, ok(eq(&csa())));
    expect_that!(first, ok(eq(&csp())));
}

/// BF 2: the walk's refusal comes back from `.await`, with its message
/// unchanged (E4), and the query was never sent: its `CREATE` did not run.
#[gtest]
fn a_refused_bind_is_a_write_error_and_nothing_is_sent() {
    let (got, created) = on_big_stack(async || {
        let db = new_db().await;
        let got = STORAGE
            .query(
                &db,
                "CREATE course:ai SET name = 'AI', department = department:cs; RETURN $id",
            )
            .bind("id", &Ref::<Course>::default())
            .await
            .map(|response| response.num_statements());
        let created = STORAGE.get(&db, &Ref::<Course>::new("ai")).await;
        (got, created)
    });
    expect_that!(
        got,
        err(is_write().and(displays_as(eq(
            "`Ref<Course>`: a `Ref<Course>` with no key; only a model's own id may have none, \
             before it is saved"
        ))))
    );
    expect_that!(created, ok(none()));
}

/// BF 2: of two refused binds, the first is the one given back, and a bind
/// that works after it does not clear it.
#[gtest]
fn the_first_refused_bind_is_the_one_given_back() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE
            .query(&db, "RETURN [$a, $b, $c]")
            .bind("a", &Ref::<Untabled>::new("u1"))
            .bind("b", &Ref::<Course>::default())
            .bind("c", &Ref::<Course>::new("csp"))
            .await
            .map(|response| response.num_statements())
    });
    expect_that!(
        got,
        err(is_write().and(displays_as(eq(
            "`Ref<Untabled>` refers to `Untabled`, which has no table; add one with \
             `with_table(…)`"
        ))))
    );
}

/// BF 3: a statement that failed is a `Database` error from its own `take`,
/// and the others can still be taken. `THROW` is not one of BD's refusals.
#[gtest]
fn a_failed_statement_is_a_database_error_from_take() {
    let (failed, fine) = on_big_stack(async || {
        let db = new_db().await;
        let mut response = STORAGE
            .query(&db, "RETURN 1; THROW 'boom'")
            .await
            .expect("it runs");
        (response.take::<i64>(1), response.take::<i64>(0))
    });
    expect_that!(failed, err(is_database()));
    expect_that!(fine, ok(eq(&1)));
}

/// BF 3: the read walk's refusal names the field, as `get`'s does.
#[gtest]
fn take_of_a_row_the_walk_cannot_read_is_a_read_error() {
    let got = on_big_stack(async || {
        let db = new_db_without_schema().await;
        STORAGE
            .query(&db, "SELECT * FROM ONLY course:bad")
            .await?
            .take::<Course>(0)
    });
    expect_that!(
        got,
        err(is_read().and(displays_as(eq(
            "`Course.name`: expected a string, found a number"
        ))))
    );
}

/// BF 4: apcsp's connection is a `Surreal<Any>`.
#[gtest]
fn query_through_the_any_engine() {
    let got = on_big_stack(async || {
        let db = surrealdb::engine::any::connect("mem://")
            .await
            .expect("an in-memory database");
        let db = prepared(db).await;
        courses_in(&db, "cs").await
    });
    expect_that!(got, ok(elements_are![eq(&csa()), eq(&csp()), eq(&web())]));
}

/// BF 4: inside a transaction, `query` sees what the transaction wrote, and
/// once it is cancelled, nothing else does.
#[gtest]
fn query_runs_inside_a_transaction() {
    let (inside, after) = on_big_stack(async || {
        let db = new_db().await;
        let transaction = db.clone().begin().await.expect("a transaction");
        transaction
            .query("CREATE department:art SET name = 'Art'")
            .query("CREATE course:paint SET name = 'Painting', department = department:art")
            .await
            .expect("it parses");
        let inside = courses_in(&transaction, "art").await;
        transaction.cancel().await.expect("cancelled");
        let after = courses_in(&db, "art").await;
        (inside, after)
    });
    expect_that!(
        inside,
        ok(elements_are![eq(&Course {
            id: Ref::new("paint"),
            name: "Painting".to_string(),
            department: Ref::new("art"),
        })])
    );
    expect_that!(after, ok(is_empty()));
}

/// BF 5: the future `.await` runs, and the `Response` it gives, are `Send`,
/// so an axum handler can hold them across an `.await`. A compile-time
/// check: it fails to build, not to run.
#[gtest]
fn the_future_and_the_response_are_send() {
    fn is_send<T: Send>(_: &T) {}
    on_big_stack(async || {
        let db = new_db().await;
        let future = STORAGE.query(&db, "RETURN 1").into_future();
        is_send(&future);
        let response = future.await.expect("it runs");
        is_send(&response);
    });
}

/// A `Query`'s `Debug` leaves its bound values out: apcsp binds password
/// hashes (`set_password`), and a debug print or log must not show them.
#[gtest]
fn a_query_s_debug_leaves_out_bound_values() {
    let printed = on_big_stack(async || {
        let db = new_db().await;
        let query = STORAGE
            .query(&db, "RETURN $hash")
            .bind("hash", &"not-for-the-logs".to_string());
        format!("{query:?}")
    });
    expect_that!(printed, not(contains_substring("not-for-the-logs")));
}

/// A `Response`'s `Debug` leaves out its rows, and its errors too, since
/// SurrealDB's messages quote values (an `ASSERT`'s "Found '…' for field"):
/// a row read back from apcsp's `user` table holds a password hash.
#[gtest]
fn a_response_s_debug_leaves_out_rows_and_errors() {
    let printed = on_big_stack(async || {
        let db = new_db().await;
        let response = STORAGE
            .query(
                &db,
                "CREATE course:secret SET name = 'not-for-the-logs', department = department:cs; \
                 THROW 'not-for-the-logs either'",
            )
            .await
            .expect("it runs");
        format!("{response:?}")
    });
    expect_that!(printed, eq("Response { statements: 2, .. }"));
}

// ----- `bind_table` (BH) -------------------------------------------------------

/// The message BH 3 proposes for a model with no table.
const NO_TABLE_TO_BIND: &str = "`Untabled` has no table to bind; add one with `with_table(…)`";

/// BH 1: the name is bound, as a string, under the name itself.
#[gtest]
fn bind_table_binds_the_table_name_under_its_own_name() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE
            .query(&db, "RETURN $course")
            .bind_table::<Course>()
            .await?
            .take::<String>(0)
    });
    expect_that!(got, ok(eq("course")));
}

/// BH 1: what it is for, a table read through `type::table(…)`.
#[gtest]
fn a_bound_table_is_read_through_type_table() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE
            .query(
                &db,
                "SELECT * FROM type::table($course) WHERE department = $department ORDER BY name",
            )
            .bind_table::<Course>()
            .bind("department", &Ref::<Department>::new("cs"))
            .await?
            .take::<Vec<Course>>(0)
    });
    expect_that!(got, ok(elements_are![eq(&csa()), eq(&csp()), eq(&web())]));
}

/// BH 1: each table a query reads is bound beside the others, a subquery's
/// too, as apcsp's schedule queries need.
#[gtest]
fn several_tables_are_bound_in_one_query() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE
            .query(
                &db,
                "SELECT VALUE name FROM type::table($course) \
                 WHERE department IN \
                     (SELECT VALUE id FROM type::table($department) \
                      WHERE name = 'Computer Science') \
                 ORDER BY name",
            )
            .bind_table::<Course>()
            .bind_table::<Department>()
            .await?
            .take::<Vec<String>>(0)
    });
    expect_that!(
        got,
        ok(elements_are![eq("AP CSA"), eq("AP CSP"), eq("Web Design")])
    );
}

/// BH 2: `Room`'s table is `classroom`, so that is both the parameter and
/// the name bound to it.
#[gtest]
fn a_table_with_a_name_of_its_own_is_bound_under_that_name() {
    let (name, rooms) = on_big_stack(async || {
        let db = new_db().await;
        let mut response = STORAGE
            .query(
                &db,
                "RETURN $classroom; SELECT VALUE name FROM type::table($classroom)",
            )
            .bind_table::<Room>()
            .await
            .expect("it runs");
        (response.take::<String>(0), response.take::<Vec<String>>(1))
    });
    expect_that!(name, ok(eq("classroom")));
    expect_that!(rooms, ok(elements_are![eq("Room 101")]));
}

/// BH 3: given back by `.await`, and the query was never sent: its `CREATE`
/// did not run. BH 4: `Untabled` has no table, yet this compiles, since
/// `bind_table` needs only `Facet`.
#[gtest]
fn bind_table_of_a_type_with_no_table_is_a_write_error_and_nothing_is_sent() {
    let (got, created) = on_big_stack(async || {
        let db = new_db().await;
        let got = STORAGE
            .query(
                &db,
                "CREATE course:ai SET name = 'AI', department = department:cs; \
                 RETURN $untabled",
            )
            .bind_table::<Untabled>()
            .await
            .map(|response| response.num_statements());
        let created = STORAGE.get(&db, &Ref::<Course>::new("ai")).await;
        (got, created)
    });
    expect_that!(got, err(is_write().and(displays_as(eq(NO_TABLE_TO_BIND)))));
    expect_that!(created, ok(none()));
}

/// BH 3, with BF 2: one refusal is kept, the first, whether `bind` or
/// `bind_table` made it.
#[gtest]
fn the_first_refusal_is_kept_across_bind_and_bind_table() {
    let (table_first, bind_first) = on_big_stack(async || {
        let db = new_db().await;
        let table_first = STORAGE
            .query(&db, "RETURN [$untabled, $id]")
            .bind_table::<Untabled>()
            .bind("id", &Ref::<Course>::default())
            .await
            .map(|response| response.num_statements());
        let bind_first = STORAGE
            .query(&db, "RETURN [$id, $untabled]")
            .bind("id", &Ref::<Course>::default())
            .bind_table::<Untabled>()
            .await
            .map(|response| response.num_statements());
        (table_first, bind_first)
    });
    expect_that!(
        table_first,
        err(is_write().and(displays_as(eq(NO_TABLE_TO_BIND))))
    );
    expect_that!(
        bind_first,
        err(is_write().and(displays_as(eq(
            "`Ref<Course>`: a `Ref<Course>` with no key; only a model's own id may have none, \
             before it is saved"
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
