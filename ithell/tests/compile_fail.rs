//! Compile-fail tests for `tables!`, `relations!` and `storage!` (decisions AJ
//! to AW): each `tests/ui/*.rs` is one misuse, and its `.stderr` pins
//! rustc's output, span included. Every error must point at the token at fault and say what to
//! write instead; the comment at the top of each file says which token and
//! what.
//!
//! To regenerate after an intentional change:
//!
//! ```text
//! TRYBUILD=overwrite cargo test -p ithell --test compile_fail
//! ```
//!
//! then read the diff before committing. The goldens depend on the pinned
//! toolchain (`rust-toolchain.toml`).

#[test]
fn ui() {
    trybuild::TestCases::new().compile_fail("tests/ui/*.rs");
}
