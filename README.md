# [![Latest version](https://img.shields.io/crates/v/v_escape_codegen.svg)](https://crates.io/crates/v_escape_codegen) [![codecov](https://codecov.io/github/zzau13/v_escape/graph/badge.svg?token=AFus7ytGT9)](https://codecov.io/github/zzau13/v_escape)

# v_escape_codegen

The `v_escape_codegen` binary turns an ASCII replacement table into a Rust
library with SIMD and scalar implementations. It generates `escape_fmt`,
`escape_string`, and `escape_bytes`, along with integration tests and a
fuzz target. The minimum supported Rust version is 1.89.0.

## Installation

```bash
cargo install v_escape_codegen
```

## Generate a library

Create a library and define the characters to escape in `src/_lib.rs`.

```bash
mkdir my_escape
cd my_escape
cargo init --lib

# Write a template to src/_lib.rs
cat <<'EOF' > src/_lib.rs
new!(
    '&' -> "&amp;",
    '/' -> "&#x2f;",
    '<' -> "&lt;",
    '>' -> "&gt;",
    '"' -> "&quot;",
    '\'' -> "&#x27;"
);
EOF

# Generate the code from the template
v_escape_codegen
cargo fmt
cargo test --all-features
```

Running `v_escape_codegen` without arguments is equivalent to `v_escape_codegen -i .`.
Use `-i <DIR>` or `--input-dir <DIR>` to target another crate. Run
`v_escape_codegen --help` to see the available options.

The generator adds `v_escape-base` to `[workspace.dependencies]` using its
own major and minor version. For example, generator 1.1.2 writes
`v_escape-base = "1.1"`. It creates a workspace for a standalone crate and
uses the existing root for a workspace member. It preserves existing
dependency requirements, comments, and custom settings.

When testing unreleased generator changes, use the matching runtime from
the same checkout. For example, set `v_escape-base = { path = "/path/to/v_escape/packages/base" }`
in `[workspace.dependencies]` if the generated code uses SWAR helpers
unavailable in `v_escape-base` 1.0.0.

Each run updates the crate's `Cargo.toml` and overwrites `src/lib.rs`,
`tests/lib.rs`, and `fuzz/fuzz_targets/fuzz_target_1.rs`. It creates
`fuzz/Cargo.toml` and `fuzz/.gitignore` if missing. Keep custom tests and
fuzz targets in separate files.

## Release the workspace

All nine public crates inherit the version in the root `Cargo.toml`. Keep
release notes under `Unreleased` in `CHANGELOG.md`. Choose the largest
change across the workspace. Use `patch` for compatible fixes, `minor` for
new APIs or new runtime requirements, and `major` for breaking changes.

Install `cargo-release` once. From a clean checkout, preview the release,
then prepare a local commit and annotated tag. This example uses `minor`.

```sh
cargo install cargo-release --version 0.25.18 --locked
cargo prepare-release minor
cargo prepare-release minor --execute
```

The command updates internal dependency requirements and the changelog,
regenerates the libraries and fuzz targets, and runs the workspace tests.
Review the commit and tag before pushing. For example, to publish 1.1.0
from the release branch, run `git push --atomic origin HEAD refs/tags/v1.1.0`.

Pushing a `vX.Y.Z` tag starts the release workflow. It verifies the tag and
generated files, runs `cargo publish --workspace --exclude benches --dry-run`
with stable Cargo (1.90 or later), publishes the workspace crates to
crates.io, and creates one GitHub release. If publication stops partway through, rerun the workflow
on the same tag. Already published versions are skipped. The private
benchmarks and fuzz packages keep their own versions.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.
