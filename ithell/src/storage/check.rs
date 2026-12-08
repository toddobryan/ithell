//! The check, from a type down (decisions U and E): every problem a type
//! has, found from its shape alone, so the answer never depends on what a
//! value holds. `.build()` runs it on every table's model and panics; the
//! walks run it on a type `.build()` never saw.

use std::collections::{HashMap, HashSet};

use facet::{ConstTypeId, Facet, Field, FieldFlags, Shape, Variant};

use super::Storage;
use super::kind::{Kind, classify, holds_one_value};
use super::path::Path;
use super::problem::{Problem, What};
use crate::table::ref_target;

/// Check `shape` and everything inside it, adding every shape it reaches
/// to `seen`. A shape already in `seen` is not checked again, which is
/// what ends a type that holds itself through a list.
pub(crate) fn check(
    storage: &Storage,
    shape: &'static Shape,
    path: &mut Path,
    seen: &mut HashSet<ConstTypeId>,
) -> Result<(), Problem> {
    Check {
        storage,
        within: None,
    }
    .check(shape, path, seen)
}

/// One check: of a model, or of the type a conversion stores.
#[derive(Clone, Copy)]
struct Check<'s> {
    storage: &'s Storage,
    /// The type whose conversion stores what is being checked, if any.
    /// Inside it, a type with a conversion of its own is refused (decision
    /// AD), so one conversion never leads to another.
    within: Option<&'static Shape>,
}

impl Check<'_> {
    fn check(
        self,
        shape: &'static Shape,
        path: &mut Path,
        seen: &mut HashSet<ConstTypeId>,
    ) -> Result<(), Problem> {
        if !seen.insert(shape.id) {
            return Ok(());
        }
        let storage = self.storage;
        match classify(storage, shape) {
            Kind::Conversion(conversion) => match self.within {
                Some(outer) => Err(Problem::new(
                    path,
                    What::NestedConversion { ty: shape, outer },
                )),
                // Its own `seen`: a type met outside a conversion's type
                // was checked without this refusal, so it is checked again.
                None => Check {
                    storage,
                    within: Some(conversion.shape),
                }
                .check(conversion.stored, path, &mut HashSet::new()),
            },
            Kind::Email | Kind::Leaf(_) => Ok(()),
            Kind::Password => Err(Problem::new(path, What::Password)),
            Kind::Ref { target } => has_table(storage, target, path),
            Kind::Option(inner) | Kind::Pointer(inner) => self.check(inner, path, seen),
            Kind::List(item) | Kind::Array(item, _) | Kind::Set(item) => {
                path.any_item(|path| self.check(item, path, seen))
            }
            Kind::Map { key, value } => {
                if key.id != String::SHAPE.id {
                    return Err(Problem::new(path, What::MapKey { key }));
                }
                path.any_item(|path| self.check(value, path, seen))
            }
            Kind::Newtype(field) => self.check(field.shape(), path, seen),
            Kind::Struct(fields) => self.check_fields(fields, path, seen),
            Kind::Tuple => Err(Problem::new(path, What::Tuple { ty: shape })),
            Kind::TupleStruct => Err(Problem::new(path, What::TupleStruct { ty: shape })),
            Kind::TupleVariant(variant) => Err(path.variant(variant.name, |path| {
                Problem::new(
                    path,
                    What::TupleVariant {
                        variant: variant.name,
                        count: variant.data.fields.len(),
                    },
                )
            })),
            Kind::RefEnum(variants) => check_ref_enum(storage, shape, variants, path),
            Kind::Enum(_, variants) => self.check_variants(variants, path, seen),
            Kind::UntaggedWithData(variant) => Err(Problem::new(
                path,
                What::UntaggedWithData {
                    ty: shape,
                    variant: variant.name,
                },
            )),
            Kind::Unsupported => Err(Problem::new(
                path,
                What::CannotConvert {
                    ty: shape,
                    within: self.within,
                },
            )),
        }
    }

    fn check_fields(
        self,
        fields: &'static [Field],
        path: &mut Path,
        seen: &mut HashSet<ConstTypeId>,
    ) -> Result<(), Problem> {
        for field in fields {
            path.field(field.name, |path| {
                if field.is_flattened() {
                    return Err(Problem::new(path, What::Flatten { field: field.name }));
                }
                if let Some(attr) = skip_attribute(field) {
                    return Err(Problem::new(path, What::Skip { attr }));
                }
                self.check(field.shape(), path, seen)
            })?;
        }
        Ok(())
    }

    fn check_variants(
        self,
        variants: &'static [Variant],
        path: &mut Path,
        seen: &mut HashSet<ConstTypeId>,
    ) -> Result<(), Problem> {
        for variant in variants {
            path.variant(variant.name, |path| {
                if holds_one_value(variant) {
                    self.check(variant.data.fields[0].shape(), path, seen)
                } else {
                    self.check_fields(variant.data.fields, path, seen)
                }
            })?;
        }
        Ok(())
    }
}

fn has_table(storage: &Storage, target: &'static Shape, path: &Path) -> Result<(), Problem> {
    if storage.tables.contains_key(&target.id) {
        Ok(())
    } else {
        Err(Problem::new(path, What::NoTable { target }))
    }
}

/// Which of facet's skips `field` has, as written. `skip` sets the flags of
/// the next two as well, so it is asked first.
fn skip_attribute(field: &Field) -> Option<&'static str> {
    if field.flags.contains(FieldFlags::SKIP) {
        Some("skip")
    } else if field.flags.contains(FieldFlags::SKIP_SERIALIZING) {
        Some("skip_serializing")
    } else if field.flags.contains(FieldFlags::SKIP_DESERIALIZING) {
        Some("skip_deserializing")
    } else if field.skip_serializing_if.is_some() {
        Some("skip_serializing_if = …")
    } else {
        None
    }
}

/// Every variant's `Ref` has a table, and no two share one, since the
/// record is all that is stored.
fn check_ref_enum(
    storage: &Storage,
    shape: &'static Shape,
    variants: &'static [Variant],
    path: &mut Path,
) -> Result<(), Problem> {
    let mut first_for: HashMap<ConstTypeId, &'static str> = HashMap::new();
    for variant in variants {
        let target = ref_target(variant.data.fields[0].shape())
            .expect("every variant of a `Kind::RefEnum` holds a `Ref`");
        path.variant(variant.name, |path| has_table(storage, target, path))?;
        if let Some(first) = first_for.insert(target.id, variant.name) {
            return Err(Problem::new(
                path,
                What::RefsShareTable {
                    enum_shape: shape,
                    first,
                    second: variant.name,
                    target,
                },
            ));
        }
    }
    Ok(())
}
