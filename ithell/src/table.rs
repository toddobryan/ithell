//! The declaration builder: what only the database needs to know about a
//! model's table (`ITHELL_PLAN.md` box 4, decisions N to S).

use std::fmt;
use std::marker::PhantomData;

use cet::FieldDescriptor;
use cet_storage::StorageDescriptor;
use facet::{Def, Facet, Field, Shape, StructKind, StructType, Type, UserType};
use heck::ToSnakeCase;

/// A table for the model `M`, being declared.
///
/// The usual way to declare one is `tables!`, which checks the same things at
/// compile time. Called directly, each mistake panics instead, at the line
/// that made it:
///
/// ```
/// use cet::Ref;
/// use facet::Facet;
/// use ithell::{OnDelete, TableSpec};
///
/// #[derive(Facet)]
/// struct Source {
///     id: Ref<Source>,
///     name: String,
/// }
///
/// #[derive(Facet)]
/// struct Question {
///     id: Ref<Question>,
///     source: Ref<Source>,
///     #[facet(cet::min = 1)]
///     number: u32,
/// }
///
/// let table = TableSpec::<Question>::new()
///     .with_on_delete("source", OnDelete::Reject)
///     .with_index("number")
///     .build();
/// assert_eq!(table.name(), "question");
/// ```
///
/// A field is named by its facet name, which is the column's: a field
/// written `r#in` is `"in"`, and a renamed field goes by its rename. Only a
/// field of `M` itself can be named, and each setting can be given once per
/// field.
///
/// An edge table is a table with [`relation`](Self::relation): its ends are
/// the model's fields named `in` and `out`.
#[derive(Debug)]
pub struct TableSpec<M> {
    name: Option<String>,
    schemafull: bool,
    relation: bool,
    enforced: bool,
    /// One per field of `M`, in the struct's order, the id included.
    fields: Vec<FieldSpec>,
    _model: PhantomData<fn() -> M>,
}

