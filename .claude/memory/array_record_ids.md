---
name: array-record-ids
description: "Probed 2026-10-28 (SurrealDB 3.2.4): array-keyed ids like question_version:[question:x, 3] work with the SurrealTable derive, Ref<T>, by_id, duplicate-CREATE rejection and range scans; but RecordId::parse_simple(to_sql()) does NOT round-trip them"
metadata:
  type: reference
---

Probed with a throwaway example against `mem://` (deleted after), for slice 1
of ANSWERING_PLAN (question versions):

- `#[derive(SurrealTable)]` with `id: RecordId` is fine with an array key;
  DDL is unchanged (the derive never types `id`). `Ref<T>`, `by_id`, and
  SurrealValue reads all round-trip `question_version:[question:x, 2]`.
- `CREATE` on an existing array id errors `Database record … already exists`,
  so the id itself can be the race guard.
- Range scan with a bound param works and stays inside one question:
  `SELECT … FROM question_version:[$q, NONE]..[$q, ..] ORDER BY id DESC LIMIT 1`
  gives the latest; `[$q]..[$q, ..]` gives all in order. The
  `type::record(…)..type::record(…)` form returned `[NONE]` — don't use it.
- **`RecordId::parse_simple(id.to_sql())` does NOT round-trip**: it parses the
  key as the STRING `"[question:x, 3]"`. Same family as the bug in
  [[dependency-watch-list]]. So never put an array id in a route param; route
  on its parts (question id + version number) and rebuild it.
