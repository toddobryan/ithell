---
name: feedback-random-ids
description: "Todd's rule (2026-10-28): every record keeps a random id that means nothing; no semantic/compound keys like table:[question:x, 3] even when they'd work. Uniqueness goes in a UNIQUE index instead"
metadata:
  type: feedback
---

Every record gets a random id that carries no meaning. Don't propose
semantic or array-keyed ids (e.g. `question_version:[question:x, 3]`) even
where they'd give uniqueness or range scans for free; put the constraint in a
UNIQUE index (`unique_together(...)` on the SurrealTable derive) instead.

**Why:** meaningless ids make it easier to evolve the design later.

**How to apply:** for "one row per (a, b)" constraints, reach for
`unique_together`; treat a unique-index violation as the race signal and
retry. The array-id probe is in [[array-record-ids]], kept for reference only.
