use std::fmt::Debug;

use facet::Facet;
use surrealdb_types::Value;

use super::QueryError;
use crate::Storage;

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
    pub fn take<T: Facet<'static>>(&mut self, index: usize) -> Result<T, QueryError> {
        let value = self
            .inner
            .take::<Value>(index)
            .map_err(|error| self.storage.refused(error, None))?;
        Ok(self.storage.from_value(value)?)
    }

    pub fn num_statements(&self) -> usize {
        self.inner.num_statements()
    }
}
