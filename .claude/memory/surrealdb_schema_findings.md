---
name: surrealdb-schema-findings
description: "SurrealDB 4.0.2 schema behaviour probed 2026-12-07 for box 6: map keys need FLEXIBLE, REFERENCE only on record-only types, sized ints read back sized, is_email vs HTML, debug engine overflows a test thread's stack"
metadata:
  type: reference
---

Measured on an embedded `surrealdb` 4.0.2 (`kv-mem`) while building box 6;
the full list is ITHELL_DECISIONS "What building box 6 found".

1. **A map's keys are an ERROR in a schemafull table unless the field is
   `FLEXIBLE`** ("Found field 'g.m.k', but no such field exists"), at any
   depth: `object`, `{m: object}`, `array<object>`. `FLEXIBLE` is a parse
   error on a type with no `object` in it, and leaves object literals strict.
2. **`REFERENCE` only on a type holding only records** (`option<…>`,
   `array<…>`, `record<a> | record<b>`); refused on `{r: record<p>}`.
3. **Sized ints exist** (`u8`…`u64`, `i8`…`i32`) and refuse out-of-range,
   but a value stored as one reads back as `Number::U8` etc., not `Int`.
   ithell uses `int` + range `ASSERT`s. `TYPE int` refuses a `u64` past
   `i64::MAX` (the walk writes a decimal).
4. **`string::is_email` is not HTML's rule** (cet's, via htmlmail): it
   refuses `a@b.1`, `.a@b.c`, `a..b@c.d`, which cet takes; takes
   `"a b"@c.d`, `a@[1.2.3.4]`, `a@bücher.de`, which cet refuses.
   SurrealDB's is the closer to the RFCs; Todd 2026-12-08 kept it, on
   condition box 9 returns a refused save as an error naming the field.
5. **`string::len` counts code points**, as Rust's `chars()` does.
6. **`AND` binds tighter than `OR`**; a `UNIQUE` index takes many `NONE`s;
   `ON DELETE THEN` takes `{ … }` or `( … )`; `Value::to_sql` of a float
   is `1.5f`, and SurrealQL takes it.
7. **The embedded engine overflows a 2 MiB test thread in a debug build.**
   `tests/schema.rs`'s `run` spawns a 64 MiB thread with its own
   current-thread tokio runtime (`RUST_MIN_STACK=33554432` also works for
   a one-off). apcsp hit the same on DEFINE TABLE ([[surrealdb-4-upgrade]]).
8. **First build of `surrealdb` with `kv-mem` took ~4.5 minutes.**
9. **Relation tables (probed 2026-12-09, for box 8).** `DEFINE TABLE e
   TYPE RELATION IN a OUT b | c` defines `in`/`out` itself; a later
   `DEFINE FIELD in` is refused ("already exists"), which is why
   surreal-table writes none and SILENTLY DROPS an assert on `in`
   (apcsp's `TopicRelatesTo`). `ALTER FIELD in ON e ASSERT …` (or
   `DEFINE FIELD OVERWRITE`) works and is enforced. Deleting either end
   deletes the edge, enforced or not; `ENFORCED` = the end must exist.
   `CREATE` on a relation table is refused; `RELATE` / `INSERT RELATION`
   work. ITHELL_DECISIONS "Box 8" lists them as probes 1-6.
