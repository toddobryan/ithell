---
name: next-session
description: "HANDOFF. 2026-12-07: boxes 1-4 DONE. Box 5 API DECIDED (T-AA), tests WRITTEN + COMMITTED (storage.rs 42, storage_spec.rs 14); just ci RED until Storage exists; who writes Storage is OPEN"
metadata:
  type: project
---

## ▶ 2026-12-07: box 5 tests COMMITTED; who writes Storage is OPEN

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
