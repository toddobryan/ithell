# ithell

SurrealDB storage for plain [`facet`](https://facet.rs) models, named after
Ithell Colquhoun, the British surrealist who spent years on occult
correspondences, which is what a storage layer is: a mapping between model
and table. Started 2026-12-05. It replaces apcsp-dioxus's `surreal-table`
and `surreal-table-macros`, which derive storage onto the model. Here the
model derives only `Facet`, its constraints come from `cet`, and the table
is declared in this layer instead.

Sibling checkouts: `../apcsp-dioxus` (the app that will use this),
`../cet` (constraints and value types), `../formoxus` (forms, the same
reflect-over-the-shape approach; its `.claude/memory/` holds much of the
design reasoning these notes link to).

## Workspace layout

```
ithell/        — the crate: TableSpec (box 4; `relation()`, box 8),
                 StorageSpec/Storage (box 5), Storage::schema (box 6),
                 HasTable/Tables and the registry (box 7); `src/private.rs` is `__private`, what generated
                 code calls.
ithell-macros/ — the proc macros `storage!` and `tables!` (box 7) and
                 `relations!` (box 8), named so by ITHELL_DECISIONS BA
                 (they were `tables!`, `table!` and `relation!`),
                 re-exported by `ithell`. Their goldens are in
                 `ithell/tests/ui/`, since they need `ithell` to expand.
reference/     — surreal-table and surreal-table-macros, moved from apcsp
                 `db60c9b` (2026-12-05) to read beside the replacement. apcsp
                 depends on them here by path and has no copy of its own, so
                 a fix apcsp needs is made here; nothing else changes in them.
                 Deleted at the end (plan box 12). Workspace lints do not
                 apply to them.
```

## Rules a change here must keep

1. **The model stays plain.** Nothing Ithell-specific is written on a
   model: no derive, no `#[facet(ithell::…)]`, no trait impl on it. A
   model carries attributes only from vocabulary crates that name no
   consumer: `cet` for what is true of the data anywhere, and
   `cet-storage` for what is true of it once stored (`unique`,
   `readonly` and so on; ITHELL_DECISIONS AI, 2026-12-07). The rest is
   declared here (`models_stay_plain.md`).
2. **No `cet` rule is redefined here.** `cet` says what is true of the
   data; this crate says how SurrealDB stores and enforces it.
3. **One facet walk, not per-type impls,** between a model and a
   `surrealdb_types::Value` (the orphan rule; ITHELL_DECISIONS "already decided"
   4).

## Plans

- `ITHELL_DECISIONS.md`: what Ithell is, the probe findings, and decisions
  A to M. All DECIDED 2026-12-05.
- `ITHELL_PLAN.md`: the work, as one list of boxes: cet's `Ref<T>` and
  representation macro, then Ithell itself, then apcsp's move onto it, then
  deleting `reference/`. Boxes 1 to 6 done (2026-12-07).
- `STORAGE_DECISIONS.md` + `STORAGE_PLAN.md`: box 5 (`StorageSpec`,
  `Storage`) split into boxes of its own, 2026-12-07; all done.
- Box 6 (the schema, ITHELL_DECISIONS AB to AI) is done (2026-12-07),
  with `with_conversion::<T, R>` (AD) first; what the database settled is
  ITHELL_DECISIONS "What building box 6 found".
- Box 7 (`table!`, `tables!`, `HasTable<S>`, ITHELL_DECISIONS AJ to AQ)
  is done (built 2026-12-08 by Claude, `TABLE_PLAN.md`; approved by Todd
  2026-12-09). Box 8, `relation!` (ITHELL_DECISIONS AR to AW,
  `RELATION_PLAN.md`), is built (2026-12-09, by Claude), awaiting Todd's
  review. Boxes 9 to 11 (queries, and apcsp's move) go together: the
  query API is ITHELL_DECISIONS AX to AZ and BB (decided), apcsp's side is
  `../apcsp-dioxus/ITHELL_MIGRATION_DECISIONS.md`. Box 9 is split into
  boxes of its own in `QUERY_PLAN.md` (2026-12-10), the live checklist
  for the queries.

## How Todd works

The same as in formoxus and cet: Todd writes the core library code; Claude
writes tests first, plans, docs and memory, and investigates. Plans give
what, why and traps, not finished code, unless Todd asks. Commit and push
only when told. Replies: numbers for Todd to act on, letters for him to
answer.

## Testing

`googletest` (`#[gtest]`, `expect_that!`) throughout. trybuild goldens pin
compile errors, spans included; regenerate with `TRYBUILD=overwrite`, then
read the diff. The toolchain is pinned (`rust-toolchain.toml`) because
goldens depend on it; keep it equal to cet's, formoxus's and apcsp's.

`just ci` runs fmt, clippy, tests and docs. Run `just hooks` once per clone
for the pre-commit fmt check.

`tests/schema.rs` runs an embedded SurrealDB (`surrealdb` with `kv-mem`,
a dev-dependency; the first build takes minutes). In a debug build the
engine overflows a test thread's stack, so its `run` helper gives it a
64 MiB thread of its own; a new test that opens a database must go
through `run`.

## `.claude/memory/`

Start at its `MEMORY.md`. Write new memories there and to the session
auto-memory.
