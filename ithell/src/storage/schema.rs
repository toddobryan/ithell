//! The schema: a `DEFINE TABLE`, its `DEFINE FIELD`s and its `DEFINE
//! INDEX`es for every table (`ITHELL_PLAN.md` box 6, decisions AB to AI in
//! `ITHELL_DECISIONS.md`). A field's type comes from the same [`classify`]
//! as the walks, so the schema describes what the walk writes.

use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt::Write as _;

use cet::{Bound, Constraints, Email};
use cet_storage::StorageDescriptor;
use facet::{ConstTypeId, Facet, Field, Shape, Variant};
use surrealdb_types::{Table, ToSql};

use super::Storage;
use super::kind::{Form, Kind, classify, holds_one_value};
use super::path::Path;
use crate::OnDelete;
use crate::table::{FieldSpec, TableEntry, end_targets};

impl Storage {
    /// SurrealQL that defines every table, for a database to run before
    /// anything is stored: one block per table, sorted by its name, each
    /// headed by a `-- name` comment, with a blank line between blocks.
    ///
    /// ```
    /// use cet::Ref;
    /// use facet::Facet;
    /// use ithell::{StorageSpec, TableSpec};
    ///
    /// #[derive(Facet)]
    /// struct Room {
    ///     id: Ref<Room>,
    ///     #[facet(cet_storage::unique)]
    ///     name: String,
    ///     #[facet(cet::min = 1)]
    ///     seats: u16,
    /// }
    ///
    /// let storage = StorageSpec::new()
    ///     .with_table(TableSpec::<Room>::new().build())
    ///     .build();
    /// assert_eq!(
    ///     storage.schema(),
    ///     "-- room\n\
    ///      DEFINE TABLE room SCHEMAFULL;\n\
    ///      DEFINE FIELD name ON TABLE room TYPE string ASSERT $value != \"\";\n\
    ///      DEFINE FIELD seats ON TABLE room TYPE int ASSERT $value >= 1 AND $value <= 65535;\n\
    ///      DEFINE INDEX uq_room_name ON TABLE room COLUMNS name UNIQUE;\n",
    /// );
    /// ```
    ///
    /// A field's type is its Rust type's, unless
    /// [`with_type`](crate::TableSpec::with_type) replaces it: an `Option`
    /// is `option<…>`, a `Ref` is a `record` and a `REFERENCE`, a struct is
    /// an object literal, and every integer is an `int` with its type's
    /// range as an `ASSERT`. Its `cet` constraints are `ASSERT`s too, all
    /// but `pattern` and `check`, and text may not be empty, since empty
    /// text is `None`. A constraint, or a `Ref`, inside a nested struct or a
    /// list is left to the app.
    ///
    /// # Panics
    ///
    /// If a `cet::min` or `cet::max` cannot be written as a value, which
    /// only a bound holding a `Ref` with no key could cause.
    pub fn schema(&self) -> String {
        let mut tables: Vec<&TableEntry> = self.tables.values().collect();
        tables.sort_by(|a, b| a.name.cmp(&b.name));
        let blocks: Vec<String> = tables.into_iter().map(|t| self.define(t)).collect();
        if blocks.is_empty() {
            String::new()
        } else {
            blocks.join("\n\n") + "\n"
        }
    }

