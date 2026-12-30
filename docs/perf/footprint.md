# Memory, size, build and start against C and Rust

How long the programs run is in [phase7.md](phase7.md). This page has the other metrics.

```sh
cargo build --release -p necrosis_driver
target/release/necrosis build --release compiler
python3 scripts/footprint-benchmark.py
```

It takes about a minute and a half and runs on macOS only. Name programs to measure only
those, or use `--metric memory`, `size`, `start` or `build`.

These were measured at `ae80780` on 2026-12-30, on an Apple M5 Pro with macOS 27.4 on mains
power. The computer was in Low Power Mode, which makes everything slower. So compare the ratios
with those of an older version of this page, not the times. The load average was 2.8 after the
run, with a music player open. C is built by Apple Clang 21.0.0 with `-O3`, and Rust by 1.75
with `-C opt-level=3`. That is the version that `rust-toolchain.toml` sets for this repository,
not the newest: Rust 1.95 crashes while it builds `large`. The figures are in
[footprint.json](footprint.json).

Our own linker made the programs of our own backend, with the runtime in Necrosis and no C in
them. LLVM's have the runtime in C and were linked by `clang`. The line under each table names
the programs within 0.03 of the better of C and Rust.

The number after each value is the ratio to C. In a program, Necrosis is:

- **ahead** if it takes at most 0.99 times as much as the better of C and Rust,
- **behind** if it takes more than 1.01 times as much,
- **level** otherwise.

A metric is reached when Necrosis is ahead in every program.

## Peak memory

The most memory that the process had at once, from `wait4`, as the median of three runs.
It includes what macOS gives each process, which is about 1.5 MB for a program that does
nothing. A kB is 1,024 bytes here.

**Not reached.** Only `pieces` is ahead of both. `calls` and `sieve` are level.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 1,568 kB (1.01) | 1,584 kB (1.02) | 1,552 kB (1.00) | 1,696 kB (1.09) |
| `calls` | 1,568 kB (1.00) | 1,568 kB (1.00) | 1,568 kB (1.00) | 1,696 kB (1.08) |
| `sieve` | 160,000 kB (1.00) | 160,000 kB (1.00) | 159,968 kB (1.00) | 160,144 kB (1.00) |
| `matrix` | 8,656 kB (1.16) | 8,656 kB (1.16) | 7,488 kB (1.00) | 7,792 kB (1.04) |
| `numbers` | 13,936 kB (1.43) | 13,936 kB (1.43) | 9,776 kB (1.00) | 6,240 kB (0.64) |
| `words` | 2,304 kB (1.20) | 2,208 kB (1.15) | 1,920 kB (1.00) | 2,144 kB (1.12) |
| `points` | 1,568 kB (1.01) | 1,584 kB (1.02) | 1,552 kB (1.00) | 1,696 kB (1.09) |
| `maze` | 35,008 kB (1.07) | 35,008 kB (1.07) | 32,832 kB (1.00) | 35,152 kB (1.07) |
| `pieces` | 1,584 kB (0.94) | 1,584 kB (0.94) | 1,680 kB (1.00) | 1,792 kB (1.07) |
| `trees` | 9,808 kB (2.70) | 9,792 kB (2.70) | 3,632 kB (1.00) | 3,824 kB (1.05) |
| **All** | **1.19** | **1.18** | **1.00** | **1.01** |

- Necrosis: ahead of both in 1 of 10 programs, level in 2. Close to a limit: `hello`, `calls`, `sieve`, `points`.
- Necrosis, own backend: ahead of both in 1 of 10 programs, level in 2. Close to a limit: `hello`, `calls`, `sieve`, `points`.

## Size of the program

The program file after `strip -x`. The system's libraries are not in it for any of the
languages.

**Not reached.** Six programs are level with C with either backend, and none is ahead. Almost all
are about a tenth of the size of Rust's.

With our own backend, `words` is 1.49 times as large as C's. The file grows in steps of 16 kB,
and its code and constants, 18,008 bytes, no longer fit into the first step. With the runtime in
C they were 13,470 bytes, and all ten programs were level.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 33,864 bytes (1.01) | 33,720 bytes (1.01) | 33,464 bytes (1.00) | 329,848 bytes (9.86) |
| `calls` | 33,768 bytes (1.01) | 33,720 bytes (1.01) | 33,464 bytes (1.00) | 330,168 bytes (9.87) |
| `sieve` | 33,960 bytes (1.01) | 33,960 bytes (1.01) | 33,592 bytes (1.00) | 346,680 bytes (10.32) |
| `matrix` | 33,960 bytes (1.01) | 33,960 bytes (1.01) | 33,640 bytes (1.00) | 346,520 bytes (10.30) |
| `numbers` | 33,960 bytes (1.01) | 33,944 bytes (1.01) | 33,592 bytes (1.00) | 347,424 bytes (10.34) |
| `words` | 34,168 bytes (1.00) | 50,584 bytes (1.49) | 34,040 bytes (1.00) | 347,592 bytes (10.21) |
| `points` | 33,768 bytes (1.01) | 33,720 bytes (1.01) | 33,464 bytes (1.00) | 330,168 bytes (9.87) |
| `maze` | 33,960 bytes (1.01) | 33,976 bytes (1.01) | 33,592 bytes (1.00) | 346,696 bytes (10.32) |
| `pieces` | 33,960 bytes (1.00) | 33,976 bytes (1.00) | 33,896 bytes (1.00) | 346,824 bytes (10.23) |
| `trees` | 33,864 bytes (1.01) | 33,896 bytes (1.01) | 33,592 bytes (1.00) | 346,696 bytes (10.32) |
| **All** | **1.01** | **1.05** | **1.00** | **10.16** |

