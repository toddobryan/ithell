# ITHELL_PLAN: SurrealDB storage for plain facet models

**Status: DRAFT, 2026-12-05.** Nothing is decided here beyond what earlier
plans already decided (listed below) and M. Decisions A to L are open for Todd.
The boxes at the end are the order of work, and only box 1 is ready to start.

## What Ithell is, and why

Ithell replaces apcsp-dioxus's `surreal-table` and `surreal-table-macros`.
Those crates work: every apcsp table derives `SurrealTable`, and the schema
file `create_tables.surql` is generated from the derives. But they put the
database on the model. A model derives `SurrealTable` and `SurrealValue`,
carries `#[surreal_table(…)]` and `#[surreal(…)]` attributes, and so the
same struct that feeds a form and crosses the wire also says how SurrealDB
indexes it.

Ithell keeps the model plain. A model derives `Facet` and nothing
storage-specific. What is true of its data wherever it lives is written on
it through `cet`. What only the database needs is declared in Ithell,
beside the model, not on it. Storage then reads the model the way formoxus
does: by reflecting over its facet `Shape`, not by a derive that the model
has to carry.

The copies in `reference/` are there so the generation code already
written (the DDL in `table_info.rs`, the attribute handling in
`field_meta.rs` and `table_meta.rs`) can be read beside the code replacing
it. They build and their tests run, but they are not maintained, and they
are deleted at the end (box 7).

## Already decided elsewhere

These come from earlier plans and memory, and this plan builds on them
rather than reopening them.

1. **Models stay plain** (Todd, 2026-11-25, `models_stay_plain.md`). No
   storage-specific attribute or trait impl goes on a model, even one that
   would cost no dependency. Facts that several consumers care about may go
   on the model in a neutral vocabulary, which is `cet`'s.

