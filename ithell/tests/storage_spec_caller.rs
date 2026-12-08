//! That a `StorageSpec` panic points at the dev's own line, not at a line
//! inside Ithell (`#[track_caller]`, as `TableSpec`'s), for each place one
//! can come from: `with_conversion` and `.build()`.
//!
//! Its own test binary, and one test, because it swaps the process's panic
//! hook, which every test in a binary shares.

use std::panic::{self, Location};
use std::sync::{Arc, Mutex};

use cet::Ref;
use facet::Facet;
use googletest::prelude::*;
use ithell::{StorageSpec, TableSpec};
use surrealdb_types::Value;

#[derive(Facet, Clone, Debug, PartialEq)]
struct Question {
    id: Ref<Question>,
    name: String,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Wide {
    id: Ref<Wide>,
    big: u128,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Code(String);

fn code_to_value(code: &Code) -> Value {
    Value::String(code.0.clone())
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a conversion's read returns a Result"
)]
fn code_from_value(_value: Value) -> Result<Code, String> {
    Ok(Code(String::new()))
}

/// Where `declare` panicked: the file and line the panic hook was given.
fn panic_location(declare: impl FnOnce() + panic::UnwindSafe) -> Option<(String, u32)> {
    let seen = Arc::new(Mutex::new(None));
    let hook_seen = Arc::clone(&seen);
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        *hook_seen.lock().unwrap() = info
            .location()
            .map(|at: &Location<'_>| (at.file().to_string(), at.line()));
    }));
    let result = panic::catch_unwind(declare);
    panic::set_hook(previous);
    assert!(result.is_err(), "the declaration did not panic");
    seen.lock().unwrap().clone()
}

#[gtest]
fn a_storage_specs_panic_points_at_the_devs_line() {
    let file = file!().to_string();

    let line = line!() + 3;
    let at = panic_location(|| {
        let spec = StorageSpec::new().with_conversion::<Code>(code_to_value, code_from_value);
        drop(spec.with_conversion::<Code>(code_to_value, code_from_value));
    });
    expect_eq!(
        at,
        Some((file.clone(), line)),
        "from a conversion given twice"
    );

    let line = line!() + 4;
    let at = panic_location(|| {
        let spec = StorageSpec::new().with_table(TableSpec::<Question>::new().build());
        let spec = spec.with_table(TableSpec::<Question>::new().build());
        drop(spec.build());
    });
    expect_eq!(at, Some((file.clone(), line)), "from a table given twice");

    let line = line!() + 3;
    let at = panic_location(|| {
        let spec = StorageSpec::new().with_table(TableSpec::<Wide>::new().build());
        drop(spec.build());
    });
    expect_eq!(
        at,
        Some((file.clone(), line)),
        "from a model the check refuses"
    );
}
