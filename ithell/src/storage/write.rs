//! A model to a `Value`, by walking it through facet's `Peek`.

use cet::Email;
use facet::{Shape, Variant};
use facet_reflect::{Peek, PeekEnum};
use surrealdb_types::{Array, Object, RecordId, Value};

use super::Storage;
use super::kind::{Form, Kind, classify, holds_one_value};
use super::path::Path;
use super::problem::{OrBug, Problem, What};

impl Storage {
    /// `peek` as a `Value`. `top` is true only for the value `to_value` was
    /// given, the one place a table's model may have an `id` with no key.
    pub(super) fn write(
        &self,
        peek: Peek<'_, 'static>,
        path: &mut Path,
        top: bool,
    ) -> Result<Value, Problem> {
        let shape = peek.shape();
        match classify(self, shape) {
            Kind::Conversion(conversion) => (conversion.write)(self, peek, path),
            Kind::Leaf(leaf) => Ok((leaf.write)(peek)),
            Kind::Email => {
                let email = peek.get::<Email>().or_bug(path)?;
                Ok(Value::String(email.as_str().to_string()))
            }
            Kind::Ref { target } => {
                let key = ref_key(peek, path)?;
                if key.is_empty() {
                    return Err(Problem::new(path, What::NoKey { ty: shape }));
                }
                Ok(Value::RecordId(RecordId::new(
                    self.table_name(target, path)?,
                    key.clone(),
                )))
            }
            Kind::Option(_) => match peek.into_option().or_bug(path)?.value() {
                None => Ok(Value::None),
                Some(inner) => self.write(inner, path, false),
            },
            Kind::List(_) | Kind::Array(..) => {
                let items = peek.into_list_like().or_bug(path)?.iter();
                self.write_items(items, path)
            }
            Kind::Set(_) => {
                let items = peek.into_set().or_bug(path)?.iter();
                self.write_items(items, path)
            }
            Kind::Map { .. } => {
                let mut object = Object::new();
                for (key, value) in peek.into_map().or_bug(path)?.iter() {
                    let key = key.get::<String>().or_bug(path)?;
                    let value = path.key(key, |path| self.write(value, path, false))?;
                    object.insert(key.clone(), value);
                }
                Ok(Value::Object(object))
            }
            Kind::Pointer(_) => {
                let inner = peek.into_pointer().or_bug(path)?.borrow_inner();
                let inner = inner.ok_or_else(|| {
                    Problem::new(path, What::Bug("a pointer with nothing in it".to_string()))
                })?;
                self.write(inner, path, false)
            }
            Kind::Newtype(_) => {
                let inner = peek.into_struct().or_bug(path)?.field(0).or_bug(path)?;
                self.write(inner, path, false)
            }
            Kind::Struct(fields) => {
                let own_id = top && self.tables.contains_key(&shape.id);
                let peek = peek.into_struct().or_bug(path)?;
                let mut object = Object::new();
                for (index, field) in fields.iter().enumerate() {
                    let value = peek.field(index).or_bug(path)?;
                    // Decision B: a new model's id has no key, and the
                    // database makes one.
                    if own_id && field.effective_name() == "id" && ref_key(value, path)?.is_empty()
                    {
                        continue;
                    }
                    let value = path.field(field.name, |path| self.write(value, path, false))?;
                    object.insert(field.effective_name(), value);
                }
                Ok(Value::Object(object))
            }
            Kind::RefEnum(_) => {
                let peek = peek.into_enum().or_bug(path)?;
                let variant = peek.active_variant().or_bug(path)?;
                let inner = peek.field(0).or_bug(path)?;
                let inner = inner.ok_or_else(|| {
                    Problem::new(path, What::Bug("a variant without its `Ref`".to_string()))
                })?;
                path.variant(variant.name, |path| self.write(inner, path, false))
            }
            Kind::Enum(form, _) => self.write_enum(peek, form, path),
            Kind::Password
            | Kind::Tuple
            | Kind::TupleStruct
            | Kind::TupleVariant(_)
            | Kind::UntaggedWithData(_)
            | Kind::Unsupported => Err(self.refusal(shape, path)),
        }
    }

