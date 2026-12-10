//! Proc macros for **ithell**: `storage!`, `tables!` and `relations!`. A
//! storage crate depends on `ithell`, which re-exports them, and not on this
//! crate.
//!
//! All three are function-like and expand where they are written, in the storage
//! crate, which is what lets a table be declared for a model from another
//! crate without anything written on the model (`ITHELL_DECISIONS.md` A
//! and AJ to AQ; the names and the several tables per call, BA).
//!
//! Generated code names every ithell item from the crate's root
//! (`::ithell::TableSpec`, `::ithell::__private::…`).

use proc_macro::TokenStream;

mod storage;
mod suggest;
mod table;

/// Declares the tables of one or more models, in a set declared with
/// [`storage!`](macro@storage).
///
/// ```ignore
/// use crate::Apcsp;
///
/// ithell::tables! {
///     in Apcsp;
///     AcademicYear,
///     QuestionNumber {
///         question => { on_delete: reject },
///         data => { type: "object", flexible },
///         created_at => { computed: "time::now()" },
///         number => { index },
///     },
///     Room {
///         name: "classroom",
///         schemaless,
///     },
/// }
/// ```
///
/// The call starts with `in` and the set, any path to it, and a `;`. Then
/// come the tables, separated by commas, with a trailing comma allowed:
/// each is a model, alone or followed by its `{ … }`.
///
/// Every field of the model is stored, and defined in the schema, whether
/// or not it is named here. Its type, its `ASSERT`s, a `REFERENCE` for a
/// `Ref`, `READONLY` and a `UNIQUE` index all come from its Rust type and
/// its `cet` and `cet_storage` keys. A table's `{ … }` says only what those
/// cannot.
///
/// # The table's keys
///
/// Written `key: value`, or a bare key, beside the fields:
///
/// | Key | Value | Builder call |
/// |---|---|---|
/// | `name` | a string: the table's name | `with_name` |
/// | `schemaless` | none: the table may hold fields the model does not have | `schemaless()` |
///
/// Without `name`, the table is named for the model in `snake_case`
/// (`HTMLPage` is `html_page`).
///
/// # A field's keys
///
/// Written `field => { key: value, … }`, the field named as Rust names it
/// (`r#in`; a renamed field by its Rust name, not its rename):
///
/// | Key | Value | Builder call |
/// |---|---|---|
/// | `type` | a string of SurrealQL: the field's type, instead of the one its Rust type gives it | `with_type` |
/// | `flexible` | none: an object that may hold keys its type does not declare; needs `type: "object"` | `with_flexible` |
/// | `computed` | a string of SurrealQL: how the database computes a field the model marks `cet_storage::computed` | `with_computed` |
/// | `assert` | a string of SurrealQL: a condition beside those the model's keys give, such as one date after another | `with_assert` |
/// | `index` | none: index the field (a `cet_storage::unique` field is indexed already) | `with_index` |
/// | `on_delete` | `reject`, `cascade`, `ignore`, `unset` or `then("…")`: what happens when the record a `Ref` field refers to is deleted | `with_on_delete` |
///
/// Each key may be written once per field, and each field once. Nothing is
/// declared on `id`.
///
/// # What is checked, and when
///
/// At compile time, at the token at fault: a call without its set, or with
/// no table; a model written twice in one call (in two calls, rustc's
/// conflicting impls); an unknown key (with the key it
/// is near), a key or field written twice, a key given the wrong kind of
/// value, `flexible` without `type: "object"`, a field the model does not
/// have or the storage crate cannot see, a model that is not a struct with
/// `id: Ref<Self>`, `computed` on a field the model does not mark
/// `computed` and a `computed` field without it, `index` on a `unique`
/// field, and `on_delete` on a field that holds no `Ref`.
///
/// When `StorageSpec::build` runs, at startup: `cet` keys that cannot hold
/// together, `on_delete` on an enum whose variants do not each hold a
/// `Ref`, and everything `build` checks across tables, such as a `Ref` to a
/// model with no table. Mistakes inside the SurrealQL strings are found
/// only by the database, when it loads the schema.
///
/// # What it expands to
///
/// For each table, the builder calls above, a `HasTable<Set>` impl for the
/// model whose `table()` builds the table once, and the table's entry in
/// the registry that `StorageSpec::with_linked_tables` reads. A table with
/// a mistake is left out, and the others are still declared.
#[proc_macro]
pub fn tables(input: TokenStream) -> TokenStream {
    table::expand(input.into(), table::Macro::Table).into()
}

