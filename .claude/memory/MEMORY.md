Memory for the `ithell` repo, created 2026-12-05. The how-Todd-works notes were copied from cet's memory (which copied them from formoxus's); formoxus's `.claude/memory/` (in `../formoxus`) holds wider design reasoning some of these link to.

**Index rule: one line per entry, under ~200 chars. Detail goes in the topic file, never here.**

## Start here / how Todd works
- [**START HERE: next session**](next_session.md) — 2026-12-10: `#[facet(default)]` read (has_default, cet K), defaults SETTLED at home (cet L); BA pushed; 2026-12-10 NIGHT HANDOFF at top: part 1 done, BD/BE decided, 2026-12-11: `query` DONE (BF, boxes 13-14), next box 7, WIP pushed non-compiling
- [SurrealDB 4.0.2: DONE](surrealdb_4_upgrade.md) — ithell committed 39eca77, apcsp 2026-12-05; findings unchanged; apcsp leftovers (session-store patch) in apcsp memory
- [User role](user_role.md) — Todd writes core library code; I write tests, plans, memory, investigate; he edits the same files concurrently — re-read first
- [Todd owns the runtime](feedback_todd_owns_the_runtime.md) — plans give what, why, traps; no finished code unless he asks; tests ahead: NO implementation; docs + dev-facing messages are MINE
- [Show scope before writing code](feedback_show_scope_before_writing_code.md) — RECURRING: a "yeah" is not approval to write code; say what would change, then wait
- [Reply format](feedback_numbered_not_bulleted.md) — replies: NUMBERS for him to act on, LETTERS to respond to, no bullets
- [Plan task-list format](feedback_plan_task_list_format.md) — plans render in VS Code preview: `- [ ] **N.** …` + blank line before lists
- [Decisions and plan in two files](feedback_decisions_and_plan_in_two_files.md) — FOO_DECISIONS.md (why) + FOO_PLAN.md (flat boxes), open side by side; never nest boxes
- [Plans spell out the why](feedback_plans_spell_out_the_why.md) — steps Todd implements get full plain sentences, not telegraphic shorthand
- [Straight double quotes](feedback_straight_quotes.md) — emitted text quotes values with straight double quotes, never curly or single
- [Dev vs user](dev_vs_user_vocabulary.md) — "dev" builds an app, "user" uses that app; correct Todd when he slips
- [No PR per change](no_pr_per_change.md) — commit/push only when told; memory rides along mid-work, but at END of a session commit+push it by default; `just hooks` once per clone
- [Hard to misuse, then docs](feedback_hard_to_misuse.md) — a wrong use that compiles: reshape the API so it takes effort; docs are the fallback
- [One function, not two](feedback_one_function_not_two.md) — extend an existing function over adding a near-duplicate
- [Raise parked gaps when built on](feedback_raise_parked_gaps_when_built_on.md) — new code on a path a known-limitation comment warns about: say so
- [Radical refactors on a branch](feedback_radical_refactors_on_a_branch.md) — big refactor on a branch: one breaking change beats many green steps

## Design
- [Storage separate from models](storage_separate_from_models.md) — Todd 2026-11-23: models derive only Facet, storage declared apart; orphan rule => one facet walk; the name; Magritte prior art
- [Models stay plain](models_stay_plain.md) — no ithell::/formoxus:: attrs on models; vocab crates (cet, cet-storage) OK; impls written in the LAYER crate OK (2026-12-08)
- [Model constraints split](model_constraints_split.md) — CET_PLAN K-Q split; REVISED 2026-12-07: unique/unique_together/readonly/computed move to cet-storage
- [Dev-defined constraints](dev_defined_constraints.md) — IDEA Todd 2026-12-05 (in cet): devs define their own constraint keys; ithell's reader design should leave room (plan F)
- [Random ids](feedback_random_ids.md) — every record keeps a random, meaningless id; uniqueness goes in a UNIQUE index, never a semantic/array key

## SurrealDB gotchas (from apcsp)
- [Array record ids](array_record_ids.md) — `table:[question:x, 3]` ids work, but `parse_simple(to_sql())` does NOT round-trip them
- [Schema findings on 4.0.2](surrealdb_schema_findings.md) — maps need FLEXIBLE, REFERENCE only on records, sized ints read back sized, is_email≠HTML (kept, more correct), engine stack, relation tables (in/out auto-defined)
- [`{..}` walks return only the deepest level](surreal_recursive_walk_deepest_level.md) — use `{..+collect}` + a filter for leaves

## Gotchas
- [Toolchain pin & goldens](toolchain_pin_and_goldens.md) — 1.100.1 + rust-src pinned, bumped with cet/formoxus/apcsp; a golden flips on another stable OR missing rust-src
- [rust-version floor](rust_version_floor.md) — 1.100 in cet+ithell (smallvec rc.1 via facet-reflect), no msrv job until the pin passes it; resolver 2 ignores rust-version
- [Mutation restore keeps the mutant](mutation_restore_mtime.md) — restoring a file by moving a backup back leaves an old mtime; touch it
- [Scratch copies need their own target](scratch_copies_need_their_own_target.md) — a copy sharing the repo's `target` reads stale builds as fresh
- [facet 0.50 compatibility](facet_050_compatibility.md) — stay on 0.46.5 until 0.50 is stable; rc.7 changes `Attr` fields to methods
