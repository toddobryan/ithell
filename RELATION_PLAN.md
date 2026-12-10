# RELATION_PLAN: building `relation!`

**Status: 2026-12-09, boxes 1 to 7 built by Claude (Todd: "I'm going to
let you build it"); `just ci` green, 311 tests and 5 doctests. Box 8,
Todd's review, is next.** What changed from the decisions while building
is at the end. This is `ITHELL_PLAN.md` box 8, split into boxes of
its own, as boxes 5 and 7 were. The decisions are `ITHELL_DECISIONS.md`
AR to AW, cited here by letter, beside the probe findings in the same
section ("probe 1" and so on).

The tests come first, with nothing behind them, so they say what a dev
should see rather than what was easy to build. As in `TABLE_PLAN.md`, a
golden's `.rs` is written with a comment saying what its error must say
and at which token, and its `.stderr` is made with `TRYBUILD=overwrite`
once the macro runs, then read line by line against that comment.

## Boxes

- [x] **1.** (Claude) **The tests, ahead of the code.** Four kinds.

  The builder, in `ithell/tests/table_spec.rs`: `relation()` and
  `enforced()` give the `DEFINE TABLE` line AV shows, through
  `Storage::schema()`; a union endpoint gives its tables in variant
  order; and one test per panic in AU and AW, each naming the model and
  the field.

  The schema, in `ithell/tests/schema.rs`: apcsp's eight edges, written
  as Ithell models, against the oracle's text from apcsp's
  `create_tables.surql`, with the one difference AV names (the `ALTER
  FIELD` for `TopicRelatesTo`'s assertion) stated in its test. Then the
  schema loaded into the embedded database: `RELATE` makes an edge, an
  `ENFORCED` edge to a missing record is refused, an endpoint's
  `assert` refuses a record that fails it, and the edge goes when one
  end is deleted (probes 3 to 5, now pinned, so a SurrealDB upgrade that
  changes them fails here).

  The macro at run time, in `ithell/tests/relation_macro.rs`: a
  `relation!` gives the same schema as the builder calls it stands for;
  an endpoint named by its Rust name (`teacher => { index }` for a field
  renamed `in`) and by `r#in` both reach the builder as `in`; the
  relation is in `with_linked_tables::<S>()` beside the tables (AT); and
  a union whose variants name a different set of models than `out:` does
  panics at startup with both lists (AS 2).

  Goldens in `ithell/tests/ui/`: `in` or `out` missing; either, or
  `enforced`, written twice; a near miss (`enforce`); `in:` given
  something that is not a type; one model twice in a union (`B | B`);
  the model has no field called `in`; `in: Teacher` over a field of type
  `Ref<Student>`; an `Option<Ref<Teacher>>` endpoint; and `on_delete`,
  `type` and `computed` on an endpoint (AW). The ones that are `table!`'s
  errors too (an unknown field, `id` with a key) need no copy.

- [x] **2.** **The builder** (AU, AW): `TableSpec::relation()` and
  `enforced()`, and what `.build()` checks about them. Why at
  `.build()` and not in each call: `with_on_delete("in", …)` may come
  before `relation()`, and the refusal must not depend on the order the
  dev wrote the calls in. Trap: an endpoint enum's variants are
  checked with the code `with_on_delete` already uses
  (`holds_only_refs` in `ithell/src/table.rs`), but more strictly, since
  an `Option` or a list of `Ref`s passes that and is not an endpoint.

- [x] **3.** **The schema** (AV). `TYPE RELATION IN … OUT … [ENFORCED]`
  after the mode; no `DEFINE FIELD` for `in` or `out`; an endpoint's
  `assert` as an `ALTER FIELD` after the table's `DEFINE FIELD`s.
  Traps: a union's tables come from the enum's variants by the same
  lookup that writes a `record<…>` type (`record` in
  `ithell/src/storage/schema.rs`), so a table renamed with `name:` is
  named by its rename. And `TeacherRoom.primary_for`, a `computed`
  `Option<Ref<Teacher>>` with a `unique` index, gets `REFERENCE` by rule
  R where the oracle writes none: check in the embedded database that
  `REFERENCE` with `VALUE` and `UNIQUE` loads and works, and if it does
  not, that is a decision for Todd, not a quiet exception.

- [x] **4.** **Parsing** (AR), in `ithell-macros`, by the parser
  `table!` uses: the keys `in`, `out` and `enforced` are accepted only
  when the macro is `relation!`, and `table!` gives its own error for
  them, so a dev who wrote `table!` for an edge is told to write
  `relation!`. Traps: `in` is a Rust keyword, so `syn::Ident`'s parser
  refuses it and the key must be parsed as `Token![in]`; and a union is
  types separated by `|`, each parsed as a `syn::Type`, which stops at
  the `|`.

- [x] **5.** **The `const` checks** (AS 1, AW). New `const fn`s in
  `ithell/src/private.rs`: the field whose facet name is `in` (the
  existing ones look a field up by its Rust name, so this is a lookup
  the other way), whether its shape is a `Ref` or an enum, and whether a
  `Ref`'s target has the `decl_id` of the model the key names. For AW,
  the expansion asks whether the field a key is on has the facet name
  `in` or `out`. Trap: `decl_id` is the same for every `Page<…>`, so
  this half passes `Ref<Page<u8>>` against `Page<String>`, and this
  plan's box 6 catches that at startup.

- [x] **6.** **Registration and the startup check** (AS 2, AT). The same
  `HasTable` impl and `inventory::submit!` as `table!`, and inside the
  `table()` it emits, before the builder runs, a call into `__private`
  that compares the endpoints' targets with the keys' models by
  `Shape.id`, as sets. Its panic names the model, the endpoint, the
  models the key names and the models the field holds.

- [x] **7.** (Claude) **Docs.** The grammar of `relation!` on the macro,
  as `table!`'s is: its three keys, and that every `table!` key works
  too. `relation()` and `enforced()` in the builder's docs; the crate
  docs; `CLAUDE.md`'s layout; and what the probe found, in
  `.claude/memory`. Then `just ci`.

- [ ] **8.** (Todd) **Review, and say when to commit.**

## What changed while building

Built 2026-12-09 by Claude. The tests: 16 in `ithell/tests/table_spec.rs`
(the builder), 16 in `ithell/tests/schema.rs` (apcsp's eight edges
against the oracle, one for an edge neither enforced nor schemafull, and
seven in the embedded database), 9 in
`ithell/tests/relation_macro.rs`, 8 goldens in `ithell/tests/ui/`
(`relation_*.rs` and `table_with_relation_key.rs`), and a unit test in
`ithell-macros`. Each golden was read against the comment at its top.

1. **An end's type is checked at startup, not compile time** (AS, now
   revised there). A field's shape is behind a function pointer, which a
   `const` cannot call, and the borrow `table!` uses instead needs the
   field's Rust name, which `relation!` does not know for an end it is not
   given. So two goldens planned in box 1 (an end referring to another
   model, an `Option` end) are run-time tests in `relation_macro.rs`
   instead, beside the generic one. What stays a compile error: no field
   named `in` or `out`, and AW's keys on an end.
2. **`from`/`to` are SurrealDB's other spelling of `IN`/`OUT`** (probed
   2026-12-09, at Todd's question): `TYPE RELATION FROM a TO b` defines
   the same fields, `in` and `out`. The keys stay `in` and `out`, since
   the fields, queries and expressions all say so (Todd, 2026-12-09:
   "keep in/out").
3. **Everything box 3 feared about `TeacherRoom.primary_for` held up:**
   SurrealDB takes `REFERENCE` with `VALUE` and a `UNIQUE` index, computes
   the record, and refuses a second primary room for one teacher
   (`a_computed_reference_on_an_edge_is_unique`). `in` and `out` need no
   escaping in an index's columns or an `ALTER FIELD`.
4. **A malformed end is still an end:** `in: "teacher"` is one error, not
   that and "needs `in: …`" too.
5. **An enum with no variants is not an end** (it would name no table);
   `on_delete`'s rule for one is unchanged.
6. **`table!` given `in`, `out` or `enforced` says to write `relation!`,**
   rather than "unknown key".
7. **apcsp's `QuestionCoversContent` has no indexes,** as in the oracle:
   apcsp's derive asks for them inside `#[surreal(…)]`, where surreal-table
   never looked. Todd (2026-12-09): apcsp gets them when it moves over,
   `ITHELL_PLAN.md` box 11.