    /// One table's block.
    fn define(&self, table: &TableEntry) -> String {
        let name = escape(&table.name);
        let mode = if table.schemafull {
            "SCHEMAFULL"
        } else {
            "SCHEMALESS"
        };
        let relation = match table.relation {
            Some(relation) => format!(
                " TYPE RELATION IN {} OUT {}{}",
                self.end_tables(table, "in"),
                self.end_tables(table, "out"),
                if relation.enforced { " ENFORCED" } else { "" }
            ),
            None => String::new(),
        };
        let mut lines = vec![
            format!("-- {}", table.name),
            format!("DEFINE TABLE {name} {mode}{relation};"),
        ];
        // An edge's ends are defined by its `TYPE RELATION`, and SurrealDB
        // refuses a `DEFINE FIELD` for one; an end's assertion is added to
        // the field SurrealDB defined (decision AV).
        let mut ends = Vec::new();
        for spec in &table.fields {
            let field = spec.field.effective_name();
            if field == "id" {
                continue;
            }
            if table.relation.is_some() && (field == "in" || field == "out") {
                if let Some(assertion) = self.assertion(table, spec) {
                    ends.push(format!(
                        "ALTER FIELD {} ON TABLE {name} ASSERT {assertion};",
                        escape(field)
                    ));
                }
                continue;
            }
            lines.push(self.define_field(table, &name, spec));
        }
        lines.extend(ends);
        lines.extend(indexes(table, &name));
        lines.join("\n")
    }

    /// The tables an edge's end `name` may be in, as its `IN` or `OUT`
    /// writes them: one, or several joined with ` | `, in the order of the
    /// enum's variants.
    fn end_tables(&self, table: &TableEntry, name: &str) -> String {
        let spec = table
            .fields
            .iter()
            .find(|spec| spec.field.effective_name() == name)
            .expect("`TableSpec::build` checked that an edge has both ends");
        let targets = end_targets(spec.field.shape())
            .expect("`TableSpec::build` checked that each end refers to tables");
        let names: Vec<String> = targets
            .into_iter()
            .map(|target| {
                let table = self
                    .tables
                    .get(&target.id)
                    .expect("`.build()` checked that every `Ref`'s model has a table");
                escape(&table.name)
            })
            .collect();
        names.join(" | ")
    }

    /// A field's `DEFINE FIELD`, its clauses in the oracle's order: `TYPE`,
    /// `FLEXIBLE`, `READONLY`, `VALUE`, `ASSERT`, `REFERENCE`.
    fn define_field(&self, table: &TableEntry, table_name: &str, spec: &FieldSpec) -> String {
        let field = spec.field;
        let shape = field.shape();
        let (surreal_type, flexible) = if let Some(declared) = &spec.surreal_type {
            (declared.clone(), spec.flexible)
        } else {
            let mut writer = TypeWriter {
                storage: self,
                holding: HashSet::new(),
                flexible: false,
            };
            let surreal_type = writer.surreal_type(shape);
            (surreal_type, writer.flexible || spec.flexible)
        };
        let mut line = format!(
            "DEFINE FIELD {} ON TABLE {table_name} TYPE {surreal_type}",
            escape(field.effective_name())
        );
        if flexible {
            line.push_str(" FLEXIBLE");
        }
        if spec.storage.readonly {
            line.push_str(" READONLY");
        }
        if let Some(expression) = &spec.computed {
            let _ = write!(line, " VALUE {expression}");
        }
        if let Some(assertion) = self.assertion(table, spec) {
            let _ = write!(line, " ASSERT {assertion}");
        }
        if self.only_records(shape) {
            line.push_str(" REFERENCE");
            if let Some(on_delete) = &spec.on_delete {
                let _ = write!(line, " ON DELETE {}", on_delete_sql(on_delete));
            }
        }
        line.push(';');
        line
    }

