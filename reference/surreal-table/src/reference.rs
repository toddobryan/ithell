use std::{marker::PhantomData, str::FromStr};

use serde::{Deserialize, Serialize};
use surrealdb_types::{
    ConversionError, Error, Kind, RecordId, RecordIdKey, SurrealValue, Table, ToSql, Value,
};

use crate::SurrealTable;

/// A typed link to a row in another table: `Ref<User>` is a `RecordId` that
/// remembers *which* table it points at.
///
/// A bare `RecordId` field says only `TYPE record` — the DB will happily store a
/// link to any table in it. `Ref<T>` reports `Kind::Record([T::table()])`, which
/// the DDL generator renders as `TYPE record<user>`, so the database enforces the
/// target table and a wrong link is rejected on write.
///
/// ```ignore
/// struct Question {
///     id: RecordId,
///     source: Ref<Source>,   // DEFINE FIELD source … TYPE record<source>
/// }
/// ```
///
/// The guarantee is one-directional by design: `Ref<T>` promises the link points
/// at `T`'s *table*, not that the row exists. Resolving it is a DB round-trip, so
/// it belongs in a store method, not in a conversion.
#[repr(transparent)]
pub struct Ref<T: SurrealTable> {
    id: RecordId,
    /// `fn() -> T` rather than `T` so `Ref<T>` stays `Send`/`Sync`/`Clone`
    /// no matter what `T` is — the marker is about the *type*, and `Ref` never
    /// owns a `T`.
    _table: PhantomData<fn() -> T>,
}

impl<T: SurrealTable> Ref<T> {
    /// Build a link from just the key — the table comes from `T`, so it can't be
    /// the wrong one.
    pub fn new(key: impl Into<RecordIdKey>) -> Self {
        Self::from_id_unchecked(RecordId::new(T::table(), key))
    }

    /// The underlying record id, for handing to a query binding.
    pub fn id(&self) -> &RecordId {
        &self.id
    }

    pub fn key(&self) -> &RecordIdKey {
        &self.id.key
    }

    /// The table `T` lives in — always `T::table()`.
    pub fn table() -> Table {
        T::table()
    }

    /// Wrap a `RecordId` without checking its table. Private: every public path
    /// in (`new`, `TryFrom`, `from_value`) either supplies the table itself or
    /// validates it, which is the whole point of the type.
    fn from_id_unchecked(id: RecordId) -> Self {
        Self {
            id,
            _table: PhantomData,
        }
    }
}

// --- conversions ------------------------------------------------------------

/// Narrowing an untyped id into a typed one is checked, so it's fallible.
impl<T: SurrealTable> TryFrom<RecordId> for Ref<T> {
    type Error = Error;

    fn try_from(id: RecordId) -> Result<Self, Error> {
        if id.table == T::table() {
            Ok(Self::from_id_unchecked(id))
        } else {
            // expected/actual as Kinds, so the message reads
            // "expected record<source>, got record<question>".
            Err(ConversionError::new(Self::kind_of(), Kind::Record(vec![id.table])).into())
        }
    }
}

/// Widening back to an untyped id always works — it only forgets.
impl<T: SurrealTable> From<Ref<T>> for RecordId {
    fn from(r: Ref<T>) -> RecordId {
        r.id
    }
}

impl<T: SurrealTable> AsRef<RecordId> for Ref<T> {
    fn as_ref(&self) -> &RecordId {
        &self.id
    }
}

// --- the payoff: `TYPE record<t>` -------------------------------------------

impl<T: SurrealTable> SurrealValue for Ref<T> {
    /// The one method that matters here. `RecordId` reports `Kind::Record(vec![])`
    /// ("any table"); naming the table is what upgrades the generated DDL from
    /// `TYPE record` to `TYPE record<user>`.
    fn kind_of() -> Kind {
        Kind::Record(vec![T::table()])
    }

    fn into_value(self) -> Value {
        self.id.into_value()
    }

    fn from_value(value: Value) -> Result<Self, Error> {
        RecordId::from_value(value)?.try_into()
    }
}

// --- serde ------------------------------------------------------------------
//
// `Ref<T>` is transparent over `RecordId` on the wire, so a model carrying one
// serializes exactly as it did with a bare `RecordId`.

impl<T: SurrealTable> Serialize for Ref<T> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.id.serialize(s)
    }
}

impl<'de, T: SurrealTable> Deserialize<'de> for Ref<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let id = RecordId::deserialize(d)?;
        Self::try_from(id).map_err(serde::de::Error::custom)
    }
}

// --- std impls, written out by hand -----------------------------------------
//
// `#[derive(Clone, Debug, …)]` on a generic struct adds a `T: Clone` bound, but
// `Ref<T>` holds no `T` — only a `PhantomData`. Deriving would make `Ref<T>`
// un-cloneable for any non-`Clone` `T` for no reason.

impl<T: SurrealTable> Clone for Ref<T> {
    fn clone(&self) -> Self {
        Self::from_id_unchecked(self.id.clone())
    }
}

impl<T: SurrealTable> std::fmt::Debug for Ref<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Ref({})", self.id.to_sql())
    }
}

impl<T: SurrealTable> std::fmt::Display for Ref<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.id.to_sql())
    }
}

impl<T: SurrealTable> PartialEq for Ref<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl<T: SurrealTable> Eq for Ref<T> {}

impl<T: SurrealTable> std::hash::Hash for Ref<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

impl<T: SurrealTable> FromStr for Ref<T> {
    type Err = Error;

    /// Parses the `table:key` form a `Ref<T>` round-trips through. Deliberately
    /// its own fallible parse rather than `RecordId::parse_simple` — `FromStr`
    /// is the contract a form widget uses on arbitrary typed input, where a
    /// malformed value must become an `Err` (so it renders as a field error),
    /// not a panic that takes down the app.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (table, key) = s.split_once(':').ok_or_else(|| {
            Error::validation(
                format!("\"{s}\" is not a valid record id (expected \"table:key\")"),
                None,
            )
        })?;
        let id = RecordId::new(Table::new(table), RecordIdKey::String(key.to_string()));
        Self::try_from(id)
    }
}
