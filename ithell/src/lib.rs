//! SurrealDB storage for plain [`facet`](https://facet.rs) models.
//!
//! A model derives `Facet` and nothing storage-specific. What is true of its
//! data wherever it lives (a field is unique, read-only, at least 1) is
//! written on the model through [`cet`](https://github.com/toddobryan/cet).
//! What only the database needs (a column's SurrealDB type, an index, what
//! happens to a reference when its target is deleted) is declared here,
//! beside the model, never on it.
//!
//! A table is declared with [`table!`], in the storage crate, beside the
//! model rather than on it; [`tables!`] names the crate's set of tables and
//! holds a conversion for each type ithell does not store itself:
//!
//! ```
//! use cet::Ref;
//! use facet::Facet;
//! use ithell::{HasTable, StorageSpec, table, tables};
//!
//! // The models, in a crate of their own: plain, with `cet` keys only.
//! #[derive(Facet, Debug, PartialEq)]
//! struct Source {
//!     id: Ref<Source>,
//!     name: String,
//! }
//!
//! #[derive(Facet, Debug, PartialEq)]
//! struct Question {
//!     id: Ref<Question>,
//!     source: Ref<Source>,
//!     #[facet(cet::min = 1)]
//!     number: u32,
//! }
//!
//! // The storage crate.
//! tables! {
//!     /// The app's tables.
//!     #[derive(Debug)]
//!     pub struct App;
//! }
//! use App as IthellTables;
//!
//! table! { Source }
//! table! {
//!     Question {
//!         source => { on_delete: reject },
//!         number => { index },
//!     }
//! }
//!
//! assert_eq!(Question::table().name(), "question");
//!
//! let storage = StorageSpec::new().with_linked_tables::<App>().build();
//! let schema = storage.schema();
//! assert!(schema.contains(
//!     "DEFINE FIELD source ON TABLE question TYPE record<source> REFERENCE ON DELETE REJECT;"
//! ));
//! assert!(schema.contains(
//!     "DEFINE FIELD number ON TABLE question TYPE int \
//!      ASSERT $value >= 1 AND $value <= 4294967295;"
//! ));
//! ```
//!
//! The [`Storage`] that [`StorageSpec`] builds turns a model into the `Value`
//! SurrealDB stores ([`Storage::to_value`]) and back
//! ([`Storage::from_value`]) by walking its facet shape, with no code
//! generated per model, and writes the SurrealQL that defines every table
//! ([`Storage::schema`]). [`TableSpec`], the builder `table!` expands to, can
//! be called directly, at the cost of finding at startup the mistakes
//! `table!` finds at compile time.
//!
//! Queries come next. At the repo root, `ITHELL_DECISIONS.md` has the
//! design and `ITHELL_PLAN.md` the work. It replaces apcsp-dioxus's
//! `surreal-table`, whose code is in `reference/` until then.

mod linked;
mod storage;
mod table;

#[doc(hidden)]
#[path = "private.rs"]
pub mod __private;

pub use ithell_macros::{table, tables};
pub use linked::{HasTable, Tables};
pub use storage::{ReadError, Storage, StorageSpec, WriteError};
pub use table::{OnDelete, Table, TableSpec};
