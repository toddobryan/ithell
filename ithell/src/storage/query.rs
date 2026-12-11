mod connection;
use std::marker::PhantomData;

use cet::Ref;
pub use connection::Connection;

mod error;
pub use error::QueryError;
use facet::Facet;
use surrealdb_types::Value;

use crate::Storage;
use crate::storage::query::connection::sealed::{Sealed, Token};
use crate::WriteError;

impl Storage {
    /// The record `id` refers to, read into a `T`, or `None` if there is
    /// no such record.
    ///
    /// `db` is a [`Surreal`](surrealdb::Surreal), or a transaction begun on
    /// one (see [`Connection`]).
    ///
    /// # Errors
    ///
    /// - [`QueryError::Write`] if `id` has no key, or `T` has no table in
    ///   this `Storage`.
    /// - [`QueryError::Read`] if the record cannot be read into a `T`; the
    ///   message names the field.
    /// - [`QueryError::Database`] if SurrealDB could not run the query.
    pub async fn get<T: Facet<'static>>(
        &self,
        db: &impl Connection,
        id: &Ref<T>,
    ) -> Result<Option<T>, QueryError> {
        let mut response = db
            .query(Token(()), "SELECT * FROM ONLY $id")
            .bind(("id", self.to_value(id)?))
            .await?;
        let value = response.take::<Value>(0)?;
        match value {
            Value::None => Ok(None),
            _ => Ok(Some(self.from_value::<T>(value)?)),
        }
    }

    /// The records `ids` refer to, each read into a `T`, in the order of
    /// `ids`.
    ///
    /// As SurrealDB's own `SELECT * FROM $ids` does, an id with no record
    /// is skipped, and an id given twice is read twice
    /// (`ITHELL_DECISIONS.md` BB 3). No ids is an empty `Vec`, without
    /// asking the database. `db` is as for [`get`](Self::get).
    ///
    /// # Errors
    ///
    /// - [`QueryError::Write`] if any id has no key, or `T` has no table
    ///   in this `Storage`.
    /// - [`QueryError::Read`] if any record cannot be read into a `T`; the
    ///   message names the field.
    /// - [`QueryError::Database`] if SurrealDB could not run the query.
    pub async fn get_many<T: Facet<'static>>(
        &self,
        db: &impl Connection,
        ids: &[Ref<T>],
    ) -> Result<Vec<T>, QueryError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids = ids
            .iter()
            .map(|id| self.to_value(id))
            .collect::<Result<Vec<Value>, _>>()?;
        let mut response = db
            .query(Token(()), "SELECT * FROM $ids")
            .bind(("ids", Value::Array(ids.into())))
            .await?;
        let values = response.take::<Vec<Value>>(0)?;
        let models = values
            .into_iter()
            .map(|value| self.from_value::<T>(value))
            .collect::<Result<Vec<T>, _>>()?;
        Ok(models)
    }

    /// Any SurrealQL through Ithell: each bound value written by the walk,
    /// each statement's result read by it.
    pub fn query<'a, C: Connection>(&'a self, db: &'a C, sql: impl Into<Cow<'a, str>>) -> Query<'a, C> {
        Query {
            storage: self,
            inner: db.query(Token(()), sql),
            error: None,
            _connection: PhantomData,
        }
    }
}

pub struct Query<'a, C: Connection> {
    storage: &'a Storage,
    inner: surrealdb::method::Query<'a, <C as Sealed>::Engine>,  // from db.query(Token(()), sql)
    error: Option<WriteError>,          // the first bind the walk refused
    _connection: PhantomData<&'a C>,    // C appears only inside Engine
}

impl<'a, C: Connection> Query<'a, C> {
    pub fn bind<T: Facet<'static>>(self, name: &str, value: &T) -> Self {
        
        let new_inner: R = self.inner.bind((name, self.storage.to_value(value))) {
        
        };


    }
}

impl<'a, C: Connection> IntoFuture for Query<'a, C> {
    type Output = Result<Response<'a>, QueryError>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send + 'a>>;
}

pub struct Response<'a> {
    storage: &'a Storage,
    inner: surrealdb::IndexedResults,
}

impl Response<'_> {
    pub fn take<T: Facet<'static>>(&mut self, index: usize) -> Result<T, QueryError>;
    pub fn num_statements(&self) -> usize;
}
