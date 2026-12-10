//! A `Value` to a model, by building it in facet's `Partial`.
//!
//! Every `Partial` step takes the `Partial` and gives it back, and a step
//! that fails uses it up, so the walk decides everything it can from the
//! `Value` before it touches the `Partial`. That is why an untagged enum
//! with data is refused (decision F in `STORAGE_DECISIONS.md`): reading
//! one would mean trying a variant and backing out.

use cet::Email;
use facet::{Characteristic, Def, Field, Shape, Type, UserType, Variant};
use surrealdb_types::{Object, RecordIdKey, ToSql, Value};

use super::Storage;
use super::kind::{Form, Kind, LeafError, Out, classify, holds_one_value, kind_of};
use super::path::Path;
use super::problem::{OrBug, Problem, What};
use crate::table::ref_target;

impl Storage {
    /// Read `value`, a `shape`, into `out`. `top` is true only for the
    /// value `from_value` was given, the one place a schemaless table's
    /// object may hold keys its model does not have.
    #[expect(clippy::too_many_lines, reason = "one arm per `Kind`, each short")]
    pub(super) fn read(
        &self,
        shape: &'static Shape,
        value: Value,
        out: Out,
        path: &mut Path,
        top: bool,
    ) -> Result<Out, Problem> {
        match classify(self, shape) {
            Kind::Conversion(conversion) => (conversion.read)(self, value, out, path),
            Kind::Leaf(leaf) => {
                if !(leaf.accepts)(&value) {
                    return Err(wrong_kind(leaf.kind, &value, path));
                }
                let number = match &value {
                    Value::Number(number) => Some(number.to_string()),
                    _ => None,
                };
                (leaf.read)(value, out).map_err(|error| match (error, number) {
                    (LeafError::Refused, Some(number)) => {
                        Problem::new(path, What::DoesNotFit { number, ty: shape })
                    }
                    (LeafError::Refused, None) => Problem::new(
                        path,
                        What::Conversion(format!(
                            "SurrealDB's value does not convert to a `{shape}`"
                        )),
                    ),
                    (LeafError::Bug(message), _) => Problem::new(path, What::Bug(message)),
                })
            }
            Kind::Email => {
                let Value::String(text) = value else {
                    return Err(wrong_kind("a string", &value, path));
                };
                let Ok(email) = Email::new(&text) else {
                    return Err(Problem::new(
                        path,
                        What::NotEmail {
                            text: format!("{text:?}"),
                        },
                    ));
                };
                out.set(email).or_bug(path)
            }
            Kind::Ref { target } => self.read_ref(target, value, out, path),
            Kind::Option(inner) => match value {
                Value::None | Value::Null => out.set_default().or_bug(path),
                value => {
                    let out = out.begin_some().or_bug(path)?;
                    self.read(inner, value, out, path, false)?
                        .end()
                        .or_bug(path)
                }
            },
            Kind::List(item) => {
                let items = array(value, path)?;
                let mut out = out.init_list().or_bug(path)?;
                for (index, value) in items.into_iter().enumerate() {
                    out = out.begin_list_item().or_bug(path)?;
                    out = path.index(index, |path| self.read(item, value, out, path, false))?;
                    out = out.end().or_bug(path)?;
                }
                Ok(out)
            }
            Kind::Array(item, length) => {
                let items = array(value, path)?;
                if items.len() != length {
                    return Err(Problem::new(
                        path,
                        What::WrongLength {
                            expected: length,
                            found: items.len(),
                        },
                    ));
                }
                let mut out = out.init_array().or_bug(path)?;
                for (index, value) in items.into_iter().enumerate() {
                    out = out.begin_nth_field(index).or_bug(path)?;
                    out = path.index(index, |path| self.read(item, value, out, path, false))?;
                    out = out.end().or_bug(path)?;
                }
                Ok(out)
            }
            Kind::Set(item) => {
                let items = array(value, path)?;
                let mut out = out.init_set().or_bug(path)?;
                for (index, value) in items.into_iter().enumerate() {
                    out = out.begin_set_item().or_bug(path)?;
                    out = path.index(index, |path| self.read(item, value, out, path, false))?;
                    out = out.end().or_bug(path)?;
                }
                Ok(out)
            }
            Kind::Map { value: entry, .. } => {
                let object = object(value, path)?;
                let mut out = out.init_map().or_bug(path)?;
                for (key, value) in object {
                    out = out
                        .begin_key()
                        .or_bug(path)?
                        .set(key.clone())
                        .or_bug(path)?
                        .end()
                        .or_bug(path)?;
                    out = out.begin_value().or_bug(path)?;
                    out = path.key(&key, |path| self.read(entry, value, out, path, false))?;
                    out = out.end().or_bug(path)?;
                }
                Ok(out)
            }
            Kind::Pointer(inner) => {
                let out = out.begin_smart_ptr().or_bug(path)?;
                self.read(inner, value, out, path, false)?
                    .end()
                    .or_bug(path)
            }
            Kind::Newtype(field) => {
                let out = out.begin_nth_field(0).or_bug(path)?;
                self.read(field.shape(), value, out, path, false)?
                    .end()
                    .or_bug(path)
            }
            Kind::Struct(fields) => {
                let object = object(value, path)?;
                let open = top
                    && self
                        .tables
                        .get(&shape.id)
                        .is_some_and(|table| !table.schemafull);
                self.read_fields(shape, fields, object, out, path, open)
            }
            Kind::RefEnum(variants) => self.read_ref_enum(variants, value, out, path),
            Kind::Enum(form, variants) => self.read_enum(shape, form, variants, value, out, path),
            Kind::Password
            | Kind::Tuple
            | Kind::TupleStruct
            | Kind::TupleVariant(_)
            | Kind::UntaggedWithData(_)
            | Kind::Unsupported => Err(self.refusal(shape, path)),
        }
    }

