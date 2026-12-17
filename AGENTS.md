# Working on v_escape

Run commands from the workspace root. Use stable Rust with `rustfmt` and
`clippy`. Keep the code compatible with Rust 1.89.0 and the 2024 edition.
Before editing, run `git status --short` to identify existing changes.

## Where to make changes

| What you want to change | Where to start |
| --- | --- |
| Bytes to escape and their replacements | The library's template in `packages/v_*escape/src/_lib.rs` |
| Template parsing, lookup tables, or SIMD strategy selection | [packages/codegen-base](packages/codegen-base/README.md) |
| The generator CLI, generated documentation, or shared tests | `packages/codegen/src/main.rs` and `packages/codegen/src/tests.rs` |
| The public `escape!` macro | `packages/proc-macro` and the integration tests in `packages/v_escape` |
| Runtime behavior, vector operations, or architecture dispatch | `packages/base/src/generic.rs`, `vector.rs`, and `arch/` |
| Benchmark inputs and performance measurements | [benches](benches/README.md), especially `src/corpora.rs` and `src/common.rs` |

## Changing a generated library

The four generated libraries are `v_htmlescape`, `v_html5escape`,
`v_jsonescape`, and `v_latexescape`. Make changes in the template or the
generator. Regeneration overwrites `src/lib.rs` and `tests/lib.rs` and may
rewrite `Cargo.toml`, so manual edits to those files can be lost.

To work on a single library, use these commands with HTML5 as an example.

```sh
cargo run -p v_escape_codegen -- -i packages/v_html5escape
cargo fmt -p v_html5escape
cargo test -p v_html5escape --all-features
```

After changing the shared generator, run `sh scripts/generate.sh`. The script
regenerates all four libraries, formats the workspace, and runs the tests
with all features enabled. Review the template and generated diffs together.
Running the generator a second time should produce identical code.

## Working with SIMD

In `packages/codegen-base/src`, `predicate.rs` defines candidates and their
byte coverage. `optimizer.rs` searches for the lowest-cost combination that
covers every target byte. `cost.rs` scores strategies and `switch.rs` emits
the corresponding `Vector` operations.

- Keep strategy selection automatic and deterministic. Use the same model
  for all escape tables. Avoid special cases tied to a library or corpus.
- Test all 256 byte values, wrapping addition, and signed comparisons.
  The combined mask must cover every target byte. Any extra match requires
  `FALSE_POSITIVE = true` and scalar verification.
- Count the OR instructions that combine results. Deduplicate constants and
  count shared transformations once. The default limits are 4 predicates,
  8 constants, and 11 operations per vector. The constant budget estimates
  register pressure in the loop that processes four vectors per iteration.
- When changing pruning or scoring, compare the optimizer with the exhaustive
  search in `packages/codegen-base/src/optimizer/tests.rs`. Cover exact matches,
  false positives, and resource limits that make a solution impossible.
- Preserve the scalar fallback and the SSE2, AVX2, NEON, and wasm32 SIMD128
  backends. Check that `escape_bytes` preserves every byte without a replacement,
  even when the input contains invalid UTF-8.

## Validating changes

Run `cargo test -p v_escape-codegen-base` while developing the optimizer.
Use `--workspace` for the full test suite because `benches` is outside the
default workspace members.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-features -- -D warnings
cargo test --workspace --all-features
cargo test --no-default-features --features fmt,string,bytes
git diff --check
```

See [.github/workflows/ci.yml](.github/workflows/ci.yml) for checks covering
other architectures, the minimum supported Rust version, and builds without
SIMD. Report which platforms you verified.

## Before committing

Follow [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/)
for commit messages.

Leave `CHANGELOG.md` unchanged for ordinary `chore` and `test` commits, including scoped
commits such as `chore(ci)` and `test(base)`. For all other commit types, add
the user-visible change under `Unreleased` using the existing categories and
style. Review the changelog diff together with the code and tests before
committing.

## Releasing the workspace

The nine public crates inherit `workspace.package.version` from the root
`Cargo.toml`. Keep `benches` and the fuzz packages on their private versions.
Choose the largest bump required by any public crate.

- Use `patch` for compatible fixes that work with the same runtime API.
- Use `minor` for new public APIs or generated code that needs new runtime
  helpers. The generator uses its major and minor version for new
  `v_escape-base` dependencies.
- Use `major` for breaking changes.

Start on the release branch with a clean working tree and the release notes
committed under `Unreleased`. Install `cargo-release` once and preview the
chosen bump. This example uses `minor`.

```sh
cargo install cargo-release --version 0.25.18 --locked
cargo prepare-release minor
```

Review the preview, then run `cargo prepare-release minor --execute` to
prepare the release locally. The command updates the workspace version and
internal dependencies, regenerates the libraries and fuzz targets, and runs
the workspace tests. The automated `chore(release)` commit moves the
`Unreleased` entries under a dated version heading. The command creates one
annotated tag and leaves the commit and tag local.

Review the commit, tag, and notes. Use the actual tag in place of `v1.1.0`.
The workspace publication check requires stable Cargo 1.90 or later.

```sh
git show --stat HEAD
git tag --points-at HEAD
python3 scripts/release-notes.py v1.1.0
cargo publish --workspace --exclude benches --dry-run
```

When publication is authorized, push the branch and release tag together
with `git push --atomic origin HEAD refs/tags/v1.1.0`. Pushing the tag starts
the [release workflow](.github/workflows/release.yml). It verifies the tag,
generated files, tests, and packages, publishes to crates.io using the
`CARGO_REGISTRY_TOKEN` repository secret, and creates one GitHub release.
If publication stops partway through, rerun the workflow on the same tag.
It skips package versions already published.

## Measuring performance

Save a Criterion baseline before changing a strategy. After the change,
repeat the measurement with the same CPU, Rust version, and `RUSTFLAGS`.

```sh
cargo bench -p benches -- --save-baseline before
cargo bench -p benches -- --baseline before
```

For a quick check of HTML application workloads, run
`cargo bench -p benches --bench v_htmlescape -- 'real/'`. Compare the
historical workloads too. Include inputs that need no escaping, multilingual
text, and structured data. Prepare inputs outside the timed loop and validate
new corpora with `cargo test -p benches`.

To investigate an x86-64 regression, generate assembly with
`cargo rustc --release -p v_htmlescape -- --emit=asm`. Find the resulting
`.s` file under `target/release` and compare the SSE2 and AVX2 loops.
Look for stack accesses, constant reloads, and redundant instructions.
Report the selected strategy, operation count, distinct constants, false
positives, and before-and-after timings for each corpus. Flag regressions
even when other workloads improve.