impl<M: Facet<'static>> TableSpec<M> {
    /// A table for `M`, schemafull, named for `M` in `snake_case`.
    ///
    /// # Panics
    ///
    /// If `M` is not a struct with named fields, if it has no `id: Ref<M>`
    /// (an `Option` of one is refused too: a saved record always has its id),
    /// or if a field's `cet` keys cannot all hold.
    #[track_caller]
    pub fn new() -> Self {
        let model = M::SHAPE;
        let Type::User(UserType::Struct(StructType {
            kind: StructKind::Struct,
            fields,
            ..
        })) = model.ty
        else {
            panic!(
                "`TableSpec<{model}>`: a table's model must be a struct with named fields, \
                 and `{model}` is {}",
                what_it_is(model)
            );
        };
        let Some(id) = fields.iter().find(|field| field.effective_name() == "id") else {
            panic!(
                "`TableSpec<{model}>`: a table's model needs `id: Ref<{model}>`, \
                 and `{model}` has no field `id`"
            );
        };
        assert!(
            ref_target(id.shape()).is_some_and(|target| target.id == model.id),
            "`TableSpec<{model}>`: a table's model needs `id: Ref<{model}>`, \
                 and `{model}`'s `id` has type `{}`",
            id.shape()
        );
        let mut specs = Vec::with_capacity(fields.len());
        for field in fields {
            specs.push(FieldSpec::new(model, field));
        }
        Self {
            name: None,
            schemafull: true,
            relation: false,
            enforced: false,
            fields: specs,
            _model: PhantomData,
        }
    }

    /// Name the table, instead of `M`'s name in `snake_case`.
    #[track_caller]
    pub fn with_name(mut self, name: &str) -> Self {
        if self.name.is_some() {
            Call::new("with_name", name, false).twice();
        }
        self.name = Some(name.to_string());
        self
    }

    /// Let the table hold fields `M` does not have.
    #[track_caller]
    pub fn schemaless(mut self) -> Self {
        assert!(self.schemafull, "`schemaless()` is written twice");
        self.schemafull = false;
        self
    }

    /// Make the table an edge, SurrealDB's `TYPE RELATION`, from the record
    /// in `M`'s field `in` to the one in its field `out`.
    ///
    /// Each end is a `Ref`, or an enum whose every variant holds one `Ref`
    /// for an end that may be in one of several tables. Which tables is
    /// read from the field's type when the table is built. An end may be
    /// indexed and given an assertion, and nothing else: SurrealDB deletes
    /// the edge when either end is deleted, and the end's type is the
    /// relation's.
    #[track_caller]
    pub fn relation(mut self) -> Self {
        assert!(!self.relation, "`relation()` is written twice");
        self.relation = true;
        self
    }

    /// Refuse an edge whose ends are not records that exist: SurrealDB's
    /// `ENFORCED`. Needs [`relation`](Self::relation).
    #[track_caller]
    pub fn enforced(mut self) -> Self {
        assert!(!self.enforced, "`enforced()` is written twice");
        self.enforced = true;
        self
    }

    /// Store `field` as the SurrealQL type `surreal_type`, instead of the one
    /// its Rust type gives it.
    #[track_caller]
    pub fn with_type(mut self, field: &str, surreal_type: &str) -> Self {
        let call = Call::new("with_type", field, true);
        let spec = self.field(&call);
        if spec.surreal_type.is_some() {
            call.twice();
        }
        spec.surreal_type = Some(surreal_type.to_string());
        self
    }

    /// Let `field`, an object, hold keys its type does not declare. Its
    /// type must be declared `object` with [`with_type`](Self::with_type).
    #[track_caller]
    pub fn with_flexible(mut self, field: &str) -> Self {
        let call = Call::new("with_flexible", field, false);
        let spec = self.field(&call);
        if spec.flexible {
            call.twice();
        }
        spec.flexible = true;
        self
    }

    /// How the database computes `field`, which the model marks
    /// `cet_storage::computed`, as a SurrealQL expression: `time::now()`, say.
    #[track_caller]
    pub fn with_computed(mut self, field: &str, expression: &str) -> Self {
        let call = Call::new("with_computed", field, true);
        let model = M::SHAPE;
        let spec = self.field(&call);
        assert!(
            spec.storage.computed,
            "{call}: `{model}`'s `{field}` is not `cet_storage::computed`. A field the database \
                 sets must say so on the model: add `#[facet(cet_storage::computed)]` to it"
        );
        if spec.computed.is_some() {
            call.twice();
        }
        spec.computed = Some(expression.to_string());
        self
    }

    /// A SurrealQL condition `field` must meet, beside those its `cet` keys
    /// give it: for a rule across fields, such as one date after another.
    /// One per field; join several with `AND`.
    #[track_caller]
    pub fn with_assert(mut self, field: &str, condition: &str) -> Self {
        let call = Call::new("with_assert", field, true);
        let spec = self.field(&call);
        if spec.assert.is_some() {
            call.twice();
        }
        spec.assert = Some(condition.to_string());
        self
    }

    /// Index `field`. A `cet_storage::unique` field is indexed already.
    #[track_caller]
    pub fn with_index(mut self, field: &str) -> Self {
        let call = Call::new("with_index", field, false);
        let model = M::SHAPE;
        let spec = self.field(&call);
        assert!(
            !spec.storage.unique,
            "{call}: `{model}`'s `{field}` is `cet_storage::unique`, which indexes it already"
        );
        if spec.index {
            call.twice();
        }
        spec.index = true;
        self
    }

    /// What happens to this record when the one `field` refers to is
    /// deleted. Without it, SurrealDB's default, `IGNORE`.
    ///
    /// `field` is a `Ref`, an `Option`, `Vec` or set of one, or an enum whose
    /// every variant holds only a `Ref`.
    #[track_caller]
    pub fn with_on_delete(mut self, field: &str, on_delete: OnDelete) -> Self {
        let call = Call::new("with_on_delete", field, true);
        let model = M::SHAPE;
        let spec = self.field(&call);
        let shape = spec.field.shape();
        if let Err(why) = holds_only_refs(shape) {
            panic!(
                "{call}: `{model}`'s `{field}` has type `{shape}`{why}, but `on_delete` applies \
                 only to a `Ref`, an `Option`, `Vec` or set of one, or an enum whose every \
                 variant holds only a `Ref`"
            );
        }
        if spec.on_delete.is_some() {
            call.twice();
        }
        spec.on_delete = Some(on_delete);
        self
    }

    /// The finished table, once what needs the whole declaration is checked.
    ///
    /// # Panics
    ///
    /// If a `cet_storage::computed` field has no [`with_computed`](Self::with_computed),
    /// or a [`with_flexible`](Self::with_flexible) field's type is not declared
    /// `object`. For a [`relation`](Self::relation), if `M` has no field `in`
    /// or `out`, if one is not a `Ref` or an enum of them, or if one has a
    /// setting an end cannot have; and [`enforced`](Self::enforced) without
    /// `relation`.
    #[track_caller]
    pub fn build(self) -> Table<M> {
        let model = M::SHAPE;
        assert!(
            self.relation || !self.enforced,
            "`TableSpec<{model}>`: `enforced()` needs `relation()`, since only an edge has ends \
             whose records must exist"
        );
        if self.relation {
            self.check_end("in", "starts from", "IN");
            self.check_end("out", "ends at", "OUT");
        }
        for spec in &self.fields {
            let name = spec.field.effective_name();
            assert!(
                !spec.storage.computed || spec.computed.is_some(),
                "`TableSpec<{model}>`: `{name}` is `cet_storage::computed`, so the database sets \
                     it, but no expression says how; add `with_computed(\"{name}\", …)`"
            );
            assert!(
                !spec.flexible || spec.surreal_type.as_deref() == Some("object"),
                "`TableSpec<{model}>`: `with_flexible(\"{name}\")` needs \
                     `with_type(\"{name}\", \"object\")`, since only an object can be flexible"
            );
        }
        Table {
            entry: TableEntry {
                model,
                name: self
                    .name
                    .unwrap_or_else(|| model.type_identifier.to_snake_case()),
                schemafull: self.schemafull,
                relation: self.relation.then_some(Relation {
                    enforced: self.enforced,
                }),
                fields: self.fields,
            },
            _model: PhantomData,
        }
    }

    /// For a relation: that `M` has the end `name` (`in` or `out`), that it
    /// is a `Ref` or an enum of them, and that nothing is declared on it
    /// that an end cannot have (decision AW). `edge` says what the end is
    /// in a sentence, and `clause` is the relation's for its type.
    #[track_caller]
    fn check_end(&self, name: &str, edge: &str, clause: &str) {
        let model = M::SHAPE;
        let Some(spec) = self
            .fields
            .iter()
            .find(|spec| spec.field.effective_name() == name)
        else {
            let written = if name == "in" { "r#in" } else { name };
            panic!(
                "`TableSpec<{model}>`: `relation()` needs a field named `{name}`, for the record \
                 each edge {edge}, and `{model}` has none; its fields are {}. Write it \
                 `{written}`, or rename a field with `#[facet(rename = \"{name}\")]`",
                self.field_names()
            );
        };
        let shape = spec.field.shape();
        if let Err(why) = end_targets(shape) {
            panic!(
                "`TableSpec<{model}>`: `{model}`'s `{name}` has type `{shape}`{why}, but an end of \
                 an edge is a `Ref`, or an enum whose every variant holds one, since an edge has \
                 exactly one record at each end"
            );
        }
        assert!(
            spec.on_delete.is_none(),
            "`TableSpec<{model}>`: `with_on_delete(\"{name}\", …)` is declared on an end of the \
             edge, and SurrealDB deletes the edge when either end is deleted, so there is nothing \
             to choose"
        );
        assert!(
            spec.surreal_type.is_none(),
            "`TableSpec<{model}>`: `with_type(\"{name}\", …)` is declared on an end of the edge, \
             whose type is the relation's `{clause}`, from the field's own type"
        );
        assert!(
            !spec.storage.computed && spec.computed.is_none(),
            "`TableSpec<{model}>`: `{name}` is an end of the edge, which `RELATE` sets, so it \
             cannot be `cet_storage::computed`"
        );
    }

    /// The field `call` names, for a `with_*` to set.
    ///
    /// # Panics
    ///
    /// If the name has a dot in it, names no field of `M`, or names the id.
    #[track_caller]
    fn field(&mut self, call: &Call<'_>) -> &mut FieldSpec {
        let model = M::SHAPE;
        let name = call.arg;
        assert!(
            !name.contains('.'),
            "{call}: only a field of `{model}` itself can be named, not one inside it"
        );
        let Some(index) = self
            .fields
            .iter()
            .position(|spec| spec.field.effective_name() == name)
        else {
            panic!(
                "{call}: `{model}` has no field `{name}`; its fields are {}",
                self.field_names()
            );
        };
        assert!(
            name != "id",
            "{call}: `id` is `{model}`'s record id, and nothing is declared on it"
        );
        &mut self.fields[index]
    }

    /// Every field's name, in backticks, as a list in a sentence.
    fn field_names(&self) -> String {
        let names: Vec<String> = self
            .fields
            .iter()
            .map(|spec| format!("`{}`", spec.field.effective_name()))
            .collect();
        match names.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => names.concat(),
        }
    }
}