    fn write_items<'m>(
        &self,
        items: impl Iterator<Item = Peek<'m, 'static>>,
        path: &mut Path,
    ) -> Result<Value, Problem> {
        let mut values = Vec::new();
        for (index, item) in items.enumerate() {
            values.push(path.index(index, |path| self.write(item, path, false))?);
        }
        Ok(Value::Array(Array::from(values)))
    }

    fn write_enum(
        &self,
        peek: Peek<'_, 'static>,
        form: Form,
        path: &mut Path,
    ) -> Result<Value, Problem> {
        let peek = peek.into_enum().or_bug(path)?;
        let variant = peek.active_variant().or_bug(path)?;
        let name = variant.effective_name().to_string();
        if let Form::Names = form {
            return Ok(Value::String(name));
        }
        let payload = path.variant(variant.name, |path| self.write_payload(peek, variant, path))?;
        match form {
            Form::Names => unreachable!("handled above"),
            Form::External => {
                let mut object = Object::new();
                object.insert(name, payload);
                Ok(Value::Object(object))
            }
            Form::Adjacent { tag, content } => {
                let mut object = Object::new();
                object.insert(tag, Value::String(name));
                object.insert(content, payload);
                Ok(Value::Object(object))
            }
            Form::Internal { tag } => {
                let Value::Object(mut object) = payload else {
                    return Err(Problem::new(
                        path,
                        What::Bug("an internally tagged variant that is not an object".to_string()),
                    ));
                };
                object.insert(tag, Value::String(name));
                Ok(Value::Object(object))
            }
        }
    }

    /// What a variant holds: an empty object for a unit variant, the value
    /// for one unnamed value, an object for named fields.
    fn write_payload(
        &self,
        peek: PeekEnum<'_, 'static>,
        variant: &'static Variant,
        path: &mut Path,
    ) -> Result<Value, Problem> {
        if holds_one_value(variant) {
            let inner = peek.field(0).or_bug(path)?.ok_or_else(|| {
                Problem::new(path, What::Bug("a variant without its value".to_string()))
            })?;
            return self.write(inner, path, false);
        }
        let mut object = Object::new();
        for (index, field) in variant.data.fields.iter().enumerate() {
            let value = peek.field(index).or_bug(path)?.ok_or_else(|| {
                Problem::new(path, What::Bug("a variant without its field".to_string()))
            })?;
            let value = path.field(field.name, |path| self.write(value, path, false))?;
            object.insert(field.effective_name(), value);
        }
        Ok(Value::Object(object))
    }

    /// The name of `target`'s table.
    pub(super) fn table_name(&self, target: &'static Shape, path: &Path) -> Result<&str, Problem> {
        self.tables
            .get(&target.id)
            .map(|table| table.name.as_str())
            .ok_or_else(|| Problem::new(path, What::NoTable { target }))
    }

    /// The problem the check gives for a refused shape, for a walk that
    /// meets one: it never should, since the check runs first.
    pub(super) fn refusal(&self, shape: &'static Shape, path: &Path) -> Problem {
        let mut path = path.clone();
        match super::check::check(
            self,
            shape,
            &mut path,
            &mut std::collections::HashSet::new(),
        ) {
            Err(problem) => problem,
            Ok(()) => Problem::new(
                &path,
                What::CannotConvert {
                    ty: shape,
                    within: None,
                },
            ),
        }
    }
}

/// A `Ref`'s key, from its field `key`.
fn ref_key<'m>(peek: Peek<'m, 'static>, path: &Path) -> Result<&'m String, Problem> {
    peek.into_struct()
        .or_bug(path)?
        .field_by_name("key")
        .or_bug(path)?
        .get::<String>()
        .or_bug(path)
}
