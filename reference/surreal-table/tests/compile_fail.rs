//! Compile-fail tests for `#[derive(SurrealTable)]`'s diagnostics.
//!
//! Each `tests/ui/*.rs` is a deliberately-broken input; the matching `.stderr`
//! pins the exact compiler output — **including the span**. That's the point:
//! these guard the `quote_spanned!` / `Error::new_spanned` work, so a refactor
//! that quietly sends an error back to pointing at `#[derive(SurrealTable)]`
//! fails here instead of silently degrading.
//!
//! To regenerate after an intentional change:
//!
//! ```text
//! TRYBUILD=overwrite cargo test -p surreal-table --test compile_fail
//! ```
//!
//! then *read the diff* before committing — an accidentally-worsened span looks
//! exactly like an intentional one to the tool.
//!
//! Note the two cases whose text comes from rustc rather than from us
//! (`field_type_not_surreal_value`, `missing_surreal_value_derive`) are the ones
//! that will need regenerating on a toolchain bump. They're also the two most
//! worth pinning, since nothing else covers the generated impl's spans.

#[test]
fn ui() {
    trybuild::TestCases::new().compile_fail("tests/ui/*.rs");
}
