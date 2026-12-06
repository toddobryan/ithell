# Everything CI runs, in CI's order, so a red build is reproducible locally.
# No `msrv`: the floor (Cargo.toml's `rust-version`) equals the pinned
# toolchain, so the pinned jobs already check it. Add one once the pin moves
# past it, as cet's justfile did before.
ci: fmt clippy test docs

fmt:
    cargo fmt --all --check

clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# nextest (`cargo install cargo-nextest --locked`) skips doctests, so they
# run separately.
test:
    cargo nextest run --workspace
    cargo test --doc --workspace

docs:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items

# Once per clone: the pre-commit hook checks formatting.
hooks:
    git config core.hooksPath .githooks
    @echo "core.hooksPath -> .githooks (pre-commit: cargo fmt --all --check)"

# Format in place, which is what the pre-commit hook tells you to run.
fmt-fix:
    cargo fmt --all