    /// The field's `ASSERT`, if it has one (decision AE): Ithell's parts,
    /// joined with `AND` and held only when an `Option` is not `NONE`, then
    /// the declaration's `with_assert`.
    fn assertion(&self, table: &TableEntry, spec: &FieldSpec) -> Option<String> {
        let (shape, optional) = self.value_shape(spec.field.shape());
        let mut parts = Vec::new();
        // Ithell's half of "empty text is `None`".
        if shape.id == String::SHAPE.id || shape.id == <Cow<'static, str>>::SHAPE.id {
            parts.push(r#"$value != """#.to_string());
        }
        // A `cet::min` replaces the integer type's lowest value, and a
        // `cet::max` its highest: a bound is a value of the type.
        let (mut lower, mut upper) = int_range(shape).unwrap_or_default();
        let mut measures = Vec::new();
        match spec.descriptor.constraints {
            Some(Constraints::Ordered { min, max }) => {
                if let Some(min) = min {
                    lower = Some(self.bound(table, spec, min, "min"));
                }
                if let Some(max) = max {
                    upper = Some(self.bound(table, spec, max, "max"));
                }
            }
            // `pattern` is the app's: HTML's syntax is not SurrealDB's
            // (decision F).
            Some(Constraints::Text {
                min_length,
                max_length,
                pattern: _,
            }) => push_bounds(&mut measures, "string::len($value)", min_length, max_length),
            Some(Constraints::Collection {
                min_items,
                max_items,
            }) => push_bounds(&mut measures, "array::len($value)", min_items, max_items),
            None => {}
        }
        parts.extend(lower.map(|lower| format!("$value >= {lower}")));
        parts.extend(upper.map(|upper| format!("$value <= {upper}")));
        parts.extend(measures);
        if shape.id == Email::SHAPE.id {
            parts.push("string::is_email($value)".to_string());
        }
        let own = match (parts.as_slice(), optional) {
            ([], _) => None,
            (_, false) => Some(parts.join(" AND ")),
            ([only], true) => Some(format!("$value IS NONE OR {only}")),
            (_, true) => Some(format!("$value IS NONE OR ({})", parts.join(" AND "))),
        };
        match (own, &spec.assert) {
            (None, None) => None,
            (Some(own), None) => Some(own),
            (None, Some(dev)) => Some(dev.clone()),
            (Some(own), Some(dev)) if optional => Some(format!("({own}) AND ({dev})")),
            (Some(own), Some(dev)) => Some(format!("{own} AND ({dev})")),
        }
    }

    /// A `cet::min` or `cet::max`, written by the walk and printed as
    /// SurrealQL.
    fn bound(&self, table: &TableEntry, spec: &FieldSpec, bound: Bound, key: &str) -> String {
        let mut path = Path::new(table.model);
        path.field(spec.field.name, |path| {
            match self.write(bound.peek(), path, false) {
                Ok(value) => value.to_sql(),
                Err(problem) => panic!("`Storage::schema`: `cet::{key}`: {problem}"),
            }
        })
    }

    /// The shape whose value is stored for `shape`, through what stores a
    /// value as what it holds, and whether an `Option` was on the way.
    fn value_shape(&self, mut shape: &'static Shape) -> (&'static Shape, bool) {
        let mut optional = false;
        loop {
            shape = match classify(self, shape) {
                Kind::Option(inner) => {
                    optional = true;
                    inner
                }
                Kind::Pointer(inner) => inner,
                Kind::Newtype(field) => field.shape(),
                Kind::Conversion(conversion) => conversion.stored,
                _ => return (shape, optional),
            };
        }
    }

    /// Whether `shape` holds records and nothing else, which is the only
    /// type SurrealDB lets be a `REFERENCE` (decisions R and AF).
    fn only_records(&self, shape: &'static Shape) -> bool {
        match classify(self, shape) {
            Kind::Ref { .. } | Kind::RefEnum(_) => true,
            Kind::Option(inner)
            | Kind::List(inner)
            | Kind::Set(inner)
            | Kind::Array(inner, _)
            | Kind::Pointer(inner) => self.only_records(inner),
            Kind::Newtype(field) => self.only_records(field.shape()),
            Kind::Conversion(conversion) => self.only_records(conversion.stored),
            _ => false,
        }
    }
}

/// A field's type, and whether it holds an `object` whose keys nothing
/// defines, which a schemafull table refuses unless the field is
/// `FLEXIBLE`.
struct TypeWriter<'s> {
    storage: &'s Storage,
    /// The structs and enums being written, to stop at one that holds
    /// itself, which has no literal type.
    holding: HashSet<ConstTypeId>,
    flexible: bool,
}