/// Declares one or more edge tables, SurrealDB's `TYPE RELATION`, in a set
/// declared with [`storage!`](macro@storage).
///
/// ```ignore
/// ithell::relations! {
///     in Apcsp;
///     Teaches {
///         in: Teacher,
///         out: Section,
///         enforced,
///         teacher => { index },
///         section => { index },
///     },
///     IsAssignedTo {
///         in: Assignment,
///         out: Section | Student,
///         enforced,
///     },
/// }
/// ```
///
/// The grammar is [`tables!`](macro@tables)'s, and every key of `tables!`
/// works here too, with three more for the whole table:
///
/// | Key | Value | Builder call |
/// |---|---|---|
/// | `in` | the model each edge starts from, or several as `A \| B` | `relation()` |
/// | `out` | the model each edge ends at, or several as `A \| B` | `relation()` |
/// | `enforced` | none: an edge's ends must be records that exist | `enforced()` |
///
/// `in` and `out` are both required. The model's ends are its fields named
/// `in` and `out`: written `r#in`, or renamed with `#[facet(rename =
/// "in")]`, so that the field keeps the name of what it holds. An end is a
/// `Ref` to the model its key names, or for several, an enum whose every
/// variant holds one `Ref`, one to each model the key names, in any order.
///
/// An end is named in the body by its Rust name, like any field
/// (`teacher => { index }` for a field renamed `in`). It may take `index`
/// and `assert`, and nothing else: SurrealDB deletes an edge when either
/// end is deleted, so `on_delete` means nothing on one; its type is the
/// relation's `IN` or `OUT`; and `RELATE` sets it, so it is not `computed`.
///
/// # What is checked, and when
///
/// At compile time, beside everything `tables!` checks: `in` or `out`
/// missing or written twice, a model written twice in one end, a key that
/// is not a model, a model with no field named `in` or `out`, and
/// `on_delete`, `type` or `computed` on an end.
///
/// When the table is first built, at startup: that each end is a `Ref` or
/// an enum of them, and refers to exactly the models its key names. A
/// field's type cannot be read at compile time, since facet keeps it behind
/// a function pointer.
#[proc_macro]
pub fn relations(input: TokenStream) -> TokenStream {
    table::expand(input.into(), table::Macro::Relation).into()
}

/// Declares a storage crate's set of tables, and the conversions for the
/// types ithell does not store itself.
///
/// ```ignore
/// // src/lib.rs
/// ithell::storage! {
///     /// apcsp's tables.
///     pub struct Apcsp;
///     Language => String { write: language_code, read: language_from_code },
/// }
///
/// // in any module, as many calls as it likes
/// ithell::tables! { in crate::Apcsp; AcademicYear, Term }
/// ```
///
/// The struct is a unit struct, written with whatever attributes and
/// visibility it needs. Each conversion is `T => R { write: …, read: … }`,
/// the arguments of `StorageSpec::with_conversion::<T, R>(write, read)`:
/// `write` is a `fn(&T) -> R` and `read` a `fn(R) -> Result<T, String>`,
/// a path to a function or a closure that captures nothing.
///
/// `StorageSpec::new().with_linked_tables::<Apcsp>()` then adds every table
/// declared in `Apcsp`, by [`tables!`](macro@tables) and
/// [`relations!`](macro@relations), and every conversion here.
#[proc_macro]
pub fn storage(input: TokenStream) -> TokenStream {
    storage::expand(input.into()).into()
}
