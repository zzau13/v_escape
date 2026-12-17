# [![Documentation](https://docs.rs/v_escape_codegen/badge.svg)](https://docs.rs/v_escape_codegen/) [![Latest version](https://img.shields.io/crates/v/v_escape_codegen.svg)](https://crates.io/crates/v_escape_codegen)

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

## Features in the generated crate

The default features are `std`, `fmt`, `string`, and `bytes`.

| Feature | Behavior |
| --- | --- |
| `fmt` | `escape_fmt(&str)` returns a value that implements `Display`. |
| `string` | `escape_string(&str, &mut String)` appends escaped text. |
| `bytes` | `escape_bytes(&[u8], &mut Vec<u8>)` appends escaped bytes. |
| `alloc` | Enables allocation support in `v_escape-base`. |
| `std` | Enables standard library support and `alloc`. |

`escape_bytes` preserves every byte outside the escape table, including
invalid UTF-8.

## Run the generated fuzz target

With nightly Rust and `cargo-fuzz` installed, run the following command
from the generated crate's directory.

```sh
cargo +nightly fuzz run fuzz_target_1 -- -runs=10000
```

The target checks arbitrary byte sequences against the template's replacement
table. For valid UTF-8 it also checks the string and formatting APIs.

## License

Licensed under either of

- [Apache License, Version 2.0](https://www.apache.org/licenses/LICENSE-2.0)
- [MIT license](https://opensource.org/licenses/MIT)

at your option.
