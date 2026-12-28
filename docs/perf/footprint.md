# Memory, size, build and start against C and Rust

How long the programs run is in [phase7.md](phase7.md). This page has the other metrics.

```sh
cargo build --release -p necrosis_driver
target/release/necrosis build --release compiler
python3 scripts/footprint-benchmark.py
```

It takes about a minute and a half and runs on macOS only. Name programs to measure only
those, or use `--metric memory`, `size`, `start` or `build`.

These were measured at `fb05946` on 2026-12-28, on an Apple M5 Pro with macOS 27.4 on mains
power. The load average was between 2.5 and 4.5, with a browser and a music player open. C is
built by Apple Clang 21.0.0 with `-O3`, and Rust by 1.75 with `-C opt-level=3`. That is the
version that `rust-toolchain.toml` sets for this repository, not the newest: Rust 1.95 crashes
while it builds `large`. The figures are in [footprint.json](footprint.json).

This run and the ones before it gave the same verdicts on memory, size and start, and two runs
gave the same on the time to build. The least certain is the memory of `pieces`: with our own
backend, two more pages of 16 kB make it level, and that has happened in a run of a few
programs. The line under each table names the programs within 0.03 of the better of C and Rust.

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
| `hello` | 1,584 kB (1.02) | 1,584 kB (1.02) | 1,552 kB (1.00) | 1,696 kB (1.09) |
| `calls` | 1,584 kB (1.01) | 1,616 kB (1.03) | 1,568 kB (1.00) | 1,696 kB (1.08) |
| `sieve` | 160,016 kB (1.00) | 160,048 kB (1.00) | 159,968 kB (1.00) | 160,144 kB (1.00) |
| `matrix` | 8,672 kB (1.16) | 8,704 kB (1.16) | 7,488 kB (1.00) | 7,792 kB (1.04) |
| `numbers` | 13,952 kB (1.43) | 13,968 kB (1.43) | 9,776 kB (1.00) | 6,240 kB (0.64) |
| `words` | 2,224 kB (1.16) | 2,336 kB (1.22) | 1,920 kB (1.00) | 2,160 kB (1.12) |
| `points` | 1,616 kB (1.04) | 1,616 kB (1.04) | 1,552 kB (1.00) | 1,696 kB (1.09) |
| `maze` | 35,008 kB (1.07) | 35,056 kB (1.07) | 32,832 kB (1.00) | 35,152 kB (1.07) |
| `pieces` | 1,616 kB (0.96) | 1,632 kB (0.97) | 1,680 kB (1.00) | 1,792 kB (1.07) |
| `trees` | 9,824 kB (2.69) | 9,840 kB (2.70) | 3,648 kB (1.00) | 3,824 kB (1.05) |
| **All** | **1.19** | **1.20** | **1.00** | **1.01** |

- Necrosis: ahead of both in 1 of 10 programs, level in 1. Close to a limit: `hello`, `calls`, `sieve`.
- Necrosis, own backend: ahead of both in 1 of 10 programs, level in 1. Close to a limit: `hello`, `sieve`, `pieces`.

## Size of the program

The program file after `strip -x`. The system's libraries are not in it for any of the
languages.

**Not reached.** Every program is smaller than in Rust and larger than in C.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 75,752 bytes (2.26) | 113,256 bytes (3.38) | 33,464 bytes (1.00) | 329,848 bytes (9.86) |
| `calls` | 75,768 bytes (2.26) | 113,272 bytes (3.38) | 33,464 bytes (1.00) | 330,168 bytes (9.87) |
| `sieve` | 75,768 bytes (2.26) | 113,272 bytes (3.37) | 33,592 bytes (1.00) | 346,680 bytes (10.32) |
| `matrix` | 75,768 bytes (2.25) | 113,272 bytes (3.37) | 33,640 bytes (1.00) | 346,520 bytes (10.30) |
| `numbers` | 75,768 bytes (2.26) | 113,272 bytes (3.37) | 33,592 bytes (1.00) | 347,424 bytes (10.34) |
| `words` | 92,296 bytes (2.71) | 113,272 bytes (3.33) | 34,040 bytes (1.00) | 347,592 bytes (10.21) |
| `points` | 75,768 bytes (2.26) | 113,272 bytes (3.38) | 33,464 bytes (1.00) | 330,168 bytes (9.87) |
| `maze` | 75,768 bytes (2.26) | 113,272 bytes (3.37) | 33,592 bytes (1.00) | 346,696 bytes (10.32) |
| `pieces` | 75,768 bytes (2.24) | 113,272 bytes (3.34) | 33,896 bytes (1.00) | 346,824 bytes (10.23) |
| `trees` | 75,768 bytes (2.26) | 113,272 bytes (3.37) | 33,592 bytes (1.00) | 346,696 bytes (10.32) |
| **All** | **2.30** | **3.37** | **1.00** | **10.16** |