impl<M: Facet<'static>> Default for TableSpec<M> {
    /// [`TableSpec::new`].
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

/// What a declaration says about one field.
#[derive(Clone, Debug)]
pub(crate) struct FieldSpec {
    pub(crate) field: &'static Field,
    /// What the model says about it, read once from its `cet` keys.
    pub(crate) descriptor: FieldDescriptor,
    /// What the model says about storing it, read once from its
    /// `cet_storage` keys.
    pub(crate) storage: StorageDescriptor,
    pub(crate) surreal_type: Option<String>,
    pub(crate) flexible: bool,
    pub(crate) computed: Option<String>,
    pub(crate) assert: Option<String>,
    pub(crate) index: bool,
    pub(crate) on_delete: Option<OnDelete>,
}

impl FieldSpec {
    /// `field` of `model`, with nothing declared on it yet.
    ///
    /// # Panics
    ///
    /// If its `cet` or `cet_storage` keys cannot all hold, with that crate's
    /// reason.
    #[track_caller]
    fn new(model: &Shape, field: &'static Field) -> Self {
        let descriptor = match FieldDescriptor::of(field) {
            Ok(descriptor) => descriptor,
            Err(error) => panic!("`TableSpec<{model}>`: {error}"),
        };
        let storage = match StorageDescriptor::of(field) {
            Ok(storage) => storage,
            Err(error) => panic!("`TableSpec<{model}>`: {error}"),
        };
        Self {
            field,
            descriptor,
            storage,
            surreal_type: None,
            flexible: false,
            computed: None,
            assert: None,
            index: false,
            on_delete: None,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct TableEntry {
    pub(crate) model: &'static Shape,
    pub(crate) name: String,
    pub(crate) schemafull: bool,
    /// `Some` for an edge table, whose ends are its fields `in` and `out`.
    pub(crate) relation: Option<Relation>,
    /// One per field of the model, in the struct's order, the id included.
    pub(crate) fields: Vec<FieldSpec>,
}

/// What makes a table an edge, beside its ends, which its fields hold.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Relation {
    pub(crate) enforced: bool,
}

/// A finished table for the model `M`, from [`TableSpec::build`].
#[derive(Debug)]
pub struct Table<M> {
    pub(crate) entry: TableEntry,
    _model: PhantomData<fn() -> M>,
}

// By hand: a derive would require `M: Clone`, which a table does not need.
impl<M> Clone for Table<M> {
    fn clone(&self) -> Self {
        Self {
            entry: self.entry.clone(),
            _model: PhantomData,
        }
    }
}

impl<M> Table<M> {
    /// The table's name in SurrealDB.
    pub fn name(&self) -> &str {
        &self.entry.name
    }
}

/// What happens to a record when one it refers to is deleted: SurrealDB's
/// `ON DELETE` clause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnDelete {
    /// The delete fails while this record refers to it.
    Reject,
    /// This record is deleted too.
    Cascade,
    /// Nothing happens, and the reference is left pointing at nothing.
    Ignore,
    /// The reference is removed.
    Unset,
    /// A SurrealQL expression runs instead.
    Then(String),
}

/// A `with_*` call as the dev wrote it, which starts each of its messages:
/// `` `with_type("data", …)` ``, `` `with_index("name")` ``.
struct Call<'a> {
    method: &'static str,
    /// The first argument: the field, or for `with_name` the table's name.
    arg: &'a str,
    /// Whether the call takes more than its first argument, shown as `…`.
    more: bool,
}

