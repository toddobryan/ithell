//! [`Connection`]: what Ithell's queries are sent through
//! (`ITHELL_DECISIONS.md` BB 2 and BC).

use surrealdb::method::Transaction;
use surrealdb::{Connection as SurrConn, Surreal};

/// A connection Ithell's queries can be sent through: a [`Surreal`], or a
/// [`Transaction`] begun on one, so several calls can succeed or fail
/// together. Take it as `&impl Connection`.
///
/// It has no methods of its own: pass it to [`Storage`](crate::Storage)'s
/// calls. Sealed: Ithell implements it for those two types only, so it may
/// change how it sends a query without breaking anyone.
pub trait Connection: sealed::Sealed {}

impl<C: SurrConn> Connection for Surreal<C> {}
impl<C: SurrConn> Connection for Transaction<C> {}

/// The half of [`Connection`] only Ithell can use.
///
/// Code outside Ithell cannot name anything in here. A method of a trait
/// it cannot name is still callable through a bound, though (`db.query(…)`
/// on a `db: &impl Connection`), so `query` also takes a `Token`, which
/// only Ithell can make.
pub(super) mod sealed {
    use std::borrow::Cow;

    use surrealdb::method::{Query, Transaction};
    use surrealdb::{Connection as SurrConn, Surreal};

    /// Proof that the caller is Ithell: its one field is private to
    /// `storage::query`, so only the code there can write `Token(())`.
    #[derive(Debug)]
    pub struct Token(pub(in crate::storage::query) ());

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
    }

    // Each forwards to the SDK's own `query`. `Surreal::query` names the
    // type's own (inherent) method, which Rust always picks over a trait's,
    // so this never calls itself.

    impl<C: SurrConn> Sealed for Surreal<C> {
        type Engine = C;

        fn query<'a>(&'a self, _: Token, sql: impl Into<Cow<'a, str>>) -> Query<'a, C> {
            Surreal::query(self, sql)
        }
    }

    impl<C: SurrConn> Sealed for Transaction<C> {
        type Engine = C;

        fn query<'a>(&'a self, _: Token, sql: impl Into<Cow<'a, str>>) -> Query<'a, C> {
            Transaction::query(self, sql)
        }
    }
}
