//! SurrealDB storage for plain [`facet`](https://facet.rs) models.
//!
//! A model derives `Facet` and nothing storage-specific. What is true of its
//! data wherever it lives (a field is unique, read-only, at least 1) is
//! written on the model through [`cet`](https://github.com/toddobryan/cet).
//! What only the database needs (a column's SurrealDB type, an index, what
//! happens to a reference when its target is deleted) is declared here,
//! beside the model, never on it.
//!
//! A table is declared with [`TableSpec`], which gives a [`Table`]. The
//! tables, and a conversion for each type ithell cannot convert itself, are
//! gathered by [`StorageSpec`] into a [`Storage`], which turns a model into
//! the `Value` SurrealDB stores ([`Storage::to_value`]) and back
//! ([`Storage::from_value`]) by walking its facet shape, with no code
//! generated per model, and writes the SurrealQL that defines every table
//! ([`Storage::schema`]).
//!
//! That is all that is built so far; `table!` and queries come next. At the repo root, `ITHELL_DECISIONS.md` has the design and
//! `ITHELL_PLAN.md` the work. It replaces apcsp-dioxus's `surreal-table`,
//! whose code is in `reference/` until then.

mod storage;
mod table;

pub use storage::{ReadError, Storage, StorageSpec, WriteError};
pub use table::{OnDelete, Table, TableSpec};
