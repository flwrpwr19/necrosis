# Parser fuzzing

The `fuzz_parse` target feeds mutated source text into the same parser entry point used by the CLI. It lives in a separate Cargo workspace so the ordinary Rust 1.75 CI gate can run without nightly or libFuzzer.

With a Rust nightly toolchain and `cargo-fuzz` available, run the two-minute Phase 0 smoke test from the repository root.

```sh
mkdir -p fuzz/corpus/fuzz_parse
cp crates/necrosis_syntax/tests/cases/positive/*.nc fuzz/corpus/fuzz_parse/
cp crates/necrosis_syntax/tests/cases/negative/*.nc fuzz/corpus/fuzz_parse/
cargo +nightly fuzz run fuzz_parse -- -max_total_time=120
```

Artifacts appear under `fuzz/artifacts/fuzz_parse/`. Reproduce a failure with `cargo +nightly fuzz run fuzz_parse PATH_TO_ARTIFACT` and add a minimized regression to the syntax tests.
