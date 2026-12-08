use std::{
    collections::{HashMap, HashSet},
    fmt::Debug,
};

use facet::{ConstTypeId, Facet, Shape};
use facet_reflect::{Partial, Peek};
use surrealdb_types::Value;

use crate::{Table, table::TableEntry};

mod check;
mod kind;
mod path;
mod problem;
mod read;
mod write;

use check::check;
use path::Path;
use problem::{OrBug, Problem};
pub use problem::{ReadError, WriteError};

/// Every table, and every conversion for a type the walk cannot convert,
/// being gathered into a [`Storage`].
///
/// ```
/// use cet::Ref;
/// use facet::Facet;
/// use ithell::{StorageSpec, TableSpec};
/// use surrealdb_types::{RecordId, Value};
///
/// #[derive(Facet, Debug, PartialEq)]
/// struct Source {
///     id: Ref<Source>,
///     name: String,
/// }
///
/// #[derive(Facet, Debug, PartialEq)]
/// struct Question {
///     id: Ref<Question>,
///     source: Ref<Source>,
///     number: u32,
/// }
///
/// let storage = StorageSpec::new()
///     .with_table(TableSpec::<Source>::new().build())
///     .with_table(TableSpec::<Question>::new().build())
///     .build();
///
/// // A new question has no key yet, so its `id` is left out for the
/// // database to make; a `Ref` to another model is stored as its record.
/// let question = Question {
///     id: Ref::default(),
///     source: Ref::new("s1"),
///     number: 3,
/// };
/// let Value::Object(object) = storage.to_value(&question)? else {
///     unreachable!("a struct is written as an object");
/// };
/// assert!(!object.contains_key("id"));
/// assert_eq!(
///     object.get("source"),
///     Some(&Value::RecordId(RecordId::new("source", "s1"))),
/// );
///
/// // Saved, it has one, and reads back as it was written.
/// let saved = Question { id: Ref::new("q1"), ..question };
/// let value = storage.to_value(&saved)?;
/// assert_eq!(storage.from_value::<Question>(value)?, saved);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// A type the walk does not convert itself, such as an enum stored as a
/// code, is given a [`with_conversion`](Self::with_conversion).
#[derive(Debug)]
pub struct StorageSpec {
    tables: Vec<TableEntry>,
    conversions: HashMap<ConstTypeId, Conversion>,
}

impl Default for StorageSpec {
    fn default() -> Self {
        Self::new()
    }
}

impl StorageSpec {
    /// No tables and no conversions yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            tables: Vec::new(),
            conversions: HashMap::new(),
        }
    }

    /// Store `M` in `table`, which [`TableSpec`](crate::TableSpec) built.
    /// A `Ref<M>` anywhere in a model needs `M`'s table to be given.
    #[must_use]
    pub fn with_table<M>(mut self, table: Table<M>) -> Self {
        self.tables.push(table.entry);
        self
    }

    /// Store every `T` by these two functions instead of the walk: `write`
    /// gives the `Value` stored, and `read` gives the `T` back, or a message
    /// saying why it cannot, which a [`ReadError`] reports after the path.
    ///
    /// It wins over the walk, so it can store a type the walk would refuse,
    /// or store one differently from how the walk would.
    ///
    /// # Panics
    ///
    /// If `T` already has a conversion.
    #[must_use]
    #[track_caller]
    pub fn with_conversion<T: Facet<'static>>(
        mut self,
        write: fn(&T) -> Value,
        read: fn(Value) -> Result<T, String>,
    ) -> Self {
        let shape = T::SHAPE;
        assert!(
            !self.conversions.contains_key(&shape.id),
            "`with_conversion::<{shape}>(…)` is written twice"
        );
        self.conversions.insert(
            shape.id,
            Conversion {
                shape,
                write: Box::new(move |peek| write(peek.get::<T>().expect("the type should match"))),
                read: Box::new(move |value, partial| {
                    let t = read(value)?;
                    Ok(partial
                        .set(t)
                        .expect("the conversion's type is the shape being read"))
                }),
            },
        );
        self
    }

    /// The finished [`Storage`], once every table's model, and everything
    /// inside it, is checked: each type is one the walk can store, or has a
    /// conversion, and each `Ref`'s model has a table.
    ///
    /// # Panics
    ///
    /// On the first problem found, with its path (`Question.source`), if a
    /// model holds something ithell cannot store; or if two tables share a
    /// name, or one model is given two tables.
    #[must_use]
    #[track_caller]
    pub fn build(self) -> Storage {
        // Decision U: two tables with one name, or one model given two.
        let mut names: HashMap<&str, &'static Shape> = HashMap::new();
        let mut models: HashSet<ConstTypeId> = HashSet::new();
        for t in &self.tables {
            assert!(
                models.insert(t.model.id),
                "`StorageSpec`: `{}`'s table is given twice",
                t.model
            );
            if let Some(other) = names.insert(t.name.as_str(), t.model) {
                panic!(
                    "`StorageSpec`: `{other}` and `{}` both have the table `{}`",
                    t.model, t.name
                );
            }
        }
        // In the order given, so the first problem reported is the same
        // every run.
        let order: Vec<&'static Shape> = self.tables.iter().map(|t| t.model).collect();
        let mut storage = Storage {
            tables: self.tables.into_iter().map(|t| (t.model.id, t)).collect(),
            conversions: self.conversions,
            checked: HashSet::new(),
        };
        // Decision E: check every table's model down, and keep what was
        // checked so the walks need not check it again.
        let mut seen = HashSet::new();
        for model in order {
            if let Err(problem) = check(&storage, model, &mut Path::new(model), &mut seen) {
                panic!("`StorageSpec`: {problem}");
            }
        }
        storage.checked = seen;
        storage
    }
}