impl<'a> Call<'a> {
    fn new(method: &'static str, arg: &'a str, more: bool) -> Self {
        Self { method, arg, more }
    }

    /// The panic for a setting given a second time.
    #[track_caller]
    fn twice(&self) -> ! {
        panic!("{self} is written twice")
    }
}

impl fmt::Display for Call<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let more = if self.more { ", …" } else { "" };
        write!(f, "`{}(\"{}\"{more})`", self.method, self.arg)
    }
}

/// The `T` of a `cet::Ref<T>`, or `None` if `shape` is not a `Ref`.
///
/// A `Ref` is known by its declaration (`decl_id`, the same for every `T`
/// within a build), not by its name: any crate can have a type called `Ref`.
pub(crate) fn ref_target(shape: &Shape) -> Option<&'static Shape> {
    (shape.decl_id == <cet::Ref<()>>::SHAPE.decl_id).then(|| shape.type_params[0].shape)
}

/// Whether `shape` holds `Ref`s and nothing else, as `on_delete` needs:
/// a `Ref`, an `Option`, list or set of one, or an enum whose every variant
/// holds exactly one. If not, the part of the message saying why, which is
/// empty when the type alone says it.
fn holds_only_refs(shape: &Shape) -> Result<(), String> {
    if ref_target(shape).is_some() {
        return Ok(());
    }
    let item = match shape.def {
        Def::Option(def) => Some(def.t),
        Def::List(def) => Some(def.t()),
        Def::Set(def) => Some(def.t),
        _ => None,
    };
    if let Some(item) = item {
        return if ref_target(item).is_some() {
            Ok(())
        } else {
            Err(String::new())
        };
    }
    enum_targets(shape).map(drop)
}

