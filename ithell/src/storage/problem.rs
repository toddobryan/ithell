//! What can go wrong between a model and a `Value`, with the message a dev
//! reads. Every message is listed in `STORAGE_DECISIONS.md`'s "Every
//! message", and pinned by `tests/storage.rs` and `tests/storage_spec.rs`.

use std::error::Error;
use std::fmt;

use facet::Shape;

use super::path::Path;

/// One problem, at one place. The check's problems are the `.build()`
/// panic after "`` `StorageSpec`: ``", and a `WriteError` or `ReadError`
/// for a type `.build()` never checked; the walks' are the rest.
#[derive(Debug)]
pub(crate) struct Problem {
    path: Path,
    what: What,
}

#[derive(Debug)]
pub(crate) enum What {
    // ----- Found by the check (no colon after the path, except one)
    /// `within`: the type whose conversion stores it, if any.
    CannotConvert {
        ty: &'static Shape,
        within: Option<&'static Shape>,
    },
    /// A type with a conversion inside the type `outer`'s conversion stores.
    NestedConversion {
        ty: &'static Shape,
        outer: &'static Shape,
    },
    Password,
    NoTable {
        target: &'static Shape,
    },
    MapKey {
        key: &'static Shape,
    },
    /// The one check problem with a colon: it is about the enum's variants.
    RefsShareTable {
        enum_shape: &'static Shape,
        first: &'static str,
        second: &'static str,
        target: &'static Shape,
    },
    Flatten {
        field: &'static str,
    },
    Skip {
        attr: &'static str,
    },
    Tuple {
        ty: &'static Shape,
    },
    TupleStruct {
        ty: &'static Shape,
    },
    TupleVariant {
        variant: &'static str,
        count: usize,
    },
    UntaggedWithData {
        ty: &'static Shape,
        variant: &'static str,
    },

    // ----- Found writing
    NoKey {
        ty: &'static Shape,
    },
    /// `Query::bind_table` of a model with no table; the path is the model.
    NoTableToBind,
    /// `Storage::relate` of a model whose table is not an edge; the path is
    /// the model.
    NotRelation,

    // ----- Found reading
    WrongKind {
        expected: &'static str,
        found: &'static str,
    },
    DoesNotFit {
        number: String,
        ty: &'static Shape,
    },
    Missing,
    UnknownField {
        holder: &'static Shape,
        key: String,
    },
    WrongLength {
        expected: usize,
        found: usize,
    },
    WrongTable {
        table: String,
        record: String,
    },
    KeyNotText {
        record: String,
    },
    NotInTables {
        tables: Vec<String>,
        record: String,
    },
    UnknownVariant {
        text: String,
        enum_shape: &'static Shape,
        variants: Vec<&'static str>,
    },
    NoTag {
        tag: &'static str,
        enum_shape: &'static Shape,
    },
    NotEmail {
        text: String,
    },
    /// A registered conversion's own message.
    Conversion(String),
    /// facet-reflect refused a step the walk thought was sound: a bug in
    /// Ithell, not a mistake of the dev's, but said rather than panicked on,
    /// since it may happen while serving a request.
    Bug(String),
}

impl Problem {
    pub(crate) fn new(path: &Path, what: What) -> Self {
        Self {
            path: path.clone(),
            what,
        }
    }
}

