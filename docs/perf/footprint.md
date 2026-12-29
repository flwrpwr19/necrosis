# Memory, size, build and start against C and Rust

How long the programs run is in [phase7.md](phase7.md). This page has the other metrics.

```sh
cargo build --release -p necrosis_driver
target/release/necrosis build --release compiler
python3 scripts/footprint-benchmark.py
```

It takes about a minute and a half and runs on macOS only. Name programs to measure only
those, or use `--metric memory`, `size`, `start` or `build`.

These were measured at `fe591a3` on 2026-12-29, on an Apple M5 Pro with macOS 27.4 on mains
power. The load average was 4.8 before and after, with a browser and a music player open. C is
built by Apple Clang 21.0.0 with `-O3`, and Rust by 1.75 with `-C opt-level=3`. That is the
version that `rust-toolchain.toml` sets for this repository, not the newest: Rust 1.95 crashes
while it builds `large`. The figures are in [footprint.json](footprint.json).

Our own linker made the programs of our own backend. LLVM's were linked by `clang`. The run
before this one, at `f9ab92b` with a load average of about 3.4, also reached only the time to
build. In it our own backend was level with C in the time to start, at 1.01. The line under each table names the programs within 0.03 of the better of C and Rust.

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
| `hello` | 1,568 kB (1.01) | 1,584 kB (1.02) | 1,552 kB (1.00) | 1,696 kB (1.09) |
| `calls` | 1,584 kB (1.01) | 1,584 kB (1.01) | 1,568 kB (1.00) | 1,696 kB (1.08) |
| `sieve` | 160,000 kB (1.00) | 160,000 kB (1.00) | 159,968 kB (1.00) | 160,144 kB (1.00) |
| `matrix` | 8,656 kB (1.16) | 8,656 kB (1.16) | 7,488 kB (1.00) | 7,792 kB (1.04) |
| `numbers` | 13,936 kB (1.43) | 13,936 kB (1.43) | 9,776 kB (1.00) | 6,240 kB (0.64) |
| `words` | 2,304 kB (1.20) | 2,288 kB (1.19) | 1,920 kB (1.00) | 2,160 kB (1.12) |
| `points` | 1,568 kB (1.01) | 1,584 kB (1.02) | 1,552 kB (1.00) | 1,696 kB (1.09) |
| `maze` | 35,008 kB (1.07) | 35,008 kB (1.07) | 32,832 kB (1.00) | 35,152 kB (1.07) |
| `pieces` | 1,584 kB (0.95) | 1,600 kB (0.96) | 1,664 kB (1.00) | 1,792 kB (1.08) |
| `trees` | 9,792 kB (2.68) | 9,792 kB (2.68) | 3,648 kB (1.00) | 3,824 kB (1.05) |
| **All** | **1.19** | **1.19** | **1.00** | **1.02** |

- Necrosis: ahead of both in 1 of 10 programs, level in 1. Close to a limit: `hello`, `calls`, `sieve`, `points`.
- Necrosis, own backend: ahead of both in 1 of 10 programs, level in 1. Close to a limit: `hello`, `calls`, `sieve`, `points`.

## Size of the program

The program file after `strip -x`. The system's libraries are not in it for any of the
languages.

**Not reached.** With our own backend every program is level with C, and with LLVM six are.
None is ahead. All are about a tenth of the size of Rust's.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 33,864 bytes (1.01) | 33,464 bytes (1.00) | 33,464 bytes (1.00) | 329,848 bytes (9.86) |
| `calls` | 33,768 bytes (1.01) | 33,384 bytes (1.00) | 33,464 bytes (1.00) | 330,168 bytes (9.87) |
| `sieve` | 33,960 bytes (1.01) | 33,800 bytes (1.01) | 33,592 bytes (1.00) | 346,680 bytes (10.32) |
| `matrix` | 33,960 bytes (1.01) | 33,800 bytes (1.00) | 33,640 bytes (1.00) | 346,520 bytes (10.30) |
| `numbers` | 33,960 bytes (1.01) | 33,736 bytes (1.00) | 33,592 bytes (1.00) | 347,424 bytes (10.34) |
| `words` | 34,168 bytes (1.00) | 33,912 bytes (1.00) | 34,040 bytes (1.00) | 347,592 bytes (10.21) |
| `points` | 33,768 bytes (1.01) | 33,384 bytes (1.00) | 33,464 bytes (1.00) | 330,168 bytes (9.87) |
| `maze` | 33,960 bytes (1.01) | 33,816 bytes (1.01) | 33,592 bytes (1.00) | 346,696 bytes (10.32) |
| `pieces` | 33,960 bytes (1.00) | 33,800 bytes (1.00) | 33,896 bytes (1.00) | 346,824 bytes (10.23) |
| `trees` | 33,864 bytes (1.01) | 33,688 bytes (1.00) | 33,592 bytes (1.00) | 346,696 bytes (10.32) |
| **All** | **1.01** | **1.00** | **1.00** | **10.16** |

