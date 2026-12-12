mod connection;
use std::borrow::Cow;
use std::fmt::Debug;
use std::marker::PhantomData;
use std::pin::Pin;

use cet::Ref;
pub use connection::Connection;

mod error;
pub use error::QueryError;
use facet::Facet;
use surrealdb_types::Value;

use super::path::Path;
use super::problem::{Problem, What};
use crate::Storage;
use crate::WriteError;
use crate::storage::query::connection::sealed::{Sealed, Token};
use crate::table::TableEntry;

impl Storage {
    /// Saves a new record of `T` in `T`'s table, and gives it back as the
    /// database stored it.
    ///
    /// A new model's id has no key ([`Ref::default()`]), and the database
    /// makes one; a key given is kept. The `cet_storage::computed` fields
    /// are not sent, since the database sets them, and the model given back
    /// has the values it set (`ITHELL_DECISIONS.md` H). `db` is as for
    /// [`get`](Self::get), so several creates can share a transaction.
    ///
    /// # Errors
    ///
    /// - [`QueryError::Write`] if `T` has no table in this `Storage`, or
    ///   holds a `Ref` with no key anywhere but its own id.
    /// - `QueryError::Refused` if the database refuses what was sent: a
    ///   taken id, a `UNIQUE` value someone else has, or an assertion it
    ///   fails (`QUERY_PLAN.md` box 9).
    /// - [`QueryError::Read`] if what the database stored cannot be read
    ///   back into a `T`.
    /// - [`QueryError::Database`] if SurrealDB could not run the query.
    pub async fn create<T: Facet<'static>>(
        &self,
        db: &impl Connection,
        model: &T,
    ) -> Result<T, QueryError> {
        let sql = "CREATE ONLY type::table($table) CONTENT $content";
        let path = Path::new(T::SHAPE);
        let entry: &TableEntry = self.table_entry::<T>()?;

        let mut content = self.to_value(model)?;
        Self::remove_computed_fields(&path, entry, &mut content)?;

        let mut response = db
            .query(Token(()), sql)
            .bind(("table", entry.name.clone()))
            .bind(("content", content))
            .await?;
        let value = response.take::<Value>(0)?;
        Ok(self.from_value::<T>(value)?)
    }

    /// Saves a new edge of `T`, an edge table's model, and gives it back as
    /// the database stored it.
    ///
    /// The edge goes from the record in `T`'s field stored as `in` to the
    /// one in its field stored as `out` (apcsp renames its ends to those
    /// names). Its id, and its `cet_storage::computed` fields, are as for
    /// [`create`](Self::create), which an edge table refuses. `db` is as
    /// for [`get`](Self::get).
    ///
    /// # Errors
    ///
    /// - [`QueryError::Write`] if `T` has no table in this `Storage`, or its
    ///   table is not a relation, or `T` holds a `Ref` with no key anywhere
    ///   but its own id.
    /// - `QueryError::Refused` if the database refuses what was sent: for
    ///   an `ENFORCED` edge, an end that is not a record that exists; or as
    ///   for `create` (`QUERY_PLAN.md` box 9).
    /// - [`QueryError::Read`] if what the database stored cannot be read
    ///   back into a `T`.
    /// - [`QueryError::Database`] if SurrealDB could not run the query.
    pub async fn relate<T: Facet<'static>>(
        &self,
        db: &impl Connection,
        model: &T,
    ) -> Result<T, QueryError> {
        let path = Path::new(T::SHAPE);
        let entry: &TableEntry = self.table_entry::<T>()?;
        if entry.relation.is_none() {
            return Err(WriteError(Problem::new(&path, What::NotRelation)).into());
        }

        let sql = "INSERT RELATION INTO $table $content";

        let mut content = self.to_value(model)?;
        Self::remove_computed_fields(&path, entry, &mut content)?;

        let mut response = db
            .query(Token(()), sql)
            .bind(("table", entry.name.clone()))
            .bind(("content", content))
            .await?;
        // `INSERT` gives an array, even of one, and has no `ONLY`.
        let value = response
            .take::<Vec<Value>>(0)?
            .into_iter()
            .next()
            .ok_or_else(|| {
                WriteError(Problem::new(
                    &path,
                    What::Bug("`INSERT RELATION` of one edge gave back none".to_string()),
                ))
            })?;
        Ok(self.from_value::<T>(value)?)
    }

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
    pub fn query<'a, C: Connection>(
        &'a self,
        db: &'a C,
        sql: impl Into<Cow<'a, str>>,
    ) -> Query<'a, C> {
        Query {
            storage: self,
            inner: db.query(Token(()), sql),
            error: None,
            _connection: PhantomData,
        }
    }

    fn remove_computed_fields(
        path: &Path,
        table_entry: &TableEntry,
        value: &mut Value,
    ) -> Result<(), QueryError> {
        let Value::Object(object) = value else {
            return Err(WriteError(Problem::new(
                path,
                // Not the value itself: it may hold what must not be
                // logged, a password hash say.
                What::Bug(
                    "a table's model was written as something other than an object".to_string(),
                ),
            ))
            .into());
        };

        for field in &table_entry.fields {
            if field.storage.computed {
                object.remove(field.field.effective_name());
            }
        }
        Ok(())
    }

    fn table_entry<T: Facet<'static>>(&self) -> Result<&TableEntry, QueryError> {
        // One lookup gives both the table's name and its fields.
        self.tables
            .get(&T::SHAPE.id)
            .ok_or_else(|| {
                WriteError(Problem::new(
                    &Path::new(T::SHAPE),
                    What::NoTable { target: T::SHAPE },
                ))
            })
            .map_err(Into::into)
    }
}

