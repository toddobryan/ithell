//! What a shape is to the walks: one function, [`classify`], that the
//! check, the write and the read all match on, so a type is handled the
//! same three times or refused the same three times (decision B in
//! `STORAGE_DECISIONS.md`).

use std::borrow::Cow;

use cet::{Email, Password};
use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use facet::{Def, Facet, Field, Shape, StructKind, Type, UserType, Variant};
use facet_reflect::{Partial, Peek};
use surrealdb_types::{SurrealValue, Value};

use super::{Conversion, Storage};
use crate::table::ref_target;

pub(crate) type Out = Partial<'static, false>;

/// What a shape is, in decision B's order: the first that fits wins.
pub(crate) enum Kind<'s> {
    Conversion(&'s Conversion),
    Password,
    /// A `cet::Ref<target>`.
    Ref {
        target: &'static Shape,
    },
    Email,
    Leaf(&'static Leaf),
    Option(&'static Shape),
    List(&'static Shape),
    Array(&'static Shape, usize),
    Set(&'static Shape),
    Map {
        key: &'static Shape,
        value: &'static Shape,
    },
    Pointer(&'static Shape),
    /// A struct with one unnamed field, stored as what it holds.
    Newtype(&'static Field),
    /// A struct with named fields, stored as an object.
    Struct(&'static [Field]),
    /// Refused (decision G).
    Tuple,
    /// A struct with two or more unnamed fields. Refused (decision G).
    TupleStruct,
    /// Refused (decision G).
    TupleVariant(&'static Variant),
    /// Every variant holds one `Ref`: stored as the bare record.
    RefEnum(&'static [Variant]),
    Enum(Form, &'static [Variant]),
    /// Refused (decision F): the variant is the first holding data.
    UntaggedWithData(&'static Variant),
    Unsupported,
}

/// How an enum is stored (ithell V).
#[derive(Clone, Copy)]
pub(crate) enum Form {
    /// Only unit variants, and no `tag`: the variant's name.
    Names,
    /// No attribute: `{ Name: payload }`.
    External,
    /// `tag` and `content`: `{ tag: "Name", content: payload }`.
    Adjacent {
        tag: &'static str,
        content: &'static str,
    },
    /// `tag` alone: the payload's fields, plus `tag: "Name"`.
    Internal { tag: &'static str },
}

pub(crate) fn classify<'s>(storage: &'s Storage, shape: &'static Shape) -> Kind<'s> {
    if let Some(conversion) = storage.conversions.get(&shape.id) {
        return Kind::Conversion(conversion);
    }
    if shape.id == Password::SHAPE.id {
        return Kind::Password;
    }
    if let Some(target) = ref_target(shape) {
        return Kind::Ref { target };
    }
    if shape.id == Email::SHAPE.id {
        return Kind::Email;
    }
    if let Some(leaf) = LEAVES.iter().find(|leaf| leaf.shape.id == shape.id) {
        return Kind::Leaf(leaf);
    }
    match shape.def {
        Def::Option(def) => return Kind::Option(def.t),
        Def::List(def) => return Kind::List(def.t()),
        Def::Array(def) => return Kind::Array(def.t, def.n),
        Def::Set(def) => return Kind::Set(def.t),
        Def::Map(def) => {
            return Kind::Map {
                key: def.k,
                value: def.v,
            };
        }
        Def::Pointer(def) => {
            return def.pointee.map_or(Kind::Unsupported, Kind::Pointer);
        }
        _ => {}
    }
    match shape.ty {
        Type::User(UserType::Struct(struct_type)) => match (struct_type.kind, struct_type.fields) {
            (StructKind::Struct, fields) => Kind::Struct(fields),
            (StructKind::TupleStruct, [only]) => Kind::Newtype(only),
            (StructKind::TupleStruct, [_, _, ..]) => Kind::TupleStruct,
            (StructKind::Tuple, _) => Kind::Tuple,
            _ => Kind::Unsupported,
        },
        Type::User(UserType::Enum(enum_type)) => classify_enum(shape, enum_type.variants),
        _ => Kind::Unsupported,
    }
}

fn classify_enum(shape: &'static Shape, variants: &'static [Variant]) -> Kind<'static> {
    if let Some(variant) = variants
        .iter()
        .find(|variant| variant.data.kind != StructKind::Struct && variant.data.fields.len() >= 2)
    {
        return Kind::TupleVariant(variant);
    }
    if !variants.is_empty()
        && variants.iter().all(
            |variant| matches!(variant.data.fields, [only] if ref_target(only.shape()).is_some()),
        )
    {
        return Kind::RefEnum(variants);
    }
    if shape.tag.is_none()
        && variants
            .iter()
            .all(|variant| variant.data.fields.is_empty())
    {
        return Kind::Enum(Form::Names, variants);
    }
    if shape.is_untagged() {
        let variant = variants
            .iter()
            .find(|variant| !variant.data.fields.is_empty())
            .expect("an enum that is not all unit variants has a variant holding data");
        return Kind::UntaggedWithData(variant);
    }
    match (shape.tag, shape.content) {
        (Some(tag), Some(content)) => Kind::Enum(Form::Adjacent { tag, content }, variants),
        // A tag can only go in an object, so a variant holding one unnamed
        // value cannot be internally tagged.
        (Some(tag), None) => {
            if variants.iter().any(|variant| {
                variant.data.kind != StructKind::Struct && !variant.data.fields.is_empty()
            }) {
                Kind::Unsupported
            } else {
                Kind::Enum(Form::Internal { tag }, variants)
            }
        }
        _ => Kind::Enum(Form::External, variants),
    }
}

/// The variant's payload is one unnamed value, stored as what it holds.
pub(crate) fn holds_one_value(variant: &Variant) -> bool {
    variant.data.kind != StructKind::Struct && variant.data.fields.len() == 1
}

/// A type SurrealDB stores as one value, converted by the oracle's own
/// `SurrealValue` impl (decision C).
pub(crate) struct Leaf {
    pub(crate) shape: &'static Shape,
    /// The kind it is read from, as a message names it: "a string".
    pub(crate) kind: &'static str,
    /// Its type in a schema: `string`. Every integer is `int` (decision AC).
    pub(crate) surreal: &'static str,
    /// Whether a value is of that kind.
    pub(crate) accepts: fn(&Value) -> bool,
    pub(crate) write: for<'m> fn(Peek<'m, 'static>) -> Value,
    /// The oracle's `from_value`, set into the `Partial`, or the oracle's
    /// error if it refused a value of the right kind.
    pub(crate) read: fn(Value, Out) -> Result<Out, LeafError>,
}

pub(crate) enum LeafError {
    /// The oracle refused it: for a number, one that does not fit.
    Refused,
    /// facet-reflect refused to set it.
    Bug(String),
}

fn write_leaf<X: Facet<'static> + SurrealValue + Clone>(peek: Peek<'_, 'static>) -> Value {
    peek.get::<X>()
        .expect("a leaf's shape is the type it reads")
        .clone()
        .into_value()
}

fn read_leaf<X: Facet<'static> + SurrealValue>(value: Value, out: Out) -> Result<Out, LeafError> {
    let x = X::from_value(value).map_err(|_| LeafError::Refused)?;
    out.set(x)
        .map_err(|error| LeafError::Bug(error.to_string()))
}

fn is_bool(value: &Value) -> bool {
    matches!(value, Value::Bool(_))
}

fn is_number(value: &Value) -> bool {
    matches!(value, Value::Number(_))
}

fn is_string(value: &Value) -> bool {
    matches!(value, Value::String(_))
}

fn is_datetime(value: &Value) -> bool {
    matches!(value, Value::Datetime(_))
}

fn is_date(value: &Value) -> bool {
    matches!(value, Value::Date(_))
}

fn is_time(value: &Value) -> bool {
    matches!(value, Value::Time(_))
}

fn is_timestamp(value: &Value) -> bool {
    matches!(value, Value::Timestamp(_))
}

macro_rules! leaves {
    ($($ty:ty => $kind:literal, $accepts:ident, $surreal:literal;)*) => {
        static LEAVES: &[Leaf] = &[$(
            Leaf {
                shape: <$ty as Facet<'static>>::SHAPE,
                kind: $kind,
                surreal: $surreal,
                accepts: $accepts,
                write: write_leaf::<$ty>,
                read: read_leaf::<$ty>,
            },
        )*];
    };
}

leaves! {
    bool => "a bool", is_bool, "bool";
    i8 => "a number", is_number, "int";
    i16 => "a number", is_number, "int";
    i32 => "a number", is_number, "int";
    i64 => "a number", is_number, "int";
    isize => "a number", is_number, "int";
    u8 => "a number", is_number, "int";
    u16 => "a number", is_number, "int";
    u32 => "a number", is_number, "int";
    u64 => "a number", is_number, "int";
    usize => "a number", is_number, "int";
    f32 => "a number", is_number, "float";
    f64 => "a number", is_number, "float";
    String => "a string", is_string, "string";
    Cow<'static, str> => "a string", is_string, "string";
    DateTime<Utc> => "a datetime", is_datetime, "datetime";
    NaiveDate => "a date", is_date, "date";
    NaiveTime => "a time", is_time, "time";
    NaiveDateTime => "a timestamp", is_timestamp, "timestamp";
}

/// A `Value`'s kind, as a message names it: "a string", "an object".
pub(crate) fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::None => "none",
        Value::Null => "null",
        Value::Bool(_) => "a bool",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Bytes(_) => "bytes",
        Value::Duration(_) => "a duration",
        Value::Datetime(_) => "a datetime",
        Value::Uuid(_) => "a uuid",
        Value::Geometry(_) => "a geometry",
        Value::Table(_) => "a table",
        Value::RecordId(_) => "a record",
        Value::File(_) => "a file",
        Value::Range(_) => "a range",
        Value::Regex(_) => "a regex",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
        Value::Set(_) => "a set",
        Value::Date(_) => "a date",
        Value::Time(_) => "a time",
        Value::Timestamp(_) => "a timestamp",
        Value::Interval(_) => "an interval",
    }
}
