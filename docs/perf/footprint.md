# Memory, size, build and start against C and Rust

How long the programs run is in [phase7.md](phase7.md). This page has the other metrics.

```sh
cargo build --release -p necrosis_driver
target/release/necrosis build --release compiler
python3 scripts/footprint-benchmark.py
```

It takes about a minute and a half and runs on macOS only. Name programs to measure only
those, or use `--metric memory`, `size`, `start` or `build`.

These were measured at `8be5ceb` on 2026-12-28, on an Apple M5 Pro with macOS 27.4 on mains
power. The load average was between 4 and 5, with a browser and a music player open. C is
built by Apple Clang 21.0.0 with `-O3`, and Rust by 1.75 with `-C opt-level=3`. The figures
are in [footprint.json](footprint.json). A second run gave the same verdict for each
program.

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
| `calls` | 1,584 kB (1.01) | 1,616 kB (1.03) | 1,568 kB (1.00) | 1,696 kB (1.08) |
| `sieve` | 160,016 kB (1.00) | 160,048 kB (1.00) | 159,968 kB (1.00) | 160,144 kB (1.00) |
| `matrix` | 8,672 kB (1.16) | 8,704 kB (1.16) | 7,488 kB (1.00) | 7,792 kB (1.04) |
| `numbers` | 13,952 kB (1.43) | 13,984 kB (1.43) | 9,776 kB (1.00) | 6,240 kB (0.64) |
| `words` | 2,224 kB (1.16) | 2,336 kB (1.22) | 1,920 kB (1.00) | 2,144 kB (1.12) |
| `points` | 1,616 kB (1.04) | 1,616 kB (1.04) | 1,552 kB (1.00) | 1,696 kB (1.09) |
| `maze` | 35,008 kB (1.07) | 35,056 kB (1.07) | 32,832 kB (1.00) | 35,152 kB (1.07) |
| `pieces` | 1,616 kB (0.96) | 1,648 kB (0.98) | 1,680 kB (1.00) | 1,792 kB (1.07) |
| `trees` | 9,840 kB (2.71) | 9,840 kB (2.71) | 3,632 kB (1.00) | 3,824 kB (1.05) |
| **All** | **1.19** | **1.20** | **1.00** | **1.01** |

- Necrosis: ahead of both in 1 of 10 programs, level in 1.
- Necrosis, own backend: ahead of both in 1 of 10 programs, level in 1.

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

**Not reached.** Necrosis starts sooner than Rust, but about 5% later than C.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 1.07 ms (1.05) | 1.07 ms (1.05) | 1.02 ms (1.00) | 1.20 ms (1.17) |

- Necrosis: ahead of both in 0 of 1 programs, level in 0.
- Necrosis, own backend: ahead of both in 0 of 1 programs, level in 0.

## Time to build

From the source to a linked release program, in a new directory each time, as the median of
three builds after one that does not count. `large` is generated: 400 rites with a loop
each, all called from `main`.

The runtime of our own backend is built once before and is not in its time, as C and Rust
also come with their libraries built. With LLVM, `necrosis build` builds its runtime in
each new directory, so that is in its time.

**Reached with our own backend**, in all 11 programs. Not reached with LLVM, which is the
slowest of the four in each.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 456 ms (9.88) | 39 ms (0.85) | 46 ms (1.00) | 63 ms (1.36) |
| `calls` | 421 ms (9.66) | 35 ms (0.81) | 44 ms (1.00) | 59 ms (1.36) |
| `sieve` | 414 ms (8.46) | 35 ms (0.72) | 49 ms (1.00) | 75 ms (1.54) |
| `matrix` | 398 ms (8.37) | 35 ms (0.74) | 48 ms (1.00) | 83 ms (1.75) |
| `numbers` | 404 ms (8.13) | 36 ms (0.72) | 50 ms (1.00) | 108 ms (2.18) |
| `words` | 422 ms (7.64) | 35 ms (0.64) | 55 ms (1.00) | 117 ms (2.12) |
| `points` | 394 ms (9.24) | 34 ms (0.81) | 43 ms (1.00) | 60 ms (1.40) |
| `maze` | 398 ms (7.39) | 36 ms (0.67) | 54 ms (1.00) | 82 ms (1.51) |
| `pieces` | 402 ms (8.34) | 34 ms (0.72) | 48 ms (1.00) | 85 ms (1.76) |
| `trees` | 400 ms (8.89) | 36 ms (0.79) | 45 ms (1.00) | 68 ms (1.50) |
| `large` | 3,067 ms (5.61) | 109 ms (0.20) | 547 ms (1.00) | 1,030 ms (1.89) |
| **All** | **8.24** | **0.66** | **1.00** | **1.65** |

- Necrosis: ahead of both in 0 of 11 programs, level in 0.
- Necrosis, own backend: ahead of both in 11 of 11 programs, level in 0. Reached.

## Where the distance is

- **Memory of `trees`.** Its largest tree has 131,071 nodes. Over what Hello World takes,
  that is about 64 bytes a node in Necrosis and 16 in C.
- **Memory of `numbers`.** Its map takes 1.43 times as much as C's and over twice as much as
  Rust's. The cause is not known yet.
- **Size.** Nearly all programs of a backend have the same size, whatever they do: the runtime
  is linked whole. In a trial, letting the linker leave out what is not used took `calls`
  with our own backend from 113,296 to 55,232 bytes.
- **Building with LLVM.** Hello World takes 0.4 s, which is mostly the runtime: a second
  build in the same directory, which finds it, took 90 ms in a trial. `large` takes over
  2.5 s more than Hello World, so its own code is slow to build as well.
- **Starting.** About 0.05 ms separates Necrosis from C. The cause is not known yet.
