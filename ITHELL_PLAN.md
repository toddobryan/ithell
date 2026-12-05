# ITHELL_PLAN: SurrealDB storage for plain facet models

**Status: DRAFT, 2026-12-05.** Todd answered A to L the same day, after
box 2's probes, and then box 3's follow-up questions. One question is
left, on J (box 3). Box 4 turns the decisions into build boxes.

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
(box 7).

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
3.3.0 (the versions apcsp locks), with each of apcsp's enum kinds derived
three ways: `SurrealValue`, `Facet` and serde.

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
a value of Ithell's own, and `id: Ref<Self>`, always present.** Because of
the orphan rule, a declaration produces a value of Ithell's own (a
`TableSpec<M>`, say), never an impl on the model; that part is settled.

On the id, Todd asked whether the storage layer could generate the `id`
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

Separately, whether the declaration may name a field other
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
the record is read back they are filled in like any other field. The id is
not one of them: under B, the caller supplies it, so it is always sent.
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

## Boxes

- [x] **1.** (Todd) Read about Magritte. Skimmed 2026-12-05.

- [x] **2.** (Claude) Probe the facts the decisions lean on. Done
  2026-12-05: see "What box 2 found".

- [ ] **3.** (Todd) Answer what A to L left open. Answered 2026-12-05:
  the id is `Ref<Self>` (B), its key a `String` (C), relations get
  `relation!` (G). Left: J's point 3 or 4, an attribute macro in `cet`
  that writes both enum attributes, or a test that they agree.

- [ ] **4.** (Claude) Turn the decisions into build boxes: tests first, by
  Claude, against the decided API; then the runtime, by Todd. `Ref<T>` in
  cet (C) comes first, since the models need it before anything here can
  read them. This plan is rewritten at that point.

- [ ] **5.** Build, per box 4.

- [ ] **6.** apcsp moves onto Ithell, per K, with its `gen-schema` output
  and its tests unchanged in what they check.

- [ ] **7.** Delete `reference/` here, and apcsp's path dependency on it.
