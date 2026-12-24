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
| Read by index | 0.69–0.70 ns | 1.04 ns | 2.51 ns |
| Set by index | 1.39 ns | 1.39 ns | 2.09 ns |
| New vector, 1000 pushes, released | 2.97–2.98 µs | 1.43 µs | 2.52 µs |
| Vector push and pop | 6.95–6.98 ns | 6.95 ns | 11.84 ns |
| Map get, number | 10.42–10.84 ns | 12.92–12.96 ns | 19.36 ns |
| Set contains, number | 3.42–3.89 ns | 3.79–4.10 ns | 6.18 ns |
| Set contains, text | 13.19–13.52 ns | 6.22–6.23 ns | 9.34 ns |
| New map, 1000 inserts, released | 8.12–8.21 µs | 14.92–15.39 µs | 20.70 µs |
| Queue push and pop | 6.95–7.33 ns | 7.32–7.33 ns | 12.35 ns |

Vectors that grow take half as long as in C, and looking up a text in a set
takes half as long too. Reading a number from a map takes about 20% longer,
and filling a new map about 85% longer.

Whole programs from our own backend (`benchmarks/`), as the median of 11
runs taken in turns. This is a run of its own, so its times differ a little from
those in `speed.json`:

| Program | C collections | Necrosis collections | Ratio |
| --- | ---: | ---: | ---: |
| `sieve` | 314 ms | 316 ms | 1.00 |
| `matrix` | 494 ms | 580 ms | 1.17 |
| `numbers` | 200 ms | 257 ms | 1.29 |
| `words` | 55 ms | 48 ms | 0.88 |
| `points` | 1077 ms | 1026 ms | 0.95 |
| `maze` | 71 ms | 75 ms | 1.06 |
| `pieces` | 288 ms | 273 ms | 0.95 |
| The compiler builds itself | 289 ms | 296 ms | 1.02 |

`matrix` and `numbers` are the clear losses. `matrix` spends its time on reads by
index, each of which is a call, and our backend needs more instructions for one
than Clang. `numbers` counts in a map with keys in sequence. A simpler hash made
it faster than C, but keys that are evenly far apart could crowd with it, and a
map of them became quadratic. The hash now mixes all bits of the key, which costs
two more multiplications and puts keys in sequence less neatly.

## Speed of release programs

Measured on 2026-12-24 at `f001a71`, on an Apple M5 Pro with macOS 27.3.1 on
mains power, as the median of 11 runs. The number after each time is the ratio
to C. `speed.json` has the same figures.

```sh
cargo build --release -p necrosis_driver
target/release/necrosis build --release compiler
python3 scripts/speed-benchmark.py --record COMMIT --limit
```

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `calls` | 366 ms (0.99) | 600 ms (1.63) | 369 ms (1.00) | 367 ms (0.99) |
| `sieve` | 122 ms (1.03) | 163 ms (1.37) | 119 ms (1.00) | 121 ms (1.02) |
| `matrix` | 18 ms (1.02) | 162 ms (9.28) | 18 ms (1.00) | 18 ms (1.02) |
| `numbers` | 75 ms (1.37) | 170 ms (3.10) | 55 ms (1.00) | 108 ms (1.96) |
| `words` | 25 ms (1.83) | 31 ms (2.24) | 14 ms (1.00) | 18 ms (1.28) |
| `points` | 84 ms (1.00) | 572 ms (6.82) | 84 ms (1.00) | 84 ms (1.00) |
| `maze` | 15 ms (1.45) | 45 ms (4.38) | 10 ms (1.00) | 16 ms (1.58) |
| `pieces` | 119 ms (0.52) | 178 ms (0.78) | 229 ms (1.00) | 148 ms (0.64) |
| `trees` | 132 ms (0.77) | 278 ms (1.63) | 170 ms (1.00) | 186 ms (1.09) |
| **All** | **1.05** | **2.60** | **1.00** | **1.13** |

`words` is the only program over the limit of 1.5 times as long as C.

### Where `words` spends its time

These are medians of 41 runs, with about 2 ms of each being the start of the
process.

| Program | Time |
| --- | ---: |
| `words` in Necrosis | 24.4 ms |
| only `split`, no counting | 11.7 ms |
| only counting, `split` once | 12.0 ms |
| `words` in C | 13.5 ms |
| only the cutting, in C | 7.1 ms |
| `words` in C, with each word copied to a block of its own | 24.2 ms |

`split` allocates and copies each word, and the C and Rust programs only point
into the text. With the same copies, C takes as long as Necrosis. If `split`
shared the memory of its text and cost what the cutting costs in C, `words`
would take about 19.8 ms, 1.47 times as long as C. That is an estimate and only
just under the limit. Counting also takes longer than in C, because `get` and
`insert` each search the map, and C searches once.

### Where our own backend spends its time

These are its slowest three programs. The shares come from `sample` on longer
versions of them, and leave out the start of the process.

- `matrix` (9.28): 97% is in `main`, whose inner loop has 42 instructions for each
  element. Each turn checks three bounds, reads the vectors' addresses from the
  stack again, and moves each float between two kinds of registers. Clang checks
  the bounds once before the loop and then uses vector instructions.
- `points` (6.82): over 80% is in the runtime, which allocates, fills, reads and
  releases an option and a record in each turn. The Rust compiler removes both.
- `maze` (4.38): 37% is in the program itself. About 11% is copying memory when
  the vector and the queue grow, and most of the rest is pushes, pops and the
  options that `pop` allocates.

Options and records without allocated memory would help two of the three, so
they should be written in Necrosis first. Checks of bounds before loops come
next, for `matrix`.
