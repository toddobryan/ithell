//! Telling a refusal from any other `surrealdb::Error` (`QUERY_PLAN.md`
//! box 9; `ITHELL_DECISIONS.md` BD, and box 6's probe, corrected
//! 2026-12-12; `REFUSAL_PLAN.md` gathers them).
//!
//! In SDK 4.0.2 a taken id and an `ENFORCED` edge's missing end come back
//! structured, with the id and no text to read. A `UNIQUE` index, an
//! `ASSERT`, a `READONLY` field and `ON DELETE REJECT` come back `Internal`,
//! and are read from SurrealDB's sentence. Since 4.1.0 a `UNIQUE` index
//! comes back structured too, with the index's name and the record that
//! has the value. A 4.0 server still sends the sentence, even to a 4.1
//! client, since the server builds the error, so both are read. Anything else, and any sentence
//! that does not match, stays `QueryError::Database`: if an upgrade changes
//! a sentence, the error is less helpful, never wrong, and a test in
//! `tests/write.rs` fails.
//!
//! Two of the sentences hold the value refused, which may be a password
//! hash or an email. It is never kept: those sentences are read from both
//! ends, around it, since it may contain any text, even the sentence's own
//! words.

use cet_storage::StorageDescriptor;
use surrealdb_types::{AlreadyExistsError, ErrorDetails, NotFoundError, ToSql, Value};

use super::{FieldName, QueryError, Refusal};
use crate::Storage;
use crate::storage::schema::{index_name, stored_column};
use crate::table::{FieldSpec, TableEntry};

/// The edge `relate` sent: its table, and its ends' ids as SurrealDB writes
/// them. SurrealDB does not say which end of an `ENFORCED` edge is missing,
/// so `relate` keeps what it sent to tell (BD 4).
pub(super) struct SentEdge<'a> {
    entry: &'a TableEntry,
    in_id: Option<String>,
    out_id: Option<String>,
}

impl<'a> SentEdge<'a> {
    /// The edge in `content`, the value `relate` is about to send for a
    /// model of `entry`'s table. Read before the send, which takes
    /// `content`.
    pub(super) fn new(entry: &'a TableEntry, content: &Value) -> Self {
        let end = |name: &str| match content {
            Value::Object(object) => match object.get(name) {
                Some(Value::RecordId(id)) => Some(id.to_sql()),
                _ => None,
            },
            _ => None,
        };
        SentEdge {
            entry,
            in_id: end("in"),
            out_id: end("out"),
        }
    }
}

impl Storage {
    /// `error` as a `QueryError`: [`QueryError::Refused`] if it is one of
    /// the refusals a user's input can cause, otherwise
    /// [`QueryError::Database`], unchanged. `edge` is what `relate` sent,
    /// and `None` from anywhere else, where a missing end cannot be named
    /// and so stays `Database`.
    ///
    /// Every place a statement's `surrealdb::Error` comes out goes through
    /// this, never through `?`, whose `From` makes it `Database` unasked.
    pub(super) fn refused(
        &self,
        error: surrealdb::Error,
        edge: Option<&SentEdge<'_>>,
    ) -> QueryError {
        match self.refusal_in(&error, edge) {
            Some(refusal) => QueryError::Refused {
                refusal: Box::new(refusal),
                source: error,
            },
            None => QueryError::Database(error),
        }
    }

    fn refusal_in(&self, error: &surrealdb::Error, edge: Option<&SentEdge<'_>>) -> Option<Refusal> {
        match error.details() {
            ErrorDetails::AlreadyExists(Some(AlreadyExistsError::Record { id })) => {
                Some(Refusal::RecordExists {
                    model_name: self.record_entry(id)?.model.to_string(),
                    id: id.clone(),
                })
            }
            ErrorDetails::AlreadyExists(Some(AlreadyExistsError::Index {
                name, record, ..
            })) => self.unique_index(name, record),
            ErrorDetails::NotFound(Some(NotFoundError::Record { id })) => missing_end(edge?, id),
            ErrorDetails::Internal => {
                let message = error.message();
                self.unique(message)
                    .or_else(|| self.readonly(message))
                    .or_else(|| self.assert(message))
                    .or_else(|| referenced(message))
            }
            _ => None,
        }
    }

    /// ``Database index `uq_pair_a_b` already contains ['1', '2'], with
    /// record `pair:p1` ``, as a 4.0 server sends it. The value, between,
    /// is never kept.
    fn unique(&self, message: &str) -> Option<Refusal> {
        let rest = message.strip_prefix("Database index `")?;
        let (index_name, rest) = rest.split_once("` already contains ")?;
        let (_value, existing_id) = rest.rsplit_once(", with record `")?;
        self.unique_index(index_name, existing_id.strip_suffix('`')?)
    }