pub struct Query<'a, C: Connection> {
    storage: &'a Storage,
    inner: surrealdb::method::Query<'a, <C as Sealed>::Engine>, // from db.query(Token(()), sql)
    error: Option<WriteError>,                                  // the first bind the walk refused
    _connection: PhantomData<&'a C>,                            // C appears only inside Engine
}

impl<C: Connection> Debug for Query<'_, C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Query")
            .field("error", &self.error)
            .finish_non_exhaustive()
    }
}

impl<C: Connection> Query<'_, C> {
    pub fn bind<T: Facet<'static>>(mut self, name: &str, value: &T) -> Self {
        match self.storage.to_value(value) {
            Ok(v) => {
                self.inner = self.inner.bind((name, v));
            }
            Err(e) => {
                self.error.get_or_insert(e);
            }
        }
        self
    }

    /// Binds `$<name>` to `<name>`, the name of `M`'s table, so the
    /// SurrealQL can read it as `type::table($<name>)` (decision BH):
    ///
    /// ```text
    /// STORAGE
    ///     .query(&db, "SELECT VALUE out FROM type::table($has_role) WHERE in = $user")
    ///     .bind_table::<HasRole>()
    ///     .bind("user", &user_id)
    /// ```
    ///
    /// A table given a name of its own (`with_name`) is bound under that
    /// name. Never write a bare `FROM $<name>`: SurrealDB reads the string
    /// as a value, not a table, and finds nothing, without an error.
    ///
    /// If `M` has no table in the `Storage`, the bind is refused as
    /// [`bind`](Self::bind)'s are: the first refusal is kept, and `.await`
    /// gives it back as [`QueryError::Write`] without sending anything.
    pub fn bind_table<M: Facet<'static>>(mut self) -> Self {
        // Copied out, so the name borrows from the `Storage`, not `self`,
        // and `self` can still be moved into `bind`.
        let storage = self.storage;
        let path = Path::new(M::SHAPE);
        if let Ok(name) = storage.table_name(M::SHAPE, &path) {
            self.bind(name, &name.to_string())
        } else {
            self.error
                .get_or_insert(WriteError(Problem::new(&path, What::NoTableToBind)));
            self
        }
    }
}

impl<'a, C: Connection> IntoFuture for Query<'a, C> {
    type Output = Result<Response<'a>, QueryError>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send + 'a>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            if let Some(error) = self.error {
                return Err(error.into());
            }
            let inner = self.inner.await?;
            Ok(Response {
                storage: self.storage,
                inner,
            })
        })
    }
}

pub struct Response<'a> {
    storage: &'a Storage,
    inner: surrealdb::IndexedResults,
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
        Ok(self.storage.from_value(self.inner.take::<Value>(index)?)?)
    }

    pub fn num_statements(&self) -> usize {
        self.inner.num_statements()
    }
}
