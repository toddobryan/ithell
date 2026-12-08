//! That a declaration's panic points at the dev's own line, not at a line
//! inside Ithell (decision O: `#[track_caller]`), for each place a panic can
//! come from: `new()`, a `with_*`, and `.build()`.
//!
//! Its own test binary, and one test, because it swaps the process's panic
//! hook, which every test in a binary shares.

use std::panic::{self, Location};
use std::sync::{Arc, Mutex};

use cet::Ref;
use facet::Facet;
use googletest::prelude::*;
use ithell::TableSpec;

#[derive(Facet, Clone, Debug, Default, PartialEq)]
struct Timestamp(i64);

#[derive(Facet, Clone, Debug, PartialEq)]
struct Question {
    id: Ref<Question>,
    name: String,
    #[facet(cet_storage::computed)]
    created_at: Timestamp,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct NoId {
    name: String,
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
fn a_declarations_panic_points_at_the_devs_line() {
    let file = file!().to_string();

    let line = line!() + 1;
    let at = panic_location(|| drop(TableSpec::<NoId>::new()));
    expect_eq!(at, Some((file.clone(), line)), "from `new()`");

    let line = line!() + 1;
    let at = panic_location(|| drop(TableSpec::<Question>::new().with_index("nmae")));
    expect_eq!(at, Some((file.clone(), line)), "from a `with_*`");

    let line = line!() + 1;
    let at = panic_location(|| drop(TableSpec::<Question>::new().build()));
    expect_eq!(at, Some((file.clone(), line)), "from `.build()`");
}