    /// The fields of a struct or a variant, from `object`. A missing field
    /// with a default (see [`has_default`]) gets it, a missing `Option` is
    /// `None`, and any other missing field is refused; so is a key no field
    /// has, unless `open` (ithell Y). A field stored as NONE is missing:
    /// that is how SurrealDB holds one the row never had.
    fn read_fields(
        &self,
        holder: &'static Shape,
        fields: &'static [Field],
        mut object: Object,
        mut out: Out,
        path: &mut Path,
        open: bool,
    ) -> Result<Out, Problem> {
        for (index, field) in fields.iter().enumerate() {
            let value = match object.remove(field.effective_name()) {
                None | Some(Value::None) if has_default(holder, field) => {
                    out = out.set_nth_field_to_default(index).or_bug(path)?;
                    continue;
                }
                Some(value) => value,
                None if matches!(field.shape().def, Def::Option(_)) => Value::None,
                None => {
                    return Err(path.field(field.name, |path| Problem::new(path, What::Missing)));
                }
            };
            out = out.begin_nth_field(index).or_bug(path)?;
            out = path.field(field.name, |path| {
                self.read(field.shape(), value, out, path, false)
            })?;
            out = out.end().or_bug(path)?;
        }
        if !open && let Some((key, _)) = object.into_iter().next() {
            return Err(path.field(key.clone(), |path| {
                Problem::new(path, What::UnknownField { holder, key })
            }));
        }
        Ok(out)
    }

    fn read_ref(
        &self,
        target: &'static Shape,
        value: Value,
        out: Out,
        path: &mut Path,
    ) -> Result<Out, Problem> {
        let Value::RecordId(record) = value else {
            return Err(wrong_kind("a record", &value, path));
        };
        let table = self.table_name(target, path)?;
        if record.table.to_string() != table {
            return Err(Problem::new(
                path,
                What::WrongTable {
                    table: table.to_string(),
                    record: record.to_sql(),
                },
            ));
        }
        let RecordIdKey::String(key) = record.key else {
            return Err(Problem::new(
                path,
                What::KeyNotText {
                    record: record.to_sql(),
                },
            ));
        };
        out.begin_field("key")
            .or_bug(path)?
            .set(key)
            .or_bug(path)?
            .end()
            .or_bug(path)?
            .begin_field("_data")
            .or_bug(path)?
            .set_default()
            .or_bug(path)?
            .end()
            .or_bug(path)
    }

    /// The variant whose `Ref`'s table holds the record.
    fn read_ref_enum(
        &self,
        variants: &'static [Variant],
        value: Value,
        out: Out,
        path: &mut Path,
    ) -> Result<Out, Problem> {
        let Value::RecordId(record) = &value else {
            return Err(wrong_kind("a record", &value, path));
        };
        let mut tables = Vec::new();
        for (index, variant) in variants.iter().enumerate() {
            let field = variant.data.fields[0].shape();
            let target =
                ref_target(field).expect("every variant of a `Kind::RefEnum` holds a `Ref`");
            let table = self.table_name(target, path)?;
            if record.table.to_string() == table {
                let out = out
                    .select_nth_variant(index)
                    .or_bug(path)?
                    .begin_nth_field(0)
                    .or_bug(path)?;
                let out = path.variant(variant.name, |path| {
                    self.read(field, value, out, path, false)
                })?;
                return out.end().or_bug(path);
            }
            tables.push(table.to_string());
        }
        Err(Problem::new(
            path,
            What::NotInTables {
                tables,
                record: record.to_sql(),
            },
        ))
    }

