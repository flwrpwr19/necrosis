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

## Reader throughput and memory

The MIR validation rules are in Necrosis. A small C transport reuses a line
buffer and a field-offset array. The compiler reads field categories and
numbers by index, with no C pointers escaping into Necrosis. Scratch grows
with the widest input line rather than the entire stream. The reader does
not retain a typed program.

```sh
target/debug/necrosis build --release bootstrap
python3 scripts/phase8-mir-perf.py --max-growth-mib 4
```

The harness verifies output counts and reports wall time, throughput, and
peak RSS at three input sizes. Linux CI runs the scaling check. It allows
4 MiB of RSS growth above the smallest workload.

A local macOS ARM64 run alternated the original and current readers on
identical MIR over five trials. Each synthetic rite has three blocks with
integer arithmetic, a store, a load, and a conditional branch. Time is the
median including process startup. RSS is the maximum of the trials.

| Rites | MIR input | Original time | Current time | Original RSS | Current RSS |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 236,896 bytes | 8.94 ms | 4.74 ms | 6.42 MiB | 1.56 MiB |
| 10,000 | 2,378,896 bytes | 48.17 ms | 13.70 ms | 49.77 MiB | 1.55 MiB |
| 100,000 | 23,888,896 bytes | 453.57 ms | 115.86 ms | 483.52 MiB | 1.55 MiB |

These measurements cover the reader process. The compiler's separate memory
gate covers clean and incremental builds and combined peak RSS across the
full process tree. See the [scaling design](../docs/compiler-scaling.md).
