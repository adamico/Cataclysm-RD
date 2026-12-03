# Crates

Every crate here is a **deep module**: a lot of behaviour behind a small interface. `cargo xtask check` runs every rule below; CI runs the same command.

```text
crates/<name>/
  Cargo.toml       [package.metadata.layer] name = "<layer>"; [lints] workspace = true
  INTERFACE.md     generated: the crate's pub items and Port traits (cargo xtask interface)
  COVERAGE.md      a context's: generated from mutation runs (cargo xtask coverage)
  src/
    lib.rs         the entry point: `mod` declarations and `pub use` of the interface
    <impl>.rs      private modules (`mod impl;`), free to use each other
  tests/
    <feature>.rs   tests, written against the public API only
```

**The interface is what `lib.rs` exposes.** Declare implementation modules private (`mod x;`) and re-export the interface from `lib.rs` by name (`pub use x::{Thing, do_thing};`). A crate may also have a few `pub mod`s that hold only interface, such as `ports` for its traits: several small entry points instead of one barrel. Name every re-export: a glob (`pub use x::*`) fails `cargo xtask check-reexports`, because it makes every `pub` item of a module interface without anyone deciding so. Share code between a crate's own modules with `pub(crate)`. `pub` means "part of the interface", and the `unreachable_pub` lint fails a `pub` item that outsiders can't reach.

**Tests live in `tests/`.** They use the crate the way its users do, through the public API, so `src/` holds only production code: `cargo xtask check-unit-tests` fails on `#[cfg(test)]` or `#[test]` there. Code that is hard to test through the interface is a signal about the interface.

**Module dependencies flow one way.** Within a crate, when module `a` uses something in `b`, `b` stays out of `a`. That includes `lib.rs`: modules it re-exports from take nothing from `lib.rs`, so shared types get a module of their own. Bring other modules' items in with `use` declarations: the cycle check sees `use` declarations and signatures, not `crate::a::f()` written inside a function body. Every `.rs` file under `src/` is declared by a `mod`. `cargo xtask check-modules` checks both.

**Crates depend along the layer table.** Each crate names its layer in `[package.metadata.layer]`. The table in the root `Cargo.toml` (`[workspace.metadata.layers]`) lists, for each layer, the layers it may depend on (its own name included, if crates in one layer may depend on each other) and the external crates it may use. `cargo xtask check-layers` fails on any other normal or build dependency; dev-dependencies are free. A layer's `disallowed-types` (for example `serde_json::Value`) reach Clippy through a `clippy.toml` that `cargo xtask clippy-config` generates in each of its crates; change the root `clippy.toml` or the layer table, and the generated files follow. Cargo itself forbids cycles between crates. `xtask/tests/` runs these checks on deliberate violations in `xtask/tests/fixtures/`, so a check that stops failing fails the tests.

**The interface page is committed and fresh.** Each crate's `INTERFACE.md` lists its `pub` items, generated from `cargo modules structure`, and, for a crate with a `ports` module, the signatures of its Port traits, so interface changes show up in review diffs. After changing the interface, run `cargo xtask interface` and commit the result; CI fails on a stale page.

**A context is covered when the mutation gate says so** ([ADR 0004](../docs/adr/0004-replay-recorded-draws.md)). `cargo mutants` changes constants and comparisons in a context, and some replay test must fail; `.cargo/mutants.toml` says what is mutated and which tests run. Pull requests mutate only their diff and fail only on a new survivor: `cargo xtask new-survivors mutants.out` matches the diff's survivors to the context's committed `COVERAGE.md` by rule and mutated expression, and the rest are **Listed survivors**. A mutant may be excluded (`exclude_re`) only if a rule on the context's statistical-only or approximation list in its `Cargo.toml` (`[package.metadata.oracle]`) names the same pattern: `cargo xtask check-oracle` fails otherwise. `COVERAGE.md` lists a context's rules as replayed, not replayed (a mutant survived or timed out), statistical-only, Approximations or stubbed (behind a Port), and names every mutant that wasn't caught; a rule's caught count is the rest of its mutants in `cargo mutants --list`. Each ticket keeps it current: the test-writer runs `cargo xtask coverage --update mutants.out` on its in-diff gate run, which also moves listed names by the diff since the page was last committed, and on a run over the Listed survivors its ticket targets (`--re`); the translator commits the result ([roles](../docs/agents/roles.md)). A full run (`cargo xtask coverage mutants.out`), on a clean checkout, rewrites it and records the commit as `Last full run`; it is an audit the person asks for, at the end of a Stage or before a go/no-go, and never in a ticket or the pre-commit hook. CI's nightly full run writes its page into the job summary only.

**Rustdoc is the only comment, and it documents the interface.** Under `src/`, write `///` and `//!` only: `cargo xtask check-comments` fails on `//` and `/* */`. Say what a comment would say through a name, or in the rustdoc of the public item it explains. Every public item has rustdoc (`missing_docs`), every crate has a `//!`, each `tests/*.rs` included, and `cargo xtask check-docs` fails rustdoc on any item that isn't `pub`.

**Names are spelled out.** Use whole words: `min_ident_chars` rejects one-letter names, and `cargo xtask check-names` rejects any word of a name on the `denied-abbreviations` list in `[workspace.metadata.naming]`. The rustc case lints are `forbid`.

**Library code returns errors instead of panicking.** `unwrap`, `expect`, `panic!`, indexing, `unreachable!`, `todo!` and `unimplemented!` fail Clippy outside tests; use `?`, `get` and error types. Tests may unwrap, expect, panic and index inside `#[test]` functions and `#[cfg(test)]` modules, so a shared helper in `tests/` goes in a `#[cfg(test)] mod`.

**Every lint exception says why.** Write `#[expect(lint, reason = "...")]`. `#[allow]`, and `#[expect]` without a reason, fail Clippy.
