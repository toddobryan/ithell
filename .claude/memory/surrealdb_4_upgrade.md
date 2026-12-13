---
name: surrealdb-4-upgrade
description: "DONE 2026-12-06: ithell on surrealdb-types 4.0.2 (committed 39eca77), apcsp committed 2026-12-05; findings unchanged; apcsp leftovers in apcsp memory surrealdb_4_upgrade.md"
metadata:
  type: project
---

**DONE 2026-12-06:** ithell's bump committed and pushed (39eca77).

2026-12-13: `reference/` is deleted (ITHELL_PLAN box 12), so what this
note says about `reference/surreal-table` is history.

**Status 2026-12-05 (later):** STARTED, same day. ithell's root
`Cargo.toml` asks for `surrealdb-types` 4.0.2 (UNCOMMITTED): required, since
apcsp builds `reference/surreal-table` with ithell's version requirement.
ithell is green on it. The 3.x findings were re-probed on 4.0.2 and are
unchanged (noted in ITHELL_DECISIONS). The apcsp side (session store PR
rynoV/tower-sessions-surrealdb-store#55, a `[patch]`, two unused imports,
a debug stack overflow on DEFINE TABLE) is tracked in apcsp's memory,
`surrealdb_4_upgrade.md`. The rest of this note is the original reminder.

Todd, 2026-12-05: "Remind me to update to the latest version of
surrealdb's crates. I think they're on 4.0.2." Checked the same day with
`cargo search`: `surrealdb` 4.0.2 and `surrealdb-types` 4.0.2 are the
latest. ithell's workspace asks for `surrealdb-types` "3.2.1" (locked
3.3.5); apcsp asks for `surrealdb` and `surrealdb-types` "3.2.1" (locked
3.2.4 and 3.3.0).

**Why it needs more than a version bump:** a major version, and every
SurrealDB fact ithell's decisions rest on was probed on 3.x
(ITHELL_DECISIONS "What box 2 found" 1, and J's finding 5): that `Value`
is a `SurrealValue` with identity conversions, that the SDK's `content()`
takes `D: SurrealValue`, and what `SerdeWrapper` does to a nested
datetime. Re-probe those after the bump.

**How to apply:** raise it with Todd at the start of the next ithell or
apcsp session, until done. Natural moment: ithell's ITHELL_PLAN box 3
(dependencies), and apcsp at the same time, since apcsp builds
`reference/surreal-table` inside its own workspace with its own versions.
The bump also touches `reference/surreal-table` (its goldens name
surrealdb-types items; re-record with `TRYBUILD=overwrite` and READ the
diff) and the `reqwest`-feature note in the root Cargo.toml.