    fn read_enum(
        &self,
        shape: &'static Shape,
        form: Form,
        variants: &'static [Variant],
        value: Value,
        out: Out,
        path: &mut Path,
    ) -> Result<Out, Problem> {
        // Which variant, and what it holds, from the value alone.
        let (name, payload) = match form {
            Form::Names => {
                let Value::String(name) = value else {
                    return Err(wrong_kind("a string", &value, path));
                };
                (name, None)
            }
            Form::External => {
                let object = object(value, path)?;
                if object.len() != 1 {
                    return Err(Problem::new(
                        path,
                        What::WrongKind {
                            expected: "an object with one key, the variant's name",
                            found: "an object",
                        },
                    ));
                }
                let (name, payload) = object.into_iter().next().expect("it has one key");
                (name, Some(payload))
            }
            Form::Adjacent { tag, content } => {
                let mut object = object(value, path)?;
                let name = tag_of(&mut object, tag, shape, path)?;
                let payload = object.remove(content).unwrap_or(Value::None);
                if let Some((key, _)) = object.into_iter().next() {
                    return Err(path.field(key.clone(), |path| {
                        Problem::new(path, What::UnknownField { holder: shape, key })
                    }));
                }
                (name, Some(payload))
            }
            Form::Internal { tag } => {
                let mut object = object(value, path)?;
                let name = tag_of(&mut object, tag, shape, path)?;
                (name, Some(Value::Object(object)))
            }
        };
        let Some((index, variant)) = variants
            .iter()
            .enumerate()
            .find(|(_, variant)| variant.effective_name() == name)
        else {
            return Err(Problem::new(
                path,
                What::UnknownVariant {
                    text: format!("{name:?}"),
                    enum_shape: shape,
                    variants: variants.iter().map(Variant::effective_name).collect(),
                },
            ));
        };
        let out = out.select_nth_variant(index).or_bug(path)?;
        path.variant(variant.name, |path| {
            self.read_payload(shape, variant, payload, out, path)
        })
    }

    /// What a variant holds, from its payload: nothing for a unit variant,
    /// one value, or an object of named fields.
    fn read_payload(
        &self,
        shape: &'static Shape,
        variant: &'static Variant,
        payload: Option<Value>,
        out: Out,
        path: &mut Path,
    ) -> Result<Out, Problem> {
        if variant.data.fields.is_empty() {
            if let Some(Value::Object(object)) = payload
                && let Some((key, _)) = object.into_iter().next()
            {
                return Err(path.field(key.clone(), |path| {
                    Problem::new(path, What::UnknownField { holder: shape, key })
                }));
            }
            return Ok(out);
        }
        let payload = payload.unwrap_or(Value::None);
        if holds_one_value(variant) {
            let field = variant.data.fields[0].shape();
            let out = out.begin_nth_field(0).or_bug(path)?;
            return self
                .read(field, payload, out, path, false)?
                .end()
                .or_bug(path);
        }
        let object = object(payload, path)?;
        self.read_fields(shape, variant.data.fields, object, out, path, false)
    }
}

/// Whether a missing `field` of `holder` (a struct, or the enum whose
/// variant holds it) is filled in rather than refused. serde, as
/// `#[cet::serde]` writes it, fills the same fields with the same values;
/// facet-json is not the reference (cet's `REF_AND_REPR_DECISIONS.md`, K, L):
///
/// 1. `#[facet(default)]` on the field: its type's `Default`.
/// 2. `#[facet(default = expr)]` on the field: `expr`. (`#[cet::serde]`
///    refuses it for now.)
/// 3. `#[facet(default)]` on `holder`: the FIELD's type's `Default`, if it
///    has one, NOT the field's value in `holder`'s `Default` (which is what
///    serde's container `default` gives). A field whose type has no
///    `Default` is still required. `#[cet::serde]` makes such a struct
///    derive its `Default`, so the two are the same value; facet-json
///    reads an empty object as the struct's `Default`, which then agrees.
///    On an enum, `#[facet(default)]` fills no variant's fields (and
///    `#[cet::serde]` refuses it there).
///
/// facet-json also fills in a missing list, map, set or `()` with no attribute
/// at all; Ithell does not, so a field a row lacks by mistake is refused
/// rather than read as empty (decision Y).
fn has_default(holder: &Shape, field: &Field) -> bool {
    field.default.is_some()
        || (holder.has_default_attr()
            && matches!(holder.ty, Type::User(UserType::Struct(_)))
            && field.shape().is(Characteristic::Default))
}

/// Take the tag's key out of `object`: the stored name of the variant.
fn tag_of(
    object: &mut Object,
    tag: &'static str,
    shape: &'static Shape,
    path: &mut Path,
) -> Result<String, Problem> {
    match object.remove(tag) {
        Some(Value::String(name)) => Ok(name),
        Some(other) => Err(path.field(tag, |path| wrong_kind("a string", &other, path))),
        None => Err(Problem::new(
            path,
            What::NoTag {
                tag,
                enum_shape: shape,
            },
        )),
    }
}

fn wrong_kind(expected: &'static str, value: &Value, path: &Path) -> Problem {
    Problem::new(
        path,
        What::WrongKind {
            expected,
            found: kind_of(value),
        },
    )
}

fn array(value: Value, path: &Path) -> Result<Vec<Value>, Problem> {
    match value {
        Value::Array(array) => Ok(array.into_inner()),
        value => Err(wrong_kind("an array", &value, path)),
    }
}

fn object(value: Value, path: &Path) -> Result<Object, Problem> {
    match value {
        Value::Object(object) => Ok(object),
        value => Err(wrong_kind("an object", &value, path)),
    }
}
