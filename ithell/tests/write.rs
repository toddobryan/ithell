//! `Storage::create`, `Storage::relate` and `QueryError::Refused`
//! (`QUERY_PLAN.md` box 7; `ITHELL_DECISIONS.md` AX, H, BD and BE).
//!
//! Recreated on msa2 (2026-12-12) from the decisions, since the first
//! version (`7156147`) is unpushed on nanoT1: revert that commit there
//! rather than merging the two.
//!
//! - `create(&db, &T) -> T` writes `CREATE ONLY $table CONTENT $value`: a
//!   new model's keyless id is left out and the database makes the key; a
//!   key given is kept; the `computed` fields are not sent, and the model
//!   given back has the values the database set (H).
//! - `relate(&db, &E) -> E` writes `INSERT RELATION INTO $table $value`,
//!   its ends from the fields renamed `in` and `out`.
//! - Both need only `T: Facet<'static>` (BE 2): a type with no table is the
//!   walk's `Write` error.
//! - What a user's input can cause is `QueryError::Refused { refusal,
//!   source }` (BD 1, 2, 5): its message is Ithell's own (BE 1, pinned
//!   below, one test per kind), naming the Rust field and, when it differs,
//!   the stored one (BD 4); SurrealDB's error is its `source()`. `query`'s
//!   `take` maps refusals too (BF 3), which is how the two kinds `create`
//!   cannot cause, `Referenced` and `Readonly`, are tested here.
//! - What means the model and the schema disagree stays `Database` (BD 1).

use std::error::Error as _;
use std::sync::LazyLock;

use cet::Ref;
use chrono::{DateTime, Utc};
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
    #[facet(cet_storage::unique)]
    username: String,
    /// Must not be empty: Ithell asserts it of every `String`.
    name: String,
    /// Stored as `label`, and must not be empty: a refusal names both.
    #[facet(rename = "label")]
    nickname: String,
    /// Set once, never changed.
    #[facet(cet_storage::readonly)]
    joined: u32,
    /// `$value ?? 'database'`: the database's value only if none was sent,
    /// so the test can see whether `create` sent it.
    #[facet(cet_storage::computed)]
    origin: String,
    /// `time::now()`, as apcsp's `created_at`.
    #[facet(cet_storage::readonly, cet_storage::computed)]
    created_at: DateTime<Utc>,
}

/// Refers to a `Person`, whose deletion it rejects.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Pet {
    id: Ref<Pet>,
    name: String,
    owner: Ref<Person>,
}

/// Two fields unique together.
#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(cet_storage::unique_together(a, b))]
struct Pair {
    id: Ref<Pair>,
    a: String,
    b: String,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Teacher {
    id: Ref<Teacher>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Section {
    id: Ref<Section>,
}

/// An `ENFORCED` edge, its ends renamed `in` and `out` as apcsp's are.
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
                .build(),
        )
        .with_table(
            TableSpec::<Pet>::new()
                .with_on_delete("owner", OnDelete::Reject)
                .build(),
        )
        .with_table(TableSpec::<Pair>::new().build())
        .with_table(TableSpec::<Teacher>::new().build())
        .with_table(TableSpec::<Section>::new().build())
        .with_table(TableSpec::<Teaches>::new().relation().enforced().build())
        .build()
});

/// What the refusals clash with, written raw so these tests need only the
/// call under test.
const ROWS: &str = "
    CREATE person:ada CONTENT { username: 'ada', name: 'Ada', label: 'A', joined: 2020 };
    CREATE pet:rex CONTENT { name: 'Rex', owner: person:ada };
    CREATE pair:p1 CONTENT { a: '1', b: '2' };
    CREATE teacher:t1;
    CREATE section:s1;
";

/// A person to create: `key` empty for a keyless id. `origin` and
/// `created_at` hold what the database must replace.
fn person(key: &str, username: &str) -> Person {
    Person {
        id: Ref::new(key),
        username: username.to_string(),
        name: "Someone".to_string(),
        nickname: "S".to_string(),
        joined: 2026,
        origin: "rust".to_string(),
        created_at: DateTime::<Utc>::default(),
    }
}

