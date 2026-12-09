---
name: models-stay-plain
description: "Todd 2026-11-25, REVISED 2026-12-07: no ithell::/formoxus:: (consumer-named) attributes on models; attributes only from vocabulary crates naming no consumer: cet, cet-storage. An impl written in the LAYER crate is fine (2026-12-08)"
metadata:
  type: feedback
---

**Revised 2026-12-07 (Todd, ITHELL_DECISIONS AI):** a model may need
several cet-compatible vocabulary crates, one per kind of fact a dev
declares. `cet` keeps what is true of data anywhere; `cet-storage` holds
what is true only once stored (`unique`, `unique_together`, `readonly`,
`computed`). Todd: readonly/computed matter to a form only because it edits
stored objects. The line is now: no attribute namespace named for one
CONSUMER (`ithell::`, `formoxus::`); a vocabulary several consumers read is
fine, even if it is about one domain (storage).

A model is just the model. What formoxus or a storage layer needs is added IN
that layer (`form!`, the app's type registry, `table!`), never written on the
model, even when it costs no dependency: `#[facet(formoxus::proxy = String)]`
was rejected on 2026-11-25 for this reason alone, after the whole proxy design
had been planned and its tests written (CUSTOM_FIELDS_PLAN box 5, `a8463e0`).

The exception Todd drew the same day: facts about the model that many consumers
care about (min/max on numbers, min_length/max_length/pattern on strings,
constraints on relations) may be declared on the model in a consumer-agnostic
way, e.g. a neutral attribute grammar crate (plan box 10,
[[facet-validate-crate]]). facet's own `#[facet(transparent)]` counts as
consumer-agnostic.

**Why:** the same model feeds forms, storage and the wire; layer-specific
attributes couple it to every layer and are what `form!`/`table!` being
function-like (call-site expansion) exists to avoid ([[storage-separate-from-models]]).

**How to apply:** when a design puts a namespaced attribute or trait impl on a
model type for one consumer's sake, stop and find the layer-side route (registry
keyed by `Shape`, call-site macro, local wrapper type). Ask "would any other
consumer care about this fact?" before proposing it on the model.

**Clarified 2026-12-08 (Todd, ITHELL_DECISIONS AN):** the rule is about
what is written in the MODEL's crate. A trait impl written in the layer's
crate (`impl ithell::HasTable<Apcsp> for Teacher` in apcsp's storage
crate, emitted by `table!`) leaves the model plain and is allowed. I had
cited rule 1 against it, wrongly; Todd asked "why couldn't we impl some
trait on each model". The real limit there is the orphan rule, which a
crate-local marker type as the trait's parameter gets around (RFC 2451).
