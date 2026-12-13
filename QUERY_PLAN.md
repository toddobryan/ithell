# QUERY_PLAN: Ithell's queries

**Status: 2026-12-12, DONE. Every box is checked but 10a, which moved
to issue #1 (`model_row!`, BJ). Ithell has `get`, `get_many`, `create`,
`relate`, `update`, `delete`, `query` (with `bind_table`) and
`in_transaction`, with `QueryError::Refused` and `NotFound`; the README has
an example of each call, compiled with the doctests. apcsp's stores are
moving onto them on its branch `ithell`.** This is `ITHELL_PLAN.md` box 9,
split into boxes of its own, as boxes 5, 7 and 8 were. Its decisions are
`ITHELL_DECISIONS.md` I (how much query API), H (no `…ForCreate`; fields
the database sets are not sent), AX to AZ (the calls, the SDK, the one
error type) and BB (`get` and `get_many` in detail), cited here by letter.
New decisions go there too, from BC on.

apcsp is the first user, on its branch `ithell`. Its
`ITHELL_MIGRATION_PLAN.md` boxes 7 to 9 are this plan's three parts seen
from apcsp's side, and each part ends with a checkpoint where apcsp's
stores can move onto the new calls. Which of apcsp's queries use which
call, and which stay raw SurrealQL for now, is apcsp's
`ITHELL_MIGRATION_DECISIONS.md` (A, with its rider: raw is where a query
starts, not where it must stay).

## How it runs

- **Tests first, by Claude, with nothing behind them,** so they say what a
  dev should see rather than what was easy to build. They are written
  against the API as decided, never against a throwaway version of it,
  so a test file does not compile until its runtime exists, and `just ci`
  is red in between, on purpose.
- **The runtime is Todd's,** unless he hands a box off.
- **Every query runs against SurrealDB itself,** in memory (`kv-mem`), on a
  thread with a 64 MiB stack. The test asserts on its own thread, since
  googletest counts an `expect_that!` only there (`tests/query.rs`,
  `on_big_stack`). Rows are made with raw SurrealQL unless the call under
  test is the one that makes them.
- **What SurrealDB does is probed before it is decided,** in a scratch
  `surreal start memory`, and then pinned by a test, so an upgrade that
  changes it fails here.
- **Nothing is pushed until the plan is done** (Todd, 2026-12-10).

## Part 1: reading by id (apcsp's box 7)

- [x] **1.** (Claude) **The tests for `get`, `get_many`, `QueryError`
  and `Connection`** (BB): `tests/query.rs`, 17 tests. The messages they
  pin from the walk were checked against the existing walk. The only
  compile errors are the missing `ithell::Connection` and
  `ithell::QueryError`; once those exist, rustc checks the rest of the
  file.

- [x] **2.** (Todd; doc comments by Claude) **`QueryError`,** a public enum: `Database(surrealdb::Error)`,
  `Write(WriteError)`, `Read(ReadError)` (BB 4). `Display` writes the
  inner error's message unchanged; `std::error::Error`; `Send + Sync +
  'static`; a `From` for each of the three, so `?` converts. Tests:
  `the_question_mark_converts_each_error`, `a_query_error_is_a_std_error`.
  Trap: since its message IS the inner one, `source()` should give the
  inner error's own `source()`, not the inner error, or `anyhow`'s chain
  prints the message twice (thiserror's `#[error(transparent)]` does
  this).

