use std::fmt::Debug;
use std::marker::PhantomData;
use std::pin::Pin;

use facet::Facet;

use super::connection::sealed::Sealed;
use super::{Connection, QueryError, Response};
use crate::Storage;
use crate::WriteError;
use crate::storage::path::Path;
use crate::storage::problem::{Problem, What};

/// A query being built by [`Storage::query`]: its values bound with
/// [`bind`](Self::bind) and [`bind_table`](Self::bind_table), and sent by
/// `.await`, which gives a [`Response`].
///
/// A value the walk refuses is not an error at once: the first refusal is
/// kept, and `.await` gives it back as [`QueryError::Write`] without
/// sending anything, so the binds chain without a `?` each. A statement
/// the database refuses is [`QueryError::Refused`] here, or from
/// [`Response::take`], whichever SurrealDB reports it in.
///
/// Its `Debug` shows only the kept refusal, never a bound value, which may
/// hold what must not be logged.
#[must_use = "a query does nothing until it is `.await`ed"]
pub struct Query<'a, C: Connection> {
    pub(super) storage: &'a Storage,
    pub(super) inner: surrealdb::method::Query<'a, <C as Sealed>::Engine>, // from db.query(Token(()), sql)
    pub(super) error: Option<WriteError>, // the first bind the walk refused
    pub(super) _connection: PhantomData<&'a C>, // C appears only inside Engine
}

impl<C: Connection> Debug for Query<'_, C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Query")
            .field("error", &self.error)
            .finish_non_exhaustive()
    }
}

impl<C: Connection> Query<'_, C> {
    /// Binds `$<name>` to `value`, written by the walk as
    /// [`Storage::to_value`] writes it: a `Ref` as a record id, a model as
    /// its object, a type with a conversion through it.
    ///
    /// ```text
    /// STORAGE
    ///     .query(&db, "UPDATE $id SET name = $name")
    ///     .bind("id", &question_id)
    ///     .bind("name", &new_name)
    /// ```
    ///
    /// If the walk refuses `value` (a `Ref` with no key, say), the first
    /// refusal is kept, and `.await` gives it back as [`QueryError::Write`]
    /// without sending anything.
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
            let storage = self.storage;
            let inner = self
                .inner
                .await
                .map_err(|error| storage.refused(error, None))?;
            Ok(Response { storage, inner })
        })
    }
}
