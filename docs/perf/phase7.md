# Phase 7 native backend comparison

Measured on an Apple M5 Pro with 24 GB RAM, macOS 27.2.1, Apple Clang
21.0.0, and Necrosis built with Rust 1.75 in release mode.

```sh
cargo build --locked --release -p necrosis_driver
python3 scripts/phase7-backends.py target/release/necrosis
```

| Workload | Backend | Cold build | Warm build | Executable runtime | Executable size |
| --- | --- | ---: | ---: | ---: | ---: |
| Inline arithmetic | cranelift | 131.9 ms | 29.1 ms | 50.49 ms | 95,448 B |
| Inline arithmetic | llvm | 154.0 ms | 36.4 ms | 50.81 ms | 95,448 B |
| Helper call | cranelift | 133.0 ms | 31.8 ms | 52.47 ms | 95,496 B |
| Helper call | llvm | 175.9 ms | 40.6 ms | 51.70 ms | 95,496 B |

Each workload runs a 50-million-iteration integer recurrence with wrapping
arithmetic. The helper-call workload puts the arithmetic in a separate rite
in the same tome. Both backends produced the same output as each other and
across the two source forms.

Build numbers are medians of five trials with alternating backend order.
Each cold trial starts without a target directory. The warm build repeats
the same command against its object cache. Executable measurements include
process startup and report the median of 15 runs. Sizes are the linked
executables, including the C runtime.

LLVM produced the same executable sizes and similar runtimes on these
workloads. LLVM builds took 22–43 ms longer with a cold cache and about
7–9 ms longer with a warm cache. These measurements cover one macOS host
and two integer workloads.

## Scalar MIR optimization

After enabling the shared release MIR pass, a local Apple Silicon run with
the debug compiler and five trials produced the following medians. These
numbers compare the two source forms on the same run. The earlier table
used a release compiler and separate measurement conditions.

| Workload | Backend | Cold build | Warm build | Executable runtime | Executable size |
| --- | --- | ---: | ---: | ---: | ---: |
| Inline arithmetic | Cranelift | 206.7 ms | 45.4 ms | 74.92 ms | 95,448 B |
| Helper call | Cranelift | 202.0 ms | 44.5 ms | 75.18 ms | 95,496 B |
| Inline arithmetic | LLVM | 256.4 ms | 58.4 ms | 74.45 ms | 95,448 B |
| Helper call | LLVM | 249.3 ms | 58.1 ms | 74.64 ms | 95,496 B |

All four executions returned the same recurrence result. The CI regression
checks the optimized MIR for surviving calls and dead branches and verifies
that unused division by zero still traps.
