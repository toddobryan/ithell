# STORAGE_PLAN: building `StorageSpec` and `Storage`

**Status: 2026-12-07, boxes 1 to 12 done; 73 tests and a doctest pass,
`just ci` green.** Todd wrote the builder (box 4); Claude wrote boxes 5 to
10 at his request ("Go ahead and write Storage::to_value and
Storage::from_value"), and the check in `.build()`, which Todd kept
("Leave your version"). What changed from the decisions while building is
at the top of `STORAGE_DECISIONS.md`. Box 13, the commit, is Todd's. This is `ITHELL_PLAN.md` box
5, split into boxes of its own. The reasons and the open decisions are in
`STORAGE_DECISIONS.md` (cited here by letter) and the API in
`ITHELL_DECISIONS.md` T to AA (cited as "ithell T").

The usual split: Claude writes the tests first, with no implementation
behind them; Todd writes the runtime; Claude writes the docs and every
message a dev reads. The tests are `ithell/tests/storage.rs` and
`ithell/tests/storage_spec.rs`. Neither compiles until box 4 gives them
`Storage` and `StorageSpec`, and `just ci` stays red until box 10.

The sizes are rough guesses, to say which boxes hide real work.

## Boxes

- [x] **1.** (Claude) **The tests,** per ithell T to AA. DONE 2026-12-07,
  committed in `63c9cd9` (56 tests), then reworked, uncommitted, to 70:
  flatten and the four skips refused (ithell U); the path spellings for a
  variant and a map entry, with Rust names (ithell Z, H); tuples and
  untagged enums with data refused, and the tests that used them dropped
  or moved to an array and a unit-only untagged enum (F, G).

- [x] **2.** (Claude) **These two files,** from the outline Todd asked for
  on 2026-12-07.

- [x] **3.** (Todd) **Decide F, G and H.** DONE 2026-12-07: refuse
  untagged enums with data (F) and tuples (G); paths use Rust names (H).
  A to E stand as proposed, to be revisited as the code shows.

- [x] **4.** (Todd) **The types and the builder,** per A. About 100 lines.
  `StorageSpec`, `Storage`, `TableEntry` and `Conversion`, with
  hand-written `Debug` where a field is a closure. Move `Table<M>`'s
  fields into a `TableEntry` it wraps, so `with_table` can unwrap it;
  `Table::name()` keeps working, and the `#[expect(dead_code)]` on its
  fields moves with them. `with_conversion::<T>` builds the two closures
  and panics if `T` already has one. `.build()` refuses two tables for one
  model and two tables with one name, then (until box 6) builds `Storage`
  without checking anything else. Give `to_value` and `from_value` their
  final signatures with a placeholder body, and `WriteError` and
  `ReadError` as empty structs that box 5 fills in, so that both test
  files compile from here on and `just ci` shows which tests fail rather
  than that nothing builds. Green after this: in `storage_spec.rs`,
  `two_tables_with_one_name_are_refused`,
  `one_model_with_two_tables_is_refused` and
  `a_conversion_given_twice_is_refused`.

- [x] **5.** (Claude, for Todd) **The path and the errors,** per D. About 120 lines.
  A private path type that the walks extend as they go down, one segment
  per spelling in ithell Z, starting from the type's name. A private
  problem type holding the path and what is wrong, whose `Display` writes
  each approved message, with or without a colon after the path as the
  message needs. `WriteError` and `ReadError` wrap it; both implement
  `Display`, `Debug` and `std::error::Error`
  (`both_errors_are_std_errors`). The `.build()` panic is
  "`` `StorageSpec`: ``" followed by the same `Display`. Every message is
  in the tests; copy them from there, not from memory.

- [x] **6.** (Claude, for Todd) **The sorting function,** per B and C. About 150
  lines, half of it the leaf table. `Kind` and `classify`, in decision B's
  order, and the leaf table made by a `macro_rules!` over the leaf types.
  Each leaf row holds its shape, a write function (the oracle's
  `into_value`) and a read function (check the kind, then the oracle's
  `from_value`). `Cow<'static, str>` is a leaf (finding 4). Move
  `ref_target` to where both `table_spec.rs` (now `table.rs`) and this can use it, and do
  the same with `field_names`' joining (trap 7). No test checks this box
  alone; boxes 7 to 10 do.

- [x] **7.** (Claude, for Todd) **The check,** per E. About 100 lines. Walk `Kind`
  from each table's model down with a visited set, building a path with
  `[]` for any item or map entry, and panic with the first problem. Keep
  every shape reached in `Storage.checked`. Then have `to_value` and
  `from_value` run the same check for a type not in `checked` and return
  it as their error. Green after this: all of `storage_spec.rs` except the
  three tests that also convert (`tables_may_come_in_any_order`,
  `a_conversion_covers_a_type_the_walk_cannot_convert`,
  `a_recursive_model_is_checked_and_builds`), and in `storage.rs` the four
  tests under "A type that is no table's model" except
  `both_errors_are_std_errors`, which also reads.

- [x] **8.** (Claude, for Todd) **Writing,** per B and traps 1 and 2. About 150
  lines. Match on `Kind` and read the value through `Peek`'s views
  (`into_struct`, `into_enum` with `active_variant`, `into_list_like`,
  `into_option`, `into_map`, `into_set`, `into_pointer`). Every enum form
  in decision B's step 8, a model's own empty id left out only at the
  top, and the "with no key" error everywhere else. Green after this:
  every test whose name says "written", the `Ref` and own-id tests, and
  `a_registered_type_is_written_by_its_conversion_wherever_it_is` up to
  its read.

- [x] **9.** (Claude, for Todd) **Reading, except enums,** per C and traps 2 to 6.
  About 200 lines, the biggest box. Build with
  `Partial::alloc_owned::<T>()` and finish with `build()` and
  `materialize::<T>()`. Fields are found by their stored names
  (`effective_name()`) but named in errors by their Rust names (H).
  Leaves; `Email` with `Email::new`; `Ref` from a
  record whose key is a string, in the right table (trap 4: set `_data`
  too); `Option` with `begin_some` or `set_default`, a missing key and
  `Null` reading as `None`; lists, arrays (with the "expected N items"
  check), sets and maps with facet-reflect's `init_*` and `begin_*`
  calls; pointers with `begin_smart_ptr`; objects, strict except at the
  top of a schemaless table. Green after this: every reading test that
  has no enum in it.

- [x] **10.** (Claude, for Todd) **Reading enums,** per B's step 8 and traps 5 and 7.
  About 120 lines. A record read back by its table for an enum of `Ref`s;
  a variant's name for a unit-only enum (with or without `untagged`);
  external, adjacent and internal tags. The value always says which
  variant it is, so nothing is tried and backed out of (F). Green after
  this: all of `storage.rs` and `storage_spec.rs`.

- [x] **11.** (Claude) **Docs.** Rustdoc on every public item, with a
  doctest on `StorageSpec` like `TableSpec`'s; update the crate doc in
  `lib.rs`, which still says `TableSpec` is all that is built; and read
  every message once more against the code that makes it.

- [x] **12.** (Claude) **`just ci` green and the handoff.** Tick
  `ITHELL_PLAN.md` box 5, say which decisions changed while building, and
  update the memory.

- [x] **13.** (Todd) **Commit.**
