# Memory, size, build and start against C and Rust

How long the programs run is in [phase7.md](phase7.md). This page has the other metrics.

```sh
cargo build --release -p necrosis_driver
target/release/necrosis build --release compiler
python3 scripts/footprint-benchmark.py
```

It takes just under two minutes and runs on macOS only. Name programs to measure only
those, or use `--metric memory`, `size`, `start` or `build`.

These were measured at `11f9f0d` on 2026-12-28, on an Apple M5 Pro with macOS 27.4 on mains
power. The load average was between 4 and 5, with a browser and a music player open. C is
built by Apple Clang 21.0.0 with `-O3`, and Rust by 1.75 with `-C opt-level=3`. That is the
version that `rust-toolchain.toml` sets for this repository, not the newest: Rust 1.95 crashes
while it builds `large`. The figures are in [footprint.json](footprint.json).

Three whole runs gave the same verdicts on memory, size and start. The least certain is the
memory of `pieces`: with our own backend, one more page of 16 kB makes it level, and that has
happened in a run of a few programs. The line under each table names the programs within 0.03
of the better of C and Rust.

The number after each value is the ratio to C. In a program, Necrosis is:

- **ahead** if it takes at most 0.99 times as much as the better of C and Rust,
- **behind** if it takes more than 1.01 times as much,
- **level** otherwise.

A metric is reached when Necrosis is ahead in every program.

## Peak memory

The most memory that the process had at once, from `wait4`, as the median of three runs.
It includes what macOS gives each process, which is about 1.5 MB for a program that does
nothing. A kB is 1,024 bytes here.

**Not reached.** Only `pieces` is ahead of both, and `sieve` is level.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 1,584 kB (1.02) | 1,600 kB (1.03) | 1,552 kB (1.00) | 1,696 kB (1.09) |
| `calls` | 1,600 kB (1.02) | 1,616 kB (1.03) | 1,568 kB (1.00) | 1,696 kB (1.08) |
| `sieve` | 160,016 kB (1.00) | 160,048 kB (1.00) | 159,968 kB (1.00) | 160,144 kB (1.00) |
| `matrix` | 8,672 kB (1.16) | 8,704 kB (1.16) | 7,488 kB (1.00) | 7,792 kB (1.04) |
| `numbers` | 13,952 kB (1.43) | 13,984 kB (1.43) | 9,776 kB (1.00) | 6,240 kB (0.64) |
| `words` | 2,224 kB (1.16) | 2,336 kB (1.22) | 1,920 kB (1.00) | 2,160 kB (1.12) |
| `points` | 1,600 kB (1.03) | 1,616 kB (1.04) | 1,552 kB (1.00) | 1,696 kB (1.09) |
| `maze` | 35,024 kB (1.07) | 35,056 kB (1.07) | 32,832 kB (1.00) | 35,152 kB (1.07) |
| `pieces` | 1,632 kB (0.97) | 1,648 kB (0.98) | 1,680 kB (1.00) | 1,792 kB (1.07) |
| `trees` | 9,824 kB (2.69) | 9,840 kB (2.70) | 3,648 kB (1.00) | 3,856 kB (1.06) |
| **All** | **1.19** | **1.20** | **1.00** | **1.02** |

- Necrosis: ahead of both in 1 of 10 programs, level in 1. Close to a limit: `hello`, `calls`, `sieve`, `pieces`.
- Necrosis, own backend: ahead of both in 1 of 10 programs, level in 1. Close to a limit: `sieve`, `pieces`.

## Size of the program

The program file after `strip -x`. The system's libraries are not in it for any of the
languages.

**Not reached.** Every program is smaller than in Rust and larger than in C.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 75,752 bytes (2.26) | 113,304 bytes (3.39) | 33,464 bytes (1.00) | 329,848 bytes (9.86) |
| `calls` | 75,768 bytes (2.26) | 113,304 bytes (3.39) | 33,464 bytes (1.00) | 330,168 bytes (9.87) |
| `sieve` | 75,768 bytes (2.26) | 113,304 bytes (3.37) | 33,592 bytes (1.00) | 346,680 bytes (10.32) |
| `matrix` | 75,768 bytes (2.25) | 113,304 bytes (3.37) | 33,640 bytes (1.00) | 346,520 bytes (10.30) |
| `numbers` | 75,768 bytes (2.26) | 113,304 bytes (3.37) | 33,592 bytes (1.00) | 347,424 bytes (10.34) |
| `words` | 92,296 bytes (2.71) | 113,304 bytes (3.33) | 34,040 bytes (1.00) | 347,592 bytes (10.21) |
| `points` | 75,768 bytes (2.26) | 113,304 bytes (3.39) | 33,464 bytes (1.00) | 330,168 bytes (9.87) |
| `maze` | 75,768 bytes (2.26) | 113,304 bytes (3.37) | 33,592 bytes (1.00) | 346,696 bytes (10.32) |
| `pieces` | 75,768 bytes (2.24) | 113,304 bytes (3.34) | 33,896 bytes (1.00) | 346,824 bytes (10.23) |
| `trees` | 75,768 bytes (2.26) | 113,304 bytes (3.37) | 33,592 bytes (1.00) | 346,696 bytes (10.32) |
| **All** | **2.30** | **3.37** | **1.00** | **10.16** |

