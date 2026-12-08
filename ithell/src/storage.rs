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
    pub fn new() -> Self {
        Self {
            tables: Vec::new(),
            conversions: HashMap::new(),
        }
    }

    pub fn with_table<M>(mut self, table: Table<M>) -> Self {
        self.tables.push(table.entry);
        self
    }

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
