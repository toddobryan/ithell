---
name: dev-defined-constraints
description: "IDEA, Todd 2026-12-05, not designed: devs should be able to create their own constraint attributes; 'not sure how, probably a good idea'; noted in MODEL_CONSTRAINTS_PLAN's 'Later' section with 4 open questions"
metadata:
  type: project
---

Todd, 2026-12-05 (from an apcsp session): "Add a note to cet that devs
should be able to create their own attributes. Not sure how we'll do that,
but it's probably a good idea."

Not decided or designed. Recorded as `MODEL_CONSTRAINTS_PLAN.md`'s
"Later: constraints a dev defines" section, just before its boxes. That
section has what is known (`check = f` is opaque to readers; decision A's
traits let a dev's TYPE take cet's keys but not add one; facet routes any
`ns::key` to `ns::__attr!`, so a dev namespace likely compiles, not
probed) and four questions: namespace, what a reader does with an unknown
key, how one key serves several readers without cet naming them, and a
compile-time type check.

**How to apply:** when a reader (formoxus, ithell) designs how it applies
cet's constraints, say whether the design leaves room for a dev's own key
([[feedback-raise-parked-gaps-when-built-on]]). Relates to
[[model-constraints-split]].