- Necrosis: ahead of both in 0 of 10 programs, level in 0.
- Necrosis, own backend: ahead of both in 0 of 10 programs, level in 0.

## Time to start

Hello World from its start to its end, as the median of 1,001 runs that take turns. Each
program ran five times before, so its file was already in memory.

**Not reached.** Necrosis starts sooner than Rust, but 5% to 6% later than C.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 1.13 ms (1.06) | 1.11 ms (1.05) | 1.06 ms (1.00) | 1.25 ms (1.18) |

- Necrosis: ahead of both in 0 of 1 programs, level in 0.
- Necrosis, own backend: ahead of both in 0 of 1 programs, level in 0.

## Time to build

From the source to a linked release program, in a new directory each time, as the median of
three builds after one that does not count. `large` is generated: 400 rites with a loop
each, all called from `main`.

Both backends build the runtime of Necrosis each time, with
`necrosis build --release --backend llvm` and `scripts/native-backend.py --release --build`, so
that is in their times. C and Rust come with their libraries built.

The last column is our own backend with its runtime built before. No command does that yet, so
it does not count. It shows what keeping the runtime between builds could give: less time than
C and Rust in all 11 programs.

**Not reached.** Our own backend is ahead of both only in `large`, and LLVM in none.

| Program | Necrosis | Necrosis, own backend | C | Rust | Own backend, runtime ready |
| --- | --: | --: | --: | --: | --: |
| `hello` | 379 ms (9.58) | 406 ms (10.26) | 40 ms (1.00) | 54 ms (1.38) | 34 ms (0.85) |
| `calls` | 412 ms (9.17) | 352 ms (7.85) | 45 ms (1.00) | 63 ms (1.40) | 36 ms (0.80) |
| `sieve` | 392 ms (8.09) | 340 ms (7.01) | 48 ms (1.00) | 74 ms (1.52) | 34 ms (0.71) |
| `matrix` | 395 ms (8.33) | 338 ms (7.14) | 47 ms (1.00) | 83 ms (1.75) | 36 ms (0.76) |
| `numbers` | 394 ms (7.97) | 406 ms (8.21) | 49 ms (1.00) | 108 ms (2.19) | 34 ms (0.69) |
| `words` | 414 ms (7.46) | 335 ms (6.03) | 56 ms (1.00) | 118 ms (2.11) | 35 ms (0.62) |
| `points` | 384 ms (9.21) | 335 ms (8.02) | 42 ms (1.00) | 59 ms (1.41) | 35 ms (0.83) |
| `maze` | 402 ms (7.47) | 337 ms (6.25) | 54 ms (1.00) | 82 ms (1.52) | 35 ms (0.66) |
| `pieces` | 397 ms (8.39) | 333 ms (7.04) | 47 ms (1.00) | 84 ms (1.78) | 35 ms (0.73) |
| `trees` | 396 ms (8.94) | 338 ms (7.64) | 44 ms (1.00) | 66 ms (1.49) | 34 ms (0.77) |
| `large` | 2,988 ms (6.04) | 411 ms (0.83) | 494 ms (1.00) | 1,016 ms (2.06) | 110 ms (0.22) |
| **All** | **8.18** | **6.11** | **1.00** | **1.67** | **0.66** |

- Necrosis: ahead of both in 0 of 11 programs, level in 0.
- Necrosis, own backend: ahead of both in 1 of 11 programs, level in 0.

## Where the distance is

- **Memory of `trees`.** Its largest tree has 131,071 nodes. Over what Hello World takes,
  that is about 64 bytes a node in Necrosis and 16 in C.
- **Memory of `numbers`.** Its map takes 1.43 times as much as C's and over twice as much as
  Rust's. The cause is not known yet.
- **Size.** Nearly all programs of a backend have the same size, whatever they do: the runtime
  is linked whole. In a trial, letting the linker leave out what is not used took `calls`
  with our own backend from 113,296 to 55,232 bytes.
- **Building with our own backend.** The small programs take 333 to 406 ms, and 34 to 36 ms
  when the runtime is already built. So about nine tenths of the time is the runtime.
- **Building with LLVM.** Hello World takes 0.4 s. A second build in the same directory, which
  finds the runtime, took 90 ms in a trial. `large` takes over 2.5 s more than Hello World, so
  its own code is slow to build as well.
- **Starting.** Necrosis takes 0.05 to 0.07 ms longer than C. The cause is not known yet.