2. **Which constraint lives where** (Todd, 2026-12-04, cet's CET_PLAN
   decisions K to Q, `model_constraints_split.md`). On the model, through
   `cet`: `min`, `max`, the lengths, `pattern`, `min_items`/`max_items`,
   `check`, `unique`, `unique_together`, `readonly` and `computed`. On the
   type: required or not (`Option`), integer range, `Email`, `Ref<T>`, and
   that empty text is `None`. In Ithell: storage types, SurrealQL
   expressions (including a `computed` field's), indexes, renames, and
   `on_delete`, which is allowed only on a `Ref<T>`.

3. **Empty text is `None`, and Ithell enforces it** with an `ASSERT`
   (decision K-Q, point 4).

4. **The orphan rule shapes the design** (`storage_separate_from_models.md`,
   2026-11-23). The SurrealDB SDK's `create`, `insert`, `update` and
   `upsert` take `D: SurrealValue`. Ithell cannot implement that foreign
   trait for an app's model type, which is foreign to it as well. So the
   conversion between a model and `surrealdb_types::Value` is one generic
   facet walk written once, not an impl per type.

5. **A storage-agnostic `Ref<T>`** that derives `Facet` and names no
   database, which the storage layer maps to a `RecordId`. apcsp's
   assignment form needs it: `groups[].questions[]` holds `String` ids until
   it exists (formoxus's CUSTOM_FIELDS_PLAN decision I, apcsp box 8).

6. **Every record keeps a random id that means nothing**
   (`feedback_random_ids.md`). Uniqueness is a `UNIQUE` index, never a
   meaningful or compound key.

## What it has to replace

surreal-table's features, with how many of apcsp's models use each
(counted 2026-12-05). The attribute names are surreal-table's.

1. **The table itself.** `SurrealTable` gives the table name (snake_case of
   the struct, or `table_name`), the id (a required `id: RecordId` field),
   `schema_mode(schemafull)` (15) or schemaless, `write_mode`
   (overwrite / if-not-exists), and `type` = any, normal or
   `relation(enforced)` (3).

2. **Per field:** `type = "…"`, a raw SurrealQL type for when the derived
   one is wrong, as for tagged enums (5, with `flexible`); `default`;
   `value = "…"` with `readonly` (4, all `time::now()`); `assertion` (1);
   `reference`, with `on_delete` (12, 5 of them `reject`); `unique` (13);
   `index` (10).

3. **Per table:** `unique_together` and multi-column `index`.

4. **Relations** (edge tables such as `teaches`, `has_role`): `in` and
   `out` fields, written `r#in` in Rust and renamed through
   `#[surreal(rename = "in")]` (7 each).

5. **A `…ForCreate` struct** for each table: the fields a caller supplies,
   leaving out the id and whatever the database sets. apcsp names them 44
   times (`QuestionForCreate` 17, `AssignmentForCreate` 11, `UserForCreate`
   8, and four more). `create_serde` adds serde to it for server functions.

6. **`Ref<T>`**: a typed `RecordId`, checked against `T`'s table when built
   from one.

7. **Schema generation.** Each derive registers its table with `inventory`
   at link time. `registered_tables()` gathers them, and apcsp's `cli
   gen-schema` writes `create_tables.surql` from them. A fixtures test fails
   when the file is stale.

8. **Compile errors** for misuse, pinned by trybuild goldens in
   `reference/surreal-table/tests/ui/`: an enum, a generic or tuple struct,
   a missing or mistyped id, a field type that is not a `SurrealValue`,
   unknown attributes, and both `index` and `unique` on one field.

9. **Enum representation**, written twice today, once for SurrealDB and once
   for serde: `#[surreal(tag = "type", rename_all = "snake_case")]` next to
   the same `#[serde(…)]` (5). facet has the same attributes.

Not in surreal-table, but next to it in apcsp, and possibly Ithell's:
`GeneralStore`'s `by_id` and `by_ids` (in apcsp's `storage` crate), and
the YAML seed loader in `fixtures`.

## Prior art

**Magritte** (Lukas Renggli, 2006), a Smalltalk meta-description
framework. A model gets one description, and views, editors and
persistence are all driven from it. That is close to what facet's `Shape`
plus `cet` gives this project, with `form!` as the editor and Ithell as the
persistence. Todd is reading it before deciding A to L. Worth noting while
reading: where Magritte puts a description that only one consumer uses,
which is decision 1 above seen from the other side.

## Decisions for Todd

**A. How a table is declared.** Three shapes:

1. A function-like `table!` macro written at a call site, the way `form!`
   is. Field names are checked at compile time, and it expands in a crate
   that does not define the model.
2. A plain builder, run once at startup, whose field names are checked
   against the model's `Shape` then. No macro at all, so nothing to learn
   beyond Rust, but a misspelled field is a startup panic rather than a
   compile error.
3. Both: the builder is the real thing, and `table!` is checked sugar over
   it, which is the relationship `form!` has to `FormSpec`.

**B. What a declaration produces, and how the database finds a model's
id.** Because of the orphan rule, a declaration has to produce a value or a
type of Ithell's own (a `TableSpec<M>`, say), never an impl on the model.
Separately: today a model must have an `id: RecordId` field. Is that still
the rule (with the field becoming a `Ref<Self>`), or does the declaration
name the id field?

**C. Where `Ref<T>` lives.** A models crate has to name it, and the model
must not depend on a database. Three places:

1. `cet`. It is a value type any consumer reads, which is what `cet` is
   for, and models already depend on `cet`.
2. A small core crate in this repo with no SurrealDB dependency (`ithell`),
   with the SurrealDB side in a second crate (`ithell-surreal`, say).
3. `ithell` itself, depending on `surrealdb-types`, as surreal-table does
   now. Simplest, but every models crate then builds SurrealDB's types,
   including for the browser.

Also part of C: what its key is (any `RecordIdKey`, or only a string or a
number), and whether `T` must be a declared table.

**D. The conversion between a model and a `Value`.** One facet walk in each
direction. To decide: which Rust types it supports at first (apcsp needs
structs, enums of every kind it has, `Option`, `Vec`, sets, chrono and
possibly jiff datetimes, `Ref<T>`, `cet::Email`), and what happens on a type
it does not support: a startup panic naming the path and type, the way
formoxus refuses a tuple struct, or an error at the first save.

**E. Schema generation, and how the tables are found.** Generating
`DEFINE TABLE`, `DEFINE FIELD` and `DEFINE INDEX` from the shape, the `cet`
constraints and the declaration is clearly Ithell's job. Less clear is how
it finds every table. surreal-table's derive registers each one through
`inventory`, which only sees tables in crates linked into the binary. A
declaration macro could register the same way, or the app could list its
tables once, the way a formoxus `types!` list does.

**F. Which `cet` constraints the database enforces.** `unique` and
`unique_together` become `UNIQUE` indexes, `readonly` becomes `READONLY`,
and `computed` becomes a `VALUE` with the expression from the declaration.
Open: do `min`, `max`, the lengths and `pattern` also become `ASSERT`s?
Doing so makes the database the last line of defence against a bug in the
app. The trap is `pattern`: `cet` checks it with `regress` (JavaScript
syntax), and SurrealDB's `string::matches` uses Rust's `regex`. The two
mostly agree, but they are not the same language.

Also part of F, for later: Todd wants devs to be able to define constraint
keys of their own (2026-12-05, cet's MODEL_CONSTRAINTS_PLAN, "Later:
constraints a dev defines"). Nothing is designed, but whatever F decides
for `cet`'s keys should not rule out a dev's key carrying its own SurrealQL.

**G. Relations.** How a declaration says a table is an edge from `A` to
`B` (enforced or not), and how its `in` and `out` fields are named. Rust
needs `r#in`, and how facet reports a raw identifier's name is to be
checked (box 2).

**H. What replaces `…ForCreate`.** It is the change apcsp will feel most,
since the structs appear 44 times. Options:

1. The id becomes optional, or a `Ref<Self>` the caller makes, so the model
   itself is what gets created, and fields the database sets are simply not
   sent. cet's decision K-Q already allows this for `computed` ("`table!`
   may just not send it").
2. Ithell provides a generic view over the model that leaves those fields
   out.
3. The app keeps its own creation structs, written by hand.

**I. How much query API Ithell provides.** Only conversion and schema,
with apcsp's stores still writing their SurrealQL, which is where it lives
today? Or also create, read by id, read many by id, update and delete, which
apcsp's `GeneralStore` partly does now?

**J. serde.** Dioxus server functions send models with serde, so apcsp's
models keep serde derives either way. The question is whether Ithell uses
serde anywhere (recommended: no, facet only), and whether an enum's
representation can be stated once, in facet's attributes, with serde told
to match, rather than in both.

**K. How apcsp moves over.** surreal-table and Ithell can live side by side,
one model at a time, because each model chooses its storage by what it
derives or declares. To decide: whether to migrate gradually, or on a
branch all at once (`feedback_radical_refactors_on_a_branch.md`), and which
model goes first. A leaf table with no references is the obvious first
choice: `academic_year`, say.

**L. Where apcsp's declarations go.** In the `storage` crate, beside the
SurrealQL, so that `models` ends up with no SurrealDB dependency at all.
That depends on C.

**M. The repo. DECIDED 2026-12-05 (Todd): public on GitHub,** like `cet`,
at github.com/toddobryan/ithell. Still to do when it happens: once Ithell
depends on `cet` by path, CI has to clone `cet` beside it, as formoxus's CI
does.

## Boxes

- [ ] **1.** (Todd) Read about Magritte. Note anything that changes or
  settles A to L.

- [ ] **2.** (Claude) Probe the facts the decisions lean on, and report
  findings, not code. Three are known now: whether `Value` itself
  implements `SurrealValue`, so the SDK accepts a converted model as-is
  (D); what facet reports as the name of a raw-identifier field such as
  `r#in` (G); and how facet's `tag` and `rename_all` lay out each kind of
  enum, compared with what apcsp stores today (D, J).

- [ ] **3.** (Todd) Decide A to L. Claude expands any letter on request.

- [ ] **4.** (Claude) Turn the decisions into build boxes: tests first, by
  Claude, against the decided API; then the runtime, by Todd. This plan is
  rewritten at that point.

- [ ] **5.** Build, per box 4.

- [ ] **6.** apcsp moves onto Ithell, per K, with its `gen-schema` output
  and its tests unchanged in what they check.

- [ ] **7.** Delete `reference/` here, and `crates/surreal-table` and
  `crates/surreal-table-macros` in apcsp.
