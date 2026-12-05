use surrealdb_types::{RecordId, SurrealValue, Table};

use crate::{FieldInfos, RelationEndpoint, table_info::TableInfo};

/// A type backed by a SurrealDB table: it knows its table, its record id, and
/// which of its fields the DB sets (so `for_creation` can drop them on insert).
pub trait SurrealTable: Clone + SurrealValue {
    fn id(&self) -> RecordId;

    fn table() -> Table;

    fn info() -> TableInfo;

    fn sql_for_define() -> String {
        Self::info().sql_for_define()
    }

    fn table_name() -> String {
        Self::table().to_string()
    }

    fn field_infos() -> FieldInfos {
        Self::info().field_infos
    }
}

pub trait SurrealRelation: SurrealTable {
    type In: RelationEndpoint;
    type Out: RelationEndpoint;
}
