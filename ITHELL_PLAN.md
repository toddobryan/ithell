# ITHELL_PLAN: building Ithell, and moving apcsp onto it

**Status: 2026-12-13, boxes 1 to 12 done but for Todd's review of box 8: apcsp is on Ithell (merged to its `main`, `9928a59`) and `reference/` is deleted.** Before that, 2026-12-09: **boxes 1 to 8 done (box 8 committed `36d7efe`, awaiting Todd's review). Boxes 9 to 11 are to be built together, the queries as apcsp's move needs them (Todd, 2026-12-09); Ithell's query API decided as `ITHELL_DECISIONS.md` AX to AZ; apcsp's side decided in apcsp-dioxus's `ITHELL_MIGRATION_DECISIONS.md` (A to F), worked in its `ITHELL_MIGRATION_PLAN.md` on apcsp's branch `ithell`.** Every decision this plan builds on is
in `ITHELL_DECISIONS.md`, by its letter (A to M) and its probe findings
(box 2's 1 to 5, J's 5 and 6). This plan is the work: the boxes in order,
each one small enough to finish and merge on its own.

## How each box runs

The same way as in formoxus and cet. At the start of a box, Todd and
Claude agree on the API it adds: the names are Todd's. Claude then writes
the tests against that API, with no implementation behind them, so the
tests say what a dev should see rather than what was easy to build. Todd
writes the runtime, and the tests' first run is against his code. Claude
writes the docs and the text of every message a dev reads (panics, compile
errors), and reviews what Todd writes. A box that belongs to cet is planned
and tracked in cet's `REF_AND_REPR_PLAN.md`, and is listed here only for
the order.

## Boxes

- [x] **1.** (cet) **`Ref<T>`,** per decisions B and C: a typed reference
  to a `T: Facet` with a `String` key, naming no database, so a models crate
  can hold one with no storage behind it. Nothing in Ithell can read a model
  that refers to another until it exists, and a model's own `id` field is
  one (B). Built in cet's `REF_AND_REPR_PLAN.md`. DONE 2026-12-06 in cet
  (not merged there yet): `cet::Ref`, and with cet's `serde` feature its
  serde form `{"type", "key"}`, safe only within one build.

- [x] **2.** (cet) **The representation macro,** per decision J: an
  attribute macro, written above a model's `#[derive(…)]`, that copies the
  facet attributes giving an enum's or a struct's representation (`tag`,
  `rename_all`, `rename`) into matching `#[serde(…)]` attributes. Ithell
  reads the facet ones and serde never sees them, so without this the two
  would be written twice and could drift. Built in cet's
  `REF_AND_REPR_PLAN.md`. DONE 2026-12-06 in cet (not merged there yet):
  `#[cet::serde]`, behind cet's `serde` feature. It also copies `content`
  and `untagged`, and writes `rename_all` as a `rename` per name, by
  facet's rule, since facet and serde split acronyms differently.

- [x] **3.** (Claude) **Dependencies and the floor.** `ithell` gains
  `facet` and `facet-reflect` at 0.46.5, the same as cet's, because two
  minor versions of facet are two unrelated `Facet` traits and nothing
  would compile; and `surrealdb-types` at its latest major, 4. The
  workspace then has a `rust-version`, derived from those dependencies.
  No runtime code. DONE 2026-12-06: `surrealdb-types` 4.0.2 (the whole
  workspace moved with apcsp on 2026-12-05, and the SurrealDB findings in
  `ITHELL_DECISIONS.md` were probed again on it, unchanged). The floor is
  1.100, not facet's 1.90: facet-reflect accepts any smallvec 2
  pre-release, and smallvec 2.0.0-rc.1 needs 1.100. cet had claimed 1.90
  only because its lockfile held an older pre-release; it now says 1.100
  too. Since that equals the pinned toolchain, Todd chose no `just msrv`
  and no CI job in either repo until the pin moves past it. Until box 4
  uses them, cargo warns that `cet` and `surrealdb-types` are unused.