- Necrosis: ahead of both in 0 of 10 programs, level in 6. Close to a limit: `hello`, `calls`, `sieve`, `matrix`, `numbers`, `words`, `points`, `maze`, `pieces`, `trees`.
- Necrosis, own backend: ahead of both in 0 of 10 programs, level in 6. Close to a limit: `hello`, `calls`, `sieve`, `matrix`, `numbers`, `points`, `maze`, `pieces`, `trees`.

## Time to start

Hello World from its start to its end, as the median of 1,001 runs that take turns. Each
program ran five times before, so its file was already in memory.

**Not reached.** Necrosis starts sooner than Rust, but 2% to 3% later than C.

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `hello` | 1.58 ms (1.02) | 1.59 ms (1.03) | 1.55 ms (1.00) | 1.83 ms (1.18) |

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
| `hello` | 138 ms (2.60) | 12 ms (0.23) | 53 ms (1.00) | 74 ms (1.40) |
| `calls` | 141 ms (2.55) | 12 ms (0.22) | 55 ms (1.00) | 78 ms (1.41) |
| `sieve` | 156 ms (2.40) | 13 ms (0.20) | 65 ms (1.00) | 102 ms (1.57) |
| `matrix` | 164 ms (2.52) | 14 ms (0.21) | 65 ms (1.00) | 116 ms (1.79) |
| `numbers` | 159 ms (2.38) | 13 ms (0.19) | 67 ms (1.00) | 152 ms (2.26) |
| `words` | 191 ms (2.54) | 14 ms (0.18) | 75 ms (1.00) | 164 ms (2.18) |
| `points` | 146 ms (2.62) | 12 ms (0.22) | 56 ms (1.00) | 80 ms (1.44) |
| `maze` | 161 ms (2.19) | 14 ms (0.20) | 73 ms (1.00) | 113 ms (1.55) |
| `pieces` | 159 ms (2.48) | 13 ms (0.20) | 64 ms (1.00) | 118 ms (1.84) |
| `trees` | 155 ms (2.56) | 13 ms (0.21) | 60 ms (1.00) | 91 ms (1.51) |
| `large` | 3,899 ms (5.37) | 143 ms (0.20) | 726 ms (1.00) | 1,463 ms (2.02) |
| **All** | **2.66** | **0.20** | **1.00** | **1.70** |

- Necrosis: ahead of both in 0 of 11 programs, level in 0.
- Necrosis, own backend: ahead of both in 11 of 11 programs, level in 0. Reached.

The first build on a computer finds an empty cache, so it also builds the runtime. Hello World
then takes 538 ms with LLVM and 54 ms with our own backend, also as the median of three. That is
10.1 and 1.0 times as long as C. Our own backend needs no C compiler for it any more. In turns
in the same mode it took 54 ms, and 230 before the runtime was in Necrosis (`fe4e7af`).

### Our own linker

On macOS our own backend links its programs itself. With `CC` set, and on Linux, `cc` links them.
The plan for the linker had these limits. All figures are for our own backend, and were
measured when the linker was done. Do not compare them with the times above.

| Goal | Before (`fb05946`) | Limit | After (`fe591a3`) | |
| --- | --: | --: | --: | --- |
| Build Hello World | 36.9 ms | 12 ms | 10.1 ms | met |
| Build `large` | 120.7 ms | 100 ms | 101.1 ms | **missed** |
| Size of Hello World | 113,256 bytes | 33,464 bytes | 33,464 bytes | met |
| Size of each other program, to C | 3.33 to 3.38 | 1.50 | 1.00 to 1.01 | met |
| Time to start, to before | 1.00 | 1.01 | 0.98 | met |

How fast the programs run is in [phase7.md](phase7.md#our-own-linker).

**Missed:** `large` took 101.1 ms, and 106.5 ms in the run before. Little of that is the
linker: in 21 rounds, compiling `large` to an object took 76.2 ms, and compiling and linking it
78.3 ms. `necrosis check` took 15.0 ms, so most of the time goes to compiling. In 31 other
rounds the whole build had a median of 96.3 ms, from 94.9 to 119.8 ms, so it was close
to the limit and could fall on either side of it.

## Where the distance is

- **Memory of `trees`.** Its largest tree has 131,071 nodes. Over what Hello World takes,
  that is about 64 bytes a node in Necrosis and 16 in C.
- **Memory of `numbers`.** Its map takes 1.43 times as much as C's and over twice as much as
  Rust's. The cause is not known yet.
- **Size.** A program has only the parts of the runtime that it uses. Hello World is 256 bytes
  larger than C's: it names more functions of the system. To be ahead, a program has to be
  smaller than C's, and most of the 33 kB is the layout of the file and not code. With its
  header, `words` is about 2,800 bytes over the first 16 kB.
- **Building with our own backend.** The small programs take 12 to 14 ms. In `large`, most of the
  time goes to compiling its 401 rites.
- **Building with LLVM.** Hello World takes 138 ms, 2.6 times as long as C. `large` takes 3.9 s,
  so its own code is slow to build as well.
- **Starting.** Necrosis takes about 0.03 to 0.04 ms longer than C. The cause is not known yet.
