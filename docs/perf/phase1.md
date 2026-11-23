# Phase 1 check benchmark

```sh
cargo bench --locked -p necrosis_check --bench check
```

The harness creates ten tomes with 250 four-line functions each. It loads
the inputs into a fresh query database for each of nine samples and runs
parsing, resolution, inference, and ownership analysis. The harness verifies
that every sample finishes with zero diagnostics and zero deferred regions.
It measures the compiler pipeline in memory. File I/O and CLI startup are
outside the timed section.

| Snapshot | Hardware | Toolchain | Median | Range | Roadmap budget |
|---|---|---|---:|---:|---:|
| CLI integration | Apple M5 Pro | Rust 1.75, release | 9.03 ms | 8.53–10.92 ms | <200 ms |
| Phase 1 core gate | Apple M5 Pro | Rust 1.75, release | 10.63 ms | 9.03–12.84 ms | <200 ms |

The harness uses the standard library and prints its measurements directly.
