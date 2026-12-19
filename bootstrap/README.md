# Necrosis bootstrap

This project is the first Necrosis-written reader for the compiler's
versioned textual MIR. It reads a canonical MIR stream from standard input
and reports the rite and block counts after checking the file envelope,
source spans, instruction arity, terminators, and branch targets.

```sh
cargo build --locked -p necrosis_driver
target/debug/necrosis build --release bootstrap
target/debug/necrosis mir bootstrap > /tmp/necrosis-bootstrap.mir
target/debug/necrosis mir --verify /tmp/necrosis-bootstrap.mir
bootstrap/target/release/mir-reader < /tmp/necrosis-bootstrap.mir
```

The Rust compiler still verifies operands, tissues, ownership, and data flow.
The new reader recognizes canonical space-separated instructions from
`necrosis mir`. It does not construct a typed graph or generate code.
The differential test compiles source fixtures and the reader itself, checks
their MIR with both programs, and requires both to reject malformed inputs.

## Memory

The reader walks the stream one line at a time and keeps only counters and
the current tokens in its source-level state. The current native runtime
keeps transient strings and split tokens in its startup region until exit,
so actual resident memory still grows with input.

One local macOS ARM64 smoke measured the reader process with
`/usr/bin/time -l` on repeated one-block void rites. Input was redirected
before starting the measurement. The compiler and Rust verifier were run
separately.

| Rites | MIR input | Peak reader RSS |
| ---: | ---: | ---: |
| 100 | 6,496 bytes | 1.70 MiB |
| 10,000 | 668,896 bytes | 13.56 MiB |

These numbers measure reader scaling only. The compiler memory gate requires
paired clean and incremental builds and peak combined RSS across the full
process tree. Reclaiming transient MIR text between lines is an open
dependency for bounded-memory reading.
