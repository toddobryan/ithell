//! A storage crate's set of tables: `storage!` declares it, each `tables!`
//! and `relations!` adds tables to it, and
//! [`StorageSpec::with_linked_tables`] gathers them (decisions AM to AQ, AT
//! and BA).

use std::any::TypeId;

use facet::Facet;

use crate::table::TableEntry;
use crate::{StorageSpec, Table};

/// A storage crate's set of tables and conversions, declared with
/// [`storage!`](macro@crate::storage).
///
/// Each [`tables!`](macro@crate::tables) and
/// [`relations!`](macro@crate::relations) adds its tables to the set its
/// call names (`in Set;`), and
/// [`StorageSpec::with_linked_tables`] gathers a set's tables and
/// conversions into one `Storage`.
pub trait Tables: 'static {
    /// Adds the set's conversions to `spec`. Written by `storage!`.
    #[doc(hidden)]
    fn __with_conversions(spec: StorageSpec) -> StorageSpec;
}

/// A model with a table in the set `S`, which [`tables!`](macro@crate::tables)
/// declares.
///
/// The impl is written in the storage crate, so the model stays plain: the
/// orphan rule allows it because `S` is that crate's own type.
///
/// ```text
/// fn create<T: HasTable<Apcsp>>(…) { … T::table().name() … }
/// Teacher::table().name()   // "teacher"
/// ```
pub trait HasTable<S: Tables>: Facet<'static> + Sized {
    /// The model's table, built the first time it is asked for.
    fn table() -> &'static Table<Self>;

    /// The table's name, owned, to bind in a query (decision BG):
    ///
    /// ```text
    /// STORAGE
    ///     .query(&db, "SELECT * FROM type::table($teaches) WHERE in = $teacher")
    ///     .bind("teaches", &Teaches::table_name())
    /// ```
    ///
    /// Bind it through `type::table(…)`: a bare `FROM $teaches` reads the
    /// string as a value, not a table, and finds nothing, without an error.
    /// A graph traversal (`<-teaches<-`) cannot take a bound name at all.
    fn table_name() -> String {
        Self::table().name().to_string()
    }
}

/// One table's entry in the registry: the set it belongs to, and its
/// table. Written by `tables!`, read by `with_linked_tables`.
#[doc(hidden)]
#[derive(Debug)]
pub struct Registration {
    set: fn() -> TypeId,
    table: fn() -> TableEntry,
}

impl Registration {
    /// `M`'s table in the set `S`.
    pub const fn new<S: Tables, M: HasTable<S>>() -> Self {
        Self {
            set: TypeId::of::<S>,
            table: entry::<S, M>,
        }
    }
}

fn entry<S: Tables, M: HasTable<S>>() -> TableEntry {
    M::table().entry.clone()
}

inventory::collect!(Registration);

impl StorageSpec {
    /// Every table `tables!` and `relations!` declared in the set `S` and
    /// linked into this binary, and every conversion `storage!` gives `S`.
    ///
    /// The tables are added in the order of their names, whatever order the
    /// linker gave, so the first problem [`build`](Self::build) reports is
    /// the same every run.
    ///
    /// Only a crate linked into the binary is seen: the binary must depend
    /// on the storage crate and use something from it, or the linker drops
    /// its tables.
    ///
    /// # Panics
    ///
    /// If a table of `S` panics when it is built, with the mistake in its
    /// declaration.
    #[must_use]
    #[track_caller]
    pub fn with_linked_tables<S: Tables>(mut self) -> Self {
        let set = TypeId::of::<S>();
        let mut tables: Vec<TableEntry> = inventory::iter::<Registration>()
            .filter(|registration| (registration.set)() == set)
            .map(|registration| (registration.table)())
            .collect();
        tables.sort_by(|a, b| a.name.cmp(&b.name));
        self.tables.extend(tables);
        S::__with_conversions(self)
    }
}