- [x] **4.** **The declaration builder,** per decisions A and B, and its
  API per N to S (agreed 2026-12-06). Tests written by Claude, ahead of the
  code: `ithell/tests/table_spec.rs` and `table_spec_caller.rs`; until the
  builder exists they do not compile, so `just ci` is red. DONE 2026-12-06:
  Todd asked Claude to write `TableSpec` ("I'd like to see an example"), in
  `ithell/src/table_spec.rs`; all 44 tests pass, `just ci` green. A value of
  Ithell's own (a `TableSpec<M>` or whatever Todd names it) built at startup
  for a model `M`: the table's name (the model's name in snake_case unless
  given), schemafull or schemaless, and for each field the storage details
  that are not on the model, which are a SurrealQL type that replaces the
  derived one, a `computed` field's expression, an index, and `on_delete`.
  Every field name it is given is checked against `M`'s shape when it is
  built, and a misspelling is a panic naming the model, the field and the
  fields it has. The builder also refuses a model with no `id: Ref<Self>`,
  `on_delete` on a field that is not a `Ref<T>` (decided in cet's K to Q),
  a field cet marks `computed` with no expression, and an expression on a
  field that is not `computed`. The trap is decision H's first one: a field
  apcsp sets with `VALUE time::now()` and `READONLY` is a `computed` field
  in cet's terms, so the dev has to mark it so on the model, and the
  builder's message should say that when it refuses the expression.

- [x] **5.** **Model to `Value` and back,** per decision D, and its API
  per T to AA (agreed 2026-12-06; tests written by Claude, ahead of the
  code: `ithell/tests/storage.rs` and `storage_spec.rs`). Built in the boxes of
  `STORAGE_PLAN.md`, with its reasons in `STORAGE_DECISIONS.md` (2026-12-07). What it does not
  convert yet is listed after AA. The original scope: one walk over
  the shape in each direction. It covers what apcsp's models hold: structs,
  `Option`, `Vec` and sets, text, numbers, `bool`, chrono datetimes,
  `cet::Email`, `Ref<T>` as a `RecordId` (its table from `T`'s
  declaration, found by comparing shapes by `Shape.id` and never by
  address, since cet's box 1 found one type's shape at two addresses), and
  enums, written from the shape's `tag` and each
  variant's `rename` (finding 3) with a unit variant of an untagged enum
  written as its name (finding 4). It also takes a conversion registered
  for one type, declared in the storage crate, for a type like apcsp's
  `Language` that is stored differently from how serde writes it (finding
  5). The tests compare the walk's output with what surreal-table's
  `SurrealValue` derive writes for the same model, which is decision K's
  check. Two traps: a datetime must become a SurrealDB datetime, not text
  (J's finding 5 is what happens otherwise); and whether an unsupported
  type is refused at startup or at the first save is decided here, when a
  test first needs it.

  Done 2026-12-07 (`STORAGE_PLAN.md`): `ithell/src/storage.rs` and
  `storage/`; 73 tests (`storage.rs` 44, `storage_spec.rs` 28,
  `storage_spec_caller.rs` 1) and a doctest, `just ci` green. A type is
  refused at `.build()` if a table's model holds it, and at the first save
  or read otherwise (`STORAGE_DECISIONS.md` E).

- [x] **6.** **The schema,** per decisions E and F: `DEFINE TABLE`,
  `DEFINE FIELD` and `DEFINE INDEX` from the shape, cet's `FieldDescriptor`,
  cet-storage's `StorageDescriptor` and the declaration. A field's type comes from its Rust type (`option<…>` for
  an `Option`, `record<question>` for a `Ref<Question>`) unless the
  declaration replaces it. cet's constraints become `ASSERT`s, all but
  `pattern` and `check`; `unique` and `unique_together` become `UNIQUE`
  indexes; `readonly` becomes `READONLY`; `computed` becomes `VALUE` with
  the declared expression; and a text field refuses the empty string,
  since empty text is `None` (already decided, point 3). The tests compare the output
  with surreal-table's for the same model, so every difference is one a
  test states on purpose, such as the new `ASSERT`s. Two traps: a `DEFAULT`
  on a field the model always sends never applies (H's second trap), so
  this box decides whether the declaration refuses one or Ithell leaves
  such a field out when it is `None`; and whatever handles cet's keys should
  leave room for a key a dev defines carrying its own SurrealQL (F's last
  paragraph).

  DECIDED 2026-12-07 as `ITHELL_DECISIONS.md` AB to AI: `Storage::schema()`;
  `DEFAULT` waits (AG), so the trap above does too. Two things come first:
  `unique`, `unique_together`, `readonly` and `computed` move to
  `cet-storage`, a plan in cet (AI), DONE 2026-12-07; and
  `with_conversion::<T, R>` (AD), which changes box 5's tests.

  Done 2026-12-07 by Claude, at Todd's request: `with_conversion::<T, R>`
  first (box 5's tests changed, 7 new), then `Storage::schema()` in
  `ithell/src/storage/schema.rs`, tested by `ithell/tests/schema.rs` (52
  tests: apcsp's tables against the oracle, one per rule, and the schema
  loaded into an embedded SurrealDB). What the database settled, and what
  is left, is `ITHELL_DECISIONS.md` "What building box 6 found" and the
  list after it. `just ci` green, 251 tests.

- [x] **7.** **`table!`,** per decisions A and E. BUILT 2026-12-08 by
  Claude, committed 2026-12-09, approved by Todd 2026-12-09.
  DECIDED 2026-12-08 as
  `ITHELL_DECISIONS.md` AJ to AQ (with `tables!`, `HasTable<S>` and
  `StorageSpec::with_linked_tables::<S>()`), and built in the boxes of
  `TABLE_PLAN.md`, by Claude at Todd's request. The original scope: a function-like macro in
  the storage crate, written beside the model's crate rather than in it,
  that expands to the builder of box 4. Its value over the builder is that
  a misspelled field or an unknown key is a compile error at the token,
  pinned by trybuild goldens, and that it registers the table with
  `inventory` so that a schema can be generated from every table linked
  into the binary. A `Ref<T>` whose `T` has no declaration becomes an error
  here, at the latest when the schema is generated. surreal-table's
  goldens in `reference/surreal-table/tests/ui/` show which misuses its
  derive caught; most still apply, and the ones about derives do not.

- [ ] **8.** **`relation!`,** per decision G: the same as `table!` for an
  edge table, which SurrealDB declares with `TYPE RELATION IN … OUT …`
  and, optionally, `ENFORCED`. Its `in` and `out` fields are a `Ref<A>`
  and a `Ref<B>` written `r#in` and `out`, which facet reports as `in` and
  `out` (finding 2), so nothing is renamed.

  DECIDED 2026-12-09 as `ITHELL_DECISIONS.md` AR to AW, and BUILT the
  same day by Claude at Todd's request (`just ci` green, 311 tests), in the
  boxes of `RELATION_PLAN.md`. A probe found that surreal-table drops an
  assertion on `in` or `out` without a word (AV fixes it). An endpoint
  need not be written `r#in`: `#[facet(rename = "in")] teacher` works
  too, and is what apcsp's edges do today.

- [x] **9.** **Queries,** per decisions H and I. Built with boxes 10 and
  11, each call when a store needs it (Todd, 2026-12-09). Its API is
  decided as `ITHELL_DECISIONS.md` AX to AZ; which calls apcsp needs, and
  which stay raw SurrealQL, is apcsp-dioxus's
  `ITHELL_MIGRATION_DECISIONS.md`, which also proposes moving every model
  at once on a branch (revising K). The original scope: create, read by id, read
  many by id, update and delete, each converting through box 5's walk, and
  one entry point that runs any SurrealQL with its values bound through the
  walk and its results read back through it. Creating sends the model
  without its `computed` fields, and reading fills them in (H). Each
  query on a table's model can take `T: HasTable<S>` (AN), so a type with
  no table does not compile. A write
  the schema refuses (an `ASSERT`, a `UNIQUE` index, `ON DELETE REJECT`)
  comes back as an error naming the field and the rule, never a panic, so
  the app can show it on the form: the email rule depends on it, since
  SurrealDB refuses some addresses cet takes (ITHELL_DECISIONS, "What
  building box 6 found" 9, decided 2026-12-08). This box
  brings in the `surrealdb` SDK (with its in-memory engine for tests),
  which is much heavier than `surrealdb-types`, so it may belong behind a
  feature.
  **Split into its own boxes in `QUERY_PLAN.md` (2026-12-10), the live
  checklist.** 2026-12-10 (apcsp's box 7): `get`, `get_many`, `QueryError` and
  `Connection` decided in detail as BB; `surrealdb` is a plain dependency
  (AY, no feature after all); `tests/query.rs` written by Claude (17
  tests), waiting for Todd's runtime: until then it does not compile,
  and `just ci` is red. **DONE 2026-12-12:** every call built and
  documented (`QUERY_PLAN.md` box 15), and pushed.

- [x] **10.** (Todd, then Claude for the check) **apcsp's first table,**
  per decisions K and L: one leaf table with no references
  (`academic_year`), declared with `table!` in apcsp's `storage` crate
  while the model still derives `SurrealTable` too. apcsp's
  `gen-schema` output and its tests must not change in what they check.
  This proves the whole path once, before it is repeated.
  2026-12-13: DONE with box 11, not before it: apcsp moved every model at
  once on a branch (apcsp's `ITHELL_MIGRATION_DECISIONS.md` D, revising K).

- [x] **11.** **The rest of apcsp,** one model at a time (K). Each model
  drops `SurrealTable` and `SurrealValue`, gains `Facet` and cet's
  attributes, uses cet's `Ref<T>`, loses its `…ForCreate` struct (H), and
  has its declaration in `storage` (L). The trap is the order: a model
  that has not moved cannot hold cet's `Ref<T>`, which does not implement
  `SurrealValue`, and a model that has moved cannot refer to one with no
  declaration. So models move from the leaves inward, each after the
  tables it refers to. `Language` registers its conversion (finding 5),
  and `GeneralStore`'s `by_id` and `by_ids` become box 9's calls.
  `QuestionCoversContent` gains `index` on both ends (Todd, 2026-12-09):
  apcsp's derive asks for them today, inside `#[surreal(…)]`, where
  surreal-table never read them, so its schema has none
  (`RELATION_PLAN.md`, "What changed while building" 7).
  2026-12-13: DONE. apcsp's `ITHELL_MIGRATION_PLAN.md` boxes 1 to 13,
  merged to its `main` (`9928a59`); `just test` and `just e2e` green.

- [x] **12.** (Claude) **Delete `reference/`** here, with apcsp's path
  dependency on it, the workspace members and comments that name it, and
  the CI note about its goldens.
  2026-12-13: DONE. apcsp's move merged to its `main` (`9928a59`), with
  `surreal-table` in none of its `Cargo.toml`s. The CI and toolchain
  notes on goldens now name `ithell/tests/ui/`, which pin rustc the same
  way.
