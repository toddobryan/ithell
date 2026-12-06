---
name: rust-version-floor
description: "DECIDED 2026-12-06 (Todd, from ithell): cet and ithell state rust-version 1.100 (smallvec 2.0.0-rc.1 via facet-reflect), no msrv job until the pin moves past it; resolver 2 ignores rust-version"
metadata:
  type: project
---

Found 2026-12-06 in ithell's box 3: facet-reflect 0.46.5 accepts any
smallvec 2 pre-release, and smallvec 2.0.0-rc.1 declares rust-version
1.100. cet's lockfile still held 2.0.0-beta.4, so its `just msrv` on 1.90
passed, but a dependent resolving fresh (or `cargo update`) gets rc.1 and
needs 1.100. Both workspaces use `resolver = "2"`, which picks the newest
version whatever `rust-version` says (resolver 3 would prefer compatible
ones, but only for this workspace's own lockfile, not a dependent's).

Todd chose (ii): state 1.100 honestly and drop the msrv check, since a
floor equal to the pinned toolchain (1.100.1) is checked by the pinned jobs
already. cet: done 2026-12-06 (Cargo.toml, justfile, ci.yml, CLAUDE.md;
its lock bumped to rc.1). ithell: set in its box 3, never had an msrv job.

**How to apply:** when the pin moves past 1.100 (or facet 0.50 changes the
tree, [[facet-050-compatibility]]), re-derive the floor with `cargo metadata`
(highest `rust_version` among packages) and add `just msrv` + a CI job back
in both repos (the ci.yml comment says what it runs).
