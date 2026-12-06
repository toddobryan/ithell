//! SurrealDB storage for plain [`facet`](https://facet.rs) models.
//!
//! A model derives `Facet` and nothing storage-specific. What is true of its
//! data wherever it lives (a field is unique, read-only, at least 1) is
//! written on the model through [`cet`](https://github.com/toddobryan/cet).
//! What only the database needs (a column's SurrealDB type, an index, what
//! happens to a reference when its target is deleted) is declared here,
//! beside the model, never on it.
//!
//! Nothing is built yet. At the repo root, `ITHELL_DECISIONS.md` has the
//! design and `ITHELL_PLAN.md` the work. It replaces apcsp-dioxus's
//! `surreal-table`, whose code is in `reference/` until then.