    /// The index `index_name` already has the value, in the record
    /// `existing_id`: from a 4.1 server's structured error or a 4.0
    /// server's sentence.
    fn unique_index(&self, index_name: &str, existing_id: &str) -> Option<Refusal> {
        let entry = self.record_entry(existing_id)?;
        Some(Refusal::Unique {
            model_name: entry.model.to_string(),
            index_name: index_name.to_string(),
            // An index Ithell did not make: its fields are not known (BD 2).
            field_names: unique_fields(entry, index_name).unwrap_or_default(),
            existing_id: existing_id.to_string(),
        })
    }

    /// ``Found changed value for field `joined`, with record `person:ada`,
    /// but field is readonly``.
    fn readonly(&self, message: &str) -> Option<Refusal> {
        let rest = message.strip_prefix("Found changed value for field `")?;
        let rest = rest.strip_suffix("`, but field is readonly")?;
        let (field, record) = rest.split_once("`, with record `")?;
        let entry = self.record_entry(record)?;
        Some(Refusal::Readonly {
            model_name: entry.model.to_string(),
            field_name: stored_field(entry, field)?,
        })
    }

    /// ``Found '' for field `name`, with record `person:y`, but field must
    /// conform to: $value != ''``. Read from the right: the value, first, is
    /// never kept, and everything after it is the schema's or the record's.
    fn assert(&self, message: &str) -> Option<Refusal> {
        let rest = message.strip_prefix("Found ")?;
        let (rest, rule) = rest.rsplit_once(", but field must conform to: ")?;
        let rest = rest.strip_suffix('`')?;
        let (rest, record) = rest.rsplit_once("`, with record `")?;
        let (_value, field) = rest.rsplit_once(" for field `")?;
        let entry = self.record_entry(record)?;
        Some(Refusal::Assert {
            model_name: entry.model.to_string(),
            field_name: stored_field(entry, field)?,
            rule: rule.to_string(),
        })
    }

    /// The table of the record `id` names, `person` in `person:ada`, if it
    /// is one of this `Storage`'s.
    fn record_entry(&self, id: &str) -> Option<&TableEntry> {
        let (table, _key) = id.split_once(':')?;
        self.tables.values().find(|entry| entry.name == table)
    }
}

/// ``Cannot delete `person:ada` as it is referenced by `pet:rex` with an ON
/// DELETE REJECT clause``.
fn referenced(message: &str) -> Option<Refusal> {
    let rest = message.strip_prefix("Cannot delete `")?;
    let rest = rest.strip_suffix("` with an ON DELETE REJECT clause")?;
    let (to_be_deleted, referenced_from) = rest.split_once("` as it is referenced by `")?;
    Some(Refusal::Referenced {
        to_be_deleted: to_be_deleted.to_string(),
        referenced_from: referenced_from.to_string(),
    })
}

/// The end of `edge` whose id is `id`, `in` or `out`. Neither, and it is
/// not this edge's end that is missing, so it stays `Database`.
fn missing_end(edge: &SentEdge<'_>, id: &str) -> Option<Refusal> {
    let stored = if edge.in_id.as_deref() == Some(id) {
        "in"
    } else if edge.out_id.as_deref() == Some(id) {
        "out"
    } else {
        return None;
    };
    Some(Refusal::MissingEnd {
        edge_model: edge.entry.model.to_string(),
        end_field: stored_field(edge.entry, stored)?,
        missing_id: id.to_string(),
    })
}

/// The fields of `entry`'s unique index `name`, found by rebuilding the
/// names Ithell gives them, never by splitting `name` on `_`
/// (`uq_user_first_name` could be table `user_first` or column
/// `first_name`). `None` if Ithell made no such index.
fn unique_fields(entry: &TableEntry, name: &str) -> Option<Vec<FieldName>> {
    for together in StorageDescriptor::unique_together(entry.model) {
        let columns: Vec<&str> = together
            .iter()
            .map(|field| stored_column(entry, field))
            .collect();
        if index_name(entry, &columns, true) == name {
            return together
                .iter()
                .map(|field| {
                    let spec = entry.fields.iter().find(|spec| spec.field.name == *field)?;
                    Some(field_name(entry, spec))
                })
                .collect();
        }
    }
    entry
        .fields
        .iter()
        .filter(|spec| spec.storage.unique)
        .find(|spec| index_name(entry, &[spec.field.effective_name()], true) == name)
        .map(|spec| vec![field_name(entry, spec)])
}

/// The field `entry` stores as `stored`, named as [`FieldName`] names it.
fn stored_field(entry: &TableEntry, stored: &str) -> Option<FieldName> {
    entry
        .fields
        .iter()
        .find(|spec| spec.field.effective_name() == stored)
        .map(|spec| field_name(entry, spec))
}

fn field_name(entry: &TableEntry, spec: &FieldSpec) -> FieldName {
    let stored = spec.field.effective_name();
    FieldName {
        model_name: entry.model.to_string(),
        named: spec.field.name.to_string(),
        renamed: (stored != spec.field.name).then(|| stored.to_string()),
    }
}
