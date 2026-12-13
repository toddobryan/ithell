# ITHELL_DECISIONS: SurrealDB storage for plain facet models

**Status: DECIDED, 2026-12-05; N to S and T to AA 2026-12-06; AB to AI 2026-12-07; AJ to AQ (box 7) 2026-12-08.** What Ithell is,
what it replaces, what the probes found, and decisions A to M, all taken
by Todd the day the repo was made; N to S are box 4's API, T to AA box 5's. The work they lead to is `ITHELL_PLAN.md`. This file was
`ITHELL_PLAN.md` until then; its first three boxes, which got to these
decisions, are recorded at the end.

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

The crates in `reference/` are there so the generation code already
written (the DDL in `table_info.rs`, the attribute handling in
`field_meta.rs` and `table_meta.rs`) can be read beside the code replacing
it. They are no longer copies: on 2026-12-05 apcsp deleted its own and now
depends on these by path (`../ithell/reference/surreal-table`), so that
Ithell can be open without all of apcsp. A fix apcsp needs in surreal-table
is made here. Nothing else changes in them, and they are deleted at the end
(`ITHELL_PLAN.md`'s last box).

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

   **REVISED 2026-12-07 (AI): `unique`, `unique_together`, `readonly` and
   `computed` move to a new crate, `cet-storage`,** since they mean
   something only for a stored model. The rest stays in `cet`.

   Ithell reads the model's half with cet's reader, which is built
   (MODEL_CONSTRAINTS_PLAN decision N). `cet::Descriptor::of(field)` gives a
   field's `constraints: Option<Constraints>`, its `validator:
   Option<Check>` (the `check` function), and the flags `unique`,
   `readonly` and `computed`. `Constraints` has one variant per kind:
   `Ordered { min, max }` (each a `Bound`, whose `peek()` gives the value),
   `Text { min_length, max_length, pattern }` and `Collection { min_items,
   max_items }`. `unique_together` is on the struct, not a field:
   `Descriptor::of_struct(shape)` lists each group's field names, and
   `Descriptor::verify(shape)` refuses keys that compile but cannot all
   hold.

   **Since AI was built (2026-12-07):** the reader is
   `cet::FieldDescriptor::of(field)`, with `constraints` and `validator`
   only. The flags are `cet_storage::StorageDescriptor::of(field)`'s
   `unique`, `readonly` and `computed`; `unique_together` is
   `StorageDescriptor::unique_together(shape)`; and each reader has its own
   `verify(shape)`. `TableSpec` reads both.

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
persistence. Todd skimmed the thesis before answering A to L (box 1).

## What box 2 found

Probed 2026-12-05 in a scratch crate on facet 0.46.5 and surrealdb-types
3.3.0 (the versions apcsp locked then), with each of apcsp's enum kinds
derived three ways: `SurrealValue`, `Facet` and serde. **Probed again the
same day on surrealdb-types 4.0.2 and surrealdb 4.0.2, when apcsp moved to
SurrealDB 4: every finding below, and J's finding 5, came out the same,**
output for output, and `content()` still takes `D: SurrealValue`.

1. **`Value` implements `SurrealValue`** (`kind_of()` is `Any`), and
   `into_value` and `from_value` are the identity on it. The SDK's
   `create`, `insert`, `update` and `upsert` take `content<D: SurrealValue>`
   (surrealdb 3.2.4), so a model converted to a `Value` by Ithell's walk
   can be handed to the SDK as it is, and a read can come back as a `Value`
   for the walk to turn into the model. No wrapper type is needed for D.

2. **facet reports `r#in` as `in`.** A field written `r#in`, `out` or
   `r#type` has the `Field.name` `"in"`, `"out"` or `"type"`, with no
   `rename`. A relation's endpoints need no rename at all, so the
   `#[surreal(rename = "in")]` apcsp writes seven times goes away (G).

3. **facet's shape records an enum's representation, enough to reproduce
   what apcsp stores.** With `#[facet(tag = "type", rename_all =
   "snake_case")]`, `Shape.tag` is `Some("type")`, and every variant's
   `rename` holds the snake_case name (`dont_accept`,
   `accept_with_penalty_per_day`), so `rename_all` is already applied.
   apcsp's `SurrealValue` stores a unit variant of such an enum as
   `{ type: 'dont_accept' }` and a struct variant as its fields plus
   `type`, which is also what serde writes. A walk that reads `tag` and
   each variant's `rename` writes the same `Value`.

4. **apcsp's `Magnet` needs no attribute under facet.** `SurrealValue`'s
   default for a plain unit enum is `{ Jc: {} }`, which is why apcsp writes
   `#[surreal(untagged)]` and a `value = "…"` on every variant to get the
   string `'Jc'`. serde writes a plain unit enum as `"Jc"`. If Ithell's walk
   writes an untagged-by-default unit variant the way serde does, as its
   name, `Magnet` is stored as it is today with nothing on it.

5. **One more case D has to cover: a type with its own storage form.**
   `Language` is not derived. It has a hand-written `SurrealValue` that
   stores its alpha code as a string, while serde writes the variant name.
   That mapping is storage-specific, so under decision 1 it cannot go on
   the model. Ithell needs a way to register a conversion for a type,
   keyed by its shape and declared in the storage crate, the way formoxus's
   `types!` registers a field for a type.

## Decisions

**A. How a table is declared. DECIDED (Todd, 2026-12-05): 3, as in
formoxus.** A builder is the real thing, checked against the model's
`Shape` when it runs, and a function-like `table!` is checked sugar over it,
which is the relationship `form!` has to `FormSpec`. The macro expands in
the storage crate, which does not define the model.

**B. What a declaration produces, and the id. DECIDED (Todd, 2026-12-05):
a value of Ithell's own, and `id: Ref<Self>`, always present. REVISED the
same day (Todd, in cet's REF_AND_REPR decisions B and K): the database
makes the key, not the caller.** A new model is built with
`id: Ref::default()`, a `Ref` with an empty key; creating it leaves the id
out of what is sent, the database makes a random key, and the model read
back has it. The field is still `Ref<Self>`, never an `Option`, so readers
of saved records never handle a missing id. Ithell refuses, before calling
SurrealDB, an empty key in any `Ref` field other than the model's own id
(SurrealDB would reject it anyway, less clearly). Because Because of
the orphan rule, a declaration produces a value of Ithell's own (a
`TableSpec<M>`, say), never an impl on the model; that part is settled.

The rest of B, as first decided, for the record. On the id, Todd asked whether the storage layer could generate the `id`
field, then answered it himself: other readers need the id, so it has to
be on the model. A macro outside the model cannot add a field to it anyway.
The field's type was box 3's question 1, and Todd chose option 1:

1. `id: Ref<Self>`, always present. The caller makes a fresh random id when
   building a new model (`Ref::new()`, say), so nothing about the model
   changes between "not saved yet" and "saved". This fits H's option 1
   with no `Option` anywhere, and fits `feedback_random_ids.md`: SurrealDB
   accepts a given id as readily as it makes one.
2. `id: Option<Ref<Self>>`, `None` until the database sets it. Every reader
   then handles a missing id, including ones that only ever see saved
   records.

Option 1's "the caller makes a fresh random id" is what the revision
replaced. Separately, whether the declaration may name a field other
than `id` can wait until a model needs it.

**C. Where `Ref<T>` lives. DECIDED (Todd, 2026-12-05): in `cet`, with
`T: Facet`.** `T` need not be a table: in an app with no storage, a
`Ref<T>` is just a reference to a `T`. Ithell maps it to a `RecordId`, taking
the table name from `T`'s declaration, so a `Ref<T>` to a type with no
declaration is an error Ithell reports (when, depends on E). This is work in
the cet repo, ahead of Ithell's use of it. **Its key is a `String`, for now**
(Todd, 2026-12-05, box 3 question 2): a random id in SurrealDB is a string,
and `feedback_random_ids.md` rules out array keys.

**D. The conversion between a model and a `Value`. DECIDED (Todd,
2026-12-05): one facet walk each way, with types supported as apcsp needs
them.** Box 2 settled the two facts it rests on: a `Value` goes to the SDK
as it is (finding 1), and the shape carries an enum's tag and variant names
(finding 3). Two things to carry into the build boxes: a unit enum with no
tag is written as its variant's name (finding 4), and a type like
`Language` with its own storage form needs a conversion registered for it
in the storage crate (finding 5). Still to choose when it comes up: a
startup panic or an error at the first save for an unsupported type.

**E. Schema generation, and how the tables are found. DECIDED (Todd,
2026-12-05): `table!` registers each table**, through `inventory` as
surreal-table's derive does. Ithell generates `DEFINE TABLE`, `DEFINE
FIELD` and `DEFINE INDEX` from the shape, the `cet` constraints and the
declaration. The trap carries over from surreal-table: `inventory` sees
only tables in crates linked into the binary, so the binary that writes the
schema (apcsp's `cli gen-schema`) must link the storage crate where the
declarations live, which it does today.

**F. Which `cet` constraints the database enforces. DECIDED (Todd,
2026-12-05): an `ASSERT` for every constraint that can be one; `pattern`
is left out.** `unique` and `unique_together` become `UNIQUE` indexes,
`readonly` becomes `READONLY`, `computed` becomes a `VALUE` with the
declaration's expression, and empty text being `None` is asserted (already
decided, point 3). `min` and `max` (rendered from `Bound::peek()` through
the same walk as any value), the lengths and the item counts become
`ASSERT`s. Two cannot: `pattern`, since cet's syntax (JavaScript's, through
`regress`) and SurrealDB's (Rust's `regex`) differ, and `check`, which is a
Rust function. Both stay checked by the app only. The paragraph below
still applies.

Also part of F, for later: Todd wants devs to be able to define constraint
keys of their own (2026-12-05, cet's MODEL_CONSTRAINTS_PLAN, "Later:
constraints a dev defines"). Nothing is designed, but whatever F decides
for `cet`'s keys should not rule out a dev's key carrying its own SurrealQL.

**G. Relations. DECIDED (Todd, 2026-12-05): a separate `relation!`
macro**, the edge-table counterpart of `table!`, saying the edge runs from
`A` to `B` and whether it is enforced. Separate rather than a key on
`table!` because SurrealDB declares an edge differently too (`DEFINE TABLE
… TYPE RELATION`, with its own `IN`/`OUT` clauses). Box 2 found that `r#in`
is reported as `in` (finding 2), so the endpoint fields need no rename.

**H. What replaces `…ForCreate`. DECIDED (Todd, 2026-12-05): 1.** The
model itself is created. Fields the database sets are not sent, and when
the record is read back they are filled in like any other field. Since B's
revision the id is one of them: a new model's id has an empty key and is
not sent. How a create says which fields to leave out is for the build
boxes; Todd's sketch (2026-12-05) is something like `m.without_id()` or
`m.without_computed()` that the conversion honours, rather than a second
struct. The conversion is Ithell's own facet walk (D), so it needs nothing
from serde.
Traps for the build boxes:

1. A field the database sets must still have a value in the Rust struct
   before it is saved. cet's `computed` already requires a `Default` for
   that reason, and a `readonly` field set by a `VALUE` (apcsp's four
   `time::now()` fields) is the same case, so it should be `computed` too.
2. A field with a SurrealQL `DEFAULT` that is always sent never gets its
   default. If the model always has a value, the declaration's default is
   dead, and Ithell should say so rather than emit it.

**I. How much query API Ithell provides. DECIDED (Todd, 2026-12-05): the
low-hanging fruit first, plus a way to run any SurrealQL through Ithell.**
To start: create, read by id, read many by id, update and delete, which
covers apcsp's `GeneralStore`. And an entry point that takes raw SurrealQL
(binding values and converting results through the walk), so that every
query apcsp writes goes through an Ithell call. As Ithell grows, the
SurrealQL it can replace is then already gathered in those calls. Eventually
Ithell may cover anything SurrealQL can say.

**J. serde. DECIDED (Todd, 2026-12-05): models keep serde for the wire,
because it is faster than facet's serializers; Ithell itself uses facet
only.** Box 2 found that facet's attributes carry an enum's representation
(finding 3), so `#[surreal(tag = …, rename_all = …)]` is replaced by
`#[facet(…)]`. `#[serde(…)]` stays, since serde's derive reads only its own
attributes, so the representation is still written twice, now in two
consumer-agnostic vocabularies rather than one of them storage-specific.

Todd asked (box 3, question 4) whether the doubling can be avoided, and if
not, that the two must not be allowed to disagree. What is known:

1. **facet cannot read serde's attributes.** facet 0.46.5's derive ignores
   `#[serde(…)]` entirely (the word does not appear in `facet-macros-impl`),
   so a `Shape` never learns serde's tag.
2. **A derive cannot add attributes to the type it derives on,** so
   facet's derive cannot emit `#[serde(…)]` either.
3. **An attribute macro can do both.** One written above `#[derive(…)]`
   sees the item before the derives run, and can add `#[facet(tag = …,
   rename_all = …)]` and, when `Serialize` or `Deserialize` is in the
   derive list, the matching `#[serde(…)]`. This is how `serde_with`'s
   `#[serde_as]` works. It would live in `cet`, since the representation is
   consumer-agnostic and models already depend on `cet`. Its traps: it must
   be written above the derive (below it, it runs too late; `serde_with`
   documents the same rule), and it must not emit `#[serde]` on a type that
   derives neither serde trait, which would not compile.
4. **Otherwise, a check.** A test helper (in `cet` or Ithell) that
   serializes each variant with serde and compares it with what the shape
   says, failing on any difference.

Todd then asked (2026-12-05) whether facet's tag is needed at all, if
serde does all the serializing: could Ithell refuse `#[facet(tag)]`,
`rename` and `rename_all`, and tell devs to use serde's? It cannot, because
Ithell's conversion is not serde, and cannot be:

5. **SurrealDB 3 does not take serde.** The SDK takes `SurrealValue`.
   surrealdb-types does offer a serde route, `SerdeWrapper<T>`, but it loses
   the types SurrealDB tells apart. PROBED: a struct with a
   `chrono::DateTime<Utc>` field is stored as `when: d'1970-01-01T00:00:00Z'`
   by the `SurrealValue` derive and as `when: '1970-01-01T00:00:00Z'`, a
   plain string, through `SerdeWrapper`, which a `TYPE datetime` field
   rejects. (It special-cases a datetime only at the top level.)
   surrealdb's own `RecordId` survives because its serde impl is special,
   but cet's `Ref<T>` cannot depend on SurrealDB, so through serde it would
   be stored as a string too. That is why the conversion is a facet walk
   (already decided, point 4): the shape tells it a field is a datetime or a
   `Ref<Question>`.
6. **So Ithell needs the representation from facet's shape,** for the walk
   and for the schema alike: an enum's tag and variant names, and any
   field's renamed name, which is what `DEFINE FIELD` must use. serde's
   attributes are invisible at run time. Refusing facet's attributes
   would leave Ithell writing names serde does not. 3 or 4 above stands.

**DECIDED (Todd, 2026-12-05): 3, an attribute macro in `cet`.** Its open
questions are in cet's `REF_AND_REPR_DECISIONS.md`, and it is built per
cet's `REF_AND_REPR_PLAN.md`. A suggestion to start from: the dev writes facet's own
attributes (`#[facet(tag = …, rename_all = …)]`, a field's or variant's
`#[facet(rename = …)]`), which Ithell needs anyway, and the macro adds the
matching `#[serde(…)]` to each. The statement is then in one vocabulary,
facet's, and the macro only mirrors it (Todd agreed, 2026-12-05). Things
its design must settle:

1. Its name, and that it goes above `#[derive(…)]`. Below the derive it
   runs too late, and a dev who puts it there should get an error saying
   so, not a silent mismatch.
2. It writes serde's attributes only when `Serialize` or `Deserialize` is
   derived, since `#[serde]` without either does not compile.
3. A `#[serde(tag, rename, rename_all, content, untagged)]` the dev wrote
   alongside is refused: two statements of one fact is what the macro is
   for removing.
4. Which of facet's representation keys it carries over, at least the ones
   apcsp uses: `tag`, `rename_all`, `rename`, and an untagged unit enum's
   default (box 2, finding 4), which needs no attribute in either.

**K. How apcsp moves over. DECIDED (Todd, 2026-12-05): gradually, one model
at a time,** so that surreal-table's output checks Ithell's: while a model
still derives `SurrealTable`, the schema Ithell generates for it and the
`Value` it converts to can be compared with surreal-table's. A leaf table
with no references (`academic_year`, say) goes first.

**L. Where apcsp's declarations go. DECIDED (Todd, 2026-12-05): in the
`storage` crate.** The models are just models, and anything specific to
storage lives in storage, so `models` ends up with no SurrealDB dependency.
C puts `Ref<T>` in `cet`, which is what makes that possible.

**M. The repo. DECIDED 2026-12-05 (Todd): public on GitHub,** like `cet`,
at github.com/toddobryan/ithell. Ithell now depends on `cet` by path
(`../cet/cet`), and CI clones `cet` beside it, as formoxus's CI does.

## Box 4: the declaration builder

Proposed by Claude and DECIDED by Todd, 2026-12-06, from every storage
attribute apcsp's models carry today. Its tests are `ithell/tests/table_spec.rs`
and `ithell/tests/table_spec_caller.rs`.

**N. The type. DECIDED: `TableSpec<M>`,** made with `TableSpec::new()` and
set up with `with_*` calls, as formoxus's `FormSpec` is. A declaration in
apcsp's `storage` crate reads:

```rust
pub fn question_number() -> Table<QuestionNumber> {
    TableSpec::new()                                  // "question_number", SCHEMAFULL
        .with_on_delete("question", OnDelete::Reject)
        .with_type("data", "object")
        .with_flexible("data")
        .with_computed("created_at", "time::now()")
        .with_index("number")
        .build()
}
```

What it declares, against surreal-table's attribute and apcsp's count of
uses: `with_type(field, "…")`, a SurrealQL type replacing the derived one
(`type`, 5); `with_flexible(field)` (`flexible`, 5); `with_computed(field,
"…")`, only on a field cet marks `computed` (`value`, 6); `with_assert(field,
"…")`, added to cet's `ASSERT`s, for a rule across fields (`assertion`, 2);
`with_index(field)` (`index`, 6); `with_on_delete(field, OnDelete::…)`, with
SurrealDB's five choices, `Reject`, `Cascade`, `Ignore`, `Unset` and
`Then(…)` (`reference(on_delete)`, 5); `schemaless()` (1); `with_name("…")`
(`table_name`, 0). Gone rather than carried over: `type = "int"` and its
`assertion` (a `u32` field and cet's `min`), `unique` and `unique_together`
(cet's, on the model), and the email `assertion` (cet's `Email`). Left out
until a model needs them: `default` (none in apcsp; H's second trap is box
6's) and an index over several fields (none).

**O. How a field is named. DECIDED: a `&str`, the field's facet name,**
so `r#in` is `"in"` and a renamed field is named by its rename, which is
also the column's name. Only a field of `M` itself, not one inside it: apcsp
declares nothing on a nested field. Each `with_*` checks the name against
`M`'s shape when it is called, and is `#[track_caller]`, so a misspelling
panics at the dev's own line. `table!` (box 7) makes these compile errors.
**`table!` is the normal way to declare a table** (Todd, 2026-12-06, as
`form!` is in formoxus): it should catch as much as it can at compile
time. A dev who calls `TableSpec::new()` directly may get those same
mistakes only at run time, and that is the risk they take by not using
the macro. The builder's panics are the backstop, not the main check.
A typed path like formoxus's `path!` was more than one level of fields
needs.

**P. Mistakes panic, and `.build()` finishes. DECIDED.** A declaration runs
once, at startup, so a `Result` would only be unwrapped. `new()` checks
that `M` is a struct with named fields and has `id: Ref<M>`, never an
`Option`; each `with_*` checks what it can see
alone; and `.build()` checks what needs the whole declaration, such as a
`computed` field with no expression. `table!` calls `.build()` itself. It
returns a `Table<M>`, a different type from `TableSpec<M>`, so an unfinished
declaration cannot be registered or used (box 7 registers a `Table`).

**Q. Schemafull by default. DECIDED.** apcsp has 14 schemafull tables and
one schemaless, and Ithell knows every field. `schemaless()` is the way out.

**R. Every `Ref` is a `REFERENCE`, automatically. DECIDED.** Every `Ref`
field of apcsp's that is not a relation's `in` or `out` carries `reference`
today, and the only one without it is a computed field on a relation. So
a table's `Ref` fields are all `REFERENCE`, and `with_on_delete` says what
happens when the target is deleted (SurrealDB's default, `IGNORE`, if not
said). A relation's `in` and `out` are box 8's.

**S. What `on_delete` accepts. DECIDED: a `Ref<T>`, an `Option`, `Vec` or
set of one, or an enum whose every variant holds only a `Ref`.** The last
is for the two fields that hold `surrealdb_types::Either2<Ref<A>, Ref<B>>`
today (`CourseContent.parent`, with `on_delete = "reject"`, and an edge's
`assignee`). Under L the model cannot depend on SurrealDB, so it gets an
enum of its own, such as `enum Parent { Course(Ref<Course>),
Source(Ref<Source>) }`. How such an enum is stored is box 5's.

**Settled with the tests (Todd, 2026-12-06).** `.build()` returns a
`Table<M>`, whose `name()` is all the tests read. The default table name is
surreal-table's rule, heck's snake_case, so `HTMLPage` is `html_page`.
Every `with_*` may be written once per field, `with_assert` included: one
expression is plenty, and several conditions are joined with `AND`.
`with_flexible` needs `with_type(field, "object")`, checked at `.build()`
so the two may come in either order. `OnDelete::Then` holds a `String`,
for now.

## Box 5: the conversion between a model and a `Value`

Proposed by Claude and DECIDED by Todd, 2026-12-06. Measured first: what
surreal-table's oracle (the `SurrealValue` derive of surrealdb-types
4.0.2) writes for each kind of type, and every type apcsp's models hold.
The tests are `ithell/tests/storage.rs` and `ithell/tests/storage_spec.rs`.

**T. `StorageSpec` → `.build()` → `Storage`. DECIDED.** The conversion
needs every table (a `Ref<Question>` becomes `question:abc` only through
`Question`'s declaration) and every registered conversion, so it is a
method of one value holding both, made as `TableSpec` is:

```rust
let storage = StorageSpec::new()
    .with_table(question())
    .with_table(source())
    .with_conversion::<Language>(language_to_value, language_from_value)
    .build();
let value: Value = storage.to_value(&question)?;   // Result<Value, WriteError>
let back: Question = storage.from_value(value)?;   // Result<Question, ReadError>
```

**REVISED 2026-12-07 (AD): a conversion is to a Rust type,
`with_conversion::<T, R>(fn(&T) -> R, fn(R) -> Result<T, String>)`.** As
first decided, a conversion was two function pointers, `fn(&T) -> Value` and
`fn(Value) -> Result<T, String>`, so that box 7 can register one at
compile time. `to_value` and `from_value` take any `T: Facet`, not only a
table's model, since box 9 binds plain values through them.

REVISED 2026-12-08 (AO): no `Storage::registered()` and no `conversion!`;
`StorageSpec::with_linked_tables::<S>()` adds the registered tables, and
conversions stay builder calls. As first planned:

Box 7 adds `Storage::registered()`, built from the `inventory`, as
surreal-table's `registered_tables()` is: `table!` submits a function
pointer that builds its `Table`, and a `conversion!` (a `macro_rules!`,
no proc macro) submits a conversion. Only something made at compile time
can go in the inventory, so a `TableSpec` built at run time cannot
register itself; that is what `StorageSpec` is for. `registered()` runs
the same checks as `.build()`.

**U. The checks are at `.build()`, which panics at startup. DECIDED**
(resolving D's "startup panic or first save"). `.build()` walks every
table's model, nested types included, and refuses, with the path and the
fix: a type the walk cannot convert and no conversion covers; a
`cet::Password` (W); a `Ref<T>` whose `T` has no table; a map whose keys
are not `String`; an enum of `Ref`s with two variants to the same table,
which a record could not tell apart; a field marked `#[facet(flatten)]` or
any of facet's `skip` attributes, which the walk does not handle yet and
would otherwise write wrong without a word (Todd, 2026-12-07); a tuple, a
struct with two or more unnamed fields, or a variant holding two or more
unnamed values, and an untagged enum with a variant holding data (V's
exceptions); two tables with one name, or one model; and a conversion
registered twice. Conversions and tables may come in any order, which is why it waits for `.build()`. A type that is no
table's model, given straight to `to_value` or `from_value`, is checked
there and gives a `WriteError` or `ReadError`.

**V. What it converts: what surreal-table handled. DECIDED** (Todd: if
surreal-table handled it, so does Ithell; if not, it waits). surreal-table
converted nothing itself, since every field had to be a `SurrealValue`, so
this is what that trait and its derive handle, as the oracle writes it:

| Rust | `Value` |
|---|---|
| `bool` | `Bool` |
| `i8` to `i64`, `isize`, `u8` to `u32` | `Number::Int` |
| `u64`, `usize` | `Int` while it fits an `i64`, `Decimal` above |
| `f32`, `f64` | `Number::Float` |
| `String` | `String` |
| `Option<T>` | `None` (the key is still written), or the `T`; `Null` reads as `None` |
| `Vec`, `[T; N]`, `BTreeSet`, `HashSet` | `Array` (not SurrealDB's `Set`) |
| `BTreeMap` / `HashMap<String, T>` | `Object` |
| `Box`, `Arc`, `Rc`, `Cow` | what they hold |
| a struct with named fields | `Object`, by facet names |
| a one-field tuple struct (`Markdown(String)`) | what it holds |
| a tuple, a tuple struct of two or more | refused (below) |
| `chrono::DateTime<Utc>`, `NaiveDate`, `NaiveTime`, `NaiveDateTime` | `Datetime`, `Date`, `Time`, `Timestamp` |
| `cet::Email` | `String` |
| `cet::Ref<T>` | `RecordId`, `T`'s table and the key |
| an enum of `Ref`s (S) | the bare `RecordId`, read back by its table |
| an enum, no attribute | `{ Unit: {} }`, `{ New: v }`, `{ Named: {..} }` |
| `tag` and `content` | `{ t: "Unit", c: {} }`, `{ t: "New", c: v }` |
| `untagged`, unit variants only | `"Unit"` (its name), as with no attribute |
| `untagged`, a variant with data | refused (below) |
| `tag` alone | `{ type: "Unit" }`, `{ type: "Named", ..fields }`; a variant holding one value is refused (below) |
| a registered type (`Language`) | its conversion |

Variant and field names are facet's, after `rename` and `rename_all`. One
difference from the oracle, on purpose (finding 4): an enum whose variants
are all unit variants, with no attribute, is written as the variant's name,
as serde writes it; apcsp gets the same from `#[surreal(untagged)]` today.

Two things surreal-table handled are refused instead (Todd, 2026-12-07),
since apcsp's models use neither. **Tuples**, a struct with two or more
unnamed fields, and a variant holding two or more unnamed values: "anything
that can be written as a tuple can be more clearly written as a
struct/object with named fields." A struct with one unnamed field
(`Markdown(String)`) and a variant holding one value are kept. **An
untagged enum with a variant holding data:** its stored value does not say
which variant it is, so reading one back means trying each variant in turn,
and facet-reflect cannot back out of a failed try without `unsafe`, which
the workspace forbids (`STORAGE_DECISIONS.md` F). An untagged enum of unit
variants only is stored as each variant's name, as with no attribute.

Found while building, and refused too (Todd, 2026-12-07): **an internally
tagged enum with a variant holding one unnamed value.** The tag is a key
beside the variant's fields, and such a variant has no fields to put it
beside. It gets the "cannot convert" message, so a conversion can still
store it.

A table model's own id with an empty key is left out of the object, so
the database makes one (B); an empty key in any other `Ref` is a
`WriteError`. `computed` fields are written like any other; leaving them
out of a create is box 9's (H).

**W. A model holding a `cet::Password` cannot be stored. DECIDED.** A
plaintext password is never written to the database; a hash is, in a
`String` field, and better in a table apart from personal data, linked to
the user (as apcsp's `credentials` table is). Later, perhaps (Todd's
idea): a password type that is hashed when written and whose hash is never
read back except to check a password against it.

**X. `chrono` is a plain dependency, with facet's `chrono` feature. DECIDED**
(Todd: SurrealDB has no feature to turn off `Date` and `Datetime`, so
neither does Ithell). `chrono` was already in the build through
surrealdb-types.

**Y. Reading is strict. DECIDED.** A missing key is a `ReadError` unless
the field is an `Option`, which reads as `None`. A key the type does not
have is a `ReadError`, except at the top level of a schemaless table,
which may hold fields its model does not.

**Z. Errors carry a path. DECIDED.** `ReadError` and `WriteError` say where,
from the type down: `` `Question.data.answer_choices[2].text`: expected a
string, found a number ``. A panic at `.build()` uses `[]` for any item,
since it names a type, not a value.

Spelled as formoxus spells a model path (Todd, 2026-12-07), so that if
paths later move into cet for both crates to share, no message changes:
`.name` for a field, `[2]` for an item by its place, `["k"]` for a map
entry (the key quoted as Rust would), `[]` for any item or entry at
`.build()`, and `$Name` for a variant. Fields and variants are named as
they are written in Rust, as formoxus names them, not after `rename` or
`rename_all` (`` `Renamed.title` ``,
`` `Internal.$AcceptWithPenalty.deduction_percent` ``; Todd, 2026-12-07:
"that's what devs will be looking at in the code. The renames really
only matter if you're looking in the db"). Only a key the model does not
have is shown as stored (`` `Source.nmae` ``), since it has no Rust name.
Tuples are refused (V), so a tuple's parts need no spelling.

**AA. The oracle check. DECIDED** (decision K). A test model that can
derive both `Facet` and `SurrealValue` is converted both ways, and the two
`Value`s must be equal; a difference is one a test states on purpose.
Models holding a `Ref` or an `Email`, which are not `SurrealValue`s, are
checked against a `Value` written out by hand.

### What `SurrealValue` handles that Ithell does not, yet

Every `SurrealValue` impl in surrealdb-types 4.0.2, checked 2026-12-06,
against V. The rest of that list is converted. Waiting until a model
needs one:

1. `std::time::Duration` (SurrealDB `duration`).
2. `uuid::Uuid` (`uuid`).
3. `bytes::Bytes` (`bytes`). A `Vec<u8>` is an array of numbers, as it is
   for the oracle.
4. `half::f16`.
5. `serde_json::Value`.
6. `geo_types`' points, lines and polygons (`geometry`).
7. `std::net::IpAddr`, `Ipv4Addr` and `Ipv6Addr`.
8. `http::HeaderMap` and `http::StatusCode`.
9. `VecDeque`, `LinkedList` and `BinaryHeap`: facet 0.46.5 has no `Facet`
   impl for them, so no model can hold one (found writing the tests).
10. The derive's `flatten` and per-variant `value` attributes. (Its
   `default` is facet's `#[facet(default)]`, read since 2026-12-10 by
   facet-json's rule: `has_default` in `storage/read.rs`.)
   `value` was apcsp's way to write `Magnet` as a string, which finding 4
   makes unneeded. facet's own `flatten` and `skip` attributes
   (`skip`, `skip_serializing`, `skip_deserializing`,
   `skip_serializing_if`) are refused by `.build()` until then (U), since
   the walk would write a flattened field as a nested object and a skipped
   one anyway.

Not waiting, never converted: `SerdeWrapper<T>`, the serde route J's
finding 5 rules out; and SurrealDB's own types (`Value`, `RecordId`,
`Datetime`, `Either2` and the rest), which a model cannot hold under L.
`i128` and `u128` are not `SurrealValue`s, so surreal-table did not handle
them either.

## Box 6: the schema

Proposed by Claude and DECIDED by Todd, 2026-12-07, against apcsp's
`crates/fixtures/src/assets/surql/create_tables.surql`, which
surreal-table generates today (the oracle for this box, as `SurrealValue`
was for box 5).

**AB. `Storage::schema(&self) -> String`. DECIDED.** Not a method on
`Table`: a field's type names other tables (`record<course>`, after any
`with_name`) and a conversion's type (AD), and only `Storage` holds them
all. A `Table` needs no `Storage` to be built; the names are filled in
when the schema is written (Todd asked). One block per table, sorted by
table name, a blank line between blocks: `DEFINE TABLE … SCHEMAFULL;`
(or `SCHEMALESS`), then a `DEFINE FIELD` per field in the struct's order
with `id` left out, then the `DEFINE INDEX`es. Plain `DEFINE`, with no
`OVERWRITE` or `IF NOT EXISTS`, as apcsp uses. apcsp's generator keeps
its banner, header and `fn::` block; after box 7 it calls
`Storage::registered().schema()` (REVISED by AO: `STORAGE.schema()`, a
`Storage` built with `with_linked_tables::<S>()`).

**AC. A field's type comes from the same `classify` as the conversion,
unless `with_type` replaces it. DECIDED.** Matching the oracle: a struct
is an object literal (`{family_name: string, …}`), an `Option` is
`option<…>`, a list or set is `array<…>`, `[T; N]` is `array<T, N>`, a
unit-only enum is a literal union (`'Hsu' | 'Jc'`), an enum of `Ref`s is
`record<a> | record<b>`, and every `Ref` anywhere in the field's type adds
`REFERENCE` (R). Different on purpose, each with a test saying so: every
integer is `int` (the oracle gives `number` for any but `i64`, which is
why apcsp wrote `type = "int"`); an enum with data is a union of object
literals (the oracle's type for one was wrong, so apcsp declared `object
FLEXIBLE`); and a map is `object FLEXIBLE`, since a schemafull table drops
keys it was not told of (to be confirmed by AH's database tests).

**AD. A conversion is to a Rust type `R`, not to a `Value`. DECIDED**
(revises T). `with_conversion::<Language, String>(|l| l.code().to_string(),
|code| Language::from_code(&code).ok_or(…))`: the schema's type is `R`'s,
so a dev never writes SurrealQL for it or touches a `Value`; `R` is
checked by `.build()` like any type; and a stored value of the wrong kind
gets the walk's own message. Costs: the conversion's closures take the
`Storage` so they can walk `R`; `R` cannot be or hold a converted type
(the check refuses the loop); and a union of plain values (`string |
int`) cannot be expressed, since `surrealdb_types::Either2` is not
`Facet` and an untagged enum with data is refused (F in
`STORAGE_DECISIONS.md`). That last could be narrowed later (below). Box
5's tests change to the new signature before box 6's are written. BUILT
2026-12-07 by Claude (Todd: "Write the tests, but either before or after
the implementation"), with two new messages, 31 and 32 in
`STORAGE_DECISIONS.md`'s catalogue, and `R = Value` ruled out until an
escape hatch is needed (Todd).

**AE. One `ASSERT` per field, its parts joined with `AND`. DECIDED.** In
this order: the integer type's range, for any integer narrower than `i64`
(`$value >= 0 AND $value <= 255`, and `$value >= 0` for `u64`); text is not
empty (`$value != ""`, ithell's half of "empty text is `None`"); `min` and
`max` (`$value >= 1`, the bound written by the walk and printed as
SurrealQL); the lengths (`string::len($value) >= n`); the item counts
(`array::len($value) <= n`); an `Email` (`string::is_email($value)`, as the
oracle has it); and last, the declaration's `with_assert`, as written. On
an `Option` field, Ithell's own parts become `$value IS NONE OR (…)`; the
dev's `with_assert` is not wrapped. `readonly` is `READONLY`, `computed` is
`VALUE` with the declared expression, `unique` is an index named
`uq_{table}_{field}`, `unique_together` is `uq_{table}_{a}_{b}`, and
`with_index` is `idx_{table}_{field}`. Clauses and indexes come in the
oracle's order.

**AF. Nested constraints are the app's alone, for now. DECIDED.** A
constraint or a `Ref` inside a nested struct (`User.name.given_name`)
cannot be reached through an object-literal type. Dotted `DEFINE FIELD`s
(`name.given_name`, `items[*].question`) could carry an `ASSERT` or a
`REFERENCE`, but apcsp has neither case and whether SurrealDB 4 takes a
`REFERENCE` there is unprobed. Below.

**AG. `DEFAULT` waits. DECIDED.** `TableSpec` has no `with_default` (N), so
H's second trap waits with it. Below.

**AH. Tests compare text, and run the schema. DECIDED.** Text: each table
against apcsp's output for the models apcsp has, every difference a test
of its own. And a few tests that load the schema into an embedded
SurrealDB (`surrealdb` with `kv-mem`, a dev-dependency) to show that it is
accepted, that the walk's output passes its `ASSERT`s, and that bad values
fail them. Things those settle: whether cet's `Email` check and
`string::is_email` agree; whether cet's lengths (in `char`s) and
`string::len` count alike; whether a `UNIQUE` index takes two `NONE`s;
that a map needs `FLEXIBLE`; and that a `u64` past `i64::MAX` (written as a
decimal) is refused by `TYPE int`.

**AI. `unique`, `unique_together`, `readonly` and `computed` move to
`cet-storage`. DECIDED (Todd, 2026-12-07).** Todd: `readonly` and
`computed` make sense only when a model is stored, and a form reads them
only because it edits stored objects; a bare form has no use for them.
So they leave `cet` for a new crate in cet's workspace, `cet-storage`,
which names no consumer, so that formoxus can read it as well as Ithell
(`#[facet(cet_storage::unique)]`, or shorter after `use cet_storage
as ds;`). `cet` keeps `Email`, `Password`, `Ref<T>`, `min`, `max`,
`min_length`, `max_length`, `pattern`, `min_items`, `max_items`, `check`,
`Constrained` and `#[cet::serde]`. This changes rule 1 (CLAUDE.md): a
model may carry attributes from vocabulary crates that name no consumer,
never `ithell::` or `formoxus::`. A plan of its own in cet, done before
box 6. Two traps: the alias works only because the grammar macro writes
its namespace itself (cet's writes `Some("cet")`, whatever the dev
typed), so `cet-storage`'s must write `Some("cet_storage")`; and
`Descriptor` loses three flags and `of_struct`, which `TableSpec` reads
today (`with_computed`, `with_index`). Named the same day (cet's
`CET_STORAGE_DECISIONS.md` A to C): the crate is `cet-storage` (first
`cet-datastore`), it depends on `cet`, its reader is
`cet_storage::StorageDescriptor`, and `cet::Descriptor` is renamed
`cet::FieldDescriptor`, so `TableSpec` reads one of each. DONE 2026-12-07
(cet's `CET_STORAGE_PLAN.md`, boxes 1 to 9). Changed while building:
`StorageDescriptor::verify` also refuses a `unique_together` written twice,
in any order (its decision D), and `TableSpec::new` now panics with
`cet-storage`'s reason for a storage key written twice, as it did with
`cet`'s for its own keys.

### What building box 6 found

Built 2026-12-07 by Claude (Todd: "Go ahead and do box 6. I'm feeling
lazy"): `ithell/src/storage/schema.rs`, tested by `ithell/tests/schema.rs`
(text, then the schema loaded into an embedded SurrealDB with `kv-mem`).
What the database settled (AH), and the choices made on the way:

1. **A map anywhere in a field's type makes it `FLEXIBLE`** (refines AC).
   Without it a schemafull table refuses the map's keys outright ("no such
   field exists"), not only at the top: inside an object literal
   (`{counts: object}`) and an array (`array<object>`) too. `FLEXIBLE`
   leaves the literal around the map strict, and SurrealDB refuses it on a
   type with no `object` in it, so it is added only when the type has one.
   A struct or enum holding itself is `object` inside itself, and flexible
   for the same reason.
2. **`REFERENCE` only on a type holding records and nothing else**
   (refines AC's "every `Ref` anywhere"): SurrealDB refuses it on an
   object literal, which is AF's case.
3. **Every integer stays `int`** (AC), though SurrealDB 4 has `u8` to
   `u64` and `i8` to `i32`: a value stored as one reads back as
   `Number::U8` and so on, not the `Int` the walk reads. They refuse a
   value out of range as the `ASSERT` does.
4. **A `cet::min` replaces the integer type's lowest value, a `cet::max`
   its highest** (refines AE), since a bound is a value of the type:
   `$value >= 1 AND $value <= 4294967295`, not also `$value >= 0`. A
   bound is printed by `Value::to_sql`, so a float is `1.5f`.
5. **The `ASSERT`'s parentheses.** An `Option`'s one part is `$value IS
   NONE OR part`, several are `$value IS NONE OR (a AND b)`; a
   `with_assert` alone is as written, and after Ithell's parts is `AND
   (…)`, with Ithell's in parentheses too when they are an `Option`'s.
   `AND` binds tighter than `OR` in SurrealQL (probed), so the parentheses
   are needed, not decoration.
6. **Each block is headed `-- table`**, as apcsp's generator writes it,
   so apcsp's file keeps its shape when the generator calls `schema()`.
7. **`string::len` counts as cet does**, in `char`s (code points): a
   combining mark or a skin-tone modifier is one each.
8. **A `UNIQUE` index takes any number of `NONE`s.**
9. **`string::is_email` and cet disagree.** cet takes HTML's rule, which
   allows a last label that is all digits (`a@b.1`) and a local part with
   a dot at either end or two together (`.a@b.c`, `a..b@c.d`);
   SurrealDB refuses those. It also takes some cet refuses (`"a b"@c.d`,
   `a@[1.2.3.4]`, `a@bücher.de`), which only matter to a value written by
   other means, refused when read. SurrealDB's is the closer of the two to
   the RFCs (5321, 5322, 6531): the dots it refuses are not allowed in an
   unquoted local part, no top-level domain is all digits, and the quoted
   local part, address literal and non-ASCII domain it takes are all
   valid. HTML's own spec calls its rule "a willful violation of RFC
   5322", made to keep forms simple. **DECIDED (Todd, 2026-12-08): keep
   `string::is_email`**, as long as a refused save is handled; box 9
   carries that.
10. **A `u64` past `i64::MAX` cannot be stored**: the walk writes it as a
    decimal, as the oracle does, and `TYPE int` refuses that.
11. **The embedded engine overflows a test thread's 2 MiB stack** in a
    debug build, so the tests run it on a thread of their own with 64 MiB.
12. **`with_type` replaces the type only**: the `ASSERT`s and `REFERENCE`
    still come from the Rust type, which is what the walk writes.

### Not converted or enforced yet, from box 6

1. A constraint or `Ref` inside a nested struct (AF): no `ASSERT` or
   `REFERENCE` in the schema; the app checks the constraint.
2. `DEFAULT` (AG), with H's second trap: a default on a field the model
   always sends never applies.
3. An untagged enum whose variants each hold one value of a different
   SurrealDB kind (`Text(String)`, `Number(u32)`): the read could pick the
   variant from the `Value`'s kind without guessing, which would lift F for
   it and let a conversion's `R` be a union (AD). Todd's idea (2026-12-07):
   Ithell defines its own `Either2` to `Either10`, deriving `Facet` as
   untagged enums (`enum Either2<A, B> { A(A), B(B) }`), stored as
   surrealdb's are, as the bare value, with the schema type `a | b`. They
   need this narrowed F to be read, and the check must refuse two
   alternatives of one kind (`Either2<String, Email>`). For a conversion's
   `R` in the storage crate only; a model cannot use them under rule 1.
4. An email address cet takes and `string::is_email` refuses (found 9
   above): it passes a form and is refused when saved. Kept so (Todd,
   2026-12-08): SurrealDB's rule is the more correct one. Box 9's writes
   return that refusal as an error naming the field, which the app shows
   on the form. (Had it gone the other way, cet would publish its rule as
   a pattern SurrealDB's regex can run, for Ithell to assert; rule 2 keeps
   Ithell from writing it itself.)
5. A `u64` past `i64::MAX` (found 10): refused by the database. `TYPE
   u64` would take it, but reads back as `Number::U64` (found 3).
6. A `with_type` on a field holding a `Ref` still gets `REFERENCE`, which
   SurrealDB refuses unless the declared type holds only records.

## Box 7: `table!`

Proposed by Claude and DECIDED by Todd, 2026-12-08. The work is
`TABLE_PLAN.md`. Claude builds it (Todd: "You'll probably get stuck
writing it").

**AJ. What a declaration looks like. DECIDED.** `table!` is an item, not an
expression, written in the storage crate:

```rust
ithell::table! {
    QuestionNumber {
        question => { on_delete: reject },
        data => { type: "object", flexible },
        created_at => { computed: "time::now()" },
        number => { index },
    }
}

ithell::table! {
    Room {
        name: "classroom",
        schemaless,
    }
}

ithell::table! { AcademicYear }
```

The grammar follows `form!`'s. A key for the whole table is written
`key: value`, and what is declared on one field is written
`field => { … }`. A key with nothing to say but its presence is a bare
word (`index`, `flexible`, `schemaless`), since `index: false` would mean
nothing (Todd). A model with nothing to declare is written without braces
(Todd). Each key is one builder call:

| `table!` | `TableSpec` |
|---|---|
| `name: "…"` | `with_name` |
| `schemaless` | `schemaless()` |
| `type: "…"` | `with_type` |
| `flexible` | `with_flexible` |
| `computed: "…"` | `with_computed` |
| `assert: "…"` | `with_assert` |
| `index` | `with_index` |
| `on_delete: reject`, `cascade`, `ignore`, `unset` or `then("…")` | `with_on_delete` |

A field the macro does not name is still stored, and still gets its
`DEFINE FIELD`, with its type, `ASSERT`s, `REFERENCE`, `READONLY` and
`UNIQUE` index all from its Rust type and its `cet` and `cet-storage`
attributes, as box 6 writes them. `table!` names only what those cannot
say. Most of apcsp's tables should need few keys or none.

**AK. A field is named as Rust names it. DECIDED (Todd).** `r#in`, and a
renamed field by its Rust name, unlike the builder, which takes the facet
name (O). This follows from AL's borrow, which is plain Rust. The expansion
finds the facet name at compile time: a field's `name` in its shape is the
Rust name and its `rename` the facet's, and a `const fn` can read both.

**AL. What is a compile error, and how. DECIDED.** Three ways, all
formoxus's, each error at the token the dev wrote, each pinned by a
trybuild golden:

1. **The macro's own parsing:** an unknown key, with a near miss offered;
   a key or a field written twice; anything declared on `id`; `flexible`
   without `type: "object"`; a key given the wrong kind of value.
2. **A borrow of each named field,** `|m: &QuestionNumber| &m.number`,
   compiled and never called: a misspelled field is rustc's E0609, with
   its own "a field with a similar name exists"; a private field is E0616;
   a model that is not a struct, or has no `id`, is E0609 on `id`; and a
   typed borrow (`fn(&M) -> &Ref<M>`) makes an `id` of another type
   rustc's E0308.
3. **`const _` items that read the shape,** which `cargo check` evaluates,
   so rust-analyzer shows them too (formoxus's `field_kind.rs` says why a
   free `const` item and not a `const {}` block in a generic function):
   `computed` on a field `cet-storage` does not mark `computed`; a
   `computed` field with no `computed` key, at the model's name; `index`
   on a `unique` field; and `on_delete` on a field that holds no `Ref`.

Left to startup, when `StorageSpec::build` runs (AO): `cet` keys that
cannot hold together (`cet`'s own check); what an enum's variants hold,
for `on_delete`, since a variant's field type is behind a function pointer,
which a `const` cannot call; everything `.build()` already refuses (a type
the walk cannot store, a `Ref` to a model with no table, two tables with
one name); and mistakes inside the SurrealQL strings, which only the
database finds, when it loads the schema. So apcsp keeps one test that
builds its `Storage`, and those fail in CI, not when deployed.

surreal-table's goldens (`reference/surreal-table/tests/ui/`) all still
have a counterpart: `derived_on_enum`, `tuple_struct`, `missing_id_field`
and `id_wrong_type` are the borrow's; `unknown_attributes` the parser's;
`field_index_and_unique` a `const` check's; and `generic_struct` is a
model written with its arguments (`Page<u8>`). The three about derives
(`missing_surreal_value_derive`, `field_type_not_surreal_value`,
`shadowed_record_id`) have none, since there is no derive.

**AM. `tables!` names the storage crate's own type. DECIDED (Todd: "like
formoxus's `types!`").** The storage crate declares it once:

```rust
// apcsp's storage crate, src/lib.rs
ithell::tables! {
    /// apcsp's tables.
    pub struct Apcsp;
}

// in each module that declares tables
use crate::Apcsp as IthellTables;
```

`table!` uses whatever `IthellTables` is in scope, as `form!` uses
`FormoxusTypes`. Without one, the error is rustc's E0425 ("cannot find
type `IthellTables` in this scope"), at the model's name, pinned by a
golden. `tables!`
declares the struct and implements Ithell's trait `Tables` for it, so
nothing else can stand in. It also holds the crate's conversions (AQ).

**AN. `table!` implements `HasTable<S>` for the model. DECIDED (Todd).**

```rust
// what table! { Teacher } emits, beside the rest
impl ::ithell::HasTable<IthellTables> for Teacher {
    fn table() -> &'static ::ithell::Table<Teacher> { … }  // built once, on first use
}

// apcsp's helpers
fn create<T: HasTable<Apcsp>>(…) { … T::table().name() … }
Teacher::table().name()   // "teacher"
```

This replaces apcsp's `T::table()` from `SurrealTable`. Rule 1 holds:
the impl is written in the storage crate, so the model's crate does not
depend on Ithell. The orphan rule allows the impl even though neither the
trait nor the model is the storage crate's, because the crate's own type is
the trait's parameter (RFC 2451); a plain `impl ithell::HasTable for
Teacher` there would be E0117. Checked with rustc 2026-12-08: a concrete
call (`Teacher::table()`) picks the one impl without help, and a helper
generic over `T: HasTable<Apcsp>` can call `T::table()`. What it buys over
a lookup on `Storage`: a helper given a model with no table does not
compile, and box 9's queries can take the same bound. A model declared
twice for one `S` is rustc's E0119 (conflicting implementations), so that
moves from `.build()` to compile time.

**AO. Every table is registered, and `StorageSpec` gathers one `S`'s.
DECIDED.** `table!` submits its table to `inventory` with its `S`, and
`StorageSpec::with_linked_tables::<S>()` adds every table registered for
`S` and linked into the binary, sorted by table name, so the first problem
`.build()` reports is the same every run. The name is Todd's ("Fine");
the type parameter was added after he agreed it, and he agreed that too:
one binary can hold several sets of tables (ithell's own test binaries,
and any app with two databases), and a schema is one set's. It also adds
`S`'s conversions, from `tables!` (AQ). apcsp's storage crate keeps one
`Storage`, built once:

```rust
pub static STORAGE: LazyLock<Storage> = LazyLock::new(|| {
    StorageSpec::new().with_linked_tables::<Apcsp>().build()
});
```

This revises box 5's plan for box 7 (after T): no `Storage::registered()`
and no `conversion!`, since AD's conversions are generic functions, which
`inventory` cannot hold, and `tables!` holds them instead; and AB's
generator calls `STORAGE.schema()`. E's trap is unchanged:
the binary must link the storage crate and use something from it, or the
linker drops its registrations.

**AP. The crates. DECIDED.** A proc macro must live in a crate of its own:
`ithell-macros`, in this workspace, with the workspace lints, re-exported
as `ithell::table!` and `ithell::tables!`; a storage crate depends on
`ithell` alone. `ithell` gains `inventory`, re-exported as
`ithell::__private::inventory` with the `const fn`s AL's checks call, so
the storage crate does not depend on it either. Generated code names every
item by its full path from the module that defines it (`::ithell::…`), as
formoxus's does. The goldens are in `ithell/tests/ui/`.

**AQ. `tables!` holds the crate's conversions. DECIDED (Todd, 2026-12-08),
as `types!` holds formoxus's entries.**

```rust
ithell::tables! {
    /// apcsp's tables.
    pub struct Apcsp;
    Language => String { write: language_code, read: language_from_code },
}
```

Each entry is `T => R { write: …, read: … }`, the arguments of
`with_conversion::<T, R>(write, read)` (AD), any expression of those
types, so a path to a function or a closure that captures nothing. The
expansion implements `Tables` for the struct with a hidden method that
makes those `with_conversion` calls, and `with_linked_tables::<S>()` calls
it, so one call adds `S`'s tables and its conversions. The name stays: a
conversion is part of the set `tables!` declares. `with_conversion` itself
stays on `StorageSpec` for a dev who uses the builder. The keys are named,
not positional (the first sketch was `Language => String(language_code,
language_from_code)`): two functions of one shape in a row are easy to
swap when reading, and `String(…)` parses as a type with `Fn`-style
arguments, so the parser would have had to take it apart. What is a
compile error: an unknown or missing key, or one written twice (the
parser's); a function of the wrong type (rustc's E0308, at the function,
from `with_conversion`'s signature); and one `T` written twice with the
same tokens (the parser's). The same `T` spelled two ways
(`Language`, `crate::Language`), or converted in `tables!` and by a
`with_conversion` call as well, is `StorageSpec`'s "written twice" panic,
at startup. What `.build()` checks about `R` (AD) is unchanged.

## Box 8: `relation!`

Todd answered Claude's five questions on 2026-12-09 (AR, AS's first half
and AT are his); the rest was proposed by Claude the same day, from
apcsp's eight edges and a probe of SurrealDB 4.0.2, and Todd agreed to
all of it ("h. perfect"). The work is `RELATION_PLAN.md`; Claude builds
it (Todd: "I'm going to let you build it").

What apcsp has: eight edge tables (`teaches`, `is_enrolled_in`,
`has_role`, `is_guardian_of`, `teacher_room`, `is_assigned_to`,
`topic_relates_to`, `question_covers_content`), every one `ENFORCED` and
schemafull. Each names its endpoints for what they are (`teacher`,
`section`) and renames them to `in` and `out`. Two have an endpoint that
can be one of several tables: `has_role`'s `out` is one of five roles,
and `is_assigned_to`'s `out` a section or a student.

**What the probe found** (2026-12-09, an embedded SurrealDB 4.0.2):

1. `DEFINE TABLE e TYPE RELATION IN a OUT b | c` defines the fields `in`
   (`record<a>`) and `out` (`record<b | c>`) itself. A `DEFINE FIELD in`
   after it is refused: "The field 'in' already exists".
2. That is why surreal-table writes no `DEFINE FIELD` for `in` or `out`,
   and also why `TopicRelatesTo`'s assertion on `in` (`$value.content.type
   = 'topic'`) never reaches the database: apcsp's `create_tables.surql`
   has no trace of it. A bug in the oracle.
3. `ALTER FIELD in ON e ASSERT …` adds the assertion, keeps the type, and
   is enforced on `RELATE`. (`DEFINE FIELD OVERWRITE` works too, but it
   restates the type, which must then agree with `IN`.)
4. Deleting either end deletes the edge, whether or not the table is
   `ENFORCED`, and a `REFERENCE … ON DELETE` on `in` cannot be written
   (point 1). So `on_delete` means nothing on an endpoint.
5. `ENFORCED` refuses an edge to a record that does not exist; without it,
   the edge is made. The endpoint's table is checked either way.
6. `CREATE` on a relation table is refused ("which is not a relation");
   `RELATE` and `INSERT RELATION INTO e { in, out, … }` work. That is for
   box 9.

**AR. What a relation looks like. DECIDED (Todd: a, b, c).** `relation!`
takes `table!`'s grammar, through the same parser, with three keys of
its own for the whole table: `in` and `out`, which name the endpoint
models, and the bare flag `enforced`.

```rust
ithell::relation! {
    Teaches {
        in: Teacher,
        out: Section,
        enforced,
        teacher => { index },
        section => { index },
    }
}

ithell::relation! {
    IsAssignedTo {
        in: Assignment,
        out: Section | Student,
        enforced,
        due_by => { assert: "$value IS NONE OR …" },
    }
}
```

`in` and `out` are both required: an edge with no `IN` is one SurrealDB
allows, but apcsp has none, and an unconstrained end is a mistake more
often than a choice. `table!`'s keys all work here too (`name`,
`schemaless`, and every key on a field). A field is named by its Rust
name (AK), so an endpoint written `#[facet(rename = "in")] teacher:
Ref<Teacher>` is `teacher => { … }`, and one written `r#in` is
`r#in => { … }`.

**AS. The endpoints are checked against the model. DECIDED (Todd: e, and
f for how).** The model must have a field whose facet name is `in`, and
one whose facet name is `out`, and each must hold exactly the models its
key names: a `Ref<A>` for `in: A`, and for `out: B | C` an enum whose
every variant holds one `Ref` (decision S's form, which box 5 already
stores as a bare record), to `B` and `C` and no others, in any order.
Restating the targets is what `in`/`out` keys cost; the check is what
keeps the two from drifting. Where each half is caught:

1. **Compile time** (a `const _` item, as AL 3): the model has no field
   whose facet name is `in` (or `out`).
2. **Startup**, when the table is built: the end is a `Ref` or an enum of
   them (an `Option<Ref<A>>` or `Vec<Ref<A>>` is refused: an edge always
   has both ends, exactly one each), the builder's check; and it refers to
   exactly the models its key names, compared by `Shape.id`, which also
   tells `Page<u8>` from `Page<String>`. The macro emits this second
   check itself, through `__private`, before the builder runs, so the
   builder needs no call for it.

REVISED while building (2026-12-09): the end's type was to be a compile
error too, by `decl_id`. It cannot be: a field's shape is behind a
function pointer (facet's `ShapeRef`), which a `const` cannot call, and
`table!`'s way around that, a borrow of the field (`shape_of(|m| &m.field)`),
needs the field's Rust name, which the macro does not know for an end it
is not given in the body. So every check of an end's type is at startup,
where apcsp's test that builds its `Storage` reaches it in CI.

A union is written `B | C` because that is how SurrealDB writes it (`OUT
section | student`), and because the dev reads it as "either".

The keys are `in` and `out`, not `from` and `to` (Todd, 2026-12-09:
"keep in/out"). SurrealDB takes `FROM`/`TO` as another spelling of
`IN`/`OUT` in `DEFINE TABLE` (probed: the same fields, `in` and `out`),
but the fields, queries (`SELECT in FROM …`) and expressions (`IF
is_primary THEN in …`) all say `in` and `out`, so the declaration does
too.

**AT. A relation registers like a table. DECIDED (Todd: d).** `relation!`
emits the same `impl HasTable<IthellTables> for M` and the same
`inventory::submit!`, so `with_linked_tables::<S>()` gathers relations
and tables together, and box 9's queries take one bound for both.

**AU. The builder: `relation()` and `enforced()` on `TableSpec`.
DECIDED (Todd: g).** Not a type of its own: a relation is a table with three
things more, and every `with_*` applies to it unchanged.

```rust
TableSpec::<Teaches>::new()
    .relation()
    .enforced()
    .with_index("in")
    .with_index("out")
    .build()
```

`relation()` takes no targets: `.build()` reads them from the `in` and
`out` fields' types, which it has to read anyway to check them, so a
builder that took them as well would only add a second place to get them
wrong. `.build()` panics if `relation()` was called and the model has no
`in` or `out`, or one that is not a `Ref` or an enum of `Ref`s; if
`enforced()` was called without `relation()`; and if an endpoint has a
setting AW refuses, whichever order the calls came in. The macro's
`in`/`out` keys are AS's check, not builder calls.

**AV. The schema. DECIDED (Todd: h).** `TYPE RELATION`, its `IN` and `OUT` from the
endpoint fields' types (a union's tables joined with ` | `, in variant
order), and `ENFORCED`, after the mode, as the oracle writes it:

```sql
DEFINE TABLE teaches SCHEMAFULL TYPE RELATION IN teacher OUT section ENFORCED;
```

No `DEFINE FIELD` for `in` or `out`, since SurrealDB defines them (probe
1). An endpoint's `assert` is written `ALTER FIELD in ON TABLE teaches
ASSERT …;` after the table's `DEFINE FIELD`s (probe 3), which fixes the
oracle's dropped assertion (probe 2) and is the one difference from the
oracle that apcsp's edges show, stated in a test. Indexes on `in` and
`out`, and a `unique_together` naming them, are written as for any field.

**AW. What an endpoint may carry. DECIDED (Todd: i).** `index`, `assert`, and
`cet-storage`'s `unique` and `unique_together`. Refused, each with its
reason: `on_delete` (the database deletes the edge with either end, probe
4), `type` (the type is `IN`'s or `OUT`'s, probe 1), `computed` (an
endpoint is set by `RELATE`, not computed), and `flexible` (it needs
`type`). In `relation!` these are `const` errors at the key, since the
endpoint is known by its facet name in a `const` (AK's `facet_name`); in
the builder, panics at `.build()`.

## Box 9: queries

Proposed by Claude, 2026-12-09; AX to AZ DECIDED by Todd the same day.
Todd, the same day: build
box 9 with boxes 10 and 11, each call when one of apcsp's stores needs
it. What apcsp needs, call by call, and what stays raw SurrealQL, is
apcsp-dioxus's `ITHELL_MIGRATION_DECISIONS.md`, which also holds the
decisions about apcsp's own code. These three are Ithell's, since any app
would need them.

**AX. The calls are methods on `Storage`, given the connection.
DECIDED (Todd, 2026-12-09).**

| Call | SurrealQL Ithell writes |
|---|---|
| `get(&db, &Ref<T>) -> Option<T>` | `SELECT * FROM ONLY $id` |
| `get_many(&db, &[Ref<T>]) -> Vec<T>` | `SELECT * FROM $ids` |
| `create(&db, &T) -> T` | `CREATE ONLY $table CONTENT $value`, without the `computed` fields (H) or a keyless id |
| `relate(&db, &E) -> E` | `INSERT RELATION INTO $table $value`, since `CREATE` is refused on an edge (box 8's probe 6) |
| `update(&db, &T) -> T` | `UPDATE ONLY $id CONTENT $value`, without the `computed` fields; a missing record is `NotFound` (BL) |
| `delete(&db, &Ref<T>) -> Option<T>` | `DELETE ONLY $id RETURN BEFORE` (BL) |
| `query(&db, "…").bind("name", &value)` | the dev's own, each value bound through the walk, and each statement's result taken as any `T: Facet` |

Each takes `T: HasTable<S>` where it needs a table (AN). apcsp's `Storage`
is already one `static` (AO), so nothing new is threaded through its
code. The connection is any type with SurrealDB's `query`: both
`Surreal<C>` and the SDK's `Transaction<C>` have one (`query(&self, …) ->
Query<'_, C>`, SDK 4.0.2), so a small trait implemented for the two lets
apcsp's `create_user` keep its three creates in one transaction. Every
call is SurrealQL text with bound `Value`s, so Ithell uses that one SDK
method and nothing else. The other shape, a wrapper holding the
connection and the `Storage`, would need a second wrapper for a
transaction.

**AY. `ithell` depends on the `surrealdb` SDK: a plain dependency,
without default features. DECIDED (Todd, 2026-12-09), "probably for all
time. It's hard to write a SurrealDB helper crate without depending on
it."** apcsp already depends on it, at
the same version (4.0.2), and ithell's tests already build it (with
`kv-mem`). A feature would spare a crate that wants only the schema, and
none does yet.

**AZ. One error type, and a refused write names its field. DECIDED
(Todd, 2026-12-09).**
`QueryError`: the database's own error, the walk's `WriteError` or
`ReadError`, or `Refused`, for a write the schema refused, with the table,
the field or index, and the rule. SurrealDB's messages name the field
(`for field `note``, `must conform to: …`) or the index (`Database index
`uq_user_username` already contains …`), and an index's name is Ithell's
own (`uq_<table>_<columns>`), so it maps back to its fields. Box 6's email
decision depends on this: a save SurrealDB refuses comes back naming the
field, for the form to show. It also fixes a bug in apcsp: `create_user`
matches `user_username_unique` and `user_email_unique`, but the indexes are
named `uq_user_username` and `uq_user_email`, so "username already
exists" never fires.

**BB. `get` and `get_many`, in detail. DECIDED (Todd, 2026-12-10;
E1 to E6 in apcsp-dioxus's session).** Pinned by `tests/query.rs`.

1. **Signatures.** Async methods on `Storage`, needing only
   `T: Facet<'static>`, not AN's `HasTable<S>`: binding the `Ref` goes
   through the write walk, which finds `T`'s table in the `Storage` (and
   refuses a type with none), and `HasTable<S>` would make every caller
   name `S`, which Rust cannot infer.
   `get(&self, db: &impl Connection, id: &Ref<T>) -> Result<Option<T>, QueryError>`;
   `get_many(&self, db: &impl Connection, ids: &[Ref<T>]) -> Result<Vec<T>, QueryError>`.
2. **`ithell::Connection`** is AX's connection trait, implemented for
   `Surreal<C>` and `Transaction<C>`. The SDK's own `Connection` is the
   engine (the `C` in `Surreal<C>`), which a dev using Ithell never needs
   to name: they take `&impl ithell::Connection` and hold a concrete
   `Surreal<Any>`. Only Ithell's own code meets both, as in `impl<C:
   surrealdb::Connection> Connection for Surreal<C>`. Todd: a cleaner API
   for Ithell's users is worth that cost to Ithell's writers. (`Executor`,
   sqlx's name, was proposed first.)
3. **`get_many` does what `SELECT * FROM $ids` does** (probed on 4.0.2):
   the ids' order, a missing id skipped, a repeated id read twice; no ids,
   an empty `Vec`. apcsp's `by_ids` did the same through the SDK's
   `select`.
4. **`QueryError`** is a public enum: `Database(surrealdb::Error)`,
   `Write(WriteError)`, `Read(ReadError)`, and box 8's `Refused`. Its
   message is the inner error's, unchanged; it is a `std::error::Error`
   (`Send + Sync + 'static`, for `anyhow`) with `From` for each inner
   error, so `?` converts.
5. **The errors:** a `Ref` with no key, or of a type with no table, is
   `Write`, with the walk's message; a stored row the walk cannot read is
   `Read`, naming the model's field (`get_many` reads each row as its own
   `T`, so `` `Course.name` ``, not a place in a list); a missing id is
   `Ok(None)`; what SurrealDB refuses is `Database`.
6. **`surrealdb` is a plain dependency** without default features (AY),
   and `kv-mem` only for the tests. The tests make their rows with raw
   SurrealQL, so they need nothing but these two calls.

**BC. The `Connection` trait's API. DECIDED (Todd, 2026-12-10: 1 to 6
"good"; then "just write this file", so Claude wrote
`ithell/src/storage/query/connection.rs` with 2's token).** What BB 2 named, written out. Sealed, as cet's `Kind`
is (`cet/src/kind.rs`), with the one method on the sealed half:

```rust
/// A connection a query can be sent through: a `Surreal<C>`, or a
/// `Transaction<C>` begun on one. Take it as `&impl Connection`.
/// Sealed: Ithell implements it for those two types only.
pub trait Connection: sealed::Sealed {}

impl<C: surrealdb::Connection> Connection for Surreal<C> {}
impl<C: surrealdb::Connection> Connection for Transaction<C> {}

mod sealed {
    use std::borrow::Cow;
    use surrealdb::method::Query;

    pub trait Sealed {
        /// The SDK's engine, the `C` in `Surreal<C>`.
        type Engine: surrealdb::Connection;

        /// The SDK's own `query`, which both types have with this
        /// signature (SDK 4.0.2, `method/mod.rs:698`,
        /// `method/transaction.rs:127`).
        fn query<'a>(&'a self, token: Token, sql: impl Into<Cow<'a, str>>)
        -> Query<'a, Self::Engine>;
    }
    // impl Sealed for Surreal<C> and Transaction<C>: each forwards to its
    // own `query` (Todd's, box 3).
}
```

(`Surreal` is `surrealdb::Surreal`; `Transaction` and `Query` are in
`surrealdb::method`.)

1. **Sealed.** Only `Surreal<C>` and `Transaction<C>` can send SurrealQL
   the way Ithell needs, and sealing leaves Ithell free to change the
   method (or add one) later without breaking anyone, the reason AX gave
   for a small trait. The other choice, an open trait, would let an app
   wrap a connection (logging, a pool), which nothing asks for yet.
2. **The method is on the sealed half, and takes a token only Ithell
   can make.** `Sealed` lives in a private module, so code outside Ithell
   cannot name it, and the public `Connection` shows no methods. But a
   method of a trait you cannot name is still callable through a bound
   (`db.query(…)` on a `db: &impl Connection`; probed in a scratch crate,
   which corrected the first draft of this point). So `query` also takes a
   `Token`, a struct whose one field is private to `storage::query`: only
   Ithell can write `Token(())`, and outside code can call `query` only
   with a diverging `todo!()`, which never sends anything. A dev who wants
   the SDK's `query` still has it on their own `Surreal<Any>`; through
   Ithell, the way in is `Storage`'s calls (and box 13's `query`). The cost
   is Ithell's own: `mod sealed` is `pub(super)`, so `query.rs` can name
   `Token`, and each call passes `Token(())`.
3. **The engine is an associated type, not a parameter.** `&impl
   Connection` then never names `C`; `Connection<C>` would make every
   caller write it.
4. **`impl Into<Cow<'a, str>>`, as the SDK's own `query` takes,** so a
   fixed string (`get`'s) and a built one (box 13's, a dev's) both go
   through without a copy.
5. **No `Send` or `Sync` bound.** `get`'s future borrows the connection,
   so it is `Send` only if the connection is `Sync`; Rust works that out
   for each concrete type (apcsp's `Surreal<Any>` is), since `get` is
   generic. A bound would only refuse something nobody has. If a future
   is not `Send` where an async server needs one, the compiler says so
   at the call.
6. **`&Surreal<C>` is not a `Connection`.** Every call takes `&impl
   Connection`, so the reference is already there.

### What QUERY_PLAN box 6 found (probed 2026-12-10, SDK and server 4.0.2)

Each refusal, sent through the SDK to an in-memory database, as Ithell
would see it. **Every one is a statement error, from `take`, never from
the `.await`**, so today `get`'s `?` would make each a `Database` error.

| # | Refused write | `kind_str()` / `details()` | Message |
|---|---|---|---|
| 1 | `ASSERT` fails (`$value != ''`) | `Internal` | ``Found '' for field `name`, with record `person:…`, but field must conform to: $value != ''`` |
| 2 | `string::is_email` | `Internal` | the same shape; the rule is SurrealDB's rewrite (`$value = NONE OR string::is_email($value)` for what was written `IS NONE OR …`) |
| 3 | integer range | `Internal` | the same shape |
| 4 | wrong type | `Validation(InvalidRequest)` | ``Couldn't coerce value for field `age` of `person:…`: Expected `none \| int` but found `'x'` `` |
| 5 | wrong type, nested object | `Validation(InvalidRequest)` | the same shape, naming the top-level field (`data`) |
| 6 | required field missing | `Validation(InvalidRequest)` | the same shape, ``found `NONE` `` |
| 7 | `UNIQUE`, one column | `Internal` (CORRECTED 2026-12-12: not `AlreadyExists(Index …)`; SDK 4.0.2 has no `Index` variant. From a 4.1.0 server, 2026-12-13: `AlreadyExists(Index { name, value, record })`, the message unchanged) | ``Database index `uq_person_username` already contains 'ada', with record `person:ada` `` |
| 8 | `UNIQUE`, two columns | `Internal` (CORRECTED, as row 7; structured from 4.1.0, as row 7) | ``Database index `uq_pair_a_b` already contains ['1', '2'], with record `pair:p1` `` |
| 9 | record id taken | `AlreadyExists(Record { id })` | ``Database record `person:ada` already exists`` |
| 10 | `ENFORCED` edge, an end missing | `NotFound(Record { id })` | `The record 'person:nobody' does not exist` (which end is not said) |
| 11 | `ON DELETE REJECT` | `Internal` | ``Cannot delete `person:ada` as it is referenced by `pet:rex` with an ON DELETE REJECT clause`` |
| 12 | `READONLY` field changed | `Internal` | ``Found changed value for field `created_at`, with record `person:ada`, but field is readonly`` |
| 13 | field not in a `SCHEMAFULL` table | `Internal` | `Found field 'extra', but no such field exists for table 'person'` |

And, for box 11: `UPDATE ONLY … CONTENT` that **leaves out** a `READONLY`
field keeps its stored value (so `update` can simply not send
`created_at`); `UPDATE ONLY` on a missing record succeeds with `NONE` and
creates nothing; `DELETE` of a missing record succeeds with `[]`.

So a taken record id and an `ENFORCED` edge's missing end come back
**structured** (`AlreadyExists(Some(Record { id }))`,
`NotFound(Some(Record { id }))`), with no text to parse. A `UNIQUE`
index, an `ASSERT`, a `READONLY` field and `ON DELETE REJECT` are
`Internal`, and name the index or field (or the records) only in the
message, in backticks, in a fixed sentence.

(CORRECTED 2026-12-12, re-probed on msa2 for box 9: this paragraph and
rows 7 and 8 first said the `UNIQUE` index came back structured, as
`AlreadyExists(Index { name, value, record })`. In SDK 4.0.2 it is
`Internal` text; `AlreadyExistsError` has no `Index` variant. So BD's
`Unique` is parsed from the message, like rows 1, 11 and 12, and BD 3's
"text that does not match stays `Database`" covers it too.)

**BD. `QueryError::Refused`. DECIDED (Todd, 2026-12-10: 1 to 3 as
proposed, 4 and 5 as below), for QUERY_PLAN box 6.**

1. **What is `Refused`: what a user's input can cause.** An `ASSERT`
   (1 to 3), a `UNIQUE` index (7, 8), a taken record id (9), an
   `ENFORCED` edge's missing end (10), `ON DELETE REJECT` (11), and a
   changed `READONLY` field (12). Each is something a form can show
   ("that username is taken", "not a valid email"). **What stays
   `Database`: a type the schema will not take, a missing field, an
   unknown field (4 to 6, 13).** The walk writes the model's own types,
   so these mean the model and the schema disagree, a bug, and their
   messages already say so.
2. **The shape:** `Refused(Refusal)`, `Refusal` a public enum with one
   variant per kind, each holding the table and what it names:
   `Assert { table, field, rule }`, `Unique { table, index, fields,
   existing }`, `RecordExists { id }`, `MissingEnd { id }`,
   `Referenced { record, by }`, `Readonly { table, field }`. A form
   needs the FIELD; for `Unique`, Ithell maps the index name back to its
   fields through the `Storage` (its own `uq_<table>_<columns>` names, AH),
   and a name it did not make leaves `fields` empty.
3. **Text that does not match stays `Database`.** Rows 1, 11 and 12 are
   read from SurrealDB's sentence; if an upgrade changes it, the error is
   still an error, only less helpful, never a wrong field. One test per
   row pins each sentence, so the upgrade fails a test instead of passing
   quietly.
4. **Field names: both** (Todd). A refusal that names a field gives the
   model's Rust field name and, when it differs, the stored one, and the
   message says so: "in field X (renamed to Y in the table)". Ithell
   knows both from the table's entry. For `MissingEnd`, Ithell knows the
   edge it sent, so it can say which end (`in` or `out`) the missing id
   was in.
5. **The message: both** (Todd). `Refused`'s message is Ithell's own,
   naming the model and field; the SurrealDB error it came from is kept
   and is its `source()`, so a dev can always reach SurrealDB's words,
   and if Ithell's message is ever wrong, the original is still there.
   Unlike `Database`, `Write` and `Read`, which pass the inner message on
   unchanged, `Refused`'s differs from its source, so an error chain
   (`anyhow`'s `{:#}`) prints both without printing either twice. In
   thiserror's terms: `Refused { refusal: Refusal, source:
   surrealdb::Error }`, displayed as `refusal`, with `source` as the
   source.

**BE. `Refused`'s messages, and `create`'s bound. DECIDED (Todd,
2026-12-10: "yes and yes").**

1. **The messages,** pinned by QUERY_PLAN box 7's tests:

   | Kind | Message |
   |---|---|
   | Assert | ``The value in field `User.email` does not pass its assertion: $value = NONE OR string::is_email($value)`` |
   | Assert, renamed | ``The value in field `TopicRelatesTo.topic` (renamed to `in` in the table) does not pass its assertion: $value.content.type = 'topic'`` |
   | Unique, one field | ``Another `User` (`user:ada`) already has this value in field `User.username` `` |
   | Unique, two fields | ``Another `Person` (`person:ada`) already has these values in fields `Person.a` and `Person.b` `` |
   | RecordExists | ``A `User` with id `user:ada` already exists`` |
   | MissingEnd | ``The record in field `Teaches.teacher` (renamed to `in` in the table), `teacher:x`, does not exist`` |
   | Referenced | ``Cannot delete `person:ada`: `pet:rex` refers to it, and its reference rejects the deletion`` |
   | Readonly | ``Field `Assignment.created_at` is read-only, but the value sent differs from the one stored`` |

   The assertion is SurrealDB's rewrite of the rule, the only form it
   reports; `Referenced` cannot name the referring field, which
   SurrealDB does not say.
2. **`create` and `relate` need only `T: Facet<'static>`,** as BB 1
   decided for `get`: a type with no table is the walk's `Write` error,
   and no caller names `S`.

**BF. `Storage::query`, any SurrealQL through Ithell. DECIDED (Todd,
2026-12-11, as proposed; Claude proposed it 2026-12-10 while Todd began
writing it), for QUERY_PLAN box 13.**

```rust
impl Storage {
    pub fn query<'a, C: Connection>(&'a self, db: &'a C, sql: impl Into<Cow<'a, str>>) -> Query<'a, C>;
}

pub struct Query<'a, C: Connection> {
    storage: &'a Storage,
    inner: surrealdb::method::Query<'a, <C as Sealed>::Engine>, // db.query(Token(()), sql)
    error: Option<WriteError>,       // the first bind the walk refused
    _connection: PhantomData<&'a C>, // C appears only inside Engine
}
impl<'a, C: Connection> Query<'a, C> {
    pub fn bind<T: Facet<'static>>(self, name: &str, value: &T) -> Self;
}
impl<'a, C: Connection> IntoFuture for Query<'a, C> {
    type Output = Result<Response<'a>, QueryError>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send + 'a>>;
}

pub struct Response<'a> {
    storage: &'a Storage,
    inner: surrealdb::IndexedResults,
}
impl Response<'_> {
    pub fn take<T: Facet<'static>>(&mut self, index: usize) -> Result<T, QueryError>;
    pub fn num_statements(&self) -> usize;
}
```

1. **Use:** `let mut response = STORAGE.query(&db, "…").bind("user",
   &user_ref).await?;` then `let rows: Vec<Course> = response.take(0)?;`.
   `query` is NOT an `async fn` (Todd's first draft was): the binds come
   after it, so it returns a builder that is `.await`ed, as the SDK's is.
2. **A bind the walk refuses is held until `.await`:** `bind` keeps the
   first `WriteError` and returns `Self`, so chains stay clean; `.await`
   gives it back as `QueryError::Write` without sending anything. The
   SDK's own `bind` does the same.
3. **`take::<T>(index)` reads statement `index` with the walk,** `T` any
   `Facet`: `Vec<Course>` for a `SELECT`, `Option<Course>` for `… FROM
   ONLY`, a scalar for `RETURN …`. A failed statement is `Database` from
   `take`; part 2's `Refused` mapping (BD) applies here too, since raw
   writes (apcsp's `set_password`) can be refused like `create`.
4. **`Query` is generic over the connection, not the engine,** so no
   public signature mentions the private `Sealed`; the `PhantomData` is
   there because Rust refuses a type parameter a struct never uses
   (Ithell-side clutter, allowed by Todd's API-for-users rule).
5. **`IntoFuture` gives a boxed `Send` future, as the SDK's `Query`
   does** (SDK `method/query.rs:410`, `BoxFuture`), so `.await` works
   directly and apcsp's axum handlers can hold it. The body is an `async
   move` block: return the held error if any; `self.inner.await?`; wrap
   in `Response`.

**BG. `HasTable::table_name() -> String`. DECIDED (Todd, 2026-12-12).**
A provided method, `Self::table().name().to_string()`, so apcsp's queries
bind table names instead of spelling them: `Query::bind` needs a sized
`&T`, and `&str` is not one. Probed on SurrealDB 4.0.2 the same day:

| Where the name goes | Bound? |
|---|---|
| `FROM type::table($t)`, also `FROM ONLY … LIMIT 1` and `UPDATE` | yes; `EXPLAIN` gives the same `IndexScan` as a spelled name |
| bare `FROM $t` | **no, and silently:** the string is a value, so the result is `[]` |
| a graph traversal, `<-type::table($e)<-` | no: a parse error |
| `INSERT [RELATION] INTO $t` (found writing `relate`, same day) | **yes, bare**: the string is the table's name; `INTO type::table($t)` is a parse error |

So apcsp binds every `FROM`/`UPDATE` table and leaves traversal names
spelled (its option F1); `format!` was refused because the queries'
SurrealQL `{ … }` destructuring would need `{{ }}`, and the queries could
not stay `&'static str` consts.

**BH. `Query::bind_table::<M>()`. DECIDED (Todd, 2026-12-12; Todd handed
the runtime to Claude, which took 3's message as proposed, a new
`What::NoTableToBind`, since `NoTable` would name the model twice).** BG's binds are long
(`.bind("has_role", &HasRole::table_name())`, one per table per query), so:

```rust
impl<C: Connection> Query<'_, C> {
    pub fn bind_table<M: Facet<'static>>(self) -> Self;
}

STORAGE
    .query(self, "SELECT VALUE out FROM type::table($has_role) WHERE in = $user")
    .bind_table::<HasRole>()
    .bind("user", user_id)
```

1. **`$<name>` is bound to `<name>`, the name of `M`'s table,** as a
   string, for `type::table(…)` (BG's table: never a bare `FROM $x`).
2. **The parameter is the table's name, not the model's:** a table given
   another one with `with_name("classroom")` is bound as `$classroom`.
3. **A model with no table is a refused bind:** held, the first refusal
   kept whether it came from `bind` or `bind_table` (BF 2), and given back
   by `.await` as `QueryError::Write`, nothing sent. Its message,
   proposed: "`` `Untabled` has no table to bind; add one with
   `with_table(…)` ``", worded as the walk's own ("which has no table;
   add one with `with_table(…)`").
4. **Needs only `M: Facet<'static>`,** as `get` does (BB): the name comes
   from the `Storage`'s own tables, so `Query` need not know the set `S`.
   `M: HasTable<S>` was weighed and refused (Todd, 2026-12-12): every
   call would need `bind_table::<HasRole, _>()`, since a method's
   turbofish names all its type parameters or none (E0107, checked with
   rustc); a `Storage` built by hand with `with_table` has no `HasTable`
   impls at all; and the bound would still miss a model whose table is
   not in the `Storage` the query runs on.
5. **A parameter with another name** (apcsp's `current_courses_for` binds
   `teaches` or `is_enrolled_in` as `$edge`) keeps BG's long form.

**BI. `QueryError::Refused`, as built. DECIDED (Todd, 2026-12-12; Todd
wrote `Refusal` and `FieldName`, Claude the `Display`s and the
classifier in `query/refused.rs`, at Todd's request), for QUERY_PLAN
box 9.** `REFUSAL_PLAN.md` gathers BD, BE and box 6's corrected probe;
these are what building it added.

1. **`refusal: Box<Refusal>`.** Unboxed, `Refused` made `QueryError` at
   least 240 bytes, and clippy's `result_large_err` fired on every call
   returning it. Boxed, `QueryError` is about the size of the
   `surrealdb::Error` that `Database` already holds; the box costs one
   allocation, only when something is refused.
2. **A missing end is named only by `relate`.** SurrealDB does not say
   which end of an `ENFORCED` edge is missing, so `relate` keeps the ids
   it sent (`SentEdge`) and compares. Through `query`, where Ithell does
   not know what was sent, the same `NotFound` stays `Database`, as does
   an id matching neither end.
3. **The two `Unique` messages BE 1 did not pin** (`tests/refusal.rs`
   pins them):
   - three or more fields are joined with commas, then " and ":
     ``…already has these values in fields `T.a`, `T.b` and `T.c` ``;
   - an index Ithell did not make, whose fields it does not know, is
     named instead: ``Another `Person` (`person:ada`) already has these
     values in index `by_hand` ``.
4. **The sentences holding the refused value are read from both ends,**
   so the value, which may contain the sentence's own words, is never
   kept and never misread (`tests/write.rs` pins a username holding
   ``', with record `pet:rex`'``).
5. **The index names are rebuilt, never split:** `schema.rs`'s
   `index_name` and `stored_column` serve both `DEFINE INDEX` and
   `Refused`, so the two cannot drift.

**BJ. `model_row!`: a new model from only the fields a caller sends.
PROPOSED (Todd raised it 2026-12-12; not decided), for QUERY_PLAN box
10a, which is now issue #1 (Todd, 2026-12-12: things work fine as they
are).** Decision H creates the model itself, so a caller writes its id
(`Ref::default()`) and a placeholder for each computed field (H trap 1),
and Rust has neither named arguments nor anonymous structs. Todd's
sketch:

```rust
let user = model_row!(User {
    username: username.to_string(),
    name: None,
    email: Email::new(email)?,
    is_active: true,
    must_change_password: false,
    last_login: None,
});
```

A macro at the call site sees only these tokens, never `struct User`, so
which fields to fill must come from elsewhere. Two ways:

1. **A runtime walk (Todd's).** The macro expands to a generic call with
   `T: Facet<'static>` that builds the model in facet's `Partial`, as the
   read walk already does: each field given is set, the id and every
   `computed` field set to default (`set_nth_field_to_default`, as
   `read.rs` uses). A `macro_rules!` is enough; no derive, no second type,
   H untouched. Its costs:
   - **A forgotten field is a runtime error, not a compile error.** It is
     a programmer's mistake, so probably a panic naming the field, which
     the first test through that call finds.
   - **Each value's type must come from the field,** or `None` cannot be
     inferred and `2026` is an `i32` where the field is a `u32` (a
     runtime shape mismatch). The macro can borrow the field's type with
     a projection, e.g. `typed(|m: &User| &m.name, None)` where `fn
     typed<M, F>(_: fn(&M) -> &F, value: F) -> F`. That also makes a
     misspelled field a compile error. So names and types are checked at
     compile time; only completeness waits for run time.
2. **A derive on the model** that generates a hidden struct of the sent
   fields and `From` into the model, the macro expanding to that struct's
   literal: completeness is a compile error too. Its costs: a second type
   underneath (generated, never written, so not H's 44 hand-written
   `…ForCreate`s), and models depending on `ithell-macros` for the derive.

Open with either: whether `Option` fields left out become `None` (shorter,
but a forgotten `name` compiles); and the name (`model_row!`, `table_row!`,
`new_model!`). Edges such as `HasRole` (`id` only) use it the same way.

**BK. `Storage::in_transaction`. DECIDED (Todd, 2026-12-12: 2 to 6 as
recommended, and 2 made exact: joined, it neither commits nor cancels),
for QUERY_PLAN box 10b.**
apcsp's `create_user` makes three records that must be kept or lost
together. Beginning a transaction is `Surreal::begin(self)`, which Ithell's
`Connection` does not offer, so apcsp first split `create_user` into a
trait on `Surreal<C>` alone (A1), naming SurrealDB's types again. Todd: Ithell
should wrap SurrealDB so a caller never deals with it directly, so the
transaction is Ithell's to give.

```rust
impl Storage {
    pub async fn in_transaction<C, T, E>(
        &self,
        db: &C,
        work: impl AsyncFnOnce(&Transaction<…>) -> Result<T, E>,
    ) -> Result<T, E>
    where
        C: Connection,
        E: From<QueryError>;
}

// apcsp's create_user, back in `UserStore` for any `C: Connection`:
STORAGE.in_transaction(self, async |tx| {
    let user = STORAGE.create(tx, &user).await?;
    STORAGE.create(tx, &credentials).await?;
    Ok(user)
}).await
```

1. **It begins, runs `work`, commits on `Ok` and cancels on `Err`.** The
   caller never holds the transaction, so it cannot forget to commit (the
   trap of handing a caller `&Transaction`: SurrealDB's `#[must_use]`
   does not fire once the value is borrowed, and an uncommitted
   transaction is rolled back when dropped, so the call would return `Ok`
   for writes that were never kept). A panic in `work` drops the
   transaction, which SDK 4.0.2 rolls back.
2. **On a transaction, it joins.** SurrealDB does not nest transactions,
   so `in_transaction` on one runs `work` inside it and **neither commits
   nor cancels** (Todd): on `Ok` and on `Err` alike it returns `work`'s
   result, and whoever began the transaction commits or cancels it, which
   for an outer `in_transaction` happens when `work`'s `Err` reaches it. A store method that
   uses `in_transaction` then works on any `Connection`: on a `Surreal` it
   is its own transaction; inside someone else's (create a user, then
   enroll them) it joins. The cost, for the docs: joined, an error cannot
   undo only `work`'s writes; it returns to the outer `work`, and if that
   catches it and returns `Ok`, the outer commit keeps them. (The
   alternative, `in_transaction` only on a `Surreal`, brings back A1.)
3. **The error is the caller's: `E: From<QueryError>`.**
   A failed begin or commit is `QueryError::Database`, turned into `E`;
   `anyhow::Error` qualifies, so apcsp's `?` is unchanged. A commit can
   fail (a transaction conflict), and that is the call's error.
4. **If the cancel after `work`'s error fails, `work`'s error is
   returned:** it is the one the caller needs, and the
   transaction, dropped, is rolled back anyway.
5. **What `work` receives: Ithell's own `Transaction`,** a
   type that implements `Connection` and nothing else, rather than
   SurrealDB's `surrealdb::method::Transaction`. Then nothing in the call
   names SurrealDB, which is the point of BK. Calling `in_transaction` on
   it joins (2). SurrealDB's own `Transaction` keeps its `Connection` impl
   (`tests/write.rs` begins one directly), and joins too.
6. **`work` is an async closure (`AsyncFnOnce`),** stable since Rust 1.85,
   which is what lets it borrow the transaction it is given.

**BL. `Storage::update` and `Storage::delete`. DECIDED (Todd, 2026-12-12:
1 and 3 as recommended; 2 changed from `bool` to the previous value), for
QUERY_PLAN boxes 11 and 12.**

What SurrealDB does, probed for box 11 on msa2 (SDK and server 4.0.2,
in-memory). The schema had `created_at` as `READONLY VALUE time::now()`
and `last_modified` as `VALUE time::now()`, as apcsp's are:

| # | Sent | Result |
|---|---|---|
| 1 | `UPDATE ONLY $id CONTENT` without `created_at` | OK: `created_at` keeps its stored value, `last_modified` is recomputed |
| 2 | the same, with `created_at`'s stored value | OK |
| 3 | a changed `READONLY` field, computed or not | `Internal`: ``Found changed value for field `born`, with record `person:ada`, but field is readonly`` (box 9's `Refusal::Readonly`) |
| 4 | a plain `READONLY` field left out | OK: it keeps its stored value |
| 5 | `UPDATE ONLY` on a missing record | `NONE`; nothing is created |
| 6 | `CONTENT` whose `id` has another key | `Internal`: ``Found person:zed for the `id` field, but a specific record has been specified`` |
| 7 | an edge's `CONTENT` with the same `in`/`out`, or none | OK; its own fields change |
| 8 | an edge's `CONTENT` with a different `out` | **OK, and the new `out` is silently ignored**: its own fields change, its ends do not |
| 9 | `DELETE ONLY $id RETURN BEFORE` | the record as it was |
| 10 | the same, on a missing record | `NONE`, not an error |
| 11 | a delete that `ON DELETE REJECT` refuses | box 6's sentence (`Refusal::Referenced`); nothing is deleted |

```rust
impl Storage {
    pub async fn update<M: Facet<'static>>(&self, db: &impl Connection, model: &M)
        -> Result<M, QueryError>;
    pub async fn delete<M: Facet<'static>>(&self, db: &impl Connection, id: &Ref<M>)
        -> Result<Option<M>, QueryError>;
}
```

The bound is `Facet<'static>`, as for every other call (BE 2): a type with
no table is the walk's `Write` error.

1. **`update` sends `UPDATE ONLY $id CONTENT $value`, without the
   `computed` fields (AX), and returns the stored record.** `$id` is the
   model's own `id`, so row 6 cannot happen. A keyless id is refused by
   the bind (`QueryError::Write`). The `computed` fields are left out, so
   a `READONLY` one keeps its value (row 1). What comes back is the
   stored record, with the fields the database recomputed, such as
   `last_modified`. A changed `READONLY` field is `Refusal::Readonly`
   (row 3), and a taken `UNIQUE` value is `Refusal::Unique`, both
   through `self.refused(error, None)` as in `create`.
2. **`update` on a missing record is an error: a new
   `QueryError::NotFound { model_name: String, id: String }`** (Todd),
   whose message is `` `Question` `question:abc` does not exist ``. For
   `get`, "not there" is an answer, so it gives an `Option`. For
   `update`, it means the work was not done, and an `Option` would put
   an `ok_or_else` in every caller (apcsp's `update_question` and
   `update_assignment` have one each today). It is not a `Refusal`:
   `Refused` carries SurrealDB's error as its `source`, and row 5 has
   none. The id is the caller's own, not a refused value, so the
   message may print it.
3. **`delete` sends `DELETE ONLY $id RETURN BEFORE` and returns the
   record as it was: `Some(model)`, or `None` if it did not exist**
   (Todd; row 10). This mirrors the SDK's `delete`. A missing record is
   not an error, since what the caller asked for, that the record be
   gone, is true. The cost, for the docs: the record is read into the
   model after it is deleted, so a stored record that no longer reads
   (a `Read` error) comes back as `Err` although the delete was done.
   Inside `in_transaction`, that `Err` cancels the transaction, which
   undoes the delete. A refused delete is `Refusal::Referenced` (row 11),
   through `self.refused(error, None)`.
4. **An edge's ends never move** (row 8). `update` works on an edge but
   changes only its own fields; its docs say so, and that moving an
   edge means `delete` and a new `relate`. Ithell does not check: that
   would take a read first, or a `WHERE in = … AND out = …` whose `NONE`
   cannot be told from a missing record. apcsp updates no edges.

## The macros' names, revisited

**BA. `storage!` names the set, and `tables!` and `relations!` declare
several tables each, in a set they name. DECIDED (Todd, 2026-12-10).**
Revises AM's and AQ's names, and AJ's and AR's one table per call.
Moving apcsp's first models, Todd found a storage module that was a
column of `table! { … }` calls, one per model. The three macros are now:

```rust
// src/lib.rs
ithell::storage! {
    /// apcsp's tables.
    pub struct Apcsp;
    Language => String { write: Language::alpha_code, read: … },
}

// any module
use crate::Apcsp;

ithell::tables! {
    in Apcsp;
    AcademicYear,
    Period,
    User {
        created_at => { computed: "time::now()" },
        last_modified => { computed: "time::now()" },
    },
}

ithell::relations! {
    in Apcsp;
    Teaches { in: Teacher, out: Section, enforced },
}
```

1. **`storage!`** is AQ's `tables!` renamed, unchanged otherwise: the set
   is what a `Storage` is built from (`with_linked_tables::<Apcsp>()`).
   It does not write the `static`; the dev still does.
2. **`tables!` and `relations!`** take the set, then a comma-separated
   list (a trailing comma allowed) of what `table!` and `relation!` each
   took: a model, with or without its `{ … }`. Nothing about one entry
   changes. The singular `table!` and `relation!` are gone: one way to
   write it, and `tables! { in Apcsp; AcademicYear }` is one table.
3. **The set is named in the call, `in Apcsp;`,** replacing AM's `use
   crate::Apcsp as IthellTables;`, the least obvious line in the old API.
   Any path works (`in crate::Apcsp;`). `in` also starts an end in
   `relations!`, but in a different place: before the `;`, it is the set.
4. **Edges stay in a macro of their own** (Todd): a relation has keys a
   table does not, and the messages stay simple.
5. **An entry with a mistake is left out of the expansion, and the rest
   still expand**, so one wrong table does not bring errors in every
   module that uses the others. A model written twice in one call is the
   parser's error, at the second; across two calls it is still rustc's
   conflicting impls.
6. **The trait `Tables` keeps its name**: it is what a set is, and only
   generated code implements it.

## How the decisions were reached

These were the first three boxes of this file, when it was the plan.

- [x] **1.** (Todd) Read about Magritte. Skimmed 2026-12-05.

- [x] **2.** (Claude) Probe the facts the decisions lean on. Done
  2026-12-05: see "What box 2 found", and J's points 5 and 6.

- [x] **3.** (Todd) Answer what A to L left open. Answered 2026-12-05:
  the id is `Ref<Self>` (B), its key a `String` (C), relations get
  `relation!` (G), and an attribute macro in `cet` writes serde's
  representation attributes from facet's (J).

The boxes that followed (build, move apcsp, delete `reference/`) are now
`ITHELL_PLAN.md`.
