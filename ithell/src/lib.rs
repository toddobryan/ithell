//! SurrealDB storage for plain [`facet`](https://facet.rs) models.
//!
//! A model derives `Facet` and nothing storage-specific. What is true of its
//! data wherever it lives (a field is unique, read-only, at least 1) is
//! written on the model through [`cet`](https://github.com/toddobryan/cet).
//! What only the database needs (a column's SurrealDB type, an index, what
//! happens to a reference when its target is deleted) is declared here,
//! beside the model, never on it.
//!
//! Tables are declared with [`tables!`], in the storage crate, beside the
//! models rather than on them, and edge tables with [`relations!`]; each
//! call names the set its tables are in, which [`storage!`] declares, with a
//! conversion for each type ithell does not store itself:
//!
//! ```
//! use cet::Ref;
//! use facet::Facet;
//! use ithell::{HasTable, StorageSpec, relations, storage, tables};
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
//! /// An edge: a question that came from another, with its ends renamed
//! /// `in` and `out`, as SurrealDB names them.
//! #[derive(Facet, Debug, PartialEq)]
//! struct DerivedFrom {
//!     id: Ref<DerivedFrom>,
//!     #[facet(rename = "in")]
//!     copy: Ref<Question>,
//!     #[facet(rename = "out")]
//!     original: Ref<Question>,
//! }
//!
//! // The storage crate.
//! storage! {
//!     /// The app's tables.
//!     #[derive(Debug)]
//!     pub struct App;
//! }
//!
//! tables! {
//!     in App;
//!     Source,
//!     Question {
//!         source => { on_delete: reject },
//!         number => { index },
//!     },
//! }
//! relations! {
//!     in App;
//!     DerivedFrom {
//!         in: Question,
//!         out: Question,
//!         enforced,
//!     },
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
//! assert!(schema.contains(
//!     "DEFINE TABLE derived_from SCHEMAFULL TYPE RELATION IN question OUT question ENFORCED;"
//! ));
//! ```
//!
//! The [`Storage`] that [`StorageSpec`] builds turns a model into the `Value`
//! SurrealDB stores ([`Storage::to_value`]) and back
//! ([`Storage::from_value`]) by walking its facet shape, with no code
//! generated per model, and writes the SurrealQL that defines every table
//! ([`Storage::schema`]). [`TableSpec`], the builder `tables!` and
//! `relations!` expand to, can be called directly, at the cost of finding at
//! startup the mistakes the macros find at compile time.
//!
//! The queries are methods on the [`Storage`], each taking the connection
//! first: a `Surreal<C>` or a transaction (see [`Connection`]).
//! [`get`](Storage::get), [`get_many`](Storage::get_many),
//! [`create`](Storage::create), [`relate`](Storage::relate),
//! [`update`](Storage::update) and [`delete`](Storage::delete) read and
//! write models by id; [`query`](Storage::query) runs any SurrealQL, its
//! values bound through the walk and its results read back through it; and
//! [`in_transaction`](Storage::in_transaction) keeps several writes or none.
//! What a user's input can cause, such as a taken `unique` value, is
//! [`QueryError::Refused`], with a [`Refusal`] for a form to show. The
//! README has an example of each call.
//!
//! At the repo root, `ITHELL_DECISIONS.md` has the design and
//! `ITHELL_PLAN.md` the work. It replaces apcsp-dioxus's `surreal-table`,
//! whose code is in `reference/` until apcsp has moved.

mod linked;
mod storage;
mod table;

#[doc(hidden)]
#[path = "private.rs"]
pub mod __private;

pub use ithell_macros::{relations, storage, tables};
pub use linked::{HasTable, Tables};
pub use storage::{
    Connection, FieldName, Query, QueryError, ReadError, Refusal, Response, Storage, StorageSpec,
    Transaction, WriteError,
};
pub use table::{OnDelete, Table, TableSpec};

// The README's examples, compiled with the doctests so they cannot drift
// from the API.
#[cfg(doctest)]
#[doc = include_str!("../../README.md")]
struct ReadmeDoctests;
