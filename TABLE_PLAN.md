# TABLE_PLAN: building `table!` and `tables!`

**Status: done. Boxes 1 to 8 built 2026-12-08, committed 2026-12-09 (`just ci`
green, 269 tests, 5 doctests); Todd approved it 2026-12-09.** What changed
from the decisions while building is at the end. This is `ITHELL_PLAN.md`
box 7, split into boxes of its own, as box 5 was. The decisions are
`ITHELL_DECISIONS.md` AJ to AQ, cited here by letter. Claude builds it,
at Todd's request ("You'll probably get stuck writing it"); Todd reviews
and says when to commit.

The tests come first, with nothing behind them, so they say what a dev
should see rather than what was easy to build. Box 2's goldens cannot be
generated before the macro exists, so box 2 writes each golden's `.rs`
with a comment saying what its error should say and where; the `.stderr`
files are made with `TRYBUILD=overwrite` once the macro runs, and read
line by line against those comments before they are kept.

## Boxes

- [x] **1.** (Claude) **The crates.** A new workspace member,
  `ithell-macros` (`proc-macro = true`), with `syn`, `quote` and
  `proc-macro2`, the workspace lints and the workspace's package fields;
  `ithell` depends on it and re-exports `table!` and `tables!` (AP).
  `ithell` gains `inventory` and a `#[doc(hidden)] pub mod __private`
  that re-exports it, for generated code to reach without the storage
  crate depending on it. `trybuild` becomes a dev-dependency of `ithell`.
  Trap: take `inventory = "0.3"`, which surreal-table already uses
  (0.3.25 in the lock file), so apcsp's build holds one `inventory`
  while both crates are in it.

- [x] **2.** (Claude) **The tests, ahead of the code.** Two kinds.
  Run-time tests in `ithell/tests/table_macro.rs`: a `table!` gives the
  same `Table` as the builder calls it stands for, compared through
  `Storage::schema()`, one test per key (AJ); `table! { Model }` with no
  braces declares a table with nothing on it; a field named by its Rust
  name reaches the builder by its facet name (AK), for `r#in` and for a
  `#[facet(rename)]`; `Teacher::table().name()` and a helper generic over
  `T: HasTable<S>` both work (AN); and `with_linked_tables::<S>()` adds
  exactly `S`'s tables, sorted by name, and not another `S`'s in the same
  test binary (AO); and a conversion in `tables!` is in the `Storage`
  that `with_linked_tables::<S>()` builds, stored as its `R` (AQ). Goldens in `ithell/tests/ui/`, one per error in AL,
  each `.rs` saying in a comment what its error must say and at which
  token, plus a missing `IthellTables` (AM) and a model declared twice
  for one `S` (AN, E0119), and `tables!`'s own errors (AQ): an unknown,
  missing or repeated key, a function of the wrong type, and one type
  converted twice. Each of surreal-table's goldens gets the
  counterpart AL names.

- [x] **3.** (Claude) **Parse, and expand into the builder.** The
  grammar of AJ into a syntax tree, and the expansion into
  `TableSpec::new()…build()`, with no checks yet beyond what parsing
  itself refuses (AL 1). Every error is a `syn::Error` spanned at the
  token at fault, with all of them reported together, not just the first.
  The near miss for an unknown key uses `form!`'s rule (formoxus's
  `suggest::edit_distance`, a distance of 2 or less), so the two macros
  suggest alike. The expansion names every
  item from the root (`::ithell::TableSpec`), never through a prelude.

- [x] **4.** (Claude) **Rust names to facet names** (AK). A `const fn` in
  `__private` that finds a field of `M` by its Rust name and gives back
  its facet name, called in the expansion where the builder takes the
  name. Why at compile time: the builder's lookup by facet name would
  miss a renamed field written by its Rust name, and that would be a
  panic at startup for something the dev wrote correctly.