- [x] **3.** (Claude, at Todd's ask) **The `Connection` trait** (BB 2), implemented for
  `Surreal<C>` and the SDK's `Transaction<C>`, for any `C:
  surrealdb::Connection`. Both have `query(&self, …) -> Query<'_, C>` in
  SDK 4.0.2 (`method/mod.rs:698`, `method/transaction.rs:127`), and every
  call is SurrealQL with bound values, so one method that hands back the
  SDK's `Query` is all Ithell needs (AX). Returning `Query`, which the
  caller `.await`s, keeps `async fn` out of a public trait. **The API is
  `ITHELL_DECISIONS.md` BC (decided):** sealed, as cet's `Kind` is, with
  the method and the engine type on the sealed half, and a `Token` only
  Ithell can make, so a dev cannot call the SDK's `query` through it.
  Written by Claude at Todd's ask (2026-12-10); `get` and `get_many`
  call `db.query(Token(()), …)`, with no import needed for the method.

- [x] **4.** (Todd) **`Storage::get`** (BB 1): the id through
  `to_value` (a keyless `Ref` and a type with no table are the walk's
  `Write` errors), bound into `SELECT * FROM ONLY $id`; the statement's
  `Value` taken; `None` (a missing record: probed, the statement succeeds
  with `NONE`) is `Ok(None)`, anything else is read with `from_value`.
  An error from the query, or from taking its statement, is `Database`.
  Tests: the eight `get_…`.

- [x] **5.** (Todd) **`Storage::get_many`** (BB 3): the ids through
  `to_value` as one array, bound into `SELECT * FROM $ids`; each row read
  as its own `T`, so a bad row's message is `` `Course.name`: … ``, not
  `` `Vec<Course>[1].name`: … `` (the test
  `get_many_of_a_row_the_walk_cannot_read_is_a_read_error`). No ids may
  skip the round trip. Tests: the seven `get_many_…`.

**Checkpoint:** `just ci` green; commit. apcsp's `GeneralStore::by_id`
and `by_ids` move onto `get` and `get_many`, and `role_by_id` and
`roles_by_ids` onto five arms of `get`, one per role table (apcsp's C).
Their tests are apcsp's existing fixtures tests, which compile again in
apcsp's box 12.

## Part 2: writing (apcsp's box 8)

- [x] **6.** (Claude; decided by Todd as BD and BE, 2026-12-10) **Probe what SurrealDB says when it refuses a
  write,** then propose `QueryError::Refused` (AZ). Each case on 4.0.2,
  the exact message, and whether it is a query error or a statement
  error: an `ASSERT` that fails (including `string::is_email`, the email
  decision in "What building box 6 found" 9); a `UNIQUE` index, on one
  column and on several (`unique_together`); a value of the wrong type;
  an `ENFORCED` edge to a missing record; `ON DELETE REJECT` (for box
  13); changing a `READONLY` field (for box 12). To propose (BC and on):
  the shape of `Refused` (the table; a field or an index, and for an
  index its fields, mapped back from Ithell's `uq_<table>_<columns>`
  names through the `Storage`; the rule); which refusals are `Refused`
  and which stay `Database`; and what happens when a message does not
  match, since matching SurrealDB's text is the fragile part.

- [x] **7.** (Claude, after Todd decides 6) **The tests for `create`,
  `relate` and `Refused`.** `create` (AX, H): a new model's keyless id is
  left out and the database makes the key; a key given is kept; the
  `computed` fields are not sent, and the model given back has the values
  the database set (apcsp's `created_at`); a type with no table is
  `Write`; inside a transaction, as apcsp's `create_user` needs, with
  its three creates undone together when the transaction is cancelled.
  `relate`: `INSERT RELATION INTO $table $value` (box 8's probe 6:
  `CREATE` is refused on an edge); the ends come from the fields renamed
  `in` and `out`; an `ENFORCED` edge to a missing record is refused. And
  one `Refused` test per case box 6 settles, through `create`.
  To decide first: whether `create` and `relate` also need only `T:
  Facet<'static>`, as BB 1 decided for `get` (a type with no table is
  then the walk's `Write` error), or AN's `HasTable<S>`, which callers
  would have to name. (Decided: `Facet` only, BE 2.)
  DONE twice: first on nanoT1 (`7156147`, never pushed: **revert it
  there** rather than merge), then recreated on msa2 2026-12-12 from the
  decisions as `tests/write.rs`, 18 tests. `Referenced` and `Readonly`,
  which `create` cannot cause, go through `query`'s `take` (BF 3). The
  setup and every raw refusal were checked against HEAD in a scratch
  worktree; the tests compile but for `create`, `relate`, `Refusal` and
  `QueryError::Refused`. Found doing it: `TableSpec`'s builder names a
  field as the TABLE does (`with_assert("label", …)` for Rust's
  `nickname`), and Ithell already asserts every `String` non-empty.

- [x] **8.** (Todd) **Leaving the `computed` fields out.** `to_value`
  already leaves out a new model's keyless id (B), but it still writes
  `computed` fields; `create` and `update` must not send them, which is
  H's trap 1. How the walk is told (a second entry point, a flag, H's
  sketch of `m.without_computed()`) is Todd's. (DONE 2026-12-12: neither;
  `to_value` keeps meaning the whole model, which `bind` relies on, and
  the private `remove_computed_fields` takes the computed fields' keys
  out of its object afterwards, for `create`, `relate` and later
  `update`.)

- [x] **9.** (Todd) **`QueryError::Refused`,** from box 6's decision.
  (DONE 2026-12-12: Todd wrote `Refusal` and `FieldName`; Claude, at
  Todd's request, the `Display`s and the classifier, `query/refused.rs`.
  A taken id and a missing end are structured; `UNIQUE`, `ASSERT`,
  `READONLY` and `ON DELETE REJECT` are read from SurrealDB's sentence,
  since 4.0.2 has no structured `UNIQUE` (box 6 corrected). Hooked into
  `create`, `relate`, `Response::take` and `Query`'s `.await`, never by
  `?`. `tests/write.rs` 19/19, `tests/refusal.rs` 4/4, `just ci` green
  at 389. Decisions BI; the plan was `REFUSAL_PLAN.md`.
  2026-12-13: a 4.1.0 server sends `UNIQUE` structured,
  `AlreadyExists(Index { name, value, record })`, and `refused.rs` reads
  that too; a 4.0 server's sentence is still read.)

- [x] **10.** (Todd) **`Storage::create` and `Storage::relate`.**
  (DONE 2026-12-12, Todd coached by Claude: `CREATE ONLY
  type::table($table) CONTENT $content`, and `INSERT RELATION INTO $table
  $content` with a BARE `$table`, since `INTO type::table(…)` is a parse
  error (BG's table); one `table_entry` lookup gives the name and the
  fields; `relate` of a table that is not an edge is `Write`
  (`NotRelation`). Their 7 tests that need no `Refused` pass; the rest of
  `tests/write.rs` waits for box 9.)

- [-] **10a.** **`model_row!`: a new model without writing its id or
  computed fields.** MOVED to issue #1 (2026-12-12, Todd: things work
  fine as they are), so nothing in this plan waits on it. See BJ.

- [x] **10b.** (BK DECIDED 2026-12-12; Claude the tests; Todd the runtime,
  coached) **`Storage::in_transaction`:** begin, run an async closure,
  commit on `Ok`, cancel on `Err`; on a transaction, join it. Raised by
  Todd 2026-12-12 while moving apcsp's `create_user`, whose three writes
  must be kept or lost together; it replaces apcsp's `UserCreateStore`
  (a trait on `Surreal<C>` alone), so `create_user` goes back into
  `UserStore` for any `Connection`. Tests: commits on `Ok`; keeps nothing
  on `Err` or on a panic; gives back `work`'s error unchanged; a failed
  commit is the call's error (if a test can cause one: a conflict in
  `mem://` may not be reachable); joined, the outer commit keeps and the outer
  cancel drops the inner writes; nested `in_transaction` joins. BEFORE
  apcsp's `create_user` continues. See BK. (DONE 2026-12-12, Todd
  coached by Claude: Ithell's `Transaction<'a, E>` borrows SurrealDB's;
  `Sealed::in_transaction` takes a `Token` and is implemented three ways,
  only `Surreal`'s beginning, committing and cancelling; a failed cancel
  is ignored so `work`'s error comes back (BK 4). `tests/transaction.rs`
  9/9 (no commit-failure test: not reachable in `mem://`); `just ci` green
  at 398.)

**Checkpoint:** `just ci` green; commit. apcsp's `create_user` (its
three writes in one transaction, and "already exists" finally firing,
since its old code matched index names that never existed),
`create_question`, `create_question_version` and `create_assignment`
move onto `create`, and the fixtures' resolver onto `create` and
`relate` (apcsp's box 12).

## Part 3: changing, deleting, and any SurrealQL (apcsp's box 9)

- [x] **11.** (Claude) **Probe and propose `update` and `delete`.**
  (DONE 2026-12-12: probed on msa2, decided as BL. `update` returns the
  stored record, and a missing one is the new `QueryError::NotFound`;
  `delete` is `DELETE ONLY $id RETURN BEFORE`, giving `Option<M>`; a
  `READONLY` field left out keeps its value; an edge's ends never move.)
  `update` is `UPDATE ONLY $id CONTENT $value` without the `computed`
  fields (AX); to probe: what `CONTENT` does to a `READONLY` field it
  leaves out (apcsp's `created_at` must survive an update), and what
  `UPDATE ONLY` does to a record that does not exist (`Ok(None)`, an
  error, or, if it creates one, a `WHERE` or a check first). `delete` is
  `DELETE $id`: to decide what deleting a missing record gives, and what
  `ON DELETE REJECT` gives (box 6's answer). apcsp's
  `update_assignment` is read, change two fields, write back
  (apcsp's B); `delete` has no caller in apcsp's stores, only tests.

- [x] **12.** (Claude, then Todd) **`update` and `delete`:** tests, then
  the runtime, as BL: `QueryError::NotFound { model_name, id }` (BL 2),
  `update` (BL 1, 4) and `delete` (BL 3), each mapping a statement error
  through `self.refused(error, None)`. (DONE 2026-12-12: Claude's tests
  first, 13 in `tests/update.rs` and 10 in `tests/delete.rs`; Todd's
  runtime, `NotFound` and docs by Claude. `update` reads its `$id` back
  out of the content the walk wrote, whose missing `"id"` means a keyless
  id; `delete` reads with `.map(…).transpose()?`. `just ci` green, 421
  tests.)

- [x] **13.** (Claude) **Propose `query`,** (DONE 2026-12-11: BF, decided as proposed) any SurrealQL through Ithell
  (I, AX): `storage.query(&db, "…").bind("name", &value)`, each value
  bound through the walk, and each statement's result read as any `T:
  Facet`. To decide: where a bind that the walk refuses surfaces (at
  `bind`, or kept until the `.await`, as the SDK does); how a statement's
  result is taken (by index, as the SDK's `take`, and whether `T` may be
  `Vec<X>` or `Option<X>` directly, since facet reads those as it reads
  anything); how a statement that failed is reported, and whether
  `Refused` applies to it. apcsp's raw stores are the cases to check the
  proposal against (its box 10: the find-by-field calls, the schedule and
  roster walks, the recursive source and question walks, `set_password`,
  `DbClock::now`), and while porting them, shapes that repeat are raised
  as possible calls of their own (apcsp's A rider; decision H there, on
  projections, is weighed then).

- [x] **14.** (Claude, then Todd) **`query`:** tests, then the runtime.
  (2026-12-11: Todd's runtime written first, then Claude's 12 tests in
  `tests/query.rs`; all 31 there pass; `Query` and `Response`
  re-exported, and their `Debug` prints no values. `just ci` green, 359 tests.)
- [x] **14a.** (Claude tests; runtime by Claude, at Todd's ask)
  **`Query::bind_table::<M>()`** (BH, 2026-12-12): binds `$<table name>` to
  the name, for `type::table($…)`. 6 tests in `tests/query.rs`
  ("`bind_table` (BH)"), all 37 there pass; `just ci` green, 366 tests.
  apcsp's `role.rs` and `schedule.rs` moved onto it.

**Checkpoint:** `just ci` green; commit. apcsp's boxes 9 and 10 can
finish: `update_question`, `update_assignment`, and every raw store on
`query`.

## Done

- [x] **15.** **Docs, and done.** The README gains a section on queries,
  with a doctest for each call; `ITHELL_PLAN.md` box 9 checked; this
  plan's status updated; everything pushed (Todd: "I want to get this
  done and then we can push"). (DONE 2026-12-12, by Claude at Todd's ask:
  the README gained a status, sections on models and tables and on
  queries (a table of the calls), an example using every call, and
  sections on transactions and errors. The example is ONE doctest rather
  than one per call, since README code blocks cannot hide their setup
  lines on GitHub. It is `no_run`, since SurrealDB's embedded engine
  overflows a doctest thread's stack in a debug build; it was run once, as
  a test on a 64 MiB stack, and passed. `lib.rs` includes the README
  under `cfg(doctest)`. The crate docs now describe the queries, and
  `Query`, `Query::bind`, `Response`, `Response::take`,
  `Response::num_statements` and `Storage::query` gained docs. `Query` is
  now `#[must_use]`.)
