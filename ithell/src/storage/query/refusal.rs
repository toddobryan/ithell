use std::fmt;

/// What a user's input asked for that the database refused, as
/// [`QueryError::Refused`](crate::QueryError::Refused) holds it: something
/// a form can show, such as "that username is taken" (`ITHELL_DECISIONS.md`
/// BD).
///
/// Models are named as in Rust (`Person`, not the table's `person`), and
/// ids as SurrealDB wrote them (`person:ada`). No refusal holds the value
/// that was refused, which may be a password hash or an email.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// A field's value does not pass its `ASSERT`.
    Assert {
        /// The model whose field it is.
        model_name: String,
        /// The field whose value was refused.
        field_name: FieldName,
        /// The assertion, as SurrealDB reports it: its own rewrite of the
        /// rule, such as `$value != ''`.
        rule: String,
    },
    /// Another record already has this value, or these values, in a
    /// `UNIQUE` index.
    Unique {
        /// The model whose table the index is on.
        model_name: String,
        /// The index's name, such as `uq_person_username`.
        index_name: String,
        /// The fields the index covers, in its order: one for a
        /// `cet_storage::unique` field, several for a `unique_together`.
        /// Empty if Ithell did not make the index, so does not know them.
        field_names: Vec<FieldName>,
        /// The id of the record that already has the value.
        existing_id: String,
    },
    /// A record was created with an id another record already has.
    RecordExists {
        /// The model whose table the record is in.
        model_name: String,
        /// The id that is taken.
        id: String,
    },
    /// An edge of an `ENFORCED` relation was given an end that is not a
    /// record that exists.
    MissingEnd {
        /// The edge's model.
        edge_model: String,
        /// The edge's field that holds the missing end, stored as `in` or
        /// `out`.
        end_field: FieldName,
        /// The id of the record that does not exist.
        missing_id: String,
    },
    /// A record was to be deleted, but another refers to it through a field
    /// declared `ON DELETE REJECT`. SurrealDB does not say which field.
    Referenced {
        /// The id of the record that was to be deleted.
        to_be_deleted: String,
        /// The id of a record that refers to it.
        referenced_from: String,
    },
    /// A `READONLY` field was sent a value that differs from the one stored.
    Readonly {
        /// The model whose field it is.
        model_name: String,
        /// The read-only field.
        field_name: FieldName,
    },
}

/// A field a [`Refusal`] names: its name in the Rust model, and its name in
/// the table when the model renames it (`#[facet(rename = …)]`).
#[derive(Clone, Debug, PartialEq)]
pub struct FieldName {
    /// The name of the model in which this field is defined.
    pub model_name: String,
    /// The field's name in the Rust model, such as `nickname`: the one a
    /// form knows.
    pub named: String,
    /// The field's name in the table, such as `label`, if it differs from
    /// `named`; `None` if the table uses the Rust name.
    pub renamed: Option<String>,
}

/// `` `Person.nickname` ``, and, when the table renames it, `` (renamed to
/// `label` in the table)`` after it: the field as every message names it
/// (`ITHELL_DECISIONS.md` BD 4).
impl fmt::Display for FieldName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}.{}`", self.model_name, self.named)?;
        if let Some(renamed) = &self.renamed {
            write!(f, " (renamed to `{renamed}` in the table)")?;
        }
        Ok(())
    }
}

/// The messages `ITHELL_DECISIONS.md` BE 1 decided, each pinned by a test
/// in `tests/write.rs`.
impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Assert {
                field_name, rule, ..
            } => write!(
                f,
                "The value in field {field_name} does not pass its assertion: {rule}"
            ),
            Refusal::Unique {
                model_name,
                index_name,
                field_names,
                existing_id,
            } => {
                write!(f, "Another `{model_name}` (`{existing_id}`) already has ")?;
                match field_names.as_slice() {
                    // An index Ithell did not make: its fields are unknown.
                    [] => write!(f, "these values in index `{index_name}`"),
                    [one] => write!(f, "this value in field {one}"),
                    [first @ .., last] => {
                        write!(f, "these values in fields ")?;
                        for (i, field_name) in first.iter().enumerate() {
                            if i > 0 {
                                write!(f, ", ")?;
                            }
                            write!(f, "{field_name}")?;
                        }
                        write!(f, " and {last}")
                    }
                }
            }
            Refusal::RecordExists { model_name, id } => {
                write!(f, "A `{model_name}` with id `{id}` already exists")
            }
            Refusal::MissingEnd {
                end_field,
                missing_id,
                ..
            } => write!(
                f,
                "The record in field {end_field}, `{missing_id}`, does not exist"
            ),
            Refusal::Referenced {
                to_be_deleted,
                referenced_from,
            } => write!(
                f,
                "Cannot delete `{to_be_deleted}`: `{referenced_from}` refers to it, and its \
                 reference rejects the deletion"
            ),
            Refusal::Readonly { field_name, .. } => write!(
                f,
                "Field {field_name} is read-only, but the value sent differs from the one stored"
            ),
        }
    }
}
