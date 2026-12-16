# v_htmlescape-bench

Benchmark suite for v_escape crates using Criterion.

## Usage

```bash
cargo bench
```

This will run benchmarks for:

- v_htmlescape
- v_html5escape
- v_jsonescape
- v_latexescape

## Documentation

- Minimum supported Rust version: 1.89.0 or later

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.

## Scalar and selected fallback

Run `cargo bench -p benches --bench fallback` to compare the byte loop
(`scalar`) with the non-SIMD dispatch target (`fallback`). Both use the same
generated template and reuse a byte buffer. To compare across revisions,
run the following before editing, then replace `--save-baseline before`
with `--baseline before` after editing.

```sh
taskset -c 4 cargo +stable bench -p benches --bench fallback -- '/fallback/' --sample-size 20 --warm-up-time 0.05 --measurement-time 0.15 --nresamples 2000 --noplot --save-baseline before
```

The example pins the run to logical CPU 4 on Linux. Adjust it for your host.

## Aggregate public API timings

Run `cargo bench -p benches --bench aggregate` to time one pass through
each input mix using `escape_string` and the normal CPU dispatch. Each
input is escaped once per pass into a reused, preallocated buffer.

- `all` includes the 17 historical and boundary cases and 9 application inputs.
- `full_words` excludes inputs shorter than one machine word from `all`.
- `fields` measures the 8 application fields without the large access log.

Compare elapsed time per pass across revisions with the same benchmark
sources, CPU and compiler. Large documents dominate `all`. Use `fields`
to check whether those documents hide changes in common short values.
