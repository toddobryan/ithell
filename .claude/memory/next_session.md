---
name: next-session
description: "HANDOFF. 2026-12-05 (2nd session): A-L + box 3 answered (id Ref<Self>, String key, relation!) except J: cet attribute macro vs agreement test; box 2 DONE; cet path dep; apcsp uses ../ithell/reference by path; COMMITTED both repos. Next: J, then box 4 (Ref<T> in cet first)"
metadata:
  type: project
---

## ▶ 2026-12-05, second session: decisions taken, probes done

Todd answered A-L in chat; they are written into ITHELL_PLAN's
"Decisions" with his reasons. In short: A builder + `table!` sugar (as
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
agree. Todd picks. Then box 4: build boxes, `Ref<T>` in cet first.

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
