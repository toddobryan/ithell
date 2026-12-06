---
name: next-session
description: "HANDOFF. 2026-12-05 (2nd session): all decided; ITHELL_PLAN.md renamed ITHELL_DECISIONS.md, NEW ITHELL_PLAN.md = 12 flat boxes (1-2 cet: Ref<T>, repr macro; 3-9 ithell; 10-11 apcsp; 12 delete reference/). Now in cet: its REF_AND_REPR plan. Uncommitted: the split + J text"
metadata:
  type: project
---

**SurrealDB 4.0.2 upgrade IN PROGRESS** ([[surrealdb-4-upgrade]]): ithell's
`surrealdb-types` bump is uncommitted and must be committed WITH apcsp's.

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
