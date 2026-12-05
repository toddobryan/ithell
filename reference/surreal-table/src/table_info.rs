use surrealdb_types::{
    Either2, Either3, Either4, Either5, Either6, Either7, Either8, Either9, Either10, Kind,
    KindLiteral, SurrealValue, Table, ToSql,
};

use crate::{Ref, SurrealTable};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableInfo {
    pub table: Table,
    pub write_mode: Option<WriteMode>,
    pub is_drop: bool,
    pub schema_mode: Option<SchemaMode>,
    pub table_type: Option<TableType>,

    pub field_infos: FieldInfos,
    pub indexes: Vec<IndexInfo>,
}

impl TableInfo {
    pub fn sql_for_define(&self) -> String {
        let mut stmts: Vec<String> = Vec::new();
        let write_mode = self.write_mode.as_ref().map(|wm| wm.to_sql()).unwrap_or("");
        let table_name = self.table.to_sql();
        let drop = if self.is_drop { " DROP" } else { "" };
        let schema_mode = self
            .schema_mode
            .as_ref()
            .map(|sm| sm.to_sql())
            .unwrap_or("");
        let table_type = self
            .table_type
            .as_ref()
            .map(|tt| tt.to_sql())
            .unwrap_or("".to_string());
        let r#as = ""; // these are placeholders for later expansion
        let changefeed = "";
        let permissions = "";
        let comment = "";

        stmts.push(
            format!("DEFINE TABLE{write_mode} {table_name}{drop}{schema_mode}{table_type}{as}{changefeed}{permissions}{comment};")
        );

        let auto_created_fields: &[&str] = match self.table_type {
            Some(TableType::Relation { .. }) => &["id", "in", "out"],
            _ => &["id"],
        };

        for fi in self
            .field_infos
            .iter()
            .filter(|info| !auto_created_fields.contains(&info.sql_name().as_str()))
        {
            stmts.push(fi.sql_for_define(write_mode, &table_name));
        }

        for idx in &self.indexes {
            stmts.push(define_index_ddl(
                write_mode,
                &table_name,
                idx,
                &self.field_infos,
            ))
        }

        stmts.join("\n")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteMode {
    Overwrite,
    IfNotExists,
}

impl WriteMode {
    pub fn to_sql(&self) -> &str {
        match self {
            WriteMode::Overwrite => " OVERWRITE",
            WriteMode::IfNotExists => " IF NOT EXISTS",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemaMode {
    Schemafull,
    Schemaless,
}

impl SchemaMode {
    pub fn to_sql(&self) -> &str {
        match self {
            SchemaMode::Schemafull => " SCHEMAFULL",
            SchemaMode::Schemaless => " SCHEMALESS",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TableType {
    Any,
    Normal,
    Relation {
        from: Vec<Table>,
        to: Vec<Table>,
        enforced: bool,
    },
}

impl TableType {
    pub fn to_sql(&self) -> String {
        let sql = match self {
            TableType::Any => "ANY".to_string(),
            TableType::Normal => "NORMAL".to_string(),
            TableType::Relation {
                from: from_tables,
                to: to_tables,
                enforced: is_enforced,
            } => relation_sql(from_tables, to_tables, is_enforced),
        };
        format!(" TYPE {sql}")
    }
}

fn relation_sql(from: &[Table], to: &[Table], enforced: &bool) -> String {
    let from = if from.is_empty() {
        "".to_string()
    } else {
        format!(" IN {}", as_relation_endpoint(from))
    };
    let to = if to.is_empty() {
        "".to_string()
    } else {
        format!(" OUT {}", as_relation_endpoint(to))
    };
    let enforced = if *enforced { " ENFORCED" } else { "" };
    format!("RELATION{from}{to}{enforced}")
}

fn as_relation_endpoint(tables: &[Table]) -> String {
    tables
        .iter()
        .map(|t| t.to_sql())
        .collect::<Vec<_>>()
        .join(" | ")
}

/// SurrealDB identifier escaping for the names we emit (fields, indexes, index
/// columns). `Table::to_sql()` is a thin wrapper over surreal's private
/// `EscapeSqonIdent`, so this *is* that escaper via the only reachable path:
/// normal idents and keywords (`in`/`out`) stay bare, while names with spaces,
/// punctuation, or a leading digit are backtick-escaped.
fn escape_ident(ident: &str) -> String {
    Table::new(ident).to_sql()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexInfo {
    pub name: String,
    pub fields: Vec<String>,
    pub is_unique: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldInfo {
    pub name: String,
    pub surreal_name: Option<String>,
    pub kind: Kind,
    /// A raw SurQL type from `#[surreal_table(type = "…")]`, overriding the
    /// type derived from `kind` — the escape hatch for when `kind_of()` is
    /// wrong (e.g. tagged enums, whose kind is a bogus literal union rather
    /// than `object`).
    pub db_type: Option<String>,
    pub is_flexible: bool,
    pub default: Option<String>, // TODO: add ALWAYS option
    pub readonly: bool,
    pub value: Option<String>,
    pub assertion: Option<String>,
    pub is_reference: bool,
    /// Only ever `Some` when `is_reference` is: the attribute can only say it
    /// inside `reference(…)`.
    pub on_delete: Option<OnDelete>,
    // TODO permissions and comment
}

/// A `REFERENCE` field's `ON DELETE` clause: what happens to THIS record when
/// the record it links to is deleted. SurrealDB's default, with no clause, is
/// `IGNORE`, which leaves the link dangling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnDelete {
    /// Refuse to delete the linked-to record while this one points at it.
    Reject,
    /// Delete this record along with it.
    Cascade,
    /// Leave the link in place, pointing at nothing.
    Ignore,
    /// Remove the link from this record.
    Unset,
}

impl OnDelete {
    pub fn as_sql(self) -> &'static str {
        match self {
            OnDelete::Reject => "REJECT",
            OnDelete::Cascade => "CASCADE",
            OnDelete::Ignore => "IGNORE",
            OnDelete::Unset => "UNSET",
        }
    }
}

impl FieldInfo {
    pub fn sql_name(&self) -> String {
        self.surreal_name.clone().unwrap_or(self.name.clone())
    }

    pub fn sql_for_define(&self, write_mode: &str, table_name: &str) -> String {
        let name = escape_ident(&self.sql_name());
        let field_type = self
            .db_type
            .clone()
            .unwrap_or_else(|| as_sql_type(&self.kind));
        let flexible = if self.is_flexible { " FLEXIBLE" } else { "" };
        let default = self
            .default
            .clone()
            .map(|expr| format!(" DEFAULT {expr}"))
            .unwrap_or("".to_string());
        let readonly = if self.readonly { " READONLY" } else { "" };
        let value: String = self
            .value
            .clone()
            .map(|v| format!(" VALUE {v}"))
            .unwrap_or("".to_string());
        let assertion: String = self
            .assertion
            .clone()
            .map(|a| format!(" ASSERT {a}"))
            .unwrap_or("".to_string());
        let reference: String = match (self.is_reference, self.on_delete) {
            (false, _) => "".to_string(),
            (true, None) => " REFERENCE".to_string(),
            (true, Some(on_delete)) => format!(" REFERENCE ON DELETE {}", on_delete.as_sql()),
        };

        format!(
            "DEFINE FIELD{write_mode} {name} \
            ON TABLE {table_name} \
            TYPE {field_type}{flexible}\
            {default}\
            {readonly}\
            {value}\
            {assertion}\
            {reference};"
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldInfos(pub Vec<FieldInfo>);

impl FieldInfos {
    pub fn get(&self, name: &str) -> Option<&FieldInfo> {
        self.0.iter().find(|fi| fi.name == name)
    }
}

/// `field_infos()["id"]`
impl std::ops::Index<&str> for FieldInfos {
    type Output = FieldInfo;
    fn index(&self, name: &str) -> &FieldInfo {
        self.get(name)
            .unwrap_or_else(|| panic!("no field named `{name}`"))
    }
}

/// Gives you `.iter()`, `.len()`, `.is_empty()`, `.first()`, slicing — all free.
impl std::ops::Deref for FieldInfos {
    type Target = [FieldInfo];
    fn deref(&self) -> &[FieldInfo] {
        &self.0
    }
}

impl FromIterator<FieldInfo> for FieldInfos {
    fn from_iter<I: IntoIterator<Item = FieldInfo>>(it: I) -> Self {
        Self(it.into_iter().collect())
    }
}
impl From<Vec<FieldInfo>> for FieldInfos {
    fn from(v: Vec<FieldInfo>) -> Self {
        Self(v)
    }
}
impl IntoIterator for FieldInfos {
    type Item = FieldInfo;
    type IntoIter = std::vec::IntoIter<FieldInfo>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
impl<'a> IntoIterator for &'a FieldInfos {
    type Item = &'a FieldInfo;
    type IntoIter = std::slice::Iter<'a, FieldInfo>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

fn define_index_ddl(
    write_mode: &str,
    table_name: &str,
    index_info: &IndexInfo,
    field_infos: &FieldInfos,
) -> String {
    let unique = if index_info.is_unique { " UNIQUE" } else { "" };
    let mut column_names: Vec<String> = Vec::new();
    for f in index_info.fields.clone() {
        let sql_col = field_infos
            .get(&f)
            .expect("we checked that fields exist in the macro")
            .sql_name();
        column_names.push(escape_ident(&sql_col));
    }

    format!(
        "DEFINE INDEX{} {} ON TABLE {} COLUMNS {}{};",
        write_mode,
        escape_ident(&index_info.name),
        table_name,
        column_names.join(", "),
        unique
    )
}

fn as_sql_type(kind: &Kind) -> String {
    match kind {
        Kind::Either(kinds) => match &kinds[..] {
            [Kind::None, x] => format!("option<{}>", as_sql_type(x)),
            _ => kind.to_sql(),
        },
        Kind::Literal(KindLiteral::Object(fields)) => {
            let field_specs: Vec<String> = fields
                .iter()
                .map(|(n, k)| format!("{}: {}", n, as_sql_type(k)))
                .collect();
            format!("{{{}}}", field_specs.join(", "))
        }
        _ => kind.to_sql(),
    }
}

pub trait RelationEndpoint: SurrealValue {
    fn tables() -> Vec<Table>;

    fn to_sql() -> String {
        Self::tables()
            .into_iter()
            .map(|t| t.to_sql())
            .collect::<Vec<_>>()
            .join(" | ")
    }
}

impl<T: SurrealTable> RelationEndpoint for Ref<T> {
    fn tables() -> Vec<Table> {
        vec![T::table()]
    }
}

macro_rules! impl_endpoint_for_eithers {
    ($($name:ident<$($p:ident),+>);+ $(;)?) => {
        $(
            // No `SurrealValue` bound needed: it's a supertrait of RelationEndpoint,
            // which already satisfies each Either's own `$p: SurrealValue` requirement.
            impl<$($p: RelationEndpoint),+> RelationEndpoint for $name<$($p),+> {
                fn tables() -> Vec<Table> {
                    let mut tables = Vec::new();
                    $( tables.extend(<$p as RelationEndpoint>::tables()); )+
                    tables
                }
            }
        )+
    };
}

impl_endpoint_for_eithers! {
    Either2<A, B>;
    Either3<A, B, C>;
    Either4<A, B, C, D>;
    Either5<A, B, C, D, E>;
    Either6<A, B, C, D, E, F>;
    Either7<A, B, C, D, E, F, G>;
    Either8<A, B, C, D, E, F, G, H>;
    Either9<A, B, C, D, E, F, G, H, I>;
    Either10<A, B, C, D, E, F, G, H, I, J>;
}

/// `TableInfo -> SurQL` is a pure function, so it's tested here directly against
/// hand-built `TableInfo`/`FieldInfo`/`IndexInfo` values — no derive, no compile
/// step. This is where the combinatorial DDL-shape coverage lives; the derive's
/// job (structs -> `TableInfo`) is tested separately by asserting on `T::info()`.
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    // Minimal starting points; vary the rest with `..` functional update.
    fn table_info(name: &str) -> TableInfo {
        TableInfo {
            table: Table::new(name),
            write_mode: None,
            is_drop: false,
            schema_mode: None,
            table_type: None,
            field_infos: FieldInfos::default(),
            indexes: Vec::new(),
        }
    }

    fn field(name: &str, kind: Kind) -> FieldInfo {
        FieldInfo {
            name: name.to_string(),
            surreal_name: None,
            kind,
            db_type: None,
            is_flexible: false,
            is_reference: false,
            on_delete: None,
            default: None,
            value: None,
            assertion: None,
            readonly: false,
        }
    }

    /// The `id` field the derive always emits; it must never become a DEFINE FIELD.
    fn id_field() -> FieldInfo {
        field("id", Kind::Record(vec![]))
    }

    fn index(name: &str, fields: &[&str], is_unique: bool) -> IndexInfo {
        IndexInfo {
            name: name.to_string(),
            fields: fields.iter().map(|s| s.to_string()).collect(),
            is_unique,
        }
    }

    fn relation(from: &[&str], to: &[&str], enforced: bool) -> TableType {
        let tables = |xs: &[&str]| xs.iter().map(|s| Table::new(*s)).collect();
        TableType::Relation {
            from: tables(from),
            to: tables(to),
            enforced,
        }
    }

    // --- the DEFINE TABLE line ------------------------------------------------

    #[test]
    fn write_mode_selects_the_table_keyword() {
        assert_eq!(table_info("t").sql_for_define(), "DEFINE TABLE t;");
        assert_eq!(
            TableInfo {
                write_mode: Some(WriteMode::IfNotExists),
                ..table_info("t")
            }
            .sql_for_define(),
            "DEFINE TABLE IF NOT EXISTS t;"
        );
        assert_eq!(
            TableInfo {
                write_mode: Some(WriteMode::Overwrite),
                ..table_info("t")
            }
            .sql_for_define(),
            "DEFINE TABLE OVERWRITE t;"
        );
    }

    #[test]
    fn schema_mode_appends_the_keyword_or_nothing() {
        assert_eq!(
            TableInfo {
                schema_mode: Some(SchemaMode::Schemafull),
                ..table_info("t")
            }
            .sql_for_define(),
            "DEFINE TABLE t SCHEMAFULL;"
        );
        assert_eq!(
            TableInfo {
                schema_mode: Some(SchemaMode::Schemaless),
                ..table_info("t")
            }
            .sql_for_define(),
            "DEFINE TABLE t SCHEMALESS;"
        );
    }

    #[test]
    fn drop_sits_between_name_and_schema_mode() {
        let ti = TableInfo {
            is_drop: true,
            schema_mode: Some(SchemaMode::Schemafull),
            ..table_info("t")
        };
        assert_eq!(ti.sql_for_define(), "DEFINE TABLE t DROP SCHEMAFULL;");
    }

    #[test]
    fn any_and_normal_table_types_have_exactly_one_space() {
        // Regression guard: the TYPE wrapper and the keyword must not both add a space.
        assert_eq!(
            TableInfo {
                table_type: Some(TableType::Any),
                ..table_info("t")
            }
            .sql_for_define(),
            "DEFINE TABLE t TYPE ANY;"
        );
        assert_eq!(
            TableInfo {
                table_type: Some(TableType::Normal),
                ..table_info("t")
            }
            .sql_for_define(),
            "DEFINE TABLE t TYPE NORMAL;"
        );
    }

    #[test]
    fn relation_renders_in_out_and_enforced() {
        let ti = TableInfo {
            table_type: Some(relation(&["teacher"], &["section"], true)),
            ..table_info("teaches")
        };
        assert_eq!(
            ti.sql_for_define(),
            "DEFINE TABLE teaches TYPE RELATION IN teacher OUT section ENFORCED;"
        );
    }

    #[test]
    fn relation_omits_empty_endpoints_and_unenforced() {
        assert_eq!(
            TableInfo {
                table_type: Some(relation(&[], &[], false)),
                ..table_info("edge")
            }
            .sql_for_define(),
            "DEFINE TABLE edge TYPE RELATION;"
        );
        assert_eq!(
            TableInfo {
                table_type: Some(relation(&["a"], &[], false)),
                ..table_info("edge")
            }
            .sql_for_define(),
            "DEFINE TABLE edge TYPE RELATION IN a;"
        );
        assert_eq!(
            TableInfo {
                table_type: Some(relation(&[], &["b"], false)),
                ..table_info("edge")
            }
            .sql_for_define(),
            "DEFINE TABLE edge TYPE RELATION OUT b;"
        );
    }

    #[test]
    fn union_endpoints_join_with_a_pipe() {
        let ti = TableInfo {
            table_type: Some(relation(&["user"], &["sysadmin", "teacher"], false)),
            ..table_info("has_role")
        };
        assert_eq!(
            ti.sql_for_define(),
            "DEFINE TABLE has_role TYPE RELATION IN user OUT sysadmin | teacher;"
        );
    }

    // --- DEFINE FIELD ---------------------------------------------------------

    #[test]
    fn field_clauses_render_in_type_value_assert_readonly_order() {
        let f = FieldInfo {
            value: Some("time::now()".into()),
            assertion: Some("string::len($value) > 0".into()),
            readonly: true,
            ..field("created", Kind::String)
        };
        assert_eq!(
            f.sql_for_define("", "t"),
            "DEFINE FIELD created ON TABLE t TYPE string READONLY VALUE time::now() ASSERT string::len($value) > 0;"
        );
    }

    #[test]
    fn default_clause_renders() {
        let f = FieldInfo {
            default: Some("[]".into()),
            ..field("tags", Kind::String)
        };
        assert_eq!(
            f.sql_for_define("", "t"),
            "DEFINE FIELD tags ON TABLE t TYPE string DEFAULT [];"
        );
    }

    #[test]
    fn every_clause_renders_in_canonical_order() {
        // TYPE[FLEXIBLE] DEFAULT READONLY VALUE ASSERT REFERENCE — the order in
        // SurrealDB's own DefineFieldStatement::fmt_sql, so output is byte-comparable.
        let f = FieldInfo {
            is_flexible: true,
            is_reference: true,
            default: Some("{}".into()),
            readonly: true,
            value: Some("time::now()".into()),
            assertion: Some("$value != NONE".into()),
            ..field("data", Kind::Object)
        };
        assert_eq!(
            f.sql_for_define("", "t"),
            "DEFINE FIELD data ON TABLE t TYPE object FLEXIBLE DEFAULT {} READONLY VALUE time::now() ASSERT $value != NONE REFERENCE;"
        );
    }

    #[googletest::gtest]
    fn on_delete_follows_reference() {
        use googletest::{expect_that, matchers::eq};

        let f = FieldInfo {
            is_reference: true,
            on_delete: Some(OnDelete::Reject),
            ..field("source", Kind::String)
        };
        expect_that!(
            f.sql_for_define("", "question"),
            eq("DEFINE FIELD source ON TABLE question TYPE string REFERENCE ON DELETE REJECT;")
        );
    }

    #[googletest::gtest]
    fn every_on_delete_renders_its_keyword() {
        use googletest::{expect_that, matchers::eq};

        for (on_delete, keyword) in [
            (OnDelete::Reject, "REJECT"),
            (OnDelete::Cascade, "CASCADE"),
            (OnDelete::Ignore, "IGNORE"),
            (OnDelete::Unset, "UNSET"),
        ] {
            let f = FieldInfo {
                is_reference: true,
                on_delete: Some(on_delete),
                ..field("f", Kind::String)
            };
            expect_that!(
                f.sql_for_define("", "t"),
                eq(&format!(
                    "DEFINE FIELD f ON TABLE t TYPE string REFERENCE ON DELETE {keyword};"
                ))
            );
        }
    }

    #[test]
    fn db_type_overrides_the_derived_kind() {
        // The escape hatch for a tagged enum whose kind_of() is a bogus literal
        // union: force bare `object`, keep the derived kind ignored.
        let f = FieldInfo {
            db_type: Some("object".into()),
            is_flexible: true,
            ..field("content", Kind::Either(vec![Kind::String, Kind::Bool])) // kind ignored
        };
        assert_eq!(
            f.sql_for_define("", "t"),
            "DEFINE FIELD content ON TABLE t TYPE object FLEXIBLE;"
        );
    }

    #[test]
    fn db_type_can_be_a_raw_union() {
        let f = FieldInfo {
            db_type: Some("string | number | object".into()),
            is_flexible: true,
            ..field("data", Kind::String)
        };
        assert_eq!(
            f.sql_for_define("", "t"),
            "DEFINE FIELD data ON TABLE t TYPE string | number | object FLEXIBLE;"
        );
    }

    #[test]
    fn plain_field_has_only_a_type() {
        assert_eq!(
            field("name", Kind::String).sql_for_define("", "t"),
            "DEFINE FIELD name ON TABLE t TYPE string;"
        );
    }

    #[test]
    fn a_field_defines_its_db_column_not_the_rust_name() {
        // `surreal_name` (the `#[surreal(rename)]` column) is what gets defined,
        // not the field's own name.
        let f = FieldInfo {
            surreal_name: Some("given_name".into()),
            ..field("first_name", Kind::String)
        };
        assert_eq!(
            f.sql_for_define("", "t"),
            "DEFINE FIELD given_name ON TABLE t TYPE string;"
        );
    }

    // --- identifier escaping --------------------------------------------------

    #[test]
    fn escape_ident_backticks_only_unsafe_names() {
        // Normal idents — and keywords — stay bare (edge columns `in`/`out` rely
        // on this).
        for bare in ["username", "in", "out", "select", "table_2"] {
            assert_eq!(escape_ident(bare), bare, "`{bare}` should not be escaped");
        }
        // Space, punctuation, or a leading digit forces backticks.
        assert_eq!(escape_ident("first name"), "`first name`");
        assert_eq!(escape_ident("a-b"), "`a-b`");
        assert_eq!(escape_ident("1abc"), "`1abc`");
    }

    #[test]
    fn unsafe_field_and_index_names_are_escaped() {
        // The DB column comes from `sql_name()` (the rename), and it's what gets
        // escaped — not the Rust field name.
        let weird = FieldInfo {
            surreal_name: Some("odd name".into()),
            ..field("odd_name", Kind::String)
        };
        assert_eq!(
            weird.sql_for_define("", "t"),
            "DEFINE FIELD `odd name` ON TABLE t TYPE string;"
        );

        let col = FieldInfo {
            surreal_name: Some("odd col".into()),
            ..field("odd_col", Kind::String)
        };
        let fis: FieldInfos = vec![col].into();
        assert_eq!(
            define_index_ddl("", "t", &index("weird idx", &["odd_col"], false), &fis),
            "DEFINE INDEX `weird idx` ON TABLE t COLUMNS `odd col`;"
        );
    }

    #[test]
    fn relation_endpoint_tables_are_escaped() {
        let ti = TableInfo {
            table_type: Some(relation(&["odd table"], &["section"], false)),
            ..table_info("edge")
        };
        assert_eq!(
            ti.sql_for_define(),
            "DEFINE TABLE edge TYPE RELATION IN `odd table` OUT section;"
        );
    }

    #[test]
    fn write_mode_threads_into_field_definitions() {
        assert_eq!(
            field("name", Kind::String).sql_for_define(" OVERWRITE", "t"),
            "DEFINE FIELD OVERWRITE name ON TABLE t TYPE string;"
        );
    }

    #[test]
    fn option_kind_renders_as_option() {
        let f = field("note", Kind::Either(vec![Kind::None, Kind::String]));
        assert_eq!(
            f.sql_for_define("", "t"),
            "DEFINE FIELD note ON TABLE t TYPE option<string>;"
        );
    }

    #[test]
    fn object_literal_kind_renders_braced_and_sorted() {
        let obj = Kind::Literal(KindLiteral::Object(BTreeMap::from([
            ("b".to_string(), Kind::Bool),
            ("a".to_string(), Kind::String),
        ])));
        assert_eq!(
            field("data", obj).sql_for_define("", "t"),
            "DEFINE FIELD data ON TABLE t TYPE {a: string, b: bool};"
        );
    }

    // --- DEFINE INDEX ---------------------------------------------------------

    #[test]
    fn unique_and_nonunique_indexes() {
        let fis: FieldInfos = vec![field("name", Kind::String)].into();
        assert_eq!(
            define_index_ddl("", "t", &index("uq_t_name", &["name"], true), &fis),
            "DEFINE INDEX uq_t_name ON TABLE t COLUMNS name UNIQUE;"
        );
        assert_eq!(
            define_index_ddl("", "t", &index("idx_t_name", &["name"], false), &fis),
            "DEFINE INDEX idx_t_name ON TABLE t COLUMNS name;"
        );
    }

    #[test]
    fn index_columns_resolve_through_surreal_name() {
        // The index names Rust fields `user`/`role`; they must emit the renamed
        // DB columns `in`/`out`.
        let user = FieldInfo {
            surreal_name: Some("in".into()),
            ..field("user", Kind::Record(vec![]))
        };
        let role = FieldInfo {
            surreal_name: Some("out".into()),
            ..field("role", Kind::Record(vec![]))
        };
        let fis: FieldInfos = vec![user, role].into();
        assert_eq!(
            define_index_ddl(
                "",
                "has_role",
                &index("uq_has_role_in_out", &["user", "role"], true),
                &fis
            ),
            "DEFINE INDEX uq_has_role_in_out ON TABLE has_role COLUMNS in, out UNIQUE;"
        );
    }

    // --- assembly + reserved-name filtering -----------------------------------

    #[test]
    fn full_block_joins_statements_and_threads_write_mode() {
        let ti = TableInfo {
            write_mode: Some(WriteMode::IfNotExists),
            schema_mode: Some(SchemaMode::Schemafull),
            field_infos: vec![id_field(), field("slug", Kind::String)].into(),
            indexes: vec![index("uq_t_slug", &["slug"], true)],
            ..table_info("t")
        };
        assert_eq!(
            ti.sql_for_define(),
            "DEFINE TABLE IF NOT EXISTS t SCHEMAFULL;\n\
             DEFINE FIELD IF NOT EXISTS slug ON TABLE t TYPE string;\n\
             DEFINE INDEX IF NOT EXISTS uq_t_slug ON TABLE t COLUMNS slug UNIQUE;"
        );
    }

    #[test]
    fn id_is_never_emitted_as_a_field() {
        let ti = TableInfo {
            field_infos: vec![id_field(), field("name", Kind::String)].into(),
            ..table_info("t")
        };
        let sql = ti.sql_for_define();
        assert!(
            !sql.contains("DEFINE FIELD id"),
            "id leaked into a field:\n{sql}"
        );
        assert!(sql.contains("DEFINE FIELD name ON TABLE t TYPE string;"));
    }

    #[test]
    fn relation_excludes_id_and_the_in_out_endpoints() {
        let in_f = FieldInfo {
            surreal_name: Some("in".into()),
            ..field("teacher", Kind::Record(vec![]))
        };
        let out_f = FieldInfo {
            surreal_name: Some("out".into()),
            ..field("section", Kind::Record(vec![]))
        };
        let ti = TableInfo {
            table_type: Some(relation(&["teacher"], &["section"], false)),
            field_infos: vec![
                id_field(),
                in_f,
                out_f,
                field("start", Kind::Either(vec![Kind::None, Kind::String])),
            ]
            .into(),
            ..table_info("teaches")
        };
        let sql = ti.sql_for_define();
        assert!(
            !sql.contains("DEFINE FIELD teacher"),
            "`in` endpoint leaked:\n{sql}"
        );
        assert!(
            !sql.contains("DEFINE FIELD section"),
            "`out` endpoint leaked:\n{sql}"
        );
        assert!(!sql.contains("DEFINE FIELD id"), "id leaked:\n{sql}");
        assert!(sql.contains("DEFINE FIELD start ON TABLE teaches TYPE option<string>;"));
    }
}