- Necrosis: ahead of both in 0 of 10 programs, level in 0.
- Necrosis, own backend: ahead of both in 0 of 10 programs, level in 0.

## Time to start

Hello World from its start to its end, as the median of 1,001 runs that take turns. Each
program ran five times before, so its file was already in memory.

**Not reached.** Necrosis starts sooner than Rust, but 5% to 6% later than C.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 1.03 ms (1.06) | 1.02 ms (1.05) | 0.97 ms (1.00) | 1.14 ms (1.17) |

- Necrosis: ahead of both in 0 of 1 programs, level in 0.
- Necrosis, own backend: ahead of both in 0 of 1 programs, level in 0.

## Time to build

From the source to a linked release program, in a new directory each time, as the median of
three builds after one that does not count. `large` is generated: 400 rites with a loop
each, all called from `main`.

| Language | Command |
| --- | --- |
| Necrosis | `necrosis build --release --backend llvm NAME.nc` |
| Necrosis, own backend | `necrosis build --release --backend own NAME.nc` |
| C | `cc -std=c11 -O3 NAME.c -o NAME` |
| Rust | `rustc -C opt-level=3 NAME.rs -o NAME` |

C and Rust come with their libraries built. So the runtime and the standard library of
Necrosis may be ready too, in the [build cache](../usage.md) that all projects share. Before
each round, both backends build `rite main() { io::println(1); }` with a new cache, and
that is not in the times. Nothing of the measured program is ready: LLVM keeps the parts of a
program in the cache, so a second build with the same one would only find them there.

**Reached with our own backend.** It is ahead of both C and Rust in all 11 programs. The margin
is smallest in Hello World, at 1.4 ms. In a separate trial of 40 rounds, in which the languages
took turns to go first, our own backend was the fastest in 39 for `hello`, 40 for `calls` and 39
for `points`. LLVM is ahead in none.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 105 ms (2.73) | 37 ms (0.96) | 38 ms (1.00) | 54 ms (1.41) |
| `calls` | 104 ms (2.57) | 37 ms (0.91) | 40 ms (1.00) | 56 ms (1.40) |
| `sieve` | 114 ms (2.43) | 37 ms (0.79) | 47 ms (1.00) | 73 ms (1.55) |
| `matrix` | 121 ms (2.55) | 38 ms (0.80) | 48 ms (1.00) | 81 ms (1.71) |
| `numbers` | 122 ms (2.55) | 37 ms (0.77) | 48 ms (1.00) | 106 ms (2.21) |
| `words` | 142 ms (2.63) | 37 ms (0.69) | 54 ms (1.00) | 115 ms (2.14) |
| `points` | 108 ms (2.65) | 37 ms (0.91) | 41 ms (1.00) | 58 ms (1.41) |
| `maze` | 117 ms (2.24) | 38 ms (0.73) | 52 ms (1.00) | 82 ms (1.56) |
| `pieces` | 118 ms (2.55) | 37 ms (0.80) | 46 ms (1.00) | 83 ms (1.79) |
| `trees` | 116 ms (2.67) | 37 ms (0.85) | 43 ms (1.00) | 65 ms (1.50) |
| `large` | 2,691 ms (5.46) | 121 ms (0.24) | 493 ms (1.00) | 994 ms (2.02) |
| **All** | **2.74** | **0.73** | **1.00** | **1.68** |

- Necrosis: ahead of both in 0 of 11 programs, level in 0.
- Necrosis, own backend: ahead of both in 11 of 11 programs, level in 0. Reached.

The first build on a computer finds an empty cache, so it also builds the runtime. Hello World
then takes 376 ms with LLVM and 181 ms with our own backend, also as the median of three. That
is 9.8 and 4.7 times as long as C.

## Where the distance is

- **Memory of `trees`.** Its largest tree has 131,071 nodes. Over what Hello World takes,
  that is about 64 bytes a node in Necrosis and 16 in C.
- **Memory of `numbers`.** Its map takes 1.43 times as much as C's and over twice as much as
  Rust's. The cause is not known yet.
- **Size.** Nearly all programs of a backend have the same size, whatever they do: the runtime
  is linked whole. In a trial, letting the linker leave out what is not used took `calls`
  with our own backend from 113,296 to 55,232 bytes.
- **Building with our own backend.** The small programs all take 37 to 38 ms, whatever they
  do. In a trial before projects shared the build cache, linking alone took 31 ms, so the linker
  is the next thing to look at.
- **Building with LLVM.** Hello World takes 105 ms, 2.7 times as long as C. `large` takes 2.7 s,
  so its own code is slow to build as well.
- **Starting.** Necrosis takes 0.05 to 0.06 ms longer than C. The cause is not known yet.