impl TypeWriter<'_> {
    fn surreal_type(&mut self, shape: &'static Shape) -> String {
        let storage = self.storage;
        match classify(storage, shape) {
            Kind::Conversion(conversion) => self.surreal_type(conversion.stored),
            Kind::Ref { target } => record(storage, target),
            Kind::Email => "string".to_string(),
            Kind::Leaf(leaf) => leaf.surreal.to_string(),
            Kind::Option(inner) => format!("option<{}>", self.surreal_type(inner)),
            Kind::List(item) | Kind::Set(item) => format!("array<{}>", self.surreal_type(item)),
            Kind::Array(item, length) => format!("array<{}, {length}>", self.surreal_type(item)),
            Kind::Map { .. } => self.object(),
            Kind::Pointer(inner) => self.surreal_type(inner),
            Kind::Newtype(field) => self.surreal_type(field.shape()),
            Kind::Struct(fields) => self.holding(shape, |writer| writer.fields(None, fields)),
            Kind::RefEnum(variants) => variants
                .iter()
                .map(|variant| {
                    let target = crate::table::ref_target(variant.data.fields[0].shape())
                        .expect("every variant of a `Kind::RefEnum` holds a `Ref`");
                    record(storage, target)
                })
                .collect::<Vec<_>>()
                .join(" | "),
            Kind::Enum(form, variants) => {
                self.holding(shape, |writer| writer.enumeration(form, variants))
            }
            Kind::Password
            | Kind::Tuple
            | Kind::TupleStruct
            | Kind::TupleVariant(_)
            | Kind::UntaggedWithData(_)
            | Kind::Unsupported => panic!(
                "`Storage::schema`: `{shape}` should have been refused by `.build()` (a bug in \
                 ithell, not in your code; please report it)"
            ),
        }
    }

    /// An object with keys nothing defines: a map, or a type holding itself.
    fn object(&mut self) -> String {
        self.flexible = true;
        "object".to_string()
    }

    /// `write`'s type for `shape`, or `object` if `shape` is already being
    /// written, inside itself.
    fn holding(
        &mut self,
        shape: &'static Shape,
        write: impl FnOnce(&mut Self) -> String,
    ) -> String {
        if !self.holding.insert(shape.id) {
            return self.object();
        }
        let written = write(self);
        self.holding.remove(&shape.id);
        written
    }

    /// An object literal of `fields`, after `tag` if there is one.
    fn fields(&mut self, tag: Option<(&str, &str)>, fields: &'static [Field]) -> String {
        let mut entries = Vec::new();
        if let Some((key, name)) = tag {
            entries.push(format!("{}: {}", escape(key), literal(name)));
        }
        for field in fields {
            entries.push(format!(
                "{}: {}",
                escape(field.effective_name()),
                self.surreal_type(field.shape())
            ));
        }
        format!("{{{}}}", entries.join(", "))
    }

    /// What a variant holds, as the walk writes it: an empty object for a
    /// unit variant, the value for one unnamed value, an object of named
    /// fields.
    fn payload(&mut self, variant: &'static Variant) -> String {
        if holds_one_value(variant) {
            self.surreal_type(variant.data.fields[0].shape())
        } else {
            self.fields(None, variant.data.fields)
        }
    }

    /// An enum, as a union with one alternative per variant (ithell V).
    fn enumeration(&mut self, form: Form, variants: &'static [Variant]) -> String {
        let alternatives: Vec<String> = variants
            .iter()
            .map(|variant| {
                let name = variant.effective_name();
                match form {
                    Form::Names => literal(name),
                    Form::External => format!("{{{}: {}}}", escape(name), self.payload(variant)),
                    Form::Adjacent { tag, content } => format!(
                        "{{{}: {}, {}: {}}}",
                        escape(tag),
                        literal(name),
                        escape(content),
                        self.payload(variant)
                    ),
                    Form::Internal { tag } => self.fields(Some((tag, name)), variant.data.fields),
                }
            })
            .collect();
        alternatives.join(" | ")
    }
}

