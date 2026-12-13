# ithell

SurrealDB storage for plain [facet](https://facet.rs) models.

A model derives `Facet` and nothing else storage-specific. Its constraints
(a field is unique, read-only, at least 1) are written on it with
[cet](https://github.com/toddobryan/cet), where every consumer of the model
can read them. What only the database needs, such as an index or what
happens to a reference when its target is deleted, is declared in ithell,
beside the model.

**Status:** working, and in use by its first app, apcsp-dioxus, which it was
built for. Built so far:

- declaring tables and edges, and the schema they make;
- the walk between a model and SurrealDB's `Value`;
- the queries below.

The design is in `ITHELL_DECISIONS.md`, and the work is in `ITHELL_PLAN.md`
and `QUERY_PLAN.md`.

## Models and tables

The models live in a crate of their own and know nothing about storage.
The storage crate declares their tables beside them:

- `storage!` names the set of tables;
- `tables!` puts tables in it, with what only the database needs (an index,
  a `computed` field's expression, what a reference does when its target is
  deleted);
- `relations!` puts edge tables in it.

A `Storage` built from the set writes the SurrealQL schema
(`STORAGE.schema()`), and turns each model into the `Value` SurrealDB stores
and back, by walking its facet shape, with no code generated per model. The
crate docs list every key the macros take, and `TableSpec`, the builder they
expand to.

## Queries

Every call is a method on the `Storage`, and takes the connection first:
a `Surreal<C>`, or a transaction (see below). Each sends SurrealQL whose
values are bound through the walk, never written into the text.

| Call | Sends | Gives back |
|---|---|---|
| `get(&db, &Ref<T>)` | `SELECT * FROM ONLY $id` | `Option<T>` |
| `get_many(&db, &[Ref<T>])` | `SELECT * FROM $ids` | `Vec<T>`, in the order of the ids; a missing id is skipped |
| `create(&db, &T)` | `CREATE ONLY … CONTENT …` | the record as stored: a keyless id given a key, the `computed` fields set |
| `relate(&db, &E)` | `INSERT RELATION INTO …` | the edge as stored |
| `update(&db, &T)` | `UPDATE ONLY $id CONTENT …` | the record as stored; `NotFound` if there is none |
| `delete(&db, &Ref<T>)` | `DELETE ONLY $id RETURN BEFORE` | `Option<T>`: the record as it was |
| `query(&db, "…")` | your SurrealQL, with `.bind("name", &value)` and `.bind_table::<M>()` | a `Response`; each statement's result is read with `.take(index)` |
| `in_transaction(&db, async \|tx\| …)` | `BEGIN`, your calls, then `COMMIT` or `CANCEL` | what your closure returns |

`create`, `relate` and `update` never send the `computed` fields, since the
database sets them. So a `created_at` that is also `readonly` keeps the value
it was given when the record was made, and a `last_modified` computed as
`time::now()` is set again on each write.

An edge's ends never move: `update` on an edge changes only its own fields.
To move one, `delete` it and `relate` a new one.

## An example

The models, their tables, and every call, against an in-memory database
(SurrealDB's `kv-mem` feature):

```rust,no_run
use std::sync::LazyLock;

use cet::Ref;
use chrono::{DateTime, Utc};
use facet::Facet;
use ithell::{QueryError, Refusal, Storage, StorageSpec, relations, storage, tables};
use surrealdb::Surreal;
use surrealdb::engine::local::Mem;

// ----- The models: plain, with `cet` keys only.

#[derive(Facet, Clone, Debug, PartialEq)]
struct Person {
    id: Ref<Person>,
    #[facet(cet_storage::unique)]
    username: String,
    name: String,
    /// Set by the database when the record is made, and never changed.
    #[facet(cet_storage::readonly, cet_storage::computed)]
    created_at: DateTime<Utc>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Pet {
    id: Ref<Pet>,
    name: String,
    owner: Ref<Person>,
}

/// An edge, its ends renamed `in` and `out`, as SurrealDB names them.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Likes {
    id: Ref<Likes>,
    #[facet(rename = "in")]
    person: Ref<Person>,
    #[facet(rename = "out")]
    pet: Ref<Pet>,
}

// ----- The storage crate: the tables, beside the models.

storage! {
    /// The app's tables.
    #[derive(Debug)]
    pub struct App;
}

tables! {
    in App;
    Person {
        created_at => { computed: "time::now()" },
    },
    Pet {
        // A person with a pet cannot be deleted.
        owner => { on_delete: reject },
    },
}

relations! {
    in App;
    Likes { in: Person, out: Pet },
}

static STORAGE: LazyLock<Storage> =
    LazyLock::new(|| StorageSpec::new().with_linked_tables::<App>().build());

// ----- The calls.

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db = Surreal::new::<Mem>(()).await?;
    db.use_ns("app").use_db("app").await?;
    db.query(STORAGE.schema().as_str()).await?;

    // A new model's id has no key, and the database makes one.
    // `created_at` is computed, so what is written here is not sent.
    let ada = STORAGE
        .create(
            &db,
            &Person {
                id: Ref::default(),
                username: "ada".to_string(),
                name: "Ada".to_string(),
                created_at: DateTime::default(),
            },
        )
        .await?;
    assert!(ada.id.has_key());

    // A key given is kept.
    let rex = STORAGE
        .create(
            &db,
            &Pet {
                id: Ref::new("rex"),
                name: "Rex".to_string(),
                owner: ada.id.clone(),
            },
        )
        .await?;

    STORAGE
        .relate(
            &db,
            &Likes {
                id: Ref::default(),
                person: ada.id.clone(),
                pet: rex.id.clone(),
            },
        )
        .await?;

    // Reading by id.
    assert_eq!(STORAGE.get(&db, &ada.id).await?, Some(ada.clone()));
    let pets = STORAGE
        .get_many(&db, &[rex.id.clone(), Ref::new("nobody")])
        .await?;
    assert_eq!(pets, vec![rex.clone()]);

    // A record is changed by reading it, changing it, and writing it back.
    let mut renamed = ada.clone();
    renamed.name = "Ada Lovelace".to_string();
    let ada = STORAGE.update(&db, &renamed).await?;
    assert_eq!(ada.name, "Ada Lovelace");

    // Any other SurrealQL. A table's name is bound too, and read with
    // `type::table`.
    let liked: Vec<Ref<Pet>> = STORAGE
        .query(&db, "SELECT VALUE out FROM type::table($likes) WHERE in = $person")
        .bind_table::<Likes>()
        .bind("person", &ada.id)
        .await?
        .take(0)?;
    assert_eq!(liked, vec![rex.id.clone()]);

    // What a user's input can cause comes back as a `Refusal`, for a form
    // to show. Rex's `owner` rejects Ada's deletion.
    match STORAGE.delete(&db, &ada.id).await {
        Err(QueryError::Refused { refusal, .. }) => {
            assert!(matches!(*refusal, Refusal::Referenced { .. }));
        }
        other => panic!("expected a refusal, got {other:?}"),
    }

    // `delete` gives back the record as it was, or `None` if there was
    // none.
    assert_eq!(STORAGE.delete(&db, &rex.id).await?, Some(rex.clone()));
    assert_eq!(STORAGE.delete(&db, &rex.id).await?, None);

    // Writes kept or lost together.
    let bob = STORAGE
        .in_transaction(&db, async |tx| {
            let bob = STORAGE
                .create(
                    tx,
                    &Person {
                        id: Ref::default(),
                        username: "bob".to_string(),
                        name: "Bob".to_string(),
                        created_at: DateTime::default(),
                    },
                )
                .await?;
            STORAGE
                .create(
                    tx,
                    &Pet {
                        id: Ref::default(),
                        name: "Tom".to_string(),
                        owner: bob.id.clone(),
                    },
                )
                .await?;
            Ok::<_, QueryError>(bob)
        })
        .await?;
    assert_eq!(bob.username, "bob");
    Ok(())
}
```

It is compiled with the crate's doctests but not run there: SurrealDB's
embedded engine needs a deeper stack than a doctest's thread has, in a debug
build. The same calls run in the crate's tests.

### Transactions

`in_transaction(&db, async |tx| …)` begins a transaction, runs the closure
with it, and commits if the closure returns `Ok` or cancels if it returns
`Err`. The caller never holds the transaction, so it cannot forget to
commit. The closure's error type is yours, as long as a `QueryError`
converts into it: `anyhow::Error` works, and so does `QueryError` itself.

Called on a transaction, `in_transaction` joins it: the closure runs inside,
and the transaction is neither committed nor cancelled there. Whoever began
it decides. So a function that uses `in_transaction` works on its own, and
also as part of a larger transaction.

### Errors

Every call returns a `QueryError`:

- **`Refused { refusal, source }`:** the database refused what a user's
  input asked for. That might be a `UNIQUE` value another record has, a
  failed assertion, an id already taken, an edge to a record that does not
  exist, a changed `readonly` field, or a delete that a reference rejects.
  - `refusal` is a `Refusal` that a form can match on, to show the error
    beside the field.
  - Its message is ithell's own, naming the model and field, as in
    ``Another `Person` (`person:ada`) already has this value in field
    `Person.username` ``.
  - The refused value itself is never in the message, since it may be
    something that must not be logged, such as a password hash.
  - `source` is SurrealDB's own error.
- **`NotFound { model_name, id }`:** `update` was given a record that does
  not exist.
- **`Write`:** a value the walk cannot write, such as a `Ref` with no key,
  or a model with no table in this `Storage`.
- **`Read`:** a stored record that does not fit the model. The message
  names the field.
- **`Database`:** SurrealDB could not run the query.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