- Necrosis: ahead of both in 0 of 10 programs, level in 6. Close to a limit: `hello`, `calls`, `sieve`, `matrix`, `numbers`, `words`, `points`, `maze`, `pieces`, `trees`.
- Necrosis, own backend: ahead of both in 0 of 10 programs, level in 10. Close to a limit: `hello`, `calls`, `sieve`, `matrix`, `numbers`, `words`, `points`, `maze`, `pieces`, `trees`.

## Time to start

Hello World from its start to its end, as the median of 1,001 runs that take turns. Each
program ran five times before, so its file was already in memory.

**Not reached.** Necrosis starts sooner than Rust, but 1% to 2% later than C.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 1.01 ms (1.02) | 1.01 ms (1.01) | 0.99 ms (1.00) | 1.17 ms (1.17) |

- Necrosis: ahead of both in 0 of 1 programs, level in 0. Close to a limit: `hello`.
- Necrosis, own backend: ahead of both in 0 of 1 programs, level in 0. Close to a limit: `hello`.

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

**Reached with our own backend.** It is ahead of both C and Rust in all 11 programs, and takes
at most a quarter of C's time. LLVM is ahead in none.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 116 ms (2.74) | 10 ms (0.24) | 42 ms (1.00) | 59 ms (1.39) |
| `calls` | 119 ms (2.66) | 10 ms (0.23) | 45 ms (1.00) | 62 ms (1.39) |
| `sieve` | 112 ms (2.41) | 10 ms (0.21) | 47 ms (1.00) | 75 ms (1.61) |
| `matrix` | 122 ms (2.63) | 10 ms (0.22) | 46 ms (1.00) | 81 ms (1.75) |
| `numbers` | 127 ms (2.50) | 10 ms (0.20) | 51 ms (1.00) | 111 ms (2.19) |
| `words` | 159 ms (2.44) | 12 ms (0.18) | 65 ms (1.00) | 138 ms (2.13) |
| `points` | 146 ms (2.62) | 14 ms (0.25) | 56 ms (1.00) | 83 ms (1.49) |
| `maze` | 134 ms (2.34) | 12 ms (0.21) | 58 ms (1.00) | 93 ms (1.62) |
| `pieces` | 149 ms (2.66) | 11 ms (0.20) | 56 ms (1.00) | 103 ms (1.84) |
| `trees` | 122 ms (2.29) | 11 ms (0.20) | 53 ms (1.00) | 68 ms (1.27) |
| `large` | 2,979 ms (5.46) | 101 ms (0.19) | 546 ms (1.00) | 1,089 ms (2.00) |
| **All** | **2.71** | **0.21** | **1.00** | **1.67** |

- Necrosis: ahead of both in 0 of 11 programs, level in 0.
- Necrosis, own backend: ahead of both in 11 of 11 programs, level in 0. Reached.

The first build on a computer finds an empty cache, so it also builds the runtime. Hello World
then takes 398 ms with LLVM and 159 ms with our own backend, also as the median of three. That
is 9.4 and 3.8 times as long as C.

### Our own linker

On macOS our own backend links its programs itself. With `CC` set, and on Linux, `cc` links them.
The plan for the linker had these limits. All figures are for our own backend.

| Goal | Before (`fb05946`) | Limit | Now (`fe591a3`) | |
| --- | --: | --: | --: | --- |
| Build Hello World | 36.9 ms | 12 ms | 10.1 ms | met |
| Build `large` | 120.7 ms | 100 ms | 101.1 ms | **missed** |
| Size of Hello World | 113,256 bytes | 33,464 bytes | 33,464 bytes | met |
| Size of each other program, to C | 3.33 to 3.38 | 1.50 | 1.00 to 1.01 | met |
| Time to start, to before | 1.00 | 1.01 | 0.98 | met |

How fast the programs run is in [phase7.md](phase7.md#our-own-linker).

**Missed:** `large` takes 101.1 ms, and took 106.5 ms in the run before. Little of that is the
linker: in 21 rounds, compiling `large` to an object took 76.2 ms, and compiling and linking it
78.3 ms. `necrosis check` took 15.0 ms, so most of the time goes to compiling. In 31 other
rounds the whole build had a median of 96.3 ms, from 94.9 to 119.8 ms, so it is close to the
limit and can fall on either side of it.

## Where the distance is

- **Memory of `trees`.** Its largest tree has 131,071 nodes. Over what Hello World takes,
  that is about 64 bytes a node in Necrosis and 16 in C.
- **Memory of `numbers`.** Its map takes 1.43 times as much as C's and over twice as much as
  Rust's. The cause is not known yet.
- **Size.** A program now has only the parts of the runtime that it uses. Hello World has the
  same size as C's, to the byte. To be ahead, a program has to be smaller than C's, and most of
  the 33 kB is the layout of the file and not code.
- **Building with our own backend.** The small programs take 10 to 14 ms. In `large`, most of the
  time goes to compiling its 401 rites.
- **Building with LLVM.** Hello World takes 116 ms, 2.7 times as long as C. `large` takes 3.0 s,
  so its own code is slow to build as well.
- **Starting.** Necrosis takes about 0.01 to 0.02 ms longer than C. The cause is not known yet.