fn teaches(teacher: &str, section: &str) -> Teaches {
    Teaches {
        id: Ref::default(),
        since: Some(2024),
        teacher: Ref::new(teacher),
        section: Ref::new(section),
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

// ----- Matchers for `QueryError`'s variants ---------------------------------

fn is_write<'a>() -> impl Matcher<&'a QueryError> {
    predicate(|error: &QueryError| matches!(error, QueryError::Write(_)))
        .with_description("is a `QueryError::Write`", "isn't a `QueryError::Write`")
}

fn is_database<'a>() -> impl Matcher<&'a QueryError> {
    predicate(|error: &QueryError| matches!(error, QueryError::Database(_))).with_description(
        "is a `QueryError::Database`",
        "isn't a `QueryError::Database`",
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

// ----- `create` ----------------------------------------------------------------

/// H, with B: a keyless id is not sent, and the database makes the key.
#[gtest]
fn create_gives_a_keyless_id_a_key() {
    let (created, stored) = on_big_stack(async || {
        let db = new_db().await;
        let created = STORAGE
            .create(&db, &person("", "cy"))
            .await
            .expect("it is created");
        let stored = STORAGE.get(&db, &created.id).await;
        (created, stored)
    });
    expect_that!(created.id.has_key(), eq(true));
    expect_that!(created.username, eq("cy"));
    expect_that!(stored, ok(some(eq(&created))));
}

/// A key given is the record's.
#[gtest]
fn create_keeps_a_key_given() {
    let created = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.create(&db, &person("cy", "cy")).await
    });
    expect_that!(created, ok(field!(Person.id, eq(&Ref::new("cy")))));
}

/// H trap 1: a `computed` field is not sent (`origin` would keep "rust"),
/// and the model given back has what the database set.
#[gtest]
fn create_leaves_out_computed_fields_and_gives_back_the_databases_values() {
    let created = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.create(&db, &person("cy", "cy")).await
    });
    expect_that!(
        created,
        ok(all!(
            field!(Person.origin, eq("database")),
            field!(Person.created_at, not(eq(&DateTime::<Utc>::default()))),
            field!(Person.joined, eq(&2026)),
        ))
    );
}

/// BE 2: the bound is only `Facet`, so this compiles, and the walk refuses
/// it, with its message unchanged.
#[gtest]
fn create_of_a_type_with_no_table_is_a_write_error() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.create(&db, &Untabled { id: Ref::new("u1") }).await
    });
    expect_that!(got, err(is_write()));
}

/// apcsp's `create_user` makes three records in one transaction: inside it
/// each is there, and once it is cancelled, none is.
#[gtest]
fn creates_in_a_transaction_are_undone_together_when_it_is_cancelled() {
    let (inside, after) = on_big_stack(async || {
        let db = new_db().await;
        let transaction = db.clone().begin().await.expect("a transaction");
        let cy = STORAGE
            .create(&transaction, &person("cy", "cy"))
            .await
            .expect("cy is created");
        STORAGE
            .create(
                &transaction,
                &Pet {
                    id: Ref::new("tom"),
                    name: "Tom".to_string(),
                    owner: cy.id.clone(),
                },
            )
            .await
            .expect("tom is created");
        STORAGE
            .create(
                &transaction,
                &Pair {
                    id: Ref::new("p2"),
                    a: "3".to_string(),
                    b: "4".to_string(),
                },
            )
            .await
            .expect("p2 is created");
        let inside = (
            STORAGE.get(&transaction, &Ref::<Person>::new("cy")).await,
            STORAGE.get(&transaction, &Ref::<Pet>::new("tom")).await,
            STORAGE.get(&transaction, &Ref::<Pair>::new("p2")).await,
        );
        transaction.cancel().await.expect("cancelled");
        let after = (
            STORAGE.get(&db, &Ref::<Person>::new("cy")).await,
            STORAGE.get(&db, &Ref::<Pet>::new("tom")).await,
            STORAGE.get(&db, &Ref::<Pair>::new("p2")).await,
        );
        (inside, after)
    });
    expect_that!(inside.0, ok(some(anything())));
    expect_that!(inside.1, ok(some(anything())));
    expect_that!(inside.2, ok(some(anything())));
    expect_that!(after.0, ok(none()));
    expect_that!(after.1, ok(none()));
    expect_that!(after.2, ok(none()));
}

