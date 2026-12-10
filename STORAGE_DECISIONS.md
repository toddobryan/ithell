# STORAGE_DECISIONS: building `StorageSpec` and `Storage`

**Status: 2026-12-07. Built (`STORAGE_PLAN.md` boxes 1 to 12). F, G and H
DECIDED by Todd; A to E built as proposed, with the changes below.** Written by Claude at Todd's request, from
Claude's outline in chat the same day. This is how `ITHELL_PLAN.md` box 5
is built. What it builds, the API and every message, was decided in
`ITHELL_DECISIONS.md` T to AA and is not reopened here; those are cited as
"ithell T" and so on, and this file's own letters start again at A. The
work is `STORAGE_PLAN.md`.

## What changed while building

1. **A: the write closure** is `for<'m> Fn(Peek<'m, 'static>) -> Value`,
   since `peek.get::<T>()` needs the value's lifetime to be `'static`.
   `Conversion` is `pub(crate)`. `TableEntry`'s `name` and `schemafull`,
   and `ref_target`, are `pub(crate)` too, and `table_spec.rs` is now
   `table.rs`.
2. **B: one more refusal** (Todd, 2026-12-07): an internally tagged enum
   with a variant holding one unnamed value has nowhere to put its tag,
   so it is refused as "cannot convert" (message 1's note). Flatten and
   skip are refused by the check as it walks a struct's fields, not by
   `classify`, since they are on the field, not its type.
3. **C: `Cow<'static, str>` is read by its own `from_value`,** like every
   other leaf, not as a `String` set as `Cow::Owned`. A value of the right
   kind that the oracle still refuses, if it is not a number, gets
   message 29.
4. **D: a third kind of problem,** facet-reflect refusing a step the walk
   thought sound, is message 30, not a panic, since it can happen while
   serving a request (Todd, 2026-12-07).
5. **E: the duplicate checks run first.** `.build()` refuses two tables
   with one name, or one model with two, before it checks any model. A
   walk that meets a refused shape (which the check should have stopped)
   reruns the check from there for its message.
6. **`with_conversion` and `.build()` are `#[track_caller]`,** as
   `TableSpec`'s methods are, so a panic points at the dev's line
   (`storage_spec_caller.rs`).

