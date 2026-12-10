use thiserror::Error;

use crate::{ReadError, WriteError};

/// Why a query through a [`Storage`](crate::Storage) failed.
///
/// Its message is the inner error's, unchanged, and `?` turns any of the
/// three inner errors into one (`ITHELL_DECISIONS.md` BB 4).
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
}