// ----- `relate` ----------------------------------------------------------------

/// The ends come from the fields renamed `in` and `out`, and the edge given
/// back has its new key and its own fields.
#[gtest]
fn relate_inserts_an_edge_between_its_ends() {
    let (related, sections) = on_big_stack(async || {
        let db = new_db().await;
        let related = STORAGE.relate(&db, &teaches("t1", "s1")).await;
        let sections = STORAGE
            .query(&db, "SELECT VALUE out FROM teaches WHERE in = $teacher")
            .bind("teacher", &Ref::<Teacher>::new("t1"))
            .await
            .expect("it runs")
            .take::<Vec<Ref<Section>>>(0);
        (related, sections)
    });
    expect_that!(
        related,
        ok(all!(
            predicate(|edge: &Teaches| edge.id.has_key()),
            field!(Teaches.since, some(eq(&2024))),
            field!(Teaches.teacher, eq(&Ref::new("t1"))),
            field!(Teaches.section, eq(&Ref::new("s1"))),
        ))
    );
    expect_that!(sections, ok(elements_are![eq(&Ref::new("s1"))]));
}

/// BE 2, as for `create`.
#[gtest]
fn relate_of_a_type_with_no_table_is_a_write_error() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.relate(&db, &Untabled { id: Ref::new("u1") }).await
    });
    expect_that!(got, err(is_write()));
}

/// BD 4: SurrealDB does not say which end is missing, but Ithell knows what
/// it sent, so it names the field, Rust's name and the table's.
#[gtest]
fn an_enforced_edge_to_a_missing_out_end_is_refused_naming_it() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.relate(&db, &teaches("t1", "nope")).await
    });
    expect_that!(
        got,
        err(
            is_refused("MissingEnd", |r| matches!(r, Refusal::MissingEnd { .. })).and(displays_as(
                eq(
                    "The record in field `Teaches.section` (renamed to `out` in the table), \
                     `section:nope`, does not exist"
                )
            ))
        )
    );
}

#[gtest]
fn an_enforced_edge_to_a_missing_in_end_is_refused_naming_it() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.relate(&db, &teaches("nope", "s1")).await
    });
    expect_that!(
        got,
        err(
            is_refused("MissingEnd", |r| matches!(r, Refusal::MissingEnd { .. })).and(displays_as(
                eq(
                    "The record in field `Teaches.teacher` (renamed to `in` in the table), \
                     `teacher:nope`, does not exist"
                )
            ))
        )
    );
}

// ----- `Refused`, one test per kind (BD 3, BE 1) ------------------------------

#[gtest]
fn an_assertion_is_refused_naming_the_field() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        let mut nameless = person("cy", "cy");
        nameless.name = String::new();
        STORAGE.create(&db, &nameless).await
    });
    expect_that!(
        got,
        err(
            is_refused("Assert", |r| matches!(r, Refusal::Assert { .. })).and(displays_as(eq(
                "The value in field `Person.name` does not pass its assertion: $value != ''"
            )))
        )
    );
}

/// BD 4: the Rust name, and the stored one beside it.
#[gtest]
fn an_assertion_on_a_renamed_field_names_both_names() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        let mut unnicknamed = person("cy", "cy");
        unnicknamed.nickname = String::new();
        STORAGE.create(&db, &unnicknamed).await
    });
    expect_that!(
        got,
        err(
            is_refused("Assert", |r| matches!(r, Refusal::Assert { .. })).and(displays_as(eq(
                "The value in field `Person.nickname` (renamed to `label` in the table) does not \
                 pass its assertion: $value != ''"
            )))
        )
    );
}

#[gtest]
fn a_unique_field_is_refused_naming_the_record_that_has_it() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.create(&db, &person("bob", "ada")).await
    });
    expect_that!(
        got,
        err(
            is_refused("Unique", |r| matches!(r, Refusal::Unique { .. })).and(displays_as(eq(
                "Another `Person` (`person:ada`) already has this value in field `Person.username`"
            )))
        )
    );
}

