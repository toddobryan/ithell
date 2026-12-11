---
name: next-session
description: "2026-12-11 (top): `query` DONE (BF, boxes 13-14, ci green, pushed); next box 7 tests. HANDOFF 2026-12-10 NIGHT below: WIP pushed non-compiling; next Claude box 7 tests. Earlier 2026-12-10: get/get_many decided (BB) + tests/query.rs written (red until Todd's runtime); #[facet(default)] read (has_default), with cet K; defaults SETTLED at home (cet L); BA built + pushed, Todd to review; apcsp move on apcsp branch `ithell`"
metadata:
  type: project
---
## ▶ 2026-12-11 (school): `query` DONE (QUERY_PLAN boxes 13-14)

BF decided as proposed; Todd wrote the runtime (`Query`/`Response`,
re-exported; hand-written `Debug` printing no values: SurrealDB errors
quote values, rows may hold password hashes). Claude's 12 tests in
`tests/query.rs`; `just ci` green (359), committed + pushed. Dropped
(Todd): a `Stored<S, T>` SurrealValue wrapper to use the plain SDK (orphan
rule + static methods + infallible `into_value` + loses BD's `Refused`).
NEXT for Claude: box 7 (create/relate/Refused tests). apcsp `role.rs` can
now move its raw queries to `STORAGE.query`.

## HANDOFF 2026-12-10 (night) -> next session

Pushed WITH WORK IN PROGRESS that does not compile, by Todd's ask
("commit and push everything"), `--no-verify` (fmt hook can't parse it):
- ithell `query.rs`: Todd's first lines of `pub async fn query(` (box 13,
  jumped ahead). Claude proposed its API as **BF** (ITHELL_DECISIONS):
  `query` is a plain fn returning a builder `Query<'a, C: Connection>`
  (`bind(name, &T)` holds the first WriteError till `.await`; IntoFuture
  = boxed Send future; `Response::take::<T: Facet>(index)`). BF DECIDED
  as proposed 2026-12-11 (Todd writing it); Claude writes box 14's tests
  next (ask first).
- apcsp `storage/src/stores/general.rs`: DONE by Todd: blanket
  `impl<C: ithell::Connection> GeneralStore for C`, bodies =
  `STORAGE.get/get_many(self, …)` (Claude explained: one impl, not one
  per engine; `dyn Connection` impossible, generic sealed method).
- apcsp `role.rs`: Todd mid-way: RoleStore on `impl<C: Connection>`,
  signatures moved to `Ref<User>`/`RoleRef`. `role_by_id`'s match: the
  Sysadmin arm lacks `?` (`.await.map` vs `.await?.map`), and the arms
  give `Option<Role>` while the fn returns `Result<Option<Role>>` (wrap
  the match in `Ok(…)`); `roles_by_ids` still calls `by_ids` +
  `Role::try_from` -> loop over `role_by_id` instead (decision C). The
  raw queries (`self.query(q).bind(…)`) are the SDK's and need
  `STORAGE.query` (BF) once it exists.
Decided today: BD (Refused: what user input causes; Rust AND stored
field names, "in field X (renamed to Y in the table)"; Ithell's message
with SurrealDB's error as `source()`), BE (the 8 messages, table in
ITHELL_DECISIONS; create/relate need only `T: Facet<'static>`).
NEXT for Claude: QUERY_PLAN box 7 (tests for create/relate/Refused,
pinning BE's messages), and BF's tests (BF decided 2026-12-11).


## ▶ 2026-12-10 (home, later): box 7 tests WRITTEN, Todd's runtime next

Pushed cet/ithell/apcsp defaults + box 6. Todd decided E1-E6 (recorded as
ithell ITHELL_DECISIONS BB): get/get_many need only `T: Facet<'static>`;
trait = `ithell::Connection` (Todd: a dev USING Ithell never names the
SDK's `Connection`, the engine `C`; ugliness inside Ithell is fine for a
cleaner API; `Executor` was proposed first); get_many = DB semantics
(order kept, missing skipped, duplicates repeated, probed on 4.0.2);
QueryError pub enum Database/Write/Read(/Refused box 8), Display = inner,
From each, Send+Sync. ithell: surrealdb now a plain dep (workspace entry
without kv-mem; dev-dep adds kv-mem); cargo warns "unused dependency"
until the runtime uses it. `ithell/tests/query.rs`: 17 tests, compile
errors are ONLY the missing `Connection`/`QueryError` imports (then rustc
will type-check the rest). Walk messages pinned there were verified
against the existing walk with a throwaway test (deleted). Big-stack
thread pattern: googletest's expect_that! only counts on the test thread,
so the DB work returns values and the test asserts after. Committed in
ithell, NOT pushed (red main until Todd's code). NEXT: Todd writes
get/get_many/QueryError/Connection; then the apcsp stores on top.
QUERY_PLAN.md (2026-12-10) splits box 9 into 15 boxes in 3 parts (read
by id / write + Refused / update, delete, query), each ending at a
checkpoint where apcsp's stores move; Claude tests first, Todd runtime;
probes before proposals for Refused (box 6), update/delete (11), query
(13). Box 1 done; NEXT Todd: boxes 2-5 (QueryError, Connection, get,
get_many). Todd: push NOTHING until the plan is done.
QueryError: Todd wrote it (storage/query/error.rs, thiserror added as a
dep, transparent + from), Claude added doc comments; `#[non_exhaustive]`
deferred (Todd). BC PROPOSED (ITHELL_DECISIONS): Connection's API =
sealed like cet's Kind, method `query` + `type Engine` on the private
Sealed half (dev sees no methods), impls for Surreal<C> + Transaction<C>
(surrealdb::method::{Query, Transaction}), no Send/Sync bounds.
BC DECIDED + query/connection.rs WRITTEN by Claude (Todd: "just write
this file"): sealed Connection with a private `Token` arg on Sealed::query
(probe: a sealed supertrait's method IS callable through `&impl
Connection`, so BC 2's first draft was wrong); `mod sealed` pub(super);
get/get_many call `db.query(Token(()), sql)` with no import. QUERY_PLAN
boxes 2-3 checked. NEXT: Todd's box 4 (get), box 5 (get_many).
PART 1 DONE 2026-12-10: Todd wrote get + get_many (bind each id through
to_value, take::<Vec<Value>>, from_value each; empty ids skip the DB);
all 17 query tests pass, ithell just ci green (345). Claude added docs
(get/get_many # Errors; clippy's missing_errors_doc only fires on
DOCUMENTED fns, so undocumented pub fns slip through) and fixed a broken
intra-doc link (`just docs` uses --document-private-items). Committed
locally, not pushed. NEXT: part 1's checkpoint (apcsp GeneralStore/role
stores on get/get_many), then part 2 box 6 (probe refusals).
Pushed ithell after part 1. BOX 6 PROBED (findings table + BD PROPOSED in
ITHELL_DECISIONS, "What QUERY_PLAN box 6 found"): every refusal is a
STATEMENT error (take), not await. UNIQUE = structured AlreadyExists(Index
{name,value,record}); taken id = AlreadyExists(Record); ENFORCED missing
end = NotFound(Record); ASSERT / READONLY change / ON DELETE REJECT /
unknown field = Internal, text only; type/missing field = Validation.
UPDATE CONTENT omitting READONLY keeps it; UPDATE ONLY missing = NONE (no
create); DELETE missing = []. BD 4 (stored vs Rust field names) and BD 5
(whose message) open. Probe source: scratchpad refusalprobe (temporary).


## ▶ 2026-12-10 (latest): `#[facet(default)]` READ, built by Claude at Todd's ask

Todd: "add #[facet(default)] support to Ithell's read walk (and have
#[cet::serde] copy it to serde)". read.rs `has_default`: field `default`
or `default = expr`; STRUCT-level `default` = each field's TYPE's Default
(NOT the struct's Default, serde's meaning), field w/o Default stays
required; ENUM-level fills no variant fields (facet-json doesn't either,
found in cet's tests). Missing key OR stored NONE -> default; NULL is
refused. Missing Vec/Map/Set still refused (facet-json fills them).
Missing message now names `#[facet(default)]`. 9 tests in storage.rs;
just ci green (328). cet side = REF_AND_REPR_DECISIONS K. Runtime code:
Todd to review read.rs `has_default`.
SETTLED at home (Todd, 2026-12-10; cet REF_AND_REPR_DECISIONS L):
facet is reflection only, so facet-json is NOT the reference; the meaning
is serde's (as cet::serde writes it) = Ithell's = each field's TYPE's
Default. `#[cet::serde]` now REFUSES a struct-level `#[facet(default)]`
without `#[derive(Default)]` (so the struct's Default is that same value,
and facet-json's `{}` agrees too), and REFUSES it on an enum (fills
nothing). Missing Vec/Map/Set stays refused (main never defaulted one
either: serde and SurrealValue both refused). `default = expr` stays
refused; if ever allowed, the derive rule needs rethinking.
apcsp: AssignmentSettings derives Default + `#[facet(default)]`,
AssignmentLatePolicy `#[default] Accept` (same values as main), 3 unit
tests in models assignment/tests.rs.

## 2026-12-10 (later): BA BUILT, committed + pushed 64fd5a6: `storage!`/`tables!`/`relations!`

Todd, moving his first models: a column of `table! {}` calls is tedious.
Decided (ITHELL_DECISIONS BA): `tables!` -> `storage!` (unchanged);
`table!`/`relation!` -> `tables!`/`relations!`, each `in Set;` then a
comma list of the old bodies; the `use … as IthellTables` alias is GONE.
One entry's mistake skips only that entry (+ PhantomData<Set> so the
`use` stays used); same model twice in a call = parser error at the 2nd.
Built by Claude (Todd's go-ahead to "make the change"), but it is
runtime code (feedback_todd_owns_the_runtime): Todd to REVIEW
ithell-macros/src/table.rs `parse_call`/`Call::expand`. `just ci`
green (319 tests; 4 new goldens: tables_without_a_set, _unknown_set,
_model_twice, _one_mistake; tables_* goldens renamed storage_*).
PARKED for Todd: facet's `#[facet(default)]` (apcsp AssignmentSettings)
is ignored by the read walk (read.rs read_fields refuses a missing
non-Option field); "waiting until a model needs one" item 10, now one does.

## 2026-12-10: the move's live handoff is in APCSP's memory

apcsp-dioxus `.claude/memory/ithell.md`, end ("HANDOFF ... school"):
branch `ithell` there, Todd in plan box 3. Nothing pending here until
plan box 7 (get/get_many/QueryError). Apcsp's decision H (PROPOSED) would
be an Ithell feature: a projection written from the read type's shape.

## 2026-12-09 (late night): AX-AZ DECIDED, apcsp move STARTED

Todd: a/b/c yes (AY "probably for all time"), apcsp A-F yes (A rider:
look for Ithell calls that replace raw SurrealQL), D corrected (models
and declarations change together). Marked in ITHELL_DECISIONS + PLAN
here, UNCOMMITTED. In apcsp: branch `ithell`, cet + cet-storage deps,
ITHELL_MIGRATION_PLAN.md (14 boxes; Ithell's query calls are its boxes
7-9). Todd moves AcademicYear/Section/Teaches BY HAND first, to feel the
API as a dev: anything awkward is an Ithell finding. Box 7 here (get,
get_many, QueryError): tests by Claude ahead, runtime Todd's unless he
hands it off. After the move: upgrade every dependency (Todd).

## 2026-12-09 (night): box 8 COMMITTED 36d7efe; migration PROPOSED

Todd: "Commit and push" (done), then: hold box 9, build it with 10 and
11; find which queries apcsp needs, which are easy, which stay raw; "ready
to start migrating apcsp". Surveyed apcsp 13ac59d. Todd then: "split it" (a)
and H "everything is rebuilt from fixtures, start from scratch". SPLIT,
UNCOMMITTED in both repos: Ithell's query API = ITHELL_DECISIONS AX-AZ
(was A-C); apcsp's side = apcsp-dioxus/ITHELL_MIGRATION_DECISIONS.md
(inventory + A-E, was D-H; E decided). Original draft: inventory (6 easy CRUD calls, 7
find-by-field, ~15 raw) + PROPOSED A-H: A methods on Storage taking any
connection with `query` (Surreal<C> and Transaction<C> both have it); B
surrealdb plain dep; C QueryError with Refused naming field/index (fixes
apcsp's stale `user_username_unique` match, real index `uq_user_username`);
D find-by-field raw for now; E update_assignment = whole update,
set_password raw; F Role stays apcsp's; G ONE BRANCH in apcsp, all models
at once (K revised: SurrealTable: SurrealValue, cet::Ref has none, so
gradual dies past leaves); H answered (no data survives)
Also fixed my wrong claim "Ref has no Default" (it does) in AW + a test
comment. NO apcsp code until Todd answers.

## ▶ 2026-12-09 (evening): box 8 `relation!` BUILT, ci green 311

Todd agreed f-k ("h. perfect. Good catch", "j. I'm going to let you
build it"). Built RELATION_PLAN boxes 1-7, UNCOMMITTED (with the
decisions/plan from the entry below): TableSpec relation()/enforced()
+ end checks at build (table.rs, `end_targets` shared with schema and
__private), schema TYPE RELATION / ALTER FIELD for an end's assert,
__private has_facet_field/is_end/check_end, macro `Macro::{Table,
Relation}` in ithell-macros/src/table.rs, `relation!` in lib.rs (grammar
doc). Tests: table_spec +16, schema +16 (apcsp's 8 edges vs oracle, 7 in
embedded DB), relation_macro.rs 9, 8 goldens, 1 macro unit test.

Changed while building (RELATION_PLAN "What changed", 7 items; AS
REVISED): an end's TYPE can't be a compile error (Field.shape is a fn
pointer, `ShapeRef`; the borrow trick needs the Rust name), so only "no
field named in/out" + AW keys are compile errors; type/target at startup.

Todd then: a "keep in/out" (recorded in AS), b yes: apcsp's
QuestionCoversContent gets `index` on both ends in ITHELL_PLAN box 11
(noted there). OPEN: his review of box 8 + say when to commit. NEXT after: ITHELL_PLAN box 9 (queries; RELATE/INSERT
RELATION for edges, CREATE is refused on a relation table).

## ▶ 2026-12-09 (later): box 7 APPROVED; box 8 `relation!` PROPOSED

Todd approved box 7 as is (TABLE_PLAN box 9 ticked, ITHELL_PLAN box 7
ticked). He answered my relation! questions: a `in`/`out` keys inside the
body, b same parser as table!, c `enforced` bare flag, d same
HasTable<S> + inventory, e check the endpoints. Written, UNCOMMITTED:
ITHELL_DECISIONS "Box 8" (AR-AW + probe findings 1-6), RELATION_PLAN.md
(8 boxes), ITHELL_PLAN box 8 note, CLAUDE.md plans line.

Probe (embedded 4.0.2, temp test deleted): TYPE RELATION auto-defines
in/out; surreal-table drops TopicRelatesTo's `in` assert (oracle bug);
`ALTER FIELD in ON t ASSERT` works; deleting an end deletes the edge, so
on_delete on an endpoint is meaningless ([[surrealdb-schema-findings]] 9).

WAITING on Todd for (proposed, my letters in chat):
1. AS's how: `out: B | C` union over an enum of Refs (S's form); const
   check by decl_id + startup check by Shape.id, as sets.
2. AU: builder `TableSpec::relation()` + `enforced()`, targets read from
   the fields' types (no targets passed).
3. AV: schema `... SCHEMAFULL TYPE RELATION IN a OUT b ENFORCED;`, no
   DEFINE FIELD in/out, endpoint assert as ALTER FIELD.
4. AW: endpoint may carry index/assert/unique/unique_together; refuse
   on_delete/type/computed/flexible.
5. Who builds (box 7 was Claude at his request; default is Todd's runtime).
Trap to raise when built: TeacherRoom.primary_for (computed
Option<Ref<Teacher>>, unique) gets REFERENCE by rule R; oracle has none.

## ▶ 2026-12-09: box 7 COMMITTED + PUSHED; pick up at school here

Todd: "Commit and push. And add context so I can pick this up at
school." Box 7 is committed as built (nothing changed since the build
below). On the other machine:

1. `git pull` here, and in `../cet` and `../formoxus` too (path deps).
   Run `just hooks` if that clone has never had it.
2. Toolchain: `rust-toolchain.toml` pins 1.100.1 + rust-src; rustup
   installs it. Missing rust-src flips goldens (toolchain_pin_and_goldens).
3. First `just ci` is slow: embedded SurrealDB (kv-mem) takes minutes,
   and trybuild's first run of 28 goldens about 3 more. Expect 269
   tests + 5 doctests green; a golden diff there means a toolchain
   mismatch, not a bug.
4. Where things are: `TABLE_PLAN.md` (boxes 1-8 done; "What changed
   while building" has 7 items; Todd was told 5 as (a)-(e)); decisions AJ-AQ in
   ITHELL_DECISIONS.md; the grammar is the doc on `table!` in
   `ithell-macros/src/lib.rs`; runtime in `ithell/src/linked.rs` and
   `ithell/src/private.rs`; tests `ithell/tests/table_macro.rs` and
   `ithell/tests/ui/` (each golden's comment says what it must show).

Still open:

1. TABLE_PLAN box 9: Todd's review of box 7. It was committed before
   review at his word; review findings become follow-up commits.
2. NEXT box 8, `relation!` (ITHELL_PLAN 8, decision G): edge table,
   `TYPE RELATION IN A OUT B [ENFORCED]`, endpoints `r#in: Ref<A>` and
   `out: Ref<B>` (facet reports `in`, no rename). PROPOSE its API to
   Todd first (as table! went: proposal, lettered questions, then
   RELATION_PLAN-style boxes); no code until he agrees. Open points to
   raise: is it `relation! { Edge: A -> B { … } }` or keys `in`/`out`;
   does it share table!'s field grammar (likely yes, one parser); is
   `enforced` a bare flag; does it register through the same
   `HasTable<S>` + inventory; checks that `r#in`/`out` exist and are
   `Ref<A>`/`Ref<B>` (const decl_id compare, as `is_ref` does).

## 2026-12-08 (evening): box 7 BUILT, ci green 269

Todd: "Go." Built TABLE_PLAN boxes 1-8: crate `ithell-macros` (syn 3),
`ithell/src/linked.rs` (Tables, HasTable, Registration via inventory,
with_linked_tables), `ithell/src/private.rs` (`__private`: const fns
shape_of/facet_name/has_storage_key/computed_without_expression/
takes_on_delete, `Message` buffer for const panics naming a field).
Tests: tests/table_macro.rs 12, 28 goldens in tests/ui (compile_fail.rs),
6 macro unit tests. Changes while building: TABLE_PLAN "What changed"
(E0425 not E0412; PhantomData use on parse errors; tables! adds no
derive). Box 9 = Todd's review; commit only when told.

## 2026-12-08 (later): box 7 `table!` DECIDED, plan written

Todd agreed the API over three replies; Claude builds it ("You'll
probably get stuck writing it"). Decisions ITHELL_DECISIONS AJ-AQ, boxes
TABLE_PLAN.md 1-9 (box 9 Todd's review). Key points:

1. `table! { Model { key: v, field => { key: v, flag } } }` or bare
   `table! { Model }`; bare flags `index`/`flexible`/`schemaless` (Todd);
   fields by RUST name, mapped to facet name in const (Todd).
2. A field not named is still stored and defined: Todd worried about
   this; my "left out" meant left out of the MACRO only.
3. `ithell::tables! { pub struct Apcsp; }` + `use crate::Apcsp as
   IthellTables;` (like formoxus's types!/FormoxusTypes, Todd's pick).
4. `table!` emits `impl HasTable<IthellTables> for M` (orphan-legal via
   the local marker, RFC 2451; rule 1 is about the MODEL crate, I had
   wrongly cited it against a trait impl). Replaces apcsp's `T::table()`.
5. `StorageSpec::with_linked_tables::<S>()` (Todd named it; the `<S>` is
   mine, Todd OK'd it); no `Storage::registered()`, no `conversion!`.
6. AQ (Todd: "let's do d now"): `tables!` holds conversions,
   `Language => String { write: f, read: g },`; with_linked_tables adds
   them. Todd approved AJ-AQ and (a)-(c); NEXT build TABLE_PLAN box 1.

## 2026-12-08: AD and box 6 BUILT and COMMITTED

Todd 2026-12-08: keep SurrealDB's `string::is_email` (the more correct
rule) as long as a refused save is handled; box 9 now says so. Then
"commit and push": done.

## 2026-12-07 (night): AD and box 6 BUILT

Todd: "1. Write the tests, but either before or after the implementation.
2. No need to run the messages by me. 3. Go ahead and do box 6. I'm
feeling lazy. (d) no R = Value until we need an escape hatch." Read 1 as
delegating the implementation too (said so in the reply).

1. AD: `with_conversion::<T, R>(fn(&T)->R, fn(R)->Result<T,String>)`;
   Conversion keeps `stored` (R) and closures take (&Storage, …, &mut
   Path); check.rs is now a `Check { storage, within }` struct, R checked
   with a fresh `seen`; messages 31/32 added (STORAGE_DECISIONS
   catalogue), hint now `with_conversion::<T, …>(…)`.
2. Box 6: `ithell/src/storage/schema.rs` (`Storage::schema`), Leaf got a
   `surreal` type, FieldSpec/TableEntry fields pub(crate). Tests:
   `tests/schema.rs` (52: apcsp tables vs oracle, rules, embedded DB).
   Dev-deps surrealdb (kv-mem, no default features) + tokio (rt).
3. Choices to surface: `-- table` header per block; cet min/max replace
   the int type's bound; FLEXIBLE for any map anywhere; REFERENCE only on
   record-only types; parentheses rules (found 5).
4. OPEN for Todd: `string::is_email` refuses some addresses cet takes
   (`a@b.1`, `.a@b.c`, `a..b@c.d`): kept AE as decided; offered cet
   publishing its rule as a regex pattern (not-yet item 4).

Docs: ITHELL_DECISIONS AD built + "What building box 6 found" + not-yet
4-6; ITHELL_PLAN box 6 ticked; CLAUDE.md; lib.rs crate doc. Probe gotchas
in [[surrealdb-schema-findings]]. NEXT: Todd reviews, commits; box 7
(`table!`): agree its API first.

## 2026-12-07 (latest): cet-storage BUILT; ithell switched (AI done)

Todd delegated cet's CET_STORAGE boxes 3-9 to Claude. cet: crate
cet-storage built and pushed (70dd8c8, 36a36d6, e731963). ithell
(CET_STORAGE box 7): cet-storage path dep (../cet/cet-storage, same CI
clone), tests on cet_storage:: keys + 2 new (cet keys crossed, storage key
twice: TableSpec::new panics with each crate's reason), TableSpec keeps a
FieldDescriptor (dead until box 6) and reads flags from StorageDescriptor.
just ci green, 191 tests. AI ticked in ITHELL_DECISIONS. NEXT here:
with_conversion::<T,R> (AD), then box 6. unique_together for box 6:
StorageDescriptor::unique_together(shape); verify refuses a repeated one.

## 2026-12-07 (cet-storage planned, in cet)

Committed ithell 1417020 (box 6 decided). Todd asked why Either must be
untagged: it needn't; tagged works today (any dev enum with data is
external), untagged only buys a bare `string | int` column. Wrote
cet/CET_STORAGE_DECISIONS.md + CET_STORAGE_PLAN.md (9 boxes; A deps, B reader
`StorageDescriptor`, C pointer arms in cet), cet CLAUDE.md + cet memory, UNCOMMITTED
in cet. Box 7 of that plan is ithell's TableSpec switch.

## 2026-12-07 (box 6 decided): cet-storage first

Committed+pushed box 5 as 84542e6. Proposed box 6's API; Todd: AB yes
(asked whether TableSpec needs a Storage: no, schema() fills names in),
AC yes, AD a Rust type R instead of a SurrealQL string
(`with_conversion::<T, R>`; Either2 is NOT Facet, so unions wait on a
narrowed F, not-yet item 3), AE yes, AF 1 (literal types, nested
constraints app-only), AG fine, AH yes incl. embedded SurrealDB (kv-mem
dev-dep). Then Todd's idea: readonly/computed/unique/unique_together
are storage-only -> new crate `cet-storage` in cet's workspace (name
his; devs `use cet_storage as ds`). Rule 1 changed in CLAUDE.md and
models_stay_plain. Verified: facet emits `ns::__attr!` as written and
cet's grammar writes `Some("cet")` itself, so aliases work if
cet-storage writes `Some("cet_storage")`. All written in
ITHELL_DECISIONS AB-AI (+ T and "already decided" 2 marked REVISED) and
ITHELL_PLAN box 6; UNCOMMITTED. NEXT: (1) a CET_STORAGE plan pair in
cet (Todd: "probably" its own plan, before box 6): move 4 keys + reader
out of cet, update TableSpec's reads; (2) with_conversion::<T,R> tests
(Todd: "Sure"); (3) SCHEMA_DECISIONS/PLAN + box 6 tests.

## 2026-12-07 (box 12): ITHELL_PLAN box 5 DONE

Todd: "1. Yes, add #[track_caller]. Go ahead and do box 12." Done,
UNCOMMITTED (with box 11): `#[track_caller]` on StorageSpec's
with_conversion and build, pinned by new tests/storage_spec_caller.rs (own
binary, swaps the panic hook; failed first, then passed). STORAGE_DECISIONS
has a new "What changed while building" section (6 items) and its status
says built; STORAGE_PLAN boxes 11-12 ticked; ITHELL_PLAN box 5 ticked with
a done note; ITHELL V's table lost the stale `{ Tup: [..] }` and records
the internally-tagged one-value refusal; CLAUDE.md layout/plans lines
updated. `just ci` green, 189 tests. NEXT: Todd commits (STORAGE box 13,
he may tell me to). Then ITHELL_PLAN box 6, the schema (DEFINE TABLE/
FIELD/INDEX from shape + cet Descriptors + declaration): propose the API
first, then tests with no implementation, then Todd writes it.

## 2026-12-07 (box 11): docs done, A-D approved

Todd: "A-D. Fine choices. Yes, do box 11." Done, UNCOMMITTED: rustdoc on
StorageSpec (doctest: new question's empty id left out, Ref written as a
record, saved one round-trips), new/with_table/with_conversion/build
(# Panics), Storage, Conversion; lib.rs crate doc names StorageSpec and
Storage. Catalogue: messages 28 (external enum object != 1 key), 29
(leaf refused, not a number; unreachable today), 30 (Bug), and D noted
under message 1; +2 tests (an_external_enums_object_needs_exactly_one_key,
an_internally_tagged_variant_holding_one_value_is_refused). `just ci`
green, 188 tests. NEXT: box 12 (STORAGE_DECISIONS status line still says
A-E "proposed": say what changed while building; tick ITHELL_PLAN box 5),
then box 13 commit, then ITHELL_PLAN box 6 (schema): propose API first.

## 2026-12-07 (committed): boxes 1-10 pushed, `just ci` green

Todd fixed his 3 clippy warnings; I rustfmt'd storage.rs (whitespace
only, the hook needs it) and added `.vscode/settings.json` (copied from
formoxus: rust-analyzer runs clippy on all targets, so pedantic warnings
reach the Problems view). `just ci` green (186 tests). Todd: "Commit and
push" -> committed and pushed. NEXT (mine): STORAGE_PLAN box 11 (rustdoc
on public items, lib.rs crate doc still says only TableSpec exists, a
doctest on StorageSpec), then box 12 (ci, tick ITHELL_PLAN box 5,
handoff); box 13 is a second commit. STILL UNAPPROVED by Todd: my
messages/choices A-D in the entry below. After box 5: ITHELL_PLAN box 6.

## 2026-12-07 (end): the walk is written, 70 tests green

Todd wrote the builder (StorageSpec/Storage/Conversion, Table wraps
TableEntry, table_spec.rs renamed table.rs), then: "Go ahead and write
Storage::to_value and Storage::from_value" (one-time delegation, like
TableSpec). I wrote ithell/src/storage/{path,problem,kind,check,write,
read}.rs, to_value/from_value/check_unseen in storage.rs, fixed his line
40 (read closure set a Result; needs `move`; write closure needs
Peek<'m,'static>), made with_table/with_conversion return Self, made
TableEntry name/schemafull + ref_target pub(crate). Wired the check into
.build() to test it, restored his, then he said "Leave your version", so
it is back in. Unapproved messages I added: What::Bug ("… (a bug in
ithell, not in your code; please report it)"), external enum object with
!= 1 key, a leaf the oracle refuses that is not a number; internally
tagged enum with a one-value variant = Unsupported. LEFT: clippy in his
code (Default for StorageSpec, if-panic -> assert, Debug missing fields)
and his storage.rs not rustfmt'd; boxes 11-13 (docs, just ci, commit).

## 2026-12-07 (final): F, G, H decided; ready for Todd's box 4

Todd: refuse untagged enums with data (F), refuse tuples / tuple structs
of 2+ / tuple variants of 2+ (G: "anything that can be written as a tuple
can be more clearly written as a struct"), Rust names for fields AND
variants in paths (H, `Renamed.title`). Unit-only untagged kept = names
(my call, said so). Tests reworked: storage.rs 43, storage_spec.rs 27
(4 new refusal tests + unit-only untagged builds); messages for the new
refusals are mine, not yet approved by Todd. Docs updated: ITHELL U, V
(table rows + exceptions paragraph), Z; STORAGE_DECISIONS F/G/H; PLAN
box 3 ticked, box 10 shrunk. Everything since 63c9cd9 UNCOMMITTED. NEXT:
Todd writes STORAGE_PLAN boxes 4-10; I do 11-12.

## 2026-12-07 (latest+1): H decided, F/G reframed

H DECIDED: variants in paths by RUST name (`$AcceptWithPenalty`); applied
to the test, ITHELL Z, STORAGE_DECISIONS H + trap 5 (select_variant_named
matches the STORED name; both names used side by side). ASKED: fields too
(`Renamed.title` vs approved `Renamed.label`)? F: formoxus has NO unsafe
(lint deny, not forbid); it allocs Partial::alloc::<T>() for the whole
model and writes from its node tree, where the variant is already chosen
(the user picked it), so it never guesses. Same split works here (dry run
first). Offered: refuse untagged enums with data, like tuples, and F
vanishes. G: Todd inclined to refuse tuples. surreal-table refused tuple
structs only as TABLES; as fields SurrealValue handled tuples (array;
SurrealQL types them as literal `[string, int]`). apcsp uses none (only
newtypes). Proposed: refuse tuples, tuple structs and tuple variants of 2+,
keep one-field forms; awaiting yes before rewriting tests.

## 2026-12-07 (latest): STORAGE_DECISIONS.md + STORAGE_PLAN.md

Todd: A yes (formoxus path spelling), B messages fine, C got it; asked
for STORAGE_DECISIONS/PLAN and which fields Storage/StorageSpec hold.
Done, UNCOMMITTED: the two files (decisions A-H, 13 boxes; 1-2 ticked),
ITHELL Z records the spelling (stored names, `$variant`, `["k"]`),
ITHELL_PLAN box 5 + CLAUDE.md point at them, +4 path tests (storage.rs
44, storage_spec.rs 22). FOUND: `unsafe_code = "forbid"` means no safe
Partial from a bare shape (alloc_shape, TypePlanCore::from_shape,
set_shape all unsafe), so untagged enums can't be read by trying
variants as V says: decision F OPEN (recommended: one read walk generic
over a sink trait, Partial or dry run). G OPEN: tuple part paths
(recommended `Pair[1]`, `$New`, `$Tup[1]`). H (variant by stored name)
pinned, Todd to confirm. NEXT: Todd answers F/G, writes boxes 4-10.

## 2026-12-07 (later): Todd writes Storage; flatten/skip refused

Todd approved the 11 messages and is WRITING StorageSpec/Storage himself
from my outline (in chat: one classify-a-shape fn shared by check, write
and read; leaves via the oracle's own SurrealValue impls; traps: Cow<str>
is a Pointer to unsized str, Partial consumes self so untagged needs a
throwaway Partial, Ref's `_data` PhantomData may need set_default, check
needs a visited set, messages with/without colon after the path). He has
started (lib.rs exports storage::{ReadError, Storage, StorageSpec,
WriteError}); do not touch src/.

Answers: B yes: refuse facet flatten + all skips at .build(); I added 6
tests to storage_spec.rs (now 20) + recorded in DECISIONS U and the
not-yet list item 10; UNCOMMITTED. Trap told: `skip` sets both
skip_serializing and skip_deserializing flags, check FieldFlags::SKIP
first. C: I had claimed the oracle writes Number::I8 etc.; WRONG, the
sized-int impls write Int (Decimal past i64), so V was already right; no
edit made. A OPEN: Todd asked whether to pull formoxus's path types into
cet for ithell + formoxus to share. My answer: not now (formoxus's
ModelPath uses Rust field names + a proc macro, NodePath has form-only
identity keys; ithell's error paths use stored names and are display-only);
adopt formoxus's spelling (`[]`, `[i]`, `$Variant`) so a later move to cet
changes no message. Waiting on his answer before pinning enum/map paths.

## 2026-12-07: box 5 tests COMMITTED; who writes Storage is OPEN

I reported box 5 (tests, the not-yet list, both snags, 11 messages to
review) and asked A (commit?) and B (Todd writes Storage, or I?). Todd,
leaving for school: "write the necessary memory and commit and push" —
that answers A only. Committed and pushed. `just ci` is RED (unresolved
`ithell::Storage`/`StorageSpec`), expected, as with box 4's tests.

NEXT: ask B again (Todd writes Storage, or delegates). He has not reviewed
the 11 messages yet; changes to them are his call. Do NOT write Storage
until he says so ([[feedback-todd-owns-the-runtime]]).

## 2026-12-06 (later): box 5 decided, tests written

Todd answered my box 5 proposal; ITHELL_DECISIONS T-AA. StorageSpec ->
.build() -> Storage { to_value, from_value } for any T: Facet;
with_table, with_conversion::<T>(fn(&T)->Value, fn(Value)->Result<T,String>);
box 7 adds Storage::registered() from inventory (table! submits a fn
pointer; conversion! macro_rules). Checks at .build() (panic). Converts
what surreal-table/SurrealValue handled (Todd's rule), oracle measured on
4.0.2; unit-only enum = name (finding 4). Password never stored (Todd's
later idea: auto-hash type). chrono plain dep + facet chrono (Todd: no
feature). Strict reading, errors with paths. The SurrealValue impls NOT
yet converted are listed after AA (Todd asked for that note).

Snags found writing tests (told Todd): facet 0.46.5 has no Facet for
VecDeque/LinkedList/BinaryHeap (moved to the not-yet list); the
SurrealValue derive breaks on a field named `map`. Models + matcher idioms
checked in a scratch crate (no ithell code). NEXT: commit when told; Todd
(or I, if he delegates again) writes Storage.


## ▶ 2026-12-06: cet done, ithell committed, box 3 DONE

cet's REF_AND_REPR work (`Ref<T>`, `#[cet::serde]`) is done and pushed,
so ITHELL_PLAN boxes 1-2 are ticked. Todd: "A yes, B (ii), go ahead with
box 3", then "make the change in cet and commit and push".

1. ithell's pending work (SurrealDB 4.0.2 bump, decisions/plan split, B/H
   revisions) COMMITTED and pushed: 39eca77.
2. cet: rust-version 1.100, msrv recipe + CI job removed, lock on smallvec
   rc.1; pushed 99f2aba ([[rust-version-floor]]).
3. Box 3 DONE (uncommitted when written): facet, facet-reflect (no
   `regex`), surrealdb-types in `ithell`; `rust-version = "1.100"`; no
   msrv. cargo warns `cet`/`surrealdb-types` unused until box 4.

**Box 4: API DECIDED (N-S), tests WRITTEN, uncommitted.** Todd said yes to
A-F of my proposal: `TableSpec<M>`, `&str` facet names, panics +
`#[track_caller]`, `.build()` -> `Table<M>`; one with_assert per field; heck snake_case names (all confirmed by Todd),
schemafull default, every Ref a REFERENCE, on_delete on Ref/Option/Vec/
set/all-Ref enum. Todd mid-turn: `table!` is THE normal way (as `form!`),
compile errors there; the builder's runtime panics are the backstop.
Tests: `ithell/tests/table_spec.rs` (42 tests + a helper; +2 for a model that is not a struct, and heck added, 2026-12-06) + `table_spec_caller.rs` (panic
location; own binary since it swaps the panic hook). Models checked in a
scratch crate (no ithell code); facet's shape Display gives
`Option<Ref<X>>` etc. as the messages assume. The only accessor tests use
is `Table::name()`. Todd then asked me to WRITE TableSpec ("Just go ahead and
write TableSpec for me. I'd like to see an example." One-time delegation,
not a standing change to [[feedback-todd-owns-the-runtime]]). Done in
`ithell/src/table_spec.rs` on his skeleton (his FieldSpec holding
`&'static Field`, kept); 44 tests + doctest pass (with_name now uses Call, schemaless twice refused, per Todd), `just ci` green; COMMITTED; box 4
ticked. Choices to surface: Descriptor read once per field in new() (a
cet error panics there); `Call` type for message prefixes; `ref_target`
by decl_id; `#[expect(dead_code)]` on Table's schemafull/fields until box
6. NEXT: box 5, the walk; agree its API with Todd first.

**Before that, box 4 was:** Agree the API with Todd first
(names are his), then I write tests with NO implementation
([[feedback-todd-owns-the-runtime]], [[feedback-show-scope-before-writing-code]]).

SurrealDB 4.0.2 upgrade DONE on both sides ([[surrealdb-4-upgrade]]).

## ▶ 2026-12-05, second session: decisions taken, probes done

Todd answered A-L in chat; they are written into ITHELL_DECISIONS.md's
"Decisions" (the old ITHELL_PLAN.md, renamed) with his reasons. In short: A builder + `table!` sugar (as
formoxus); C `Ref<T>` goes in CET, `T: Facet`, not necessarily a table;
E `table!` registers via inventory; F ASSERT everything except `pattern`
(and `check`); G leaning `relation!`; H create the model itself, don't send
DB-set fields; I CRUD first + a raw-SurrealQL entry point so all queries
pass through ithell; J serde stays for the wire, ithell uses facet only;
K gradual, surreal-table's output as the oracle; L declarations in apcsp's
`storage`.

Box 2 (probes) is DONE, findings in the plan: `Value: SurrealValue`
(identity), `r#in` reports as `in`, facet's shape carries `tag` and
rename_all-applied variant `rename`s, Magnet needs no attrs if unit
variants go out as their name, `Language` needs a per-type conversion hook.

Box 3, answered later the same session: id is `Ref<Self>` (not Option),
`Ref<T>`'s key a `String` for now, relations get a separate `relation!`
(DEFINE TABLE … TYPE RELATION differs). LEFT OPEN, J: Todd asked to avoid
stating the enum representation twice (facet + serde). facet's derive
ignores `#[serde]` (probed: no "serde" in facet-macros-impl), and a derive
can't add attributes; an ATTRIBUTE macro in cet above the derive could
write both (serde_with's `#[serde_as]` pattern). Else a test that they
agree. Todd asked whether to just forbid facet's tag/rename and use serde's:
NO, measured: SurrealDB 3 takes SurrealValue, its serde route
(`SerdeWrapper`) stores a nested chrono DateTime as a plain string, and
cet's Ref<T> would be a string too, so the walk is facet and needs facet's
names (plan J points 5-6). DECIDED: attribute macro in cet (Todd, reluctantly);
suggested design: dev writes #[facet(...)], macro mirrors it to #[serde(...)]. Then the plan was split (Todd: decisions and work in two files, side by side):
ITHELL_DECISIONS.md (why) and a new ITHELL_PLAN.md, 12 flat boxes. Boxes
1-2 are cet's, planned in cet's REF_AND_REPR_{DECISIONS,PLAN}.md; next
work is there.

Also done this session, COMMITTED in both repos (Todd: "commit both"):

1. ithell: `cet = { path = "../cet/cet" }` (workspace dep, used by
   `ithell`; cargo warns "unused dependency" until code uses it), CI clones
   cet in all 4 jobs, CLAUDE.md/Cargo.toml say `reference/` is now LIVE
   for apcsp (fixes apcsp needs are made here).
2. apcsp: `crates/surreal-table{,-macros}` git-rm'd, workspace dep points
   at `../ithell/reference/surreal-table`, `trybuild` workspace dep dropped
   (only surreal-table used it), its `ithell.md` memory updated.
   `cargo check --workspace --all-targets` green.

Not done: `rust-version`/`just msrv` for ithell (Cargo.toml comment says
add it once ithell has deps; cet's floor is 1.90 from facet).