- [x] **5.** (Claude) **The borrows** (AL 2): one never-called closure
  per named field, and the typed one for `id`. Each borrow's tokens carry
  the span of the dev's field name, so rustc's error and its "similar
  name" help land on what the dev wrote.

- [x] **6.** (Claude) **The `const` checks** (AL 3). `const fn`s in
  `__private` that read `M`'s shape: a field's `cet_storage` attributes,
  by namespace and key, for `computed` and `unique`; and the field's own
  shape, through formoxus's `shape_of(|m: &M| &m.field)` trick, for
  whether it holds a `Ref`. The expansion emits one free `const _` item
  per check, spanned at the key, with the message as a string literal,
  since a `const` panic cannot format. Traps: compare names, never
  `TypeId`s, which are not `const`; and an enum's variants cannot be
  looked into (AL), so `on_delete` on an enum passes this check and is
  left to the builder's at startup.

- [x] **7.** (Claude) **`tables!`, `HasTable` and the registry** (AM to
  AQ). `tables!` declares the struct and implements `ithell::Tables`
  for it, with a hidden method that adds its conversions to a
  `StorageSpec` (AQ). `table!` emits the `HasTable<IthellTables>` impl, whose
  `table()` builds the `Table` once into a `static` (`OnceLock`) inside
  the impl, and an `inventory::submit!` of a registration holding `S`'s
  type id and a function that gives that same table. `StorageSpec::
  with_linked_tables::<S>()` collects them and calls `S`'s method for its
  conversions. Trap: `StorageSpec` takes a
  `Table<M>` by value and the `static` keeps its own, so either `Table`
  becomes `Clone` or the registration hands `StorageSpec` what it needs
  from the shared one; the table must be built once, so a panic in it is
  reported once.

- [x] **8.** (Claude) **Docs.** The whole grammar of `table!` on the macro
  itself: every key, what value it takes and which builder call it
  stands for. A dev learns the grammar there and nowhere else, which is a
  lesson from formoxus, whose `form!` grammar is still undocumented. Also
  `tables!`, `HasTable`, `with_linked_tables`, the crate docs and
  `CLAUDE.md`'s layout; and how apcsp's `gen-schema` and generic helpers
  use them (AN, AO). Then `just ci`.

- [x] **9.** (Todd) **Review, and say when to commit.** Committed at his word
  before review; approved 2026-12-09, with no changes.

## What changed while building

Built 2026-12-08 by Claude. The tests: `ithell/tests/table_macro.rs`
(12, run time), `ithell/tests/compile_fail.rs` with 28 goldens in
`ithell/tests/ui/`, and 6 unit tests in `ithell-macros`. Each golden was
read against the comment at its top before it was kept.

1. **A missing `IthellTables` is E0425**, not E0412 as AM first said:
   rustc 1.100 reports "cannot find type `IthellTables` in this scope"
   under that code. AM is corrected.
2. **When parsing fails, `table!` still names `IthellTables`** (a
   `PhantomData` const), and nothing else, so its errors are not joined by
   an "unused import" warning on the dev's `use … as IthellTables`, nor by
   errors that only follow from them.
3. **`tables!` emits the struct as written,** with no derive of its own:
   a dev who wants `Debug` (the workspace lints ask for one on a `pub`
   type) writes `#[derive(Debug)]` on it, and a derive added by the macro
   would clash with theirs.
4. **A misspelled conversion key is one error,** not that and "has no
   `write`" as well.
5. **`Table<M>` is `Clone`,** by hand, so `M` need not be: the registry
   and `HasTable::table()` share the one table built, and
   `with_linked_tables` adds a clone of it.
6. **The model in an error is named as written,** without the spaces
   `to_string` adds (`Page<String>`, `models::Question`); the builder's
   panics name it by its shape, as before.
7. **A model that is an enum or a tuple struct is rustc's "no field `id`
   on type `&Status`"** (E0609, at the model), with the fields it has for
   a tuple struct. It does not say "a table's model is a struct", but it
   is at the right token and says what is missing.

