# ithell

SurrealDB storage for plain [facet](https://facet.rs) models.

A model derives `Facet` and nothing else storage-specific. Its constraints
(a field is unique, read-only, at least 1) are written on it with
[cet](https://github.com/toddobryan/cet), where every consumer of the model
can read them. What only the database needs, such as an index or what
happens to a reference when its target is deleted, is declared in ithell,
beside the model.

**Status:** not yet built. See `ITHELL_DECISIONS.md` for the design and `ITHELL_PLAN.md` for the work.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
