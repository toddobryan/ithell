//! [`Connection`]: what Ithell's queries are sent through
//! (`ITHELL_DECISIONS.md` BB 2 and BC).

use surrealdb::method::Transaction as SurrTransaction;
use surrealdb::{Connection as SurrConn, Surreal};

/// A connection Ithell's queries can be sent through: a [`Surreal`], or a
/// transaction, so several calls are kept or lost together. Take it as
/// `&impl Connection`.
///
/// For a transaction, use [`Storage::in_transaction`](crate::Storage::in_transaction):
/// it begins one, hands its `work` Ithell's own [`Transaction`], and
/// commits or cancels it, so nothing is left uncommitted by mistake
/// (`ITHELL_DECISIONS.md` BK). A transaction begun with SurrealDB's own
/// `Surreal::begin` is a `Connection` too.
///
/// It has no methods of its own: pass it to [`Storage`](crate::Storage)'s
/// calls. Sealed: Ithell implements it for those three types only (a
/// `Surreal`, SurrealDB's transaction, and Ithell's), so it may change how
/// it sends a query without breaking anyone.
pub trait Connection: sealed::Sealed {}

/// The transaction [`Storage::in_transaction`](crate::Storage::in_transaction)
/// gives its `work`: every call made with it runs inside the transaction.
///
/// It is a [`Connection`] and nothing more: pass it to `Storage`'s calls,
/// or to any function that takes `&impl Connection`. It cannot be
/// committed or cancelled, since `in_transaction` does that when `work`
/// returns. `in_transaction` on it joins the same transaction rather than
/// beginning another, as SurrealDB cannot nest them, so a function that
/// makes its own transaction can also be called inside someone else's.
///
/// It borrows the SurrealDB transaction it stands for, whether
/// `in_transaction` began it or joined one begun elsewhere.
#[derive(Debug)]
pub struct Transaction<'a, C: SurrConn> {
    pub(super) surreal_transaction: &'a SurrTransaction<C>,
}

impl<C: SurrConn> Connection for Surreal<C> {}
impl<C: SurrConn> Connection for SurrTransaction<C> {}
impl<C: SurrConn> Connection for Transaction<'_, C> {}

/// The half of [`Connection`] only Ithell can use.
///
/// Code outside Ithell cannot name anything in here. A method of a trait
/// it cannot name is still callable through a bound, though (`db.query(…)`
/// on a `db: &impl Connection`), so `query` also takes a `Token`, which
/// only Ithell can make.
pub(super) mod sealed {
    use std::borrow::Cow;

    use surrealdb::method::{Query, Transaction as SurrTransaction};
    use surrealdb::{Connection as SurrConn, Surreal};

    use super::Transaction;
    use crate::QueryError;

    /// Proof that the caller is Ithell: its one field is private to
    /// `storage::query`, so only the code there can write `Token(())`.
    #[derive(Debug)]
    pub struct Token(pub(in crate::storage::query) ());

    #[allow(async_fn_in_trait)]
    pub trait Sealed {
        /// The SDK's engine: the `C` in `Surreal<C>`.
        type Engine: SurrConn;

        /// The SDK's own `query`, which [`Surreal`] and [`Transaction`]
        /// both have, with this signature (SDK 4.0.2). A query on a
        /// transaction runs inside it.
        fn query<'a>(
            &'a self,
            token: Token,
            sql: impl Into<Cow<'a, str>>,
        ) -> Query<'a, Self::Engine>;

        /// Runs `work` in a transaction, for
        /// [`Storage::in_transaction`](crate::Storage::in_transaction)
        /// (`ITHELL_DECISIONS.md` BK). On a [`Surreal`], it begins one,
        /// commits it if `work` returns `Ok` and cancels it if `work`
        /// returns `Err`. On a transaction, SurrealDB's or Ithell's, it
        /// joins: `work` runs inside it, and nothing is committed or
        /// cancelled, which is left to whoever began it.
        ///
        /// It takes a `Token`, as `query` does, so that only Ithell can call
        /// it: from outside, the way in is `Storage::in_transaction`.
        async fn in_transaction<T, E: From<QueryError>>(
            &self,
            token: Token,
            work: impl AsyncFnOnce(&Transaction<'_, Self::Engine>) -> Result<T, E>,
        ) -> Result<T, E>;
    }

    // One impl per kind of connection. Each `query` forwards to the SDK's
    // own: `Surreal::query` names the type's own (inherent) method, which
    // Rust always picks over a trait's, so it never calls itself. Only the
    // `Surreal`'s `in_transaction` begins, commits and cancels; the two
    // transactions' join theirs (BK 2).

    impl<C: SurrConn> Sealed for Surreal<C> {
        type Engine = C;

        fn query<'a>(&'a self, _: Token, sql: impl Into<Cow<'a, str>>) -> Query<'a, C> {
            Surreal::query(self, sql)
        }

        async fn in_transaction<T, E: From<QueryError>>(
            &self,
            _: Token,
            work: impl AsyncFnOnce(&Transaction<'_, Self::Engine>) -> Result<T, E>,
        ) -> Result<T, E> {
            let tx: SurrTransaction<C> = self.clone().begin().await.map_err(QueryError::from)?;
            let result = work(&Transaction {
                surreal_transaction: &tx,
            })
            .await;
            match result {
                Ok(_) => {
                    tx.commit().await.map_err(QueryError::from)?;
                }
                Err(_) => {
                    // return the results error, even if the cancel fails, so ignore the
                    // cancel's result
                    let _ = tx.cancel().await;
                }
            }
            result
        }
    }

    impl<C: SurrConn> Sealed for SurrTransaction<C> {
        type Engine = C;

        fn query<'a>(&'a self, _: Token, sql: impl Into<Cow<'a, str>>) -> Query<'a, C> {
            SurrTransaction::query(self, sql)
        }

        async fn in_transaction<T, E: From<QueryError>>(
            &self,
            _: Token,
            work: impl AsyncFnOnce(&Transaction<'_, Self::Engine>) -> Result<T, E>,
        ) -> Result<T, E> {
            work(&Transaction {
                surreal_transaction: self,
            })
            .await
        }
    }

    impl<C: SurrConn> Sealed for Transaction<'_, C> {
        type Engine = C;

        fn query<'b>(&'b self, _: Token, sql: impl Into<Cow<'b, str>>) -> Query<'b, C> {
            SurrTransaction::query(self.surreal_transaction, sql)
        }

        async fn in_transaction<T, E: From<QueryError>>(
            &self,
            _: Token,
            work: impl AsyncFnOnce(&Transaction<'_, Self::Engine>) -> Result<T, E>,
        ) -> Result<T, E> {
            work(self).await
        }
    }
}
