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

For a standalone crate, the generator adds `[workspace]` and declares
`v_escape-base = "1"` in `[workspace.dependencies]`. For a workspace member,
it uses the existing workspace root. Existing dependency sources, comments,
and custom settings are preserved.

When testing unreleased generator changes, use the matching runtime from
the same checkout. For example, set `v_escape-base = { path = "/path/to/v_escape/packages/base" }`
in `[workspace.dependencies]` if the generated code uses SWAR helpers
unavailable in `v_escape-base` 1.0.0.

Each run updates the crate's `Cargo.toml` and overwrites `src/lib.rs`,
`tests/lib.rs`, and `fuzz/fuzz_targets/fuzz_target_1.rs`. It creates
`fuzz/Cargo.toml` and `fuzz/.gitignore` if missing. Keep custom tests and
fuzz targets in separate files.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.