/// What an end of an edge refers to: a `Ref`'s `T`, or each variant's of an
/// enum whose every variant holds one `Ref`, in the variants' order. If
/// `shape` is neither, the part of the message saying why, which is empty
/// when the type alone says it.
pub(crate) fn end_targets(shape: &Shape) -> Result<Vec<&'static Shape>, String> {
    match ref_target(shape) {
        Some(target) => Ok(vec![target]),
        None => match enum_targets(shape)? {
            targets if targets.is_empty() => Err(", which has no variants".to_string()),
            targets => Ok(targets),
        },
    }
}

/// Each variant's `Ref` target, for an enum whose every variant holds one
/// `Ref`; or why `shape` is not one, as [`holds_only_refs`] says it.
fn enum_targets(shape: &Shape) -> Result<Vec<&'static Shape>, String> {
    let (Def::Undefined, Type::User(UserType::Enum(enum_type))) = (shape.def, shape.ty) else {
        return Err(String::new());
    };
    let mut targets = Vec::with_capacity(enum_type.variants.len());
    for variant in enum_type.variants {
        let name = variant.name;
        match variant.data.fields {
            [only] => match ref_target(only.shape()) {
                Some(target) => targets.push(target),
                None => {
                    return Err(format!(
                        ", whose variant `{name}` holds a `{}`",
                        only.shape()
                    ));
                }
            },
            [] => return Err(format!(", whose variant `{name}` holds nothing")),
            _ => return Err(format!(", whose variant `{name}` holds more than a `Ref`")),
        }
    }
    Ok(targets)
}

/// How a shape that is not a struct with named fields is described, after
/// "is": "an enum", "a tuple struct".
fn what_it_is(shape: &Shape) -> &'static str {
    match shape.ty {
        Type::User(UserType::Struct(StructType { kind, .. })) => match kind {
            StructKind::TupleStruct => "a tuple struct",
            StructKind::Unit => "a unit struct",
            StructKind::Tuple => "a tuple",
            StructKind::Struct => "a struct",
        },
        Type::User(UserType::Enum(_)) => "an enum",
        Type::User(UserType::Union(_)) => "a union",
        _ => "not a struct",
    }
}
