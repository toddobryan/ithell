# `QueryError::Refused`: the plan (QUERY_PLAN box 9)

Everything needed to write box 9, gathered from `ITHELL_DECISIONS.md`
(BD, BE, BF 3, box 6's probe, corrected 2026-12-12) and re-probed on SDK
and server 4.0.2. `tests/write.rs` is the finish line: all 18 pass.

## What a refusal is

Something **a user's input** can cause, which a form could show ("that
username is taken"). Six kinds:

| Kind | The user… |
|---|---|
| `Assert` | sent a value a field's `ASSERT` rejects |
| `Unique` | sent a value (or values) another record already has |
| `RecordExists` | created a record with an id that is taken |
| `MissingEnd` | related to a record that does not exist (an `ENFORCED` edge) |
| `Referenced` | deleted a record that an `ON DELETE REJECT` reference points at |
| `Readonly` | changed a `READONLY` field |

**Everything else stays `QueryError::Database`**, unchanged: a wrong type,
a missing field, an unknown field (those mean the model and the schema
disagree, a bug), and any text that does not match a sentence below. If
a SurrealDB upgrade changes a sentence, the error gets less helpful, never
wrong, and a test in `write.rs` fails.

## The types

### `Refusal` (in `query/refusal.rs`, exported as `ithell::Refusal`)

A public enum, one struct-style variant per kind; the tests match
`Refusal::Assert { .. }` and so on. What each must hold is whatever its
message (below) prints:

| Variant | Holds |
|---|---|
| `Assert` | the model, the field (both names), the rule |
| `Unique` | the model, the index name, the field or fields (both names each), the id of the record that has the value |
| `RecordExists` | the model, the id |
| `MissingEnd` | the edge's model, the end's field (both names), the missing id |
| `Referenced` | the id being deleted, the id that refers to it |
| `Readonly` | the model, the field (both names) |

- **"Both names":** the Rust field name, and the stored name **only when
  it differs** (`nickname` / `label`, `section` / `out`).
- **The model** is its Rust name, `Person`, not the table's, `person`.
- **Ids** stay the text SurrealDB gave (`person:ada`); no need to parse
  them into `Ref`s.
- **Never hold the value that was refused.** It may be a password hash
  or an email. Two of SurrealDB's sentences contain it (see below).
- Derive `Debug` at least (`QueryError` derives it). `Clone` and
  `PartialEq` are cheap and help callers.
- If `Unique`'s index is not one Ithell made, its fields are empty (BD 2).

### `QueryError::Refused` (in `query/error.rs`)

```text
Refused { refusal: Refusal, source: surrealdb::Error }
```

- Its message is `refusal`'s Display: `#[error("{refusal}")]`.
- `source` is its `source()`. thiserror treats a field named `source` as
  the source on its own; `#[source]` says so explicitly.
- **No `#[from]`.** A `surrealdb::Error` needs the `Storage` to be
  classified, which `From` can't have. `Database` keeps its `#[from]`
  (`tests/query.rs` checks it).
- Update the `create` and `relate` doc comments: they say
  "`QueryError::Refused` … (box 9)" without a link; make it
  [`QueryError::Refused`].

## The messages (`impl Display for Refusal`)

Each is pinned exactly by a test in `write.rs`. Backticks are literal.

| Kind | Message |
|---|---|
| Assert | ``The value in field `Person.name` does not pass its assertion: $value != ''`` |
| Assert, renamed | ``The value in field `Person.nickname` (renamed to `label` in the table) does not pass its assertion: $value != ''`` |
| Unique, one field | ``Another `Person` (`person:ada`) already has this value in field `Person.username` `` |
| Unique, two fields | ``Another `Pair` (`pair:p1`) already has these values in fields `Pair.a` and `Pair.b` `` |
| RecordExists | ``A `Person` with id `person:ada` already exists`` |
| MissingEnd | ``The record in field `Teaches.section` (renamed to `out` in the table), `section:nope`, does not exist`` |
| Referenced | ``Cannot delete `person:ada`: `pet:rex` refers to it, and its reference rejects the deletion`` |
| Readonly | ``Field `Person.joined` is read-only, but the value sent differs from the one stored`` |

- The "renamed" clause comes right after the field it renames, wherever a
  field is named. It is the same few words four times over, so a helper is
  likely to pay off.
- The two-field `Unique` joins with " and ". Three or more fields aren't
  pinned by any test; pick something sensible, such as commas then " and ".
- `Referenced` names no field, because SurrealDB doesn't say which one.

## What SurrealDB sends (`surrealdb::Error`, SDK 4.0.2)

Read it with `error.details()` (an `&ErrorDetails`) and `error.message()`.

| Kind | `details()` | `message()` |
|---|---|---|
| RecordExists | `AlreadyExists(Some(AlreadyExistsError::Record { id }))` | ``Database record `person:ada` already exists`` |
| MissingEnd | `NotFound(Some(NotFoundError::Record { id }))` | `The record 'section:nope' does not exist` (which end is not said) |
| Unique | `Internal` from a 4.0 server; `AlreadyExists(Some(AlreadyExistsError::Index { name, value, record }))` from 4.1.0 (2026-12-13) | ``Database index `uq_pair_a_b` already contains ['1', '2'], with record `pair:p1` `` |
| Assert | `Internal` | ``Found '' for field `name`, with record `person:y`, but field must conform to: $value != ''`` |
| Readonly | `Internal` | ``Found changed value for field `joined`, with record `person:ada`, but field is readonly`` |
| Referenced | `Internal` | ``Cannot delete `person:ada` as it is referenced by `pet:rex` with an ON DELETE REJECT clause`` |
| (stays `Database`) wrong type | `Validation(Some(InvalidRequest))` | ``Couldn't coerce value for field `name` of `person:z`: …`` |

- **Two are structured:** match `details()` and take the `id`; no text to
  parse. The types are in `surrealdb_types` (`surrealdb::Error` is its
  `Error` re-exported).
- **Four are `Internal`:** parse `message()`. All four sentences put
  field, index and record names in backticks.
- **The user's value appears in Assert's sentence (first, after `Found `)
  and Unique's (after `already contains `).** Treat it as arbitrary text,
  which can contain backticks, commas or the words of the sentence
  itself. So:
  - **Unique:** read the index name from the left (`Database index ``…`),
    then the record from the right (the **last** ``, with record ` ``).
  - **Assert:** read from the right. The rule is the text after the last
    `, but field must conform to: `. The record comes before that, the
    field before the record. Everything right of the value is either
    schema or record id, never user text, so `rfind` finds the real
    markers.
  - Throw the value away; don't even put it in a `String` you keep.

## Getting from SurrealDB's names to the message's

All of this is in the `Storage`, keyed by type id (`self.tables`, a
`HashMap<ConstTypeId, TableEntry>`):

- **Table name to model:** the record id's table, the part before the
  first `:`, is a `TableEntry`'s `name`. Find the entry whose `name`
  matches. `entry.model` is the model's `Shape`; print it the way
  `Path`'s Display prints its root (`Person`).
- **Stored field name to Rust name:** `entry.fields` is a
  `Vec<FieldSpec>`. `spec.field.effective_name()` is the stored name and
  `spec.field.name` is the Rust one. They differ exactly when it was
  renamed.
- **Index name to fields:** Ithell names a unique index
  `uq_<table>_<stored columns joined by _>` (`schema.rs`, `fn indexes`):
  - one for each `unique_together` group, from
    `StorageDescriptor::unique_together(entry.model)`, whose Rust names
    map to stored ones through `entry.fields`;
  - one for each field with `spec.storage.unique`.

  **Don't split the name on `_`:** `uq_user_first_name` could be table
  `user`, column `first_name`, or table `user_first`, column `name`.
  Instead, rebuild the `uq_…` names for the record's table and compare. A
  name that matches none is an index Ithell didn't make, so its fields
  stay empty.
- **Which end is missing (`MissingEnd`):** SurrealDB doesn't say, but
  `relate` knows what it sent. Compare the missing `id` with the content's
  `in` and `out` values. A sent `RecordId` prints as `section:nope` with
  `.to_sql()` (`surrealdb_types::ToSql`). Comparing whole ids rather than
  table names also works when both ends are the same table (user → user).

## Where to classify

1. **One private method on `Storage`** (in `call.rs`, or a new
   `query/refused.rs`) that takes a `surrealdb::Error` and gives a
   `QueryError`: `Refused` if it recognises the error, otherwise
   `Database(error)` unchanged. It owns the error, so a match that fails
   hands it back as it is.
2. **`MissingEnd` needs what `relate` sent,** which the general method
   doesn't have. Either `relate` handles `NotFound` itself before calling
   the general method, or the method takes an optional "the edge I sent".
   That's your call.
3. **The trap: `?` on a `surrealdb::Error` skips the classifier.**
   `#[from]` turns it into `Database` without asking. Every place a
   statement's error can come out needs an explicit
   `.map_err(|error| self.<classify>(error))?`:
   - `create` and `relate`: the `.await?` on `db.query(…)` and
     `response.take(…)?`. Statement errors arrive at `take`, but map both.
   - `Response::take` (`response.rs`), which has `self.storage`, is how
     `Referenced` and `Readonly` are tested (BF 3).
   - `Query`'s `into_future` (`builder.rs`), its `self.inner.await?`.
   - `get` and `get_many` can't be refused (they only read), so leave them.
4. **The `Read` side of `take`** (`from_value(…)?`) is a `ReadError`, not
   a `surrealdb::Error`, so it keeps its plain `?`.

## Steps

1. `Refusal`, the enum only, plus its re-export. It compiles with a
   dead-code warning.
2. `impl Display for Refusal`, with the messages above.
3. `QueryError::Refused { refusal, source }`. Now `tests/write.rs`
   compiles: 8 pass (the 7 for `create`/`relate`, and the one that stays
   `Database`), and the 10 refusal tests fail with `Database`.
4. The classifier for the two structured kinds, `RecordExists` and
   `MissingEnd`, hooked into `create` and `relate`. That turns
   `a_taken_id_is_refused`, `a_refusal_keeps_surrealdbs_error_as_its_source`
   and both `MissingEnd` tests green.
5. The four parsed kinds, one at a time, each with its test: `Unique`
   (two tests), `Assert` (two), then `Readonly` and `Referenced` once
   `Response::take` and `into_future` are hooked up.
6. `a_type_the_schema_will_not_take_stays_a_database_error` passes
   throughout. If it ever goes red, a pattern is too loose.
7. `just ci` green. Tick QUERY_PLAN box 9, and record anything decided
   along the way in `ITHELL_DECISIONS.md`.