impl fmt::Display for Problem {
    #[expect(clippy::too_many_lines, reason = "one arm per message, each short")]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = &self.path;
        match &self.what {
            What::CannotConvert { ty, within: None } => write!(
                f,
                "`{path}` has type `{ty}`, which ithell cannot convert; register a conversion \
                 for it with `with_conversion::<{ty}, …>(…)`"
            ),
            What::CannotConvert {
                ty,
                within: Some(outer),
            } => write!(
                f,
                "`{path}` has type `{ty}`, which ithell cannot convert, inside what `{outer}`'s \
                 conversion stores; {STORES_ITSELF}"
            ),
            What::NestedConversion { ty, outer } => write!(
                f,
                "`{path}` has type `{ty}`, which has a conversion of its own, inside what \
                 `{outer}`'s conversion stores; {STORES_ITSELF}"
            ),
            What::Password => write!(
                f,
                "`{path}` has type `Password`, which is never stored; store a hash of it in a \
                 `String` field, in a table of its own"
            ),
            What::NoTable { target } => write!(
                f,
                "`{path}` refers to `{target}`, which has no table; add one with `with_table(…)`"
            ),
            What::MapKey { key } => write!(
                f,
                "`{path}` is a map with keys of type `{key}`, but a SurrealDB object's keys are \
                 strings"
            ),
            What::RefsShareTable {
                enum_shape,
                first,
                second,
                target,
            } => write!(
                f,
                "`{path}`: `{enum_shape}`'s variants `{first}` and `{second}` both refer to \
                 `{target}`, so a record cannot say which it is"
            ),
            What::Flatten { field } => write!(
                f,
                "`{path}` is `#[facet(flatten)]`, which ithell does not handle yet; without it, \
                 `{field}` is stored as an object of its own"
            ),
            What::Skip { attr } => write!(
                f,
                "`{path}` is `#[facet({attr})]`, which ithell does not handle yet; it stores \
                 every field of a model"
            ),
            What::Tuple { ty } => write!(
                f,
                "`{path}` has type `{ty}`, a tuple, which ithell does not store; use a struct \
                 with named fields instead"
            ),
            What::TupleStruct { ty } => write!(
                f,
                "`{path}` has type `{ty}`, a struct with unnamed fields, which ithell does not \
                 store; name its fields instead"
            ),
            What::TupleVariant { variant, count } => write!(
                f,
                "`{path}` holds {count} unnamed values, which ithell does not store; name them \
                 instead, as `{variant} {{ … }}`"
            ),
            What::UntaggedWithData { ty, variant } => write!(
                f,
                "`{path}` has type `{ty}`, which is `#[facet(untagged)]` and has a variant \
                 holding data, `{variant}`, so ithell could not tell its variants apart when \
                 reading; use `#[facet(tag = \"…\")]` instead"
            ),
            What::NoKey { ty } => write!(
                f,
                "`{path}`: a `{ty}` with no key; only a model's own id may have none, before it \
                 is saved"
            ),
            What::NoTableToBind => write!(
                f,
                "`{path}` has no table to bind; add one with `with_table(…)`"
            ),
            What::NotRelation => write!(
                f,
                "`{path}`'s table is not a relation, so it cannot be related; create it with \
                 `create`, or declare it with `relations!`"
            ),
            What::WrongKind { expected, found } => {
                write!(f, "`{path}`: expected {expected}, found {found}")
            }
            What::DoesNotFit { number, ty } => {
                write!(f, "`{path}`: {number} does not fit in a `{ty}`")
            }
            What::Missing => write!(
                f,
                "`{path}`: missing, and only an `Option` field or one with a \
                 `#[facet(default)]` may be"
            ),
            What::UnknownField { holder, key } => {
                write!(f, "`{path}`: `{holder}` has no field `{key}`")
            }
            What::WrongLength { expected, found } => {
                write!(f, "`{path}`: expected {expected} items, found {found}")
            }
            What::WrongTable { table, record } => {
                write!(
                    f,
                    "`{path}`: expected a record in `{table}`, found `{record}`"
                )
            }
            What::KeyNotText { record } => write!(
                f,
                "`{path}`: expected a record with a string key, found `{record}`"
            ),
            What::NotInTables { tables, record } => {
                let tables: Vec<String> = tables.iter().map(|table| format!("`{table}`")).collect();
                write!(
                    f,
                    "`{path}`: expected a record in {}, found `{record}`",
                    in_a_sentence(&tables, "or")
                )
            }
            What::UnknownVariant {
                text,
                enum_shape,
                variants,
            } => {
                let variants: Vec<String> = variants
                    .iter()
                    .map(|variant| format!("`{variant}`"))
                    .collect();
                write!(
                    f,
                    "`{path}`: {text} is not a variant of `{enum_shape}`; its variants are {}",
                    in_a_sentence(&variants, "and")
                )
            }
            What::NoTag { tag, enum_shape } => write!(
                f,
                "`{path}`: no `{tag}`, which says which variant of `{enum_shape}` it is"
            ),
            What::NotEmail { text } => write!(f, "`{path}`: {text} is not an email address"),
            What::Conversion(message) => write!(f, "`{path}`: {message}"),
            What::Bug(message) => write!(
                f,
                "`{path}`: {message} (a bug in ithell, not in your code; please report it)"
            ),
        }
    }
}

/// The end of a message about a conversion's type.
const STORES_ITSELF: &str = "a conversion must store a type ithell converts itself";

/// `a`, `a and b`, `a, b and c`, with `word` for "and" or "or".
pub(crate) fn in_a_sentence(items: &[String], word: &str) -> String {
    match items.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} {word} {last}", rest.join(", ")),
        _ => items.concat(),
    }
}

/// Why [`Storage::to_value`](super::Storage::to_value) could not write a
/// value, and where in it.
#[derive(Debug)]
pub struct WriteError(pub(crate) Problem);

/// Why [`Storage::from_value`](super::Storage::from_value) could not read a
/// value, and where in it.
#[derive(Debug)]
pub struct ReadError(pub(crate) Problem);

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Error for WriteError {}

impl Error for ReadError {}

/// Turns facet-reflect's refusal of a step the walk thought was sound into
/// a [`What::Bug`] at `path`.
pub(crate) trait OrBug<T> {
    fn or_bug(self, path: &Path) -> Result<T, Problem>;
}

impl<T, E: fmt::Display> OrBug<T> for Result<T, E> {
    fn or_bug(self, path: &Path) -> Result<T, Problem> {
        self.map_err(|error| Problem::new(path, What::Bug(error.to_string())))
    }
}