#[gtest]
fn two_fields_unique_together_are_refused_naming_both() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE
            .create(
                &db,
                &Pair {
                    id: Ref::new("p2"),
                    a: "1".to_string(),
                    b: "2".to_string(),
                },
            )
            .await
    });
    expect_that!(
        got,
        err(
            is_refused("Unique", |r| matches!(r, Refusal::Unique { .. })).and(displays_as(eq(
                "Another `Pair` (`pair:p1`) already has these values in fields `Pair.a` and \
                 `Pair.b`"
            )))
        )
    );
}

/// The refused value sits inside SurrealDB's sentence, and may hold the
/// sentence's own words: it is read around, from both ends, so the record
/// named is the one that has the value, not one the value names.
#[gtest]
fn a_unique_value_holding_the_sentences_words_still_names_the_right_record() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        let tricky = "x', with record `pet:rex`";
        STORAGE
            .create(&db, &person("cy", tricky))
            .await
            .expect("cy is created");
        STORAGE.create(&db, &person("dee", tricky)).await
    });
    expect_that!(
        got,
        err(
            is_refused("Unique", |r| matches!(r, Refusal::Unique { .. })).and(displays_as(eq(
                "Another `Person` (`person:cy`) already has this value in field `Person.username`"
            )))
        )
    );
}

/// The username differs, so only the id clashes.
#[gtest]
fn a_taken_id_is_refused() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE.create(&db, &person("ada", "ada2")).await
    });
    expect_that!(
        got,
        err(is_refused("RecordExists", |r| matches!(
            r,
            Refusal::RecordExists { .. }
        ))
        .and(displays_as(eq(
            "A `Person` with id `person:ada` already exists"
        ))))
    );
}

/// Through `query` (BF 3): `pet:rex`'s `owner` rejects the deletion.
#[gtest]
fn a_rejected_deletion_is_refused_naming_who_refers_to_it() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE
            .query(&db, "DELETE $person")
            .bind("person", &Ref::<Person>::new("ada"))
            .await
            .expect("it runs")
            .take::<Vec<Person>>(0)
    });
    expect_that!(
        got,
        err(
            is_refused("Referenced", |r| matches!(r, Refusal::Referenced { .. })).and(displays_as(
                eq(
                    "Cannot delete `person:ada`: `pet:rex` refers to it, and its reference \
                     rejects the deletion"
                )
            ))
        )
    );
}

/// Through `query` (BF 3): `joined` is read-only.
#[gtest]
fn a_changed_readonly_field_is_refused() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE
            .query(&db, "UPDATE $person SET joined = 1999")
            .bind("person", &Ref::<Person>::new("ada"))
            .await
            .expect("it runs")
            .take::<Vec<Person>>(0)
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
}

/// BD 5: Ithell's message is the error's own, and SurrealDB's is its
/// `source()`, so an error chain prints both, neither twice.
#[gtest]
fn a_refusal_keeps_surrealdbs_error_as_its_source() {
    let (message, source) = on_big_stack(async || {
        let db = new_db().await;
        let error = STORAGE
            .create(&db, &person("ada", "ada2"))
            .await
            .expect_err("the id is taken");
        (error.to_string(), error.source().map(ToString::to_string))
    });
    expect_that!(
        message,
        eq("A `Person` with id `person:ada` already exists")
    );
    expect_that!(
        source,
        some(all!(
            contains_substring("person:ada"),
            contains_substring("already exists"),
            not(eq("A `Person` with id `person:ada` already exists")),
        ))
    );
}

/// BD 1: a value the schema will not take means the model and the schema
/// disagree, a bug, not something a user caused: it stays `Database`.
#[gtest]
fn a_type_the_schema_will_not_take_stays_a_database_error() {
    let got = on_big_stack(async || {
        let db = new_db().await;
        STORAGE
            .query(
                &db,
                "CREATE person:cy CONTENT { username: 'cy', name: 5, label: 'C', joined: 2026 }",
            )
            .await
            .expect("it runs")
            .take::<Vec<Person>>(0)
    });
    expect_that!(got, err(is_database()));
}
