---
name: next-session
description: "HANDOFF. 2026-12-05: repo CREATED by Claude (Todd asked): ithell/ crate empty, reference/ = surreal-table{,-macros} copied from apcsp db60c9b, just ci green (72), committed + pushed to github.com/toddobryan/ithell (PUBLIC, Todd); ITHELL_PLAN.md DRAFT, A-L open (M decided); Todd reading about Magritte (box 1)"
metadata:
  type: project
---

## ▶ 2026-12-05: the repo exists, public, first commit pushed

Todd (in an apcsp session): "create a new ithell project, but copy
surreal-table and surreal-table-macros into it, so we don't have to flip
back and forth to look at the generation code we already wrote." Then he
went to read about Magritte.

Done by Claude:

1. Workspace modelled on cet's: toolchain 1.100.1 + rust-src, justfile
   (`ci` = fmt clippy test docs; no msrv until `ithell` has deps), CI
   (no msrv job), `.githooks/pre-commit`, licenses, README, CLAUDE.md,
   `clippy.toml` (SurrealDB/SurrealQL as doc idents).
2. `reference/`: both crates copied, `publish = false`, apcsp's `server = []`
   stubs removed, an empty `[lints]` (opting out of the workspace's
   pedantic set). One golden re-recorded:
   `field_type_not_surreal_value.stderr`, because the workspace leaves out
   `surrealdb-types`' `reqwest` feature (noted in Cargo.toml).
3. `ithell/`: an empty lib with its crate doc.
4. Memory: cet's how-Todd-works notes, formoxus's
   `storage_separate_from_models.md`, apcsp's three SurrealDB notes.
5. `ITHELL_PLAN.md`: what and why, six things already decided elsewhere,
   an inventory of surreal-table with apcsp's counts, decisions A-M, and
   boxes 1-7.

Then Todd: "Make it public, then commit and push" (decision M). One
initial commit, pushed to github.com/toddobryan/ithell. Next: box 1 (Todd,
Magritte), box 2 (Claude, three probes), box 3 (Todd, A-L).

Added after the push (uncommitted until Todd's next ithell commit): the
dev-defined-constraints idea (`dev_defined_constraints.md`, and a paragraph
at the end of plan decision F), and this repo's auto-memory store under
~/.claude/projects/, seeded as a mirror of `.claude/memory/` (as cet's is).