/// `record<table>` for `target`'s table.
fn record(storage: &Storage, target: &'static Shape) -> String {
    let table = storage
        .tables
        .get(&target.id)
        .expect("`.build()` checked that every `Ref`'s model has a table");
    format!("record<{}>", escape(&table.name))
}

/// The lowest and highest value of an integer type, each left out where it
/// is `int`'s own, or `None` for a type that is not an integer.
fn int_range(shape: &Shape) -> Option<(Option<String>, Option<String>)> {
    macro_rules! of {
        ($($ty:ty),*) => {$(
            if shape.id == <$ty as Facet<'static>>::SHAPE.id {
                let min = i128::try_from(<$ty>::MIN).expect("every integer type fits an i128");
                let max = i128::try_from(<$ty>::MAX).expect("every integer type fits an i128");
                return Some((
                    (min > i128::from(i64::MIN)).then(|| min.to_string()),
                    (max < i128::from(i64::MAX)).then(|| max.to_string()),
                ));
            }
        )*};
    }
    of!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);
    None
}

/// `measure >= min` and `measure <= max`, for those given.
fn push_bounds(parts: &mut Vec<String>, measure: &str, min: Option<usize>, max: Option<usize>) {
    if let Some(min) = min {
        parts.push(format!("{measure} >= {min}"));
    }
    if let Some(max) = max {
        parts.push(format!("{measure} <= {max}"));
    }
}

/// An index's name, `uq_<table>_<columns>` for a unique one and
/// `idx_<table>_<columns>` for any other, `columns` as the table stores
/// them (decision AH). `QueryError::Refused` rebuilds these names to find a
/// `UNIQUE` refusal's fields.
pub(super) fn index_name(table: &TableEntry, columns: &[&str], unique: bool) -> String {
    let prefix = if unique { "uq" } else { "idx" };
    format!("{prefix}_{}_{}", table.name, columns.join("_"))
}

/// The column a `unique_together` stores for its field `name`, a Rust
/// name: the field's own name in the table, or `name` itself if the model
/// has no such field.
pub(super) fn stored_column(table: &TableEntry, name: &'static str) -> &'static str {
    table
        .fields
        .iter()
        .find(|spec| spec.field.name == name)
        .map_or(name, |spec| spec.field.effective_name())
}

/// The table's indexes, in the oracle's order: each `unique_together` as
/// written, then each field's own, in the struct's order (decision AE).
fn indexes(table: &TableEntry, table_name: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut index = |columns: &[&str], unique: bool| {
        let name = index_name(table, columns, unique);
        let columns: Vec<String> = columns.iter().map(|column| escape(column)).collect();
        let unique = if unique { " UNIQUE" } else { "" };
        lines.push(format!(
            "DEFINE INDEX {} ON TABLE {table_name} COLUMNS {}{unique};",
            escape(&name),
            columns.join(", ")
        ));
    };
    for together in StorageDescriptor::unique_together(table.model) {
        let columns: Vec<&str> = together
            .iter()
            .map(|name| stored_column(table, name))
            .collect();
        index(&columns, true);
    }
    for spec in &table.fields {
        let name = spec.field.effective_name();
        if spec.storage.unique {
            index(&[name], true);
        }
        if spec.index {
            index(&[name], false);
        }
    }
    lines
}

fn on_delete_sql(on_delete: &OnDelete) -> String {
    match on_delete {
        OnDelete::Reject => "REJECT".to_string(),
        OnDelete::Cascade => "CASCADE".to_string(),
        OnDelete::Ignore => "IGNORE".to_string(),
        OnDelete::Unset => "UNSET".to_string(),
        OnDelete::Then(expression) => format!("THEN {expression}"),
    }
}

/// A name as SurrealQL writes an identifier: bare where it can be, a
/// keyword included, in backticks otherwise. SurrealDB's own escaping,
/// reached through `Table`, as surreal-table did.
fn escape(name: &str) -> String {
    Table::new(name).to_sql()
}

/// A string literal, in single quotes as the oracle writes one.
fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}
