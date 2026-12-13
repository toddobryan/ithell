use thiserror::Error;

use crate::storage::query::Refusal;
use crate::{ReadError, WriteError};

/// Why a query through a [`Storage`](crate::Storage) failed.
///
/// `Database`'s, `Write`'s and `Read`'s message is the inner error's,
/// unchanged, and `?` turns any of those three inner errors into one
/// (`ITHELL_DECISIONS.md` BB 4). `Refused`'s and `NotFound`'s messages are
/// Ithell's own (BD 5, BL 2).
#[derive(Debug, Error)]
pub enum QueryError {
    /// SurrealDB could not run the query: for example, no namespace or
    /// database was chosen, or the connection failed.
    #[error(transparent)]
    Database(#[from] surrealdb::Error),
    /// A value the query was given could not be written for SurrealDB, as
    /// [`Storage::to_value`](crate::Storage::to_value) would refuse it: for
    /// example, a `Ref` with no key, or a `Ref` to a model with no table in
    /// this `Storage`.
    #[error(transparent)]
    Write(#[from] WriteError),
    /// A record SurrealDB returned could not be read into the model, as
    /// [`Storage::from_value`](crate::Storage::from_value) would refuse it:
    /// for example, a stored value of the wrong type. The message names the
    /// field, as in `` `Course.name`: expected a string, found a number ``.
    #[error(transparent)]
    Read(#[from] ReadError),
    /// The database refused what a user's input asked for: a value that
    /// fails an assertion or is already taken, an id that exists, and so on
    /// (see [`Refusal`]). Its message is Ithell's own, naming the model and
    /// field, as in ``Another `User` (`user:ada`) already has this value in
    /// field `User.username` ``; SurrealDB's error is kept as its
    /// [`source()`](std::error::Error::source), so a chain prints both.
    #[error("{refusal}")]
    Refused {
        /// What was refused, for a form to show.
        refusal: Box<Refusal>,
        /// SurrealDB's error, unchanged.
        source: surrealdb::Error,
    },
    /// The record a call was to change does not exist, as when
    /// [`Storage::update`](crate::Storage::update) is given a model whose
    /// record was deleted (`ITHELL_DECISIONS.md` BL 2). Its message names
    /// the model and the id, as in `` `Question` `question:abc` does not
    /// exist ``. Nothing was written.
    #[error("`{model_name}` `{id}` does not exist")]
    NotFound {
        /// The Rust model's name, as `Question`.
        model_name: String,
        /// The record's id, as SurrealQL writes it: `question:abc`.
        id: String,
    },
}
