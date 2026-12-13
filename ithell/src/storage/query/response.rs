use std::fmt::Debug;

use facet::Facet;
use surrealdb_types::Value;

use super::QueryError;
use crate::Storage;

/// What a [`Query`](super::Query) gave back once sent: each statement's
/// result, read with [`take`](Self::take) by its index.
///
/// Its `Debug` shows only how many statements there are, never a result.
pub struct Response<'a> {
    pub(super) storage: &'a Storage,
    pub(super) inner: surrealdb::IndexedResults,
}

impl Debug for Response<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Response")
            .field("statements", &self.inner.num_statements())
            .finish_non_exhaustive()
    }
}

impl Response<'_> {
    /// Statement `index`'s result (counted from 0), read into a `T` by the
    /// walk, as [`Storage::from_value`](crate::Storage::from_value) reads it.
    ///
    /// `T` is whatever the statement gives: a `Vec<M>` for a `SELECT`, an
    /// `Option<M>` for a `SELECT … FROM ONLY … LIMIT 1`, and a `Vec` of the
    /// field's type for a `SELECT VALUE` of one field (`Vec<Ref<M>>` for
    /// `SELECT VALUE id`).
    ///
    /// # Errors
    ///
    /// - [`QueryError::Refused`] if the database refused this statement, as
    ///   for [`Storage::create`](crate::Storage::create).
    /// - [`QueryError::Read`] if its result cannot be read into a `T`; the
    ///   message names the field.
    /// - [`QueryError::Database`] if the statement failed otherwise.
    pub fn take<T: Facet<'static>>(&mut self, index: usize) -> Result<T, QueryError> {
        let value = self
            .inner
            .take::<Value>(index)
            .map_err(|error| self.storage.refused(error, None))?;
        Ok(self.storage.from_value(value)?)
    }

    /// How many statements' results the response holds, taken or not.
    pub fn num_statements(&self) -> usize {
        self.inner.num_statements()
    }
}
