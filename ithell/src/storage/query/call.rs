use std::borrow::Cow;
use std::marker::PhantomData;

use cet::Ref;
use facet::Facet;
use surrealdb_types::{ToSql, Value};

use super::connection::sealed::Token;
use super::refused::SentEdge;
use super::{Connection, Query, QueryError};
use crate::WriteError;
use crate::storage::path::Path;
use crate::storage::problem::{Problem, What};
use crate::storage::query::connection::sealed::Sealed;
use crate::table::TableEntry;
use crate::{Storage, Transaction};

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
    /// - [`QueryError::Refused`] if the database refuses what was sent: a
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
            .await
            .map_err(|error| self.refused(error, None))?;
        let value = response
            .take::<Value>(0)
            .map_err(|error| self.refused(error, None))?;
        Ok(self.from_value::<T>(value)?)
    }

    /// Replaces the record `model`'s id names with `model`, and gives it
    /// back as the database stored it.
    ///
    /// Every field is sent but the `cet_storage::computed` ones, which the
    /// database sets: one that is also `readonly`, as a `created_at`, keeps
    /// the value it was given when the record was made, and any other, as
    /// a `last_modified`, is computed again (`ITHELL_DECISIONS.md` BL 1).
    /// The model given back has the values it set. A `readonly` field that
    /// is not `computed` is sent, so an unchanged value passes and a
    /// changed one is refused. `db` is as for [`get`](Self::get).
    ///
    /// The usual way to change a record is to [`get`](Self::get) it, change
    /// its fields, and `update` it:
    ///
    /// ```text
    /// let mut question = STORAGE.get(&db, &id).await?.ok_or(...)?;
    /// question.text = new_text;
    /// let question = STORAGE.update(&db, &question).await?;
    /// ```
    ///
    /// An edge's ends never move: on an edge, `update` changes only its own
    /// fields, and SurrealDB keeps the ends it had, whatever `in` and `out`
    /// hold, without an error (BL 4). To move an edge,
    /// [`delete`](Self::delete) it and [`relate`](Self::relate) a new one.
    ///
    /// # Errors
    ///
    /// - [`QueryError::Write`] if `T` has no table in this `Storage`, if
    ///   `model`'s id has no key (it was never saved), or if `model` holds a
    ///   `Ref` with no key anywhere else.
    /// - [`QueryError::NotFound`] if there is no record with `model`'s id;
    ///   nothing is written, and none is made (BL 2).
    /// - [`QueryError::Refused`] if the database refuses what was sent: a
    ///   changed `readonly` field, a `UNIQUE` value another record has, or
    ///   an assertion it fails.
    /// - [`QueryError::Read`] if what the database stored cannot be read
    ///   back into a `T`.
    /// - [`QueryError::Database`] if SurrealDB could not run the query.
    pub async fn update<T: Facet<'static>>(
        &self,
        db: &impl Connection,
        model: &T,
    ) -> Result<T, QueryError> {
        let sql = "UPDATE ONLY $id CONTENT $content";
        let path = Path::new(T::SHAPE);
        let table_entry: &TableEntry = self.table_entry::<T>()?;

        let mut content = self.to_value(model)?;
        Self::remove_computed_fields(&path, table_entry, &mut content)?;

        let id = match &content {
            Value::Object(object) => object.get("id").cloned(),
            _ => None,
        }
        .ok_or_else(|| {
            WriteError(Problem::new(
                &path,
                What::NoKey {
                    ty: <Ref<T>>::SHAPE,
                },
            ))
        })?;

        let mut response = db
            .query(Token(()), sql)
            .bind(("id", id.clone()))
            .bind(("content", content))
            .await
            .map_err(|error| self.refused(error, None))?;
        let value = response
            .take::<Value>(0)
            .map_err(|error| self.refused(error, None))?;
        if matches!(value, Value::None) {
            return Err(QueryError::NotFound {
                model_name: table_entry.model.to_string(),
                id: id.to_sql(),
            });
        }

        Ok(self.from_value::<T>(value)?)
    }

    /// Deletes the record `id` refers to, and gives it back as it was, or
    /// `None` if there was no such record.
    ///
    /// A missing record is not an error: what was asked, that the record
    /// be gone, is true (`ITHELL_DECISIONS.md` BL 3). Deleting a record
    /// deletes the edges to and from it, as SurrealDB always does. `db` is
    /// as for [`get`](Self::get).
    ///
    /// The record is read into a `T` after it is deleted, so one that no
    /// longer reads (its stored values do not fit `T`) is a
    /// [`QueryError::Read`] although it is gone. Inside
    /// [`in_transaction`](Self::in_transaction), that error cancels the
    /// transaction, which undoes the delete.
    ///
    /// # Errors
    ///
    /// - [`QueryError::Write`] if `id` has no key, or `T` has no table in
    ///   this `Storage`.
    /// - [`QueryError::Refused`] if a reference whose deletion rule is
    ///   [`OnDelete::Reject`](crate::OnDelete::Reject) still points at the
    ///   record; nothing is deleted.
    /// - [`QueryError::Read`] if the deleted record cannot be read into a
    ///   `T`; the record is deleted all the same.
    /// - [`QueryError::Database`] if SurrealDB could not run the query.
    pub async fn delete<T: Facet<'static>>(
        &self,
        db: &impl Connection,
        id: &Ref<T>,
    ) -> Result<Option<T>, QueryError> {
        let sql = "DELETE ONLY $id RETURN BEFORE";

        let mut response = db
            .query(Token(()), sql)
            .bind(("id", self.to_value(id)?))
            .await
            .map_err(|error| self.refused(error, None))?;
        let value = response
            .take::<Option<Value>>(0)
            .map_err(|error| self.refused(error, None))?;
        Ok(value.map(|v| self.from_value::<T>(v)).transpose()?)
    }

    /// Runs `work` in a transaction, so its writes are kept or lost together
    /// (`ITHELL_DECISIONS.md` BK).
    ///
    /// ```text
    /// let user = STORAGE
    ///     .in_transaction(&db, async |tx| {
    ///         let user = STORAGE.create(tx, &user).await?;
    ///         STORAGE.create(tx, &credentials_for(&user)).await?;
    ///         Ok::<_, anyhow::Error>(user)
    ///     })
    ///     .await?;
    /// ```
    ///
    /// On a [`Surreal`](surrealdb::Surreal), it begins a transaction and
    /// hands `work` a [`Transaction`] to make its calls with. If `work`
    /// returns `Ok`, the transaction is committed and `work`'s value given
    /// back; if `Err`, it is cancelled and `work`'s error given back,
    /// unchanged. A panic in `work` drops the transaction, which SurrealDB
    /// rolls back. Nothing is ever left uncommitted by mistake, since the
    /// caller never holds the transaction itself.
    ///
    /// On a transaction (a [`Transaction`], or one begun with SurrealDB's
    /// own `begin`), it **joins**: `work` runs inside it, and nothing is
    /// committed or cancelled, on `Ok` or `Err`, since SurrealDB cannot
    /// nest transactions. Whoever began it decides. So a function that
    /// makes its own transaction can also be called inside someone else's.
    /// Joined, an `Err` undoes nothing by itself: it must reach whoever
    /// began the transaction, and if an outer `work` catches it and returns
    /// `Ok`, the outer commit keeps the inner writes.
    ///
    /// `work`'s error type is the caller's, `E`, so `work` can use `?` on
    /// any of Ithell's calls (anything with a `From<QueryError>` will do,
    /// `anyhow::Error` included).
    ///
    /// # Errors
    ///
    /// - `work`'s own error, unchanged, which also cancels the transaction
    ///   if this call began it. If that cancel fails, `work`'s error is
    ///   still the one given back, and the dropped transaction is rolled
    ///   back anyway.
    /// - [`QueryError::Database`], as an `E`, if SurrealDB could not begin
    ///   or commit the transaction: a commit can fail when another
    ///   transaction wrote the same records first.
    pub async fn in_transaction<T, E: From<QueryError>, C: Connection>(
        &self,
        db: &C,
        work: impl AsyncFnOnce(&Transaction<'_, <C as Sealed>::Engine>) -> Result<T, E>,
    ) -> Result<T, E> {
        db.in_transaction(Token(()), work).await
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
    /// - [`QueryError::Refused`] if the database refuses what was sent: for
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
        // Kept to tell which end is missing, if one is (BD 4).
        let edge = SentEdge::new(entry, &content);

        let mut response = db
            .query(Token(()), sql)
            .bind(("table", entry.name.clone()))
            .bind(("content", content))
            .await
            .map_err(|error| self.refused(error, Some(&edge)))?;
        // `INSERT` gives an array, even of one, and has no `ONLY`.
        let value = response
            .take::<Vec<Value>>(0)
            .map_err(|error| self.refused(error, Some(&edge)))?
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
    /// each statement's result read by it (`ITHELL_DECISIONS.md` BF).
    ///
    /// For what the other calls do not cover: a `WHERE`, a graph walk, a
    /// `SET` of one field. Values are bound with [`Query::bind`], a table's
    /// name with [`Query::bind_table`], and `.await` sends the query; each
    /// statement's result is then read with [`Response::take`](super::Response::take):
    ///
    /// ```text
    /// let user: Option<User> = STORAGE
    ///     .query(&db, "SELECT * FROM ONLY type::table($user) WHERE username = $username LIMIT 1")
    ///     .bind_table::<User>()
    ///     .bind("username", &username)
    ///     .await?
    ///     .take(0)?;
    /// ```
    ///
    /// Write the values as `$names` and bind them, never into the text, so
    /// that the walk writes them as the model's other calls do, and a
    /// user's input can never change the query. `db` is as for
    /// [`get`](Self::get).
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
