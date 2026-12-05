---
name: surreal-recursive-walk-deepest-level
description: "SurrealDB `$x.{..}(<~edge)` returns only the DEEPEST level of a recursive walk, not every leaf — a shallow leaf beside deeper branches is silently dropped. Use `{..+collect}` and filter (e.g. `array::len(<~source) = 0` for true leaves). Found 2026-10-24 via the Unknown source"
metadata:
  type: project
---

**`.{..}(<~source)` is not "all leaves".** It returns the nodes at the walk's
final depth. With uneven trees, a leaf that ends earlier is dropped with no
error. Both `sources_for_course` and `questions_for_course`
(`crates/storage/src/stores/question.rs`) used it, which was invisible while
every seeded source tree had uniform depth. The 2026-10-24 `unknown_source`
event (a one-level `Unknown` root beside three-level chapters) exposed it:
Unknown wasn't listed, and its questions wouldn't have been either.

**Fix pattern:** `FROM $course.{..+collect}(<~source) WHERE record::tb(id) =
'source' AND array::len(<~source) = 0` for leaves; drop the `array::len`
filter for "everything in the tree". `+collect` includes the start record, so
filter it out by table.

**How to apply:** any time a query walks a hierarchy with `{..}`, ask whether
the depths can differ; if so, use `+collect` plus a filter, and test with an
uneven tree. A sibling of the CLAUDE.md "Array-from-traversal gotcha".
Related: [[question-editor-plan]].
