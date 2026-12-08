//! Where in a value a problem is, spelled as formoxus spells a model path
//! (decision Z in `ITHELL_DECISIONS.md`): `Question.sources[1]`,
//! `Collections.dict["k"]`, `Internal.$AcceptWithPenalty.deduction_percent`,
//! and `Deep.items[].big` in a `.build()` panic, which names a type.

use std::borrow::Cow;
use std::fmt;

use facet::Shape;

/// A path from a type down, which the walks extend as they go.
#[derive(Clone, Debug)]
pub(crate) struct Path {
    /// The type the walk started from, shown as facet displays it.
    root: &'static Shape,
    segments: Vec<Segment>,
}

#[derive(Clone, Debug)]
enum Segment {
    /// A field by its Rust name (decision H in `STORAGE_DECISIONS.md`), or
    /// a stored key the model does not have, which has no Rust name.
    Field(Cow<'static, str>),
    /// An item of a list, an array or a set, by its place.
    Index(usize),
    /// A map's entry, by its key.
    Key(String),
    /// Any item or entry, for the check, which names a type, not a value.
    AnyItem,
    /// An enum's variant, by its Rust name.
    Variant(&'static str),
}

impl Path {
    pub(crate) fn new(root: &'static Shape) -> Self {
        Self {
            root,
            segments: Vec::new(),
        }
    }

    /// Run `f` with `segment` on the end of the path, then take it off again.
    fn with<T>(&mut self, segment: Segment, f: impl FnOnce(&mut Self) -> T) -> T {
        self.segments.push(segment);
        let result = f(self);
        self.segments.pop();
        result
    }

    pub(crate) fn field<T>(
        &mut self,
        name: impl Into<Cow<'static, str>>,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        self.with(Segment::Field(name.into()), f)
    }

    pub(crate) fn index<T>(&mut self, index: usize, f: impl FnOnce(&mut Self) -> T) -> T {
        self.with(Segment::Index(index), f)
    }

    pub(crate) fn key<T>(&mut self, key: &str, f: impl FnOnce(&mut Self) -> T) -> T {
        self.with(Segment::Key(key.to_string()), f)
    }

    pub(crate) fn any_item<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.with(Segment::AnyItem, f)
    }

    pub(crate) fn variant<T>(&mut self, name: &'static str, f: impl FnOnce(&mut Self) -> T) -> T {
        self.with(Segment::Variant(name), f)
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.root)?;
        for segment in &self.segments {
            match segment {
                Segment::Field(name) => write!(f, ".{name}")?,
                Segment::Index(index) => write!(f, "[{index}]")?,
                Segment::Key(key) => write!(f, "[{key:?}]")?,
                Segment::AnyItem => write!(f, "[]")?,
                Segment::Variant(name) => write!(f, ".${name}")?,
            }
        }
        Ok(())
    }
}