7. **A conversion is to a Rust type `R`** (`ITHELL_DECISIONS.md` AD,
   built 2026-12-07, after box 5): `with_conversion::<T, R>(fn(&T) -> R,
   fn(R) -> Result<T, String>)`. `Conversion` keeps `R`'s shape, and its
   closures take the `Storage` and the path, to walk `R`. The check walks
   `R` with a `seen` set of its own (a type met outside it was checked
   without AD's refusal), knowing which conversion it is inside, so it can
   refuse a converted type there (messages 31 and 32). Decision 6 below
   and API point 1 describe the first version.

## Settled elsewhere, not reopened here

1. **The API** (ithell T): `StorageSpec::new()`, `.with_table(Table<M>)`,
   `.with_conversion::<T>(fn(&T) -> Value, fn(Value) -> Result<T, String>)`,
   `.build() -> Storage`, then `storage.to_value(&t) -> Result<Value,
   WriteError>` and `storage.from_value::<T>(value) -> Result<T,
   ReadError>`, for any `T: Facet<'static>`.
2. **The checks run at `.build()`, and panic** (ithell U). Tables and
   conversions may come in any order. A conversion given twice panics in
   `with_conversion` itself, since the test for it never calls `.build()`.
3. **What is converted, and how** (ithell V), what is never stored (W),
   strict reading (Y), and errors with a path (Z).
4. **Flatten and skip are refused** (ithell U, Todd 2026-12-07): any
   field with facet's `flatten`, `skip`, `skip_serializing`,
   `skip_deserializing` or `skip_serializing_if`.
5. **Paths are spelled as formoxus spells them** (ithell Z, Todd
   2026-12-07): `.name`, `[2]`, `["k"]`, `[]` at `.build()`, and `$Name`
   for a variant, with fields and variants by their Rust names (H).
6. **Tuples and untagged enums with data are refused** (ithell V and U,
   Todd 2026-12-07; F and G here).
7. **The tests are written.** `ithell/tests/storage.rs` (44 now) and
   `storage_spec.rs` (28 now) say what a dev sees, and every message in them
   was approved by Todd. They are the specification; this file is about
   how to meet it.

## What reading the dependencies found

Found by Claude, 2026-12-07, reading facet-reflect 0.46.5, facet-core
0.46.5 and surrealdb-types 4.0.2, and probing facet's attributes in a
scratch crate.

1. **`unsafe` is forbidden in this workspace** (`unsafe_code = "forbid"`
   in `Cargo.toml`, which no `#[allow]` can override). That rules out
   every facet-reflect call that makes a `Partial` from a bare
   `&'static Shape` (`Partial::alloc_shape`, `TypePlanCore::from_shape`)
   or moves a value into one (`set_shape`, `set_from_peek`). A `Partial`
   can only be made safely for a type known at compile time:
   `Partial::alloc_owned::<T>()`, which gives a `Partial<'static, false>`.
   formoxus has no `unsafe` either: it makes one `Partial` for the whole
   model and fills it from its form's nodes, where every choice is already
   made. That is why untagged enums with data are refused (F).
2. **Every `Partial` method takes `self` and returns `Result<Self, _>`.**
   A step that fails uses the `Partial` up, so a read cannot back out of a
   wrong guess and try another.
3. **The oracle writes every integer as `Number::Int`**, or as `Decimal`
   once a `u64` or `usize` is past `i64::MAX`; `f32` and `f64` as
   `Number::Float`. `Number` also has width variants (`I8`, `U64` and so
   on), but the oracle never writes them, and `Number`'s `PartialEq` widens
   before comparing, so a test could not tell if the walk did.
4. **`Cow<'static, str>` is `Def::Pointer` to `str`**, which is unsized,
   so a `Partial` cannot build what it points to.
5. **`Email` and `Password` are `#[facet(transparent)]`** around a
   `String` (the shape's `inner`). `Email` also has an invariant
   (`Email::is_valid`).
6. **`Ref<T>` is a struct with two fields,** `key: String` and
   `_data: PhantomData<fn() -> T>`. `T` is the first of the shape's
   `type_params`, and every `Ref` shares one `decl_id`, which is how
   `ref_target` in `table_spec.rs` (now `table.rs`) knows one.
7. **`#[facet(skip)]` sets both** the skip-serializing and the
   skip-deserializing flags, so a check that asks those two first names the
   wrong attribute. `FieldFlags::SKIP` has to be asked first.
8. **A shape's `id` is a `ConstTypeId`, which is `Hash` and `Eq`,** so it
   can key a `HashMap`. Enums carry `shape.tag`, `shape.content` and
   `shape.is_untagged()`, and each variant has `effective_name()`, the name
   after `rename_all`.

## Decisions

**A. What `StorageSpec` and `Storage` hold. PROPOSED.**

```rust
pub struct StorageSpec {
    tables: Vec<TableEntry>,
    conversions: HashMap<ConstTypeId, Conversion>,
}

pub struct Storage {
    tables: HashMap<ConstTypeId, TableEntry>,
    conversions: HashMap<ConstTypeId, Conversion>,
    checked: HashSet<ConstTypeId>,
}

pub(crate) struct TableEntry {
    model: &'static Shape,
    name: String,
    schemafull: bool,
    fields: Vec<FieldSpec>,
}

struct Conversion {
    shape: &'static Shape,
    write: Box<dyn Fn(Peek<'_, '_>) -> Value + Send + Sync>,
    read: Box<dyn Fn(Value, Partial<'static, false>)
        -> Result<Partial<'static, false>, String> + Send + Sync>,
}
```

Why each one:

1. **`StorageSpec.tables` is a `Vec`, in the order given.** Two tables for
   one model, and two tables with one name, are refused at `.build()`
   (ithell U), and the message names both models ("`` `Source` and
   `Origin` both have the table `source` ``"), so both entries have to be
   kept until then. A map would quietly drop one.
2. **`StorageSpec.conversions` is a map from the type's `Shape.id`.** A
   second conversion for a type panics at once, in `with_conversion`, so
   the map's `insert` is the check.
3. **`Storage.tables` is a map from the model's `Shape.id`.** The walk
   asks it three things: which table a `Ref<T>`'s `T` has, whether the type
   being written is a table's model (so its empty `id` is left out), and
   whether that table is schemaless (so unknown top-level keys are kept).
   Shapes are compared by `id`, never by address: cet's box 1 found one
   type's shape at two addresses.
4. **`Storage.checked` is every shape `.build()`'s check reached.**
   `to_value` and `from_value` take any type, and a type no table holds is
   checked when it is converted (ithell U). With this set they skip the
   check for every type `.build()` already passed, and run it only for one
   it never saw.
5. **`TableEntry` is `Table<M>` without the `M`.** `StorageSpec` holds
   tables for many models, so it cannot be generic. `FieldSpec` is already
   not generic, so the simplest shape is for `Table<M>` to wrap a
   `TableEntry` and a `PhantomData`, and `with_table` to unwrap it. Box 6
   (the schema) reads the fields from there, so they are kept.
6. **A `Conversion` is two boxed closures** that wrap the dev's function
   pointers, made in `with_conversion::<T>` where `T` is known: `write`
   calls `peek.get::<T>()` and then the dev's function, and `read` calls
   the dev's function and then `partial.set(t)`. `shape` is kept for
   messages.

Two traps here. **`Send + Sync`**: apcsp's server will share one `Storage`
across threads, so every closure must be `Send + Sync`, and nothing in
`Storage` may be a `RefCell` (so `checked` is filled at `.build()` and
never grows later). **`Debug`**: the workspace warns on a public type
without `Debug` (`missing_debug_implementations`), and a boxed closure is
not `Debug`, so `Conversion` needs a hand-written one that prints its
shape.

**B. One function sorts a shape, for the check, the write and the read.
PROPOSED.** A `Kind` enum and a `classify(storage, shape) -> Kind`
function say what a shape is to the walk. The check at `.build()`, the
write walk and the read walk each match on `Kind` and on nothing else.
That way a type is handled the same three times or refused the same three
times, and adding a type is one new arm in one place
(`feedback_one_function_not_two.md`). The order of the tests is the
decision, since the first match wins:

1. A registered conversion, by `Shape.id`. It comes first so that it
   overrides everything below it, the walk's own handling included: that
   is how `Language` is written as its code.
2. `Password`, by `Shape.id`: refused (ithell W).
3. `Ref<T>`, by `decl_id` (`ref_target`, made `pub(crate)`), with `T`'s
   table looked up here.
4. `Email`, by `Shape.id`. It has to come before the transparent newtype
   below, or it would be read as a plain `String` and its own message
   ("`` "bogus" is not an email address ``") would never be given.
5. A leaf, from a table keyed by `Shape.id` (decision C).
6. A container, from `shape.def`: `Option`, a list (`Vec`), an array
   (`[T; N]`), a set, a map (refused unless its keys are `String`), and a
   pointer (`Box`, `Arc`, `Rc`).
7. A struct, from `shape.ty`: with named fields, an object; with one
   unnamed field (`Markdown`), what it holds; a tuple, or a struct with two
   or more unnamed fields, refused (G). A field with `flatten` or any
   `skip` is refused here.
8. An enum, from `shape.ty`. First, any variant holding two or more
   unnamed values is refused (G). Then, in this order: every variant
   holding exactly one `Ref` (the bare record; refused if two variants
   point to one table); every variant a unit variant, with no attribute or
   with `untagged` (the variant's name); `untagged` with any variant
   holding data, refused (F); `tag` with `content`; `tag` alone; otherwise
   external.
9. Anything else: cannot be converted.

**C. Leaves are written by the oracle's own impls. PROPOSED.** The
leaves are `bool`, every integer, `f32`, `f64`, `String`,
`Cow<'static, str>`, and chrono's `DateTime<Utc>`, `NaiveDate`,
`NaiveTime` and `NaiveDateTime`. Each is a row in one table, made by a
small `macro_rules!`, holding its shape, a write function and a read
function. The write function is `peek.get::<X>()?.clone().into_value()`,
the oracle's own `SurrealValue` impl, so a leaf agrees with the oracle by
construction instead of by care. This is not an impl on a model, so it
does not break the one-walk rule (CLAUDE.md rule 3).

Reading cannot simply call the oracle's `from_value`, because the
messages are Ithell's. So the read function first checks the `Value`'s
kind, which gives "expected a string, found a number", and then calls
`X::from_value`. A number that is the right kind but fails is one that
does not fit, which gives "`` 300 does not fit in a `u8` ``". A small
helper names a `Value`'s kind for these messages ("a string", "a number",
"a datetime", "a record", "an object", "an array", and so on).

`Cow<'static, str>` is a leaf, not a pointer, because of finding 4: it is
read as a `String` and set as `Cow::Owned`.

**D. Errors are one value per problem, with two `Display` forms.
PROPOSED.** The approved messages come in two forms: most put a colon
after the path ("`` `Source.name`: expected a string, found a number ``"),
but the ones that say what a field is have none ("`` `Wide.big` has type
`u128`, which… ``", "`` `Orphan.target` refers to `Lonely`, which… ``").
And the `.build()` panic is "`` `StorageSpec`: ``" followed by exactly the
text a `WriteError` gives for the same problem. So one private problem
type, holding the path and what is wrong, should make all three: the
`WriteError`, the `ReadError` and the panic. Then a message is written
once.

The path is a small private type that the walk extends as it goes down,
with one segment kind per spelling in ithell Z: a field, an item by its
place, a map entry by its key, any item (`[]`, for the check), and a
variant. It starts with the type's name as facet displays it (`Question`,
`Ref<Source>`). A map key is quoted with `{:?}`, so a key holding a quote
cannot break the path.

**E. Where the check runs. PROPOSED.** `.build()` runs the check from
every table's model down and keeps every shape it reached in
`Storage.checked`. `to_value::<T>` and `from_value::<T>` run the same
check on `T` first, unless `T`'s shape is in `checked`. The check is on
the type, not the value, so an empty `Vec<u128>` is refused just as a full
one is, and the answer never depends on what the value holds.

The check needs its own set of shapes it has already visited, or a type
that holds itself through a list (`Node { children: Vec<Node> }`, which a
test has) would loop forever.

**F. Untagged enums with data are refused. DECIDED (Todd, 2026-12-07).**
Ithell V had said an untagged enum is read back by trying each variant in
order, and the first that reads wins. Findings 1 and 2 make that hard: a
failed try uses up the `Partial`, and there is no safe way to make a
throwaway `Partial` for a variant from its shape alone. The options were a
read walk generic over a real `Partial` and a dry run (one walk, but a
trait and a third closure on `Conversion`), a separate "would this read"
check (a second walk that can drift from the first), or relaxing the
lint to allow `unsafe`. apcsp's models have no untagged enum with data,
so Todd chose to refuse them instead, which removes the need to guess at
all: every read now knows which variant it is reading before it touches
the `Partial`. An untagged enum whose variants are all unit variants is
kept, and stored as each variant's name, the same as with no attribute,
since a name says which variant it is.

**G. Tuples are refused. DECIDED (Todd, 2026-12-07):** "Anything that
can be written as a tuple can be more clearly written as a struct/object
with named fields." That covers a tuple, a struct with two or more unnamed
fields, and a variant holding two or more unnamed values. SurrealDB has no
tuple type (the oracle writes one as an array), and apcsp's models hold
none. Kept: a struct with one unnamed field (`Markdown(String)`), stored
as what it holds, and a variant holding one value (`External::New`), whose
value's path is the variant itself, `` `External.$New` ``. This also
settled how a tuple's parts would be spelled in a path: they never are.

**H. Fields and variants are named in a path by their Rust names. DECIDED
(Todd, 2026-12-07):** "that's what devs will be looking at in the code.
The renames really only matter if you're looking in the db." So
`` `Renamed.title` `` (not its stored `label`) and
`` `Internal.$AcceptWithPenalty.deduction_percent` ``, as formoxus names
them, from `Field::name` and `Variant::name`, not `effective_name()`. The
one name a path shows as stored is a key the model does not have
(`` `Source.nmae` ``), which has no Rust name. The trap: the walk still
needs the stored names to read and write keys and tags, and
`Partial::select_variant_named` matches the stored name (trap 5), so the
two names are used side by side.

## Traps

1. **A model's own `id` is left out only at the top.** When the type
   being written is a table's model and the field is its `id` with an
   empty key, the key is left out of the object, so the database makes
   one (ithell B). Anywhere else, including a lone `Ref<Source>` and a
   table's model held inside another value, an empty key is the "with no
   key" error.
2. **`None` is written as `Value::None`, and its key stays.** A missing
   key and `Null` both read back as `None`.
3. **Unknown keys are allowed only at the top of a schemaless table.**
   An object nested inside it is still strict (a test pins this).
4. **Building a `Ref` needs both fields set.** `key` is set from the
   record's string key. `_data`, the `PhantomData`, probably needs
   `set_default` (or `set_nth_field_to_default`) too, or `build()` reports
   it as not set. Try it first, in a one-line test.
5. **`select_variant_named` matches the stored name,** the one after
   `rename_all` (facet-reflect builds its lookup from `effective_name()`),
   not the Rust name a path shows (H). Pass it the name read from the
   `Value`, never the path's.
6. **`Email`'s invariant.** If `Partial::build()` also checks
   `Email::is_valid`, a bad address fails there with facet's message
   instead of Ithell's. Reading `Email` as its own case (decision B's
   step 4), with `Email::new`, gives Ithell's.
7. **Lists of names in messages** ("`` its variants are `Hsu` and `Jc` ``",
   "`` a record in `class` or `source` ``") are joined as `TableSpec`'s
   `field_names` already joins them. Pull that out into one helper, with
   the word ("and", "or") as an argument, rather than writing it twice.
8. **`Storage` must be `Send + Sync` and `Debug`** (decision A).

## Every message

All approved by Todd, 2026-12-07 (28 to 30 and the note under 1 later
the same day), except 31 and 32, which Claude wrote after AD that evening
(Todd: messages need not be run by him); the tests pin them exactly, so copy
them from here or from the tests, never from memory. `{braces}` mark what
is filled in:

- `{path}` is the path of ithell Z: the type's name as facet displays it,
  then `.field` and `$Variant` by Rust name (H), `[2]` for an item by its
  place, `["k"]` for a map entry (`{:?}`), and `[]` for any item or entry
  in a `.build()` panic.
- `{type}` and `{model}` are a shape as facet displays it (`u128`,
  `Ref<Source>`, `(u32, u32)`).
- `{kind}` names a `Value`'s kind or the kind expected: "a string", "a
  number" and "a datetime" are pinned; the rest ("a bool", "a record", "an
  object", "an array", "none", "null" and so on) follow the same pattern.
- Names the stored value is compared with are the stored ones: table
  names, a tag's key, a key the model does not have, and the variant names
  in "its variants are".

Some messages put a colon after the path and some do not (D); the
templates show which.

### What the check finds

The `.build()` panic is "`` `StorageSpec`: ``" followed by the text. The
same text, without the prefix, is the `WriteError` or `ReadError` that
`to_value` or `from_value` gives for a type `.build()` never checked (E).

1. A type the walk cannot convert and no conversion covers.

   ```text
   `{path}` has type `{type}`, which ithell cannot convert; register a conversion for it with `with_conversion::<{type}, …>(…)`
   ```

   An internally tagged enum with a variant holding one unnamed value
   gets this message too, since the tag is a key beside the variant's
   fields and such a variant has none (Todd, 2026-12-07).

   Tests: `a_field_the_walk_cannot_convert_is_refused`,
   `a_type_deep_inside_a_model_is_refused_at_its_path`,
   `a_type_inside_a_variant_is_refused_at_its_path`,
   `a_type_inside_a_map_is_refused_at_its_path`,
   `a_path_names_a_renamed_field_by_its_rust_name`;
   `a_type_the_walk_cannot_convert_is_a_write_error` and
   `…_is_a_read_error` in `storage.rs`.

2. A `cet::Password` (ithell W).

   ```text
   `{path}` has type `Password`, which is never stored; store a hash of it in a `String` field, in a table of its own
   ```

   Tests: `a_password_is_refused`; `a_password_is_never_written`.

3. A `Ref<T>` whose `T` has no table. `{model}` is `T`.

   ```text
   `{path}` refers to `{model}`, which has no table; add one with `with_table(…)`
   ```

   Tests: `a_ref_to_a_model_with_no_table_is_refused`,
   `a_ref_inside_an_option_is_checked_too`;
   `a_ref_to_a_model_with_no_table_is_a_write_error`.

4. A map whose keys are not `String`. `{type}` is the key's type.

   ```text
   `{path}` is a map with keys of type `{type}`, but a SurrealDB object's keys are strings
   ```

   Test: `a_map_whose_keys_are_not_strings_is_refused`.

5. An enum of `Ref`s with two variants to one table. The variants are
   the first two found, by Rust name; `{model}` is the table's model.

   ```text
   `{path}`: `{enum}`'s variants `{A}` and `{B}` both refer to `{model}`, so a record cannot say which it is
   ```

   Test: `an_enum_of_refs_with_two_variants_to_one_table_is_refused`.

6. A field marked `flatten`. `{field}` is the field's Rust name.

   ```text
   `{path}` is `#[facet(flatten)]`, which ithell does not handle yet; without it, `{field}` is stored as an object of its own
   ```

   Test: `a_flattened_field_is_refused`.

7. A field marked with any of facet's skips. `{attr}` is `skip`,
   `skip_serializing`, `skip_deserializing` or
   `skip_serializing_if = …`, asked in that order, since `skip` sets the
   other two's flags as well (trap in finding 7).

   ```text
   `{path}` is `#[facet({attr})]`, which ithell does not handle yet; it stores every field of a model
   ```

   Tests: `a_skipped_field_is_refused`,
   `a_field_skipped_when_written_is_refused`,
   `a_field_skipped_when_read_is_refused`,
   `a_field_skipped_by_a_condition_is_refused`,
   `a_skipped_field_deep_inside_a_model_is_refused_at_its_path`.

8. A tuple (G).

   ```text
   `{path}` has type `{type}`, a tuple, which ithell does not store; use a struct with named fields instead
   ```

   Test: `a_tuple_is_refused`.

9. A struct with two or more unnamed fields (G).

   ```text
   `{path}` has type `{type}`, a struct with unnamed fields, which ithell does not store; name its fields instead
   ```

   Test: `a_tuple_struct_is_refused`.

10. A variant holding two or more unnamed values (G). `{path}` ends in
    the variant's `$Name`; `{n}` is how many values it holds.

    ```text
    `{path}` holds {n} unnamed values, which ithell does not store; name them instead, as `{Variant} { … }`
    ```

    Test: `a_tuple_variant_is_refused`.

11. An untagged enum with a variant holding data (F). `{Variant}` is the
    first such variant, by Rust name.

    ```text
    `{path}` has type `{type}`, which is `#[facet(untagged)]` and has a variant holding data, `{Variant}`, so ithell could not tell its variants apart when reading; use `#[facet(tag = "…")]` instead
    ```

    Test: `an_untagged_enum_with_data_is_refused`.

31. Inside the type a conversion stores (`ITHELL_DECISIONS.md` AD), a
    type the walk cannot convert. `{Type}` is the converted type. The path
    goes on into the stored type by its field names, so it ends at the
    converted field when the stored type is the problem itself. Added by
    Claude, 2026-12-07 (Todd: messages need not be run by him).

    ```text
    `{path}` has type `{type}`, which ithell cannot convert, inside what `{Type}`'s conversion stores; a conversion must store a type ithell converts itself
    ```

    Test: `a_conversion_to_a_type_the_walk_cannot_convert_is_refused`.

32. Inside the type a conversion stores, a type with a conversion of its
    own, the converted type itself included: one conversion never leads
    to another (AD).

    ```text
    `{path}` has type `{type}`, which has a conversion of its own, inside what `{Type}`'s conversion stores; a conversion must store a type ithell converts itself
    ```

    Tests: `a_conversion_to_a_type_with_a_conversion_is_refused`,
    `a_conversion_to_a_type_holding_a_converted_type_is_refused`,
    `a_conversion_to_its_own_type_is_refused`.

### What `.build()` and `with_conversion` refuse

No path: these are about the declarations, not a model.

12. Two tables with one name (at `.build()`), the models in the order
    given.

    ```text
    `StorageSpec`: `{model}` and `{model}` both have the table `{name}`
    ```

    Test: `two_tables_with_one_name_are_refused`.

13. One model given two tables (at `.build()`).

    ```text
    `StorageSpec`: `{model}`'s table is given twice
    ```

    Test: `one_model_with_two_tables_is_refused`.

14. A conversion given twice (in `with_conversion`, so no
    `` `StorageSpec`: `` prefix).

    ```text
    `with_conversion::<{type}, …>(…)` is written twice
    ```

    Test: `a_conversion_given_twice_is_refused`.

### What writing finds (`WriteError`)

15. A `Ref` with an empty key anywhere but a table's model's own `id` at
    the top (trap 1), a lone `Ref` included.

    ```text
    `{path}`: a `{type}` with no key; only a model's own id may have none, before it is saved
    ```

    Tests: `an_empty_key_outside_the_models_id_is_refused`,
    `an_empty_key_in_a_list_is_refused_at_its_index`,
    `an_empty_ref_on_its_own_is_refused`.

### What reading finds (`ReadError`)

16. A value of the wrong kind.

    ```text
    `{path}`: expected {kind}, found {kind}
    ```

    Tests: `a_value_of_the_wrong_kind_is_refused`,
    `a_wrong_kind_in_a_list_is_refused_at_its_index`,
    `a_wrong_kind_in_a_map_is_refused_at_its_key`,
    `a_wrong_kind_inside_a_variant_is_refused_at_its_path`,
    `a_datetime_read_from_text_is_refused`.

17. A number of the right kind that does not fit its field. `{number}` is
    the number as stored.

    ```text
    `{path}`: {number} does not fit in a `{type}`
    ```

    Test: `a_number_too_big_for_its_field_is_refused`.

18. A missing key for a field that is not an `Option` and has no
    `#[facet(default)]` (ithell Y; the default added 2026-12-10).

    ```text
    `{path}`: missing, and only an `Option` field or one with a `#[facet(default)]` may be
    ```

    Test: `a_missing_field_is_refused_unless_it_is_an_option`.

19. A key the type does not have, anywhere but the top of a schemaless
    table (ithell Y). The path ends in the stored key, which has no Rust
    name; `{struct}` is the struct holding it.

    ```text
    `{path}`: `{struct}` has no field `{key}`
    ```

    Tests: `an_unknown_field_is_refused`,
    `a_schemaless_tables_nested_object_is_still_strict`.

20. An array of the wrong length for a `[T; N]`.

    ```text
    `{path}`: expected {N} items, found {M}
    ```

    Test: `an_array_of_the_wrong_length_is_refused`.

21. A record in the wrong table, for a `Ref`. `{record}` is the
    `RecordId` as SurrealDB displays it (`class:c1`).

    ```text
    `{path}`: expected a record in `{table}`, found `{record}`
    ```

    Test: `a_record_in_another_table_is_refused`.

22. A record whose key is not a string, for a `Ref`.

    ```text
    `{path}`: expected a record with a string key, found `{record}`
    ```

    Test: `a_record_whose_key_is_not_text_is_refused`.

23. A record in none of an enum of `Ref`s' tables. The tables in the
    variants' order, joined with "or" (trap 7).

    ```text
    `{path}`: expected a record in `{table}` or `{table}`, found `{record}`
    ```

    Test: `a_record_in_no_table_of_an_enum_of_refs_is_refused`.

24. A name that is no variant, for an enum stored as its variants' names.
    `{text}` is quoted as Rust's `{:?}` quotes it; the variants are their
    stored names, joined with "and" (trap 7).

    ```text
    `{path}`: {text} is not a variant of `{enum}`; its variants are `{A}` and `{B}`
    ```

    Test: `an_unknown_variant_name_is_refused`.

25. An internally tagged enum's object with no tag. `{tag}` is the tag's
    key.

    ```text
    `{path}`: no `{tag}`, which says which variant of `{enum}` it is
    ```

    Test: `an_internally_tagged_enum_needs_its_tag`.

26. Text that is not an email address, for a `cet::Email`. `{text}` as
    in 24.

    ```text
    `{path}`: {text} is not an email address
    ```

    Test: `text_that_is_not_an_email_address_is_refused`.

27. A registered conversion's own refusal: whatever its read function
    returned, after the path.

    ```text
    `{path}`: {the conversion's message}
    ```

    Since `ITHELL_DECISIONS.md` AD (2026-12-07) the read function is
    given an `R`, read by the walk first, so a stored value of the wrong
    kind gets 16 and never reaches it
    (`a_stored_value_of_the_wrong_kind_is_refused_before_the_conversion`).

    Test: `a_conversions_refusal_is_a_read_error_at_its_path`.

28. An externally tagged enum's object with other than one key: its one
    key is the variant's name, so none or two cannot say which it is.

    ```text
    `{path}`: expected an object with one key, the variant's name, found an object
    ```

    Test: `an_external_enums_object_needs_exactly_one_key`.

29. A value of the right kind that the oracle refuses for a leaf, when it
    is not a number (a number gets 17). No leaf does this today, so no
    test reaches it; it is there in case the oracle starts to.

    ```text
    `{path}`: SurrealDB's value does not convert to a `{type}`
    ```

### Anywhere

30. facet-reflect refusing a step the walk thought was sound. A bug in
    ithell, but said, not panicked on, since it can happen while serving
    a request. `{message}` is facet-reflect's. No test can reach it.

    ```text
    `{path}`: {message} (a bug in ithell, not in your code; please report it)
    ```
