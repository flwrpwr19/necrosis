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

## Memory in Necrosis

Programs from our own backend now use a runtime whose allocation, counts,
`Option`, `Result` and records are written in Necrosis. These figures compare
it with the same rites in C, which the Cranelift, LLVM and C backends keep.
They were measured on 2026-12-24 on an Apple M5 Pro with macOS 27.3.1. Each is
the range of two runs, taken in turns. The x64 column is one run of our own
rites under Rosetta, so it says little about a real x64 processor.

```sh
python3 scripts/native-backend.py --part memory --memory c
python3 scripts/native-backend.py --part memory --memory own
```

| Operation | C | Necrosis | Necrosis, x64 |
| --- | ---: | ---: | ---: |
| Retain and release | 1.11–1.13 ns | 0.89–1.10 ns | 1.41 ns |
| New option, released | 3.49–3.63 ns | 3.83–3.84 ns | 6.07 ns |
| New record of 4, released | 8.28–8.54 ns | 10.84–10.88 ns | 15.91 ns |
| Field of a record | 0.88–0.92 ns | 0.83–0.88 ns | 1.44 ns |
| Chain of 100 options, released | 370–371 ns | 368–369 ns | 648 ns |

A new record takes about 29% longer than in C, and a new option about 8%. The
others are the same or faster. The compiler, built with our own backend,
builds itself in 0.19 s with either memory.

## Collections in Necrosis

Vectors, maps, sets and queues of programs from our own backend are now written
in Necrosis too. These figures compare them with the same rites in C. They were
measured on 2026-12-24 on the same Apple M5 Pro, but on battery in low power
mode, where everything takes about 1.6 times as long. So compare the columns
with each other, not with the table above. Each is the range of two runs, taken
in turns. The x64 column is one run under Rosetta.

| Operation | C | Necrosis | Necrosis, x64 |
| --- | ---: | ---: | ---: |
| Read by index | 0.70–1.04 ns | 1.04 ns | 1.74 ns |
| Set by index | 1.04–1.39 ns | 1.39 ns | 2.09 ns |
| New vector, 1000 pushes, released | 2.96–2.97 µs | 1.43–1.44 µs | 2.50 µs |
| Vector push and pop | 6.95 ns | 6.95 ns | 11.83 ns |
| Map get, number | 10.32–11.02 ns | 8.38–9.08 ns | 14.74 ns |
| Set contains, number | 3.55 ns | 2.47–2.82 ns | 5.07 ns |
| Set contains, text | 13.12–13.17 ns | 6.11–6.45 ns | 9.42 ns |
| New map, 1000 inserts, released | 8.12–8.22 µs | 12.74–12.81 µs | 18.62 µs |
| Queue push and pop | 6.95–7.30 ns | 7.31–7.48 ns | 12.44 ns |

Vectors that grow take half as long as in C, and looking up a text in a set
takes half as long too. Filling a new map takes about 56% longer.

Whole programs from our own backend (`benchmarks/`), as the median of 11
runs taken in turns:

| Program | C collections | Necrosis collections | Ratio |
| --- | ---: | ---: | ---: |
| `sieve` | 313 ms | 314 ms | 1.00 |
| `matrix` | 491 ms | 621 ms | 1.26 |
| `numbers` | 199 ms | 178 ms | 0.89 |
| `words` | 55 ms | 49 ms | 0.89 |
| `points` | 1047 ms | 997 ms | 0.95 |
| `maze` | 69 ms | 72 ms | 1.04 |
| `pieces` | 288 ms | 273 ms | 0.95 |
| The compiler builds itself | 285 ms | 292 ms | 1.02 |

`matrix` is the one clear loss. It spends its time on reads by index, each of
which is a call, and our backend needs more instructions for one than Clang.