/// Every table and conversion, checked, ready to turn a model into the
/// `Value` SurrealDB stores and back again. Built by [`StorageSpec`].
#[derive(Debug)]
pub struct Storage {
    tables: HashMap<ConstTypeId, TableEntry>,
    conversions: HashMap<ConstTypeId, Conversion>,
    checked: HashSet<ConstTypeId>,
}

impl Storage {
    /// `t` as a SurrealDB `Value`, ready to hand to the SDK's `content`.
    ///
    /// # Errors
    ///
    /// A [`WriteError`], with the path to the problem, if `t` holds a
    /// `Ref` with no key anywhere but a table model's own `id`, or if `T`
    /// is a type [`StorageSpec::build`] never checked and has a problem it
    /// would have refused.
    pub fn to_value<T: Facet<'static>>(&self, t: &T) -> Result<Value, WriteError> {
        let mut path = Path::new(T::SHAPE);
        self.check_unseen(T::SHAPE, &mut path).map_err(WriteError)?;
        self.write(Peek::new(t), &mut path, true)
            .map_err(WriteError)
    }

    /// A `T` read back from a SurrealDB `Value`. Reading is strict: a
    /// missing field that is not an `Option`, or a key `T` does not have
    /// (except at the top of a schemaless table), is refused.
    ///
    /// # Errors
    ///
    /// A [`ReadError`], with the path to the problem, if `value` does not
    /// hold a `T`, or if `T` is a type [`StorageSpec::build`] never checked
    /// and has a problem it would have refused.
    pub fn from_value<T: Facet<'static>>(&self, value: Value) -> Result<T, ReadError> {
        let mut path = Path::new(T::SHAPE);
        self.check_unseen(T::SHAPE, &mut path).map_err(ReadError)?;
        let out = Partial::alloc_owned::<T>()
            .or_bug(&path)
            .map_err(ReadError)?;
        let out = self
            .read(T::SHAPE, value, out, &mut path, true)
            .map_err(ReadError)?;
        out.build()
            .or_bug(&path)
            .and_then(|built| built.materialize::<T>().or_bug(&path))
            .map_err(ReadError)
    }

    /// Run the check on `shape`, unless `.build()` already did (decision E
    /// in `STORAGE_DECISIONS.md`).
    fn check_unseen(&self, shape: &'static Shape, path: &mut Path) -> Result<(), Problem> {
        if self.checked.contains(&shape.id) {
            return Ok(());
        }
        check(self, shape, path, &mut HashSet::new())
    }
}

/// A type's [`with_conversion`](StorageSpec::with_conversion), wrapped to
/// take and give what the walks hold.
pub(crate) struct Conversion {
    shape: &'static Shape,
    write: Box<dyn for<'m> Fn(Peek<'m, 'static>) -> Value + Send + Sync>,
    read: Box<
        dyn Fn(Value, Partial<'static, false>) -> Result<Partial<'static, false>, String>
            + Send
            + Sync,
    >,
}

impl Debug for Conversion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Conversion")
            .field("shape", &self.shape)
            .finish_non_exhaustive()
    }
}
