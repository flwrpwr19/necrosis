# Phase 7 native backend comparison

Memory, size, build and start against C and Rust are in [footprint.md](footprint.md).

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
python3 scripts/native-backend.py --part memory
```

It took `--memory c` or `--memory own` then. That option went with the runtime in C, so the
script now measures only the one in Necrosis.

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
runs taken in turns. This is an earlier run of its own, so its times differ from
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
map of them became quadratic. The hash then mixed all bits of the key, which costs
two more multiplications and puts keys in sequence less neatly.

Now a map with number keys starts with a hash of one multiplication again, and
has the mixing one as a second. It changes to the second once, if its keys crowd,
and then keeps it. While a map grows, it adds up how far the entries are from
their starts. Between two growths, one new key that is far from its start is
enough. Both looks are needed. Growing places every key again, and keys can then
crowd although no new key was far from its start: without the sum, the check of
keys that are evenly far apart fails. Without the look at each new key, keys that
arrive late could crowd until the next growth. So keys that are evenly far apart
cost one change of hash, and not quadratic time.

A lookup never changes the hash, and both hashes are fixed, so neither protects
against keys that an attacker chooses: 131,072 such keys took seconds in the C
runtime. This was so before too.

## Speed of release programs

Measured on 2026-12-25 at `d445569`, on an Apple M5 Pro with macOS 27.3.1 on
battery, as the median of 11 runs. The number after each time is the ratio to C.
`speed.json` now has those of `5234c4a`,
in [Our own linker](#our-own-linker). On battery everything takes about 1.6
times as long as on mains power, so compare ratios with earlier figures, and not
times.

```sh
cargo build --release -p necrosis_driver
target/release/necrosis build --release compiler
python3 scripts/speed-benchmark.py --record COMMIT --limit
```

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `calls` | 578 ms (1.00) | 958 ms (1.65) | 580 ms (1.00) | 579 ms (1.00) |
| `sieve` | 178 ms (0.96) | 236 ms (1.27) | 186 ms (1.00) | 188 ms (1.01) |
| `matrix` | 27 ms (1.01) | 246 ms (9.37) | 26 ms (1.00) | 26 ms (1.00) |
| `numbers` | 112 ms (1.33) | 187 ms (2.21) | 84 ms (1.00) | 164 ms (1.94) |
| `words` | 38 ms (1.77) | 41 ms (1.91) | 21 ms (1.00) | 27 ms (1.27) |
| `points` | 134 ms (1.00) | 167 ms (1.25) | 134 ms (1.00) | 134 ms (1.00) |
| `maze` | 22 ms (1.51) | 45 ms (3.11) | 15 ms (1.00) | 24 ms (1.65) |
| `pieces` | 182 ms (0.51) | 274 ms (0.77) | 355 ms (1.00) | 216 ms (0.61) |
| `trees` | 215 ms (0.87) | 434 ms (1.75) | 248 ms (1.00) | 265 ms (1.07) |
| **All** | **1.05** | **1.96** | **1.00** | **1.11** |

With LLVM, `words` is over the limit of 1.5 times as long as C, and `maze` is
just over it at 1.51. It was 1.45 on mains power, with the same code.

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

Options and records of numbers that stay inside one rite now take no allocated
memory, reads of collections leave a number without making an option, and small
rites are part of their callers. The whole set went from 2.60 to 1.96 times as long
as C. A rite that leaves a text or another object behind stays a call, because its
caller would pay for that object on every call.

| Program | Before (`f001a71`) | After (`d445569`) | Expected |
| --- | --: | --: | --: |
| `points` | 6.82 | 1.25 | 1.3 |
| `maze` | 4.38 | 3.11 | 2.1 |
| `numbers` | 3.10 | 2.21 | 2.1 |
| `words` | 2.24 | 1.91 | 2.0 |

That was at `d445569`. `maze` missed what was expected. The trial behind that figure used a vector and
an index instead of the queue, so it had no calls to the queue. `numbers` is just
above.

Since then, an innermost loop that counts checks its bounds once before it
starts, and floats are calculated in float registers. The whole set went from
1.96 to 1.67 times as long as C at `fd4bf62`, where 1.7 was expected. That comes
from `matrix`, which went from 9.37 to 2.17, where 2.3 was expected. Its inner
loop went from 42 instructions to 9. The other programs took the same time as
before, within 2% when old and new builds ran in turns.

Simple loops over float vectors now calculate two numbers at a time, and do eight
turns at once. `matrix` went from 2.17 to 1.16 at `59563a9`, where at most 1.2 was
the goal, and the whole set from 1.67 to 1.55. The code of the other programs is
the same as before, byte for byte, so that their changes are noise: `maze` takes
11 ms in C, and went from 2.82 to 3.08. Sums stay as they are, because splitting
them up would change their last bits.

A loop that writes one to seven items ahead of what it reads still takes one
number at a time, because the processor would wait for most reads. Further ahead,
most loops gain, down to 0.38 of the time before. Two of the short loops measured
do not: nine items ahead takes 1.24 times as long as before, and eleven 1.06.

A push to a vector or a queue now needs no call while there is room, if the item is
a number, a `char` or a `bool`. Release programs also take such an item from a queue
without a call, if the option around it stays inside one rite. Measuring a queue
needs no call for any item. A push or a take of a text or another counted value
still calls the runtime, and so does every operation on a collection with an owner
(`~T`). Collections and texts are also kept in registers, and large vectors grow
with `realloc`, which often need not copy. These are the times at `65a97b4`, on mains
power, with a browser and a music player open:

| Program | Before (`59563a9`) | After (`65a97b4`) | Goal |
| --- | --: | --: | --: |
| `maze` | 3.08 | 2.13 | 2.4 |
| `sieve` | 1.33 | 1.14 | 1.25 |
| **All** | **1.55** | **1.48** | **1.50** |

All three goals were reached. **Missed:** no other program was to get more than 5%
worse against C, but `trees` went from 1.69 to 1.81, which is 7%, and `pieces` from
0.79 to 0.83, which is just over 5%. A second measurement gave 1.85 and 0.77, with
2.06 for `maze`, 1.18 for `sieve` and 1.45 for the whole set.

The old and new programs of `trees` and `pieces` also ran in turns with C, twice, 31
times each. The old `trees` took 1.72 and 1.80 times as long as C there, and the new
one 1.75 and 1.80. `pieces` took 0.80 and 0.77 before, and 0.79 and 0.77 after. In
processor cycles, as the median of 16 runs in turns, the new `trees` took 1% more than
the old one, and `pieces` 1% fewer. So the new code explains at most a small part of
the 7% and the 5%, and what explains the rest is not known. `maze` took 24% fewer
cycles than before, `sieve` 12% and `numbers` 5%.

The shares below come from `sample` on longer versions of the programs. Those of
`maze` are from `65a97b4`, the others are older.

- `maze` (2.13): 98% is in the program itself, where 59% was before. The other 2%
  is almost all in growing and freeing the collections. The program still loads the
  length and the address of a collection for each access.
- `numbers` (2.22): 54% is the search for a number in the map. Most of the rest
  is also in the map's rites.
- `words` (1.74): about a third is the search for a word in the map, with its
  hash and the comparison of texts.

### Faster maps and texts

Maps with number keys now have the two hashes described above. Neither runtime
calls the C library any more to copy a short part of a text or to test short
texts for equality; ours already tested them itself. To find a separator, the C
runtime looks at up to 16 bytes itself, 8 at a time, and leaves the rest to
`memchr`. Ours always calls `memchr`. Joining texts still uses the C library in
both. Ordering them does in the C runtime, while ours orders them itself, as
before. The changes to the C runtime reach LLVM. These are the times over C at
`b670c1c`, on mains power, with a browser open. Each figure comes from medians
of 11 runs, and macOS went from 27.3.1 to 27.4 between Before and After:

| Program | Before (`65a97b4`) | After (`b670c1c`) | Goal |
| --- | --: | --: | --: |
| `words`, LLVM | 1.68 | 1.15 | 1.25 |
| `numbers`, LLVM | 1.36 | 0.76 | 0.85 |
| **All**, LLVM | **1.06** | **0.93** | **1.00** |
| `numbers`, own backend | 2.22 | 0.91 | 1.10 |
| `words`, own backend | 1.74 | 1.74 | 1.70 |
| **All**, own backend | **1.48** | **1.31** | **1.40** |

**Missed:** `words` in our own backend. Earlier runs gave 1.69 to 1.75, and three
later ones 1.73, 1.73 and 1.67, so the goal is not reliably met. No other program
got more than 5% worse against C.

**Lost:** keys that are Fibonacci steps apart, which the old hash happened to
suit. In a trial before the change, a map of them took 15% longer with LLVM.

With LLVM, no program now takes more than 1.5 times as long as C, and `words` no
longer needs texts that share memory to get there. `maze` is close to the limit:
1.49, and 1.50, 1.49 and 1.47 in three runs with `--limit`. So CI does not use
`--limit` yet.

### Cheaper calls and loops

Our own backend now turns a last recursive call into a loop in rites that only have
numbers and booleans, tests a quick return
before a call, reads options and records without calls, divides by constants without
a division, calculates equal things once and keeps the fields of collections in
registers through loops. The LLVM backend did not change.

These were measured at `aac19d5` on 2026-12-28, on an Apple M5 Pro with macOS 27.4 on
mains power, as the median of 11 runs. A browser and a music player were open, and the
load average was 3.7 before the run and 5.0 after it. The number after each time is the
ratio to C. Rust was 1.95 here and in the earlier runs, as the programs were built in a
directory where this repository's 1.75 does not apply. The scripts now always use 1.75.

```sh
cargo build --release -p necrosis_driver
target/release/necrosis build --release compiler
python3 scripts/speed-benchmark.py --record aac19d5
```

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `calls` | 372 ms (1.00) | 307 ms (0.82) | 372 ms (1.00) | 370 ms (1.00) |
| `sieve` | 128 ms (1.07) | 132 ms (1.10) | 120 ms (1.00) | 124 ms (1.04) |
| `matrix` | 19 ms (1.08) | 21 ms (1.20) | 18 ms (1.00) | 18 ms (1.02) |
| `numbers` | 44 ms (0.74) | 55 ms (0.92) | 60 ms (1.00) | 114 ms (1.89) |
| `words` | 17 ms (1.13) | 26 ms (1.74) | 15 ms (1.00) | 20 ms (1.29) |
| `points` | 88 ms (1.02) | 87 ms (1.01) | 86 ms (1.00) | 86 ms (1.00) |
| `maze` | 19 ms (1.46) | 21 ms (1.63) | 13 ms (1.00) | 22 ms (1.67) |
| `pieces` | 128 ms (0.50) | 211 ms (0.82) | 258 ms (1.00) | 163 ms (0.63) |
| `trees` | 162 ms (0.97) | 160 ms (0.95) | 168 ms (1.00) | 184 ms (1.09) |
| **All** | **0.96** | **1.09** | **1.00** | **1.13** |

| Own backend against C | Before (`b670c1c`) | After (`aac19d5`) | Goal |
| --- | --: | --: | --: |
| `calls` | 1.64 | 0.82 | 0.90 |
| `trees` | 1.59 | 0.95 | 0.90 |
| `maze` | 2.21 | 1.63 | 1.40 |
| **All** | **1.31** | **1.09** | |

`calls` reached its goal.

**Missed:** `trees` takes 0.95 times as long as C, over 0.90. It is faster than C.

**Missed:** `maze` takes 1.63 times as long as C, over 1.40. Three runs of each program
with the same code gave 1.74 before, so 1.63 may be on the low side. C took 13 ms in
this run and 10 ms at `b670c1c`.

**Missed:** no other program was to get more than 5% worse against C. In this run
`pieces` in our own backend went from 0.73 to 0.82, and `trees` with LLVM from 0.78 to
0.97. Both were then run in turns with C, 31 times each, twice. The builds of `b66c3d4`,
from before this work, took the place of `b670c1c`; between the two, only the maps of the
runtime changed. `pieces` in our own backend took 0.79 and 0.80 times as long as C
before, and 0.81 and 0.82 now. So it is 2% to 3% slower, and the rest of the difference
in the table is not explained. `trees` with LLVM is the same program byte for byte as
at `b66c3d4`, and took 0.88 times as long as C in both runs.

**Time to build.** A compiler built by our own backend in release mode built the
current sources of the compiler, the one from `b66c3d4` and the one from `aac19d5` in
turns, 41 times each, twice. These are the times of `necrosis native`, without linking:

| | `b66c3d4` | `aac19d5` | More |
| --- | --: | --: | --: |
| Least, first run | 232 ms | 258 ms | 11% |
| Median, first run | 238 ms | 264 ms | 11% |
| Least, second run | 236 ms | 262 ms | 11% |
| Median, second run | 246 ms | 269 ms | 9% |

**Missed:** the new passes were to make the build at most 10% slower. It is 9% to 11%
slower, over the limit in three of the four figures. The compiler's sources also grew.
Each compiler building its own sources, the least time went from 218 to 268 ms, 23% more. One rite with 2000 loops takes 3.4 s to
build, where it took 2.2 s before the last step, as `find_loop` builds the predecessors
again for each loop.

**Size.** Hello World from our own backend grew from 96,792 to 113,304 bytes. Its code
grew by 816 bytes, past the end of a 16 kB page.

**Changed behaviour.** In release mode of our own backend, a last call of a rite to
itself becomes a loop if all parameters and locals of the rite are `int`, `float` or
`bool` and it borrows none of them. Endless recursion of this kind now runs on. Before,
it ran out of stack. Any other rite, such as one with a `str` or a collection, still
uses stack for each call.

Some rites that still use stack now run out of it earlier. Of six rites tried on each
target, one got worse on ARM64 and two on x64. A rite that loops over a `&mut Vec` and then calls
itself reached about 74,000 calls on ARM64, where it reached about 103,000 before, and
about 87,000 on x64, where it reached about 129,000. The cause is not known yet.

### Our own linker

On macOS our own backend now links its programs itself. LLVM's programs are still linked by
`clang`.

These were measured at `5234c4a` on 2026-12-29, on an Apple M5 Pro with macOS 27.4 on mains power,
as the median of 11 runs. A browser and a music player were open. The load average was 3.0 before
the run and 3.8 after it. The number after each time is the ratio to C. Rust is 1.75 here and was
1.95 in the section before, so its figures do not compare.

```sh
cargo build --release -p necrosis_driver
target/release/necrosis build --release compiler
python3 scripts/speed-benchmark.py --trials 11 --record 5234c4a
```

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `calls` | 367 ms (1.00) | 308 ms (0.84) | 366 ms (1.00) | 370 ms (1.01) |
| `sieve` | 126 ms (1.01) | 126 ms (1.01) | 125 ms (1.00) | 124 ms (1.00) |
| `matrix` | 19 ms (1.01) | 21 ms (1.10) | 19 ms (1.00) | 19 ms (1.03) |
| `numbers` | 42 ms (0.74) | 53 ms (0.94) | 56 ms (1.00) | 77 ms (1.37) |
| `words` | 18 ms (1.19) | 26 ms (1.76) | 15 ms (1.00) | 19 ms (1.28) |
| `points` | 88 ms (1.00) | 88 ms (1.00) | 88 ms (1.00) | 90 ms (1.02) |
| `maze` | 17 ms (1.50) | 19 ms (1.70) | 11 ms (1.00) | 15 ms (1.33) |
| `pieces` | 123 ms (0.51) | 187 ms (0.78) | 240 ms (1.00) | 142 ms (0.59) |
| `trees` | 148 ms (0.84) | 152 ms (0.87) | 175 ms (1.00) | 178 ms (1.02) |
| **All** | **0.94** | **1.07** | **1.00** | **1.04** |

No program was to get more than 5% worse against C than at `aac19d5`. With our own backend none
did: `maze` got worse most, by 4.6%.

**Missed:** with LLVM, `words` went from 1.13 to 1.19 times as long as C, which is 5.2% worse.
Our linker has no part in it, because `clang` links these programs. C took 15.2 ms before and
14.7 ms now, and Necrosis 17.2 and 17.5 ms. A run at `fe591a3`, with 3 runs of each program, gave
1.12 for `words`, but had `numbers` 5.8% worse, which is 0.5% here.

**Missed:** `maze` with LLVM took 1.505 times as long as C, just over the limit of 1.5 for each
program. It took 1.52 at `fe591a3`, 1.45 at `f9ab92b` and 1.46 at `aac19d5`. `clang` links it too.
The cause of the difference was not looked for.

**Where a rite starts.** A first run at `f9ab92b` had `calls` with our own backend at 0.99 times
as long as C, 20% worse than before. Our linker and `cc` gave the same instructions, at other
addresses. The same code placed at each of the 16 offsets in 64 bytes took 302 to 314 ms at 14 of
them, 360 ms at offset 12 and 378 ms at offset 16, which was ours. The linker now starts each
rite at a multiple of 64 bytes. That made Hello World no larger, and the compiler 4% larger.

### Before the second speed plan

The plan `2026-12-30-speed` wants `words` at 1.30 and `maze` at 1.40 times C's time with our own
backend. This is where their time goes now, and what the plan's changes gave when made by hand.

All of it was measured at `2dc9c26` on 2026-12-30, on an Apple M5 Pro with macOS 27.4 on mains
power. **The Mac was in Low Power Mode**, so the times do not compare with those of the other
sections. Only ratios count here, from runs in turns. A browser and a music player were open. The
load average was between 1.2 and 2.7.

```sh
python3 scripts/speed-benchmark.py --trials 11
```

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `calls` | 581 ms (1.00) | 459 ms (0.79) | 579 ms (1.00) | 583 ms (1.01) |
| `sieve` | 196 ms (0.94) | 205 ms (0.99) | 208 ms (1.00) | 192 ms (0.92) |
| `matrix` | 27 ms (1.03) | 30 ms (1.14) | 26 ms (1.00) | 26 ms (1.03) |
| `numbers` | 62 ms (0.74) | 78 ms (0.93) | 84 ms (1.00) | 116 ms (1.39) |
| `words` | 24 ms (1.11) | 36 ms (1.68) | 22 ms (1.00) | 27 ms (1.25) |
| `points` | 134 ms (1.00) | 133 ms (1.00) | 133 ms (1.00) | 134 ms (1.00) |
| `maze` | 22 ms (1.51) | 26 ms (1.76) | 15 ms (1.00) | 19 ms (1.28) |
| `pieces` | 182 ms (0.50) | 277 ms (0.77) | 360 ms (1.00) | 202 ms (0.56) |
| `trees` | 212 ms (0.81) | 221 ms (0.85) | 260 ms (1.00) | 275 ms (1.06) |
| **All** | **0.93** | **1.05** | **1.00** | **1.03** |

The numbers below are medians of 21 runs in turns. The base is the unchanged program of our own
backend. It took 1.66 to 1.70 times as long as C for `words` in these runs, and 1.73 to 1.76 for
`maze`. In the trials the quartiles of a program are up to 3.3% from its median, and the same
trial differed by up to 2.3% of the base from one round to the next. So a difference of up to
about 2% may be chance.

**`words` apart.** Each part is a program of its own. The time of the first row is taken off the
others:

| Part | Own backend | C |
| --- | --: | --: |
| Start, and making the text | 3.1 ms | 2.7 ms |
| Only `split` | 12.7 ms | 8.4 ms |
| Only counting, with one `split` | 20.4 ms | 10.4 ms |
| Counting with `get` alone | 10.2 ms | |
| Counting with `insert` alone | 11.7 ms | |

`sample` saw a version with more rounds twice, with about 2,250 samples each time:

| Work | Share |
| --- | --: |
| The map | 48 to 50% |
| of this, the search in `find_text` | 15 to 16% |
| of this, comparing texts in `str_equal` | 7 to 8% |
| of this, the hash in `mark_of_text` | 5 to 6% |
| Making, keeping and releasing the words of `split` | 25 to 26% |
| `retain`, `release` and `release_tagged` | 11% |
| `memchr` of macOS | 7 to 8% |
| `split` itself | 3 to 4% |
| The program itself | 2 to 3% |

**Trials for `words`.** The first two are compilers that run the passes of Task 3 for the
runtime. The others change the runtime's source by hand. "Small rites" has them written into
their callers: `str_equal`, `mark_of`, `find`, `entry_of`, `drop`, `give`, `release`, and the
push and the copy in `split`. The hash and the search stay rites of their own. **These changes do
more than copy rites.** The map calls the search for texts directly, some tests are made before
`release_tagged` is called, and `split` makes short texts in place. So a pass that only copies
rites may gain less.

| Trial | Against the base | Against C |
| --- | --: | --: |
| Task 3, the four passes, with or without rites that C can call | 1.00 and 1.01 | 1.66 and 1.69 |
| The passes with rites that C can call, limits of 14 blocks and 60 instructions instead of 6 and 24, and `small_rites` run twice | 0.96 | 1.59 |
| Small rites by hand | 0.84 and 0.86 | 1.43 and 1.44 |
| of this, only those of `maps.nc` | 0.90 | 1.49 |
| of this, only those of `counts.nc` | 0.95 | 1.58 |
| of this, only those of `vectors.nc` and `texts.nc` | 1.00 | 1.66 |
| Task 4, a text keeps its hash | 1.01 | 1.72 |
| Task 4 without a test of the count when the hash is read | 1.00 | 1.66 |
| Small rites, and Task 4 without that test | 0.86 | 1.42 |

- **Task 3, as it is written, gains nothing.** The passes copy only rites with up to 6 blocks and
  24 instructions that call nothing, and none that C can call. Allowing those that C can call
  changed nothing by itself: `words` came out the same, byte for byte. So the two results in the
  first row are two measurements of one program. It ran as many instructions as before, 648
  million. The output of the first measurement, 1.00, was not kept. The 0.96 has three changes at
  once, and their shares were not measured apart. Only the changes by hand came below the 1.45
  that the plan expects. Which of them it needs was not tried.
- **Task 4 gains less than 2%, which speaks against it.** `split` makes new texts in each round,
  so a word's hash is used twice at most: by `get` and by `insert`. All hashes are 5 to 6% of the
  samples, so at most half of that could be saved. `words` ran 3% more instructions with Task 4.
  The cause was not measured. The trial stores a zero in each new text and tests for a kept hash,
  and it also splits `mark_of_text` into two rites. A program that looks for the same texts many
  times could gain. None was measured.
- **No trial got `words` to 1.30.** The best one took 1.42 times as long as C. It reads the hash
  without a test, so it is not right for every text.

No task covers two things that take more than 10% of `words`:

- `split` makes a text of its own for each word, and releases it. C only keeps where the word
  starts and how long it is.
- The program looks for each word twice, with `get` and with `insert`. C looks once. `get` alone
  is 28% of the program.

**The size of `words`.** The program has 50,544 bytes after `strip -x` here, and C's has 34,016.
Its first segment has 19,160 bytes with the header, which is 2,776 over a step of 16 kB. The
rites have 12,728 bytes of code: `maps` 2,984, `output` 1,868, `counts` 1,624, `texts` 1,492,
`blocks` 1,128, the program itself 944, and all others together 2,688. **Between the rites are
another 3,892 bytes, because each starts at a multiple of 64.** With multiples of 16 they would
be 740, and the segment would fit into one step. That is calculated and was not built. "Where a
rite starts" above says why it is 64.

**`maze` apart.** The program without its search was timed beside the whole one:

| Part | Own backend | C |
| --- | --: | --: |
| An empty program | 2.8 ms | 2.6 ms |
| Filling the vector | 12.5 ms | 7.4 ms |
| The search | 9.9 ms | 4.3 ms |

C has the room for all 4 million distances from the start, and fills them with vector
instructions. Room for all of them from the start, without other changes, made our program 2.7%
faster. That is the share of growing in the unchanged program only.

**One turn of the search.** The search has 2,993,504 turns, and each cell is pushed once. So a
turn with one push is the average one. It has 65 instructions, and the processor counted 65 per
turn as well. C has 29.

| Kind | Instructions |
| --- | --: |
| The work itself | 34 |
| Five checks of an index | 16 |
| Moves between registers | 5 |
| Variables on the stack, loaded or stored | 5 |
| Fields of the queue, stored | 3 |
| Jumps without a test | 2 |

The fields of the queue are loaded only before the loop and after a call that may grow it.

**Moves for Task 5.** The whole loop, without its lesions, has 16 moves between registers. **8
are needed**: two arguments for each of the four calls of `queue_push`. The other 8 are double: 4
when a cell is taken from the queue, and 1 in each of the four pushes. A turn with one push has 5
moves, and none is needed. Besides these, the cell is stored to the stack and loaded again at
once. Of the 8 double moves, 5 have both sides in one block. The other 3 go to the next block, so
a rule that only looks within a block leaves 11 moves.

**Trials for `maze`.** The assembly of our own backend was changed by hand. Assembled again
without a change, it took 1.00 times as long as the base. **The trials of Task 5 without double
moves also took out more than moves:** the store of the cell to the stack and both loads of it in
each turn, or one of the loads in the trial within a block. That is in every row below with these
moves, also together with other tasks. Its share was not measured apart.

| Trial | Against the base | Against C |
| --- | --: | --: |
| Task 5, no double moves, and the cell not on the stack | 0.93 | 1.61 |
| Task 5, only the moves within a block, and one load of the cell less | 0.95 | 1.65 |
| Task 5, direct branches | 0.94 | 1.63 |
| Task 6, one check for five indexes | 1.00 | 1.73 |
| Task 7, late fields in the search | 0.99 | 1.73 |
| Task 7, late length in the fill | 1.01 | 1.76 |
| Task 5, no double moves, the cell not on the stack, and direct branches | 0.92 and 0.93 | 1.59 and 1.60 |
| Tasks 5 and 6 | 0.90 and 0.90 | 1.56 and 1.55 |
| Tasks 5 and 7 | 0.86 | 1.49 |
| Tasks 5, 6 and 7 | 0.82 to 0.83 | 1.42 to 1.45 |

- **Task 5 gains 7.5 to 8.5%.** Both of its parts gain by themselves. This includes the cell that
  is no longer on the stack, so without that Task 5 may gain less, and so may all three together.
  All direct branches are in the fill.
- **Task 6 gains nothing alone,** although a turn has 12 instructions fewer. That is less than 2%
  and speaks against it. After Task 5 it gained 1.8% in one round, which may be chance, and 3.1%
  in another, and after Tasks 5 and 7 it gained 3.7%. The processor probably foresees the
  branches of the checks, so that they cost little while something else is slower. That is a
  guess. The 1.50 that the plan expects after Task 6 was not reached.
- **Task 7 gains nothing alone, but 7.5 to 7.9% after Tasks 5 and 6.** Right after Task 5 it
  gains 6.8%, nearly all of it in the fill. The reason for the difference was not looked for.
- **All three together do not reach 1.40.** They end at 1.42 to 1.45.

No task covers the rest of the fill. After Tasks 5 to 7 it still takes 9.6 ms against 7.4 in C
(1.30), and the search takes 8.4 ms against 4.3 (1.92). Two more trials were made on top of the
three tasks:

- Constants that are calculated in each turn of the fill, such as `side * (side - 1)`, worked out
  ahead, and `cell % side` calculated once instead of twice: no gain here, but 11% right after
  Task 5.
- The same with room for all values from the start: 0.76 to 0.77 of the base, and 1.33 times as
  long as C. This is the only trial below 1.40.

The count of visited cells in a register instead of on the stack gained nothing.

The trials show what the changes can give, not that they are right in every program. They were
only checked by what `words` and `maze` print. What Task 5 does for the runtime was not tried.

### After the second speed plan

The plan `2026-12-30-speed` is done. It was to bring our own backend to at most 1.30 times C's
time for `words`, 1.40 for `maze` and 1.00 over the whole set. **It reached none of the three
goals.** `words` takes 1.52, `maze` 1.57 and the whole set 1.01.

These were measured at `c57c674` on 2026-12-30, on an Apple M5 Pro with macOS 27.4 on mains power,
as the median of 11 runs. **The Mac was not in Low Power Mode**, unlike in the section before, so
only the ratios compare. A browser and a music player were open. The load average was 3.6 before
the run and 4.4 after it. The number after each time is the ratio to C.

```sh
cargo build --release -p necrosis_driver
target/release/necrosis build --release compiler
python3 scripts/speed-benchmark.py --trials 11 --record c57c674
```

| Program | Necrosis | Necrosis, own backend | C | Rust |
| --- | --: | --: | --: | --: |
| `calls` | 377 ms (0.99) | 314 ms (0.83) | 379 ms (1.00) | 377 ms (1.00) |
| `sieve` | 123 ms (1.02) | 129 ms (1.06) | 121 ms (1.00) | 125 ms (1.03) |
| `matrix` | 18 ms (1.03) | 20 ms (1.14) | 18 ms (1.00) | 18 ms (1.03) |
| `numbers` | 43 ms (0.73) | 51 ms (0.88) | 58 ms (1.00) | 79 ms (1.36) |
| `words` | 17 ms (1.11) | 23 ms (1.52) | 15 ms (1.00) | 19 ms (1.24) |
| `points` | 85 ms (1.00) | 86 ms (1.01) | 85 ms (1.00) | 85 ms (1.00) |
| `maze` | 16 ms (1.47) | 17 ms (1.57) | 11 ms (1.00) | 14 ms (1.26) |
| `pieces` | 124 ms (0.50) | 164 ms (0.67) | 247 ms (1.00) | 141 ms (0.57) |
| `trees` | 147 ms (0.89) | 132 ms (0.80) | 166 ms (1.00) | 173 ms (1.04) |
| **All** | **0.94** | **1.01** | **1.00** | **1.03** |

The plan's base `2dc9c26` was measured again between two runs of the new state, in the same power
mode. These are the ratios to C of our own backend:

| Program | Base | Now, first run | Now, second run | Goal |
| --- | --: | --: | --: | --: |
| `calls` | 0.85 | 0.83 | 0.85 | |
| `sieve` | 1.08 | 1.06 | 1.06 | |
| `matrix` | 1.14 | 1.14 | 1.12 | |
| `numbers` | 0.96 | 0.88 | 0.93 | |
| `words` | 1.57 | 1.52 | 1.51 | 1.30 |
| `points` | 1.04 | 1.01 | 1.00 | |
| `maze` | 1.67 | 1.57 | 1.53 | 1.40 |
| `pieces` | 0.75 | 0.67 | 0.66 | |
| `trees` | 0.92 | 0.80 | 0.79 | |
| **All** | **1.07** | **1.01** | **1.01** | **1.00** |

In turns with the base and C, with 21 runs, `words` takes 0.89 times as long as at the base and
1.50 times as long as C. For `maze` it is 0.93 and 1.58. `calls` takes 1.00 times as long as at
the base and `points` 0.98.

No program got more than 5% worse against C than at the base, in the same power mode. In Low Power
Mode the base had `sieve` at 0.99 and `calls` at 0.79. Against those figures `sieve` would be 8%
worse and `calls` 5%, but the base itself takes 1.08 and 0.85 in this mode.

**Missed:** `words` was to take at most 1.30 times as long as C, and takes 1.50 to 1.54.

**Missed:** `maze` was to take at most 1.40 times as long as C, and takes 1.53 to 1.58.

**Missed:** the whole set was to take at most 1.00 times as long as C, and takes 1.01.

**Slower than C** with our own backend: `words`, `maze`, `matrix` and `sieve`. `points` is level.
**Slower than Rust:** the same four and `pieces`. With LLVM, `maze`, `words`, `matrix` and `sieve`
are slower than C, and only `maze` is clearly slower than Rust.

**What the rest of the time is.** These come from smaller programs, with 21 runs in turns. The
first row of each program is a whole run. For `split` and for counting, the first row of `words` is
taken off, and for filling the vector, the empty program. The search is `maze` itself without the
program that only fills the vector:

| Part | Own backend | C | Ratio |
| --- | --: | --: | --: |
| `words`: start, and making the text | 2.9 ms | 2.7 ms | 1.05 |
| `words`: only `split` | 7.5 ms | 6.3 ms | 1.19 |
| `words`: only counting, with one `split` | 12.6 ms | 7.5 ms | 1.68 |
| `maze`: an empty program | 2.9 ms | 2.5 ms | 1.16 |
| `maze`: filling the vector | 8.2 ms | 5.9 ms | 1.40 |
| `maze`: the search | 7.8 ms | 3.8 ms | 2.03 |

- For `words` most of the rest is in counting. The program looks for each word twice, with `get`
  and with `insert`, and hashes it both times. C does both once.
- For `maze` the search takes twice as long as in C, and is the larger part of the rest. The fill
  makes its vector larger as it goes, and C has the room from the start and fills it with vector
  instructions.

**Trials for `words`.** The runtime was changed by hand. These changes are not safe in every
program, and none is in the runtime. Each was timed in two rounds of 31 runs in turns:

| Trial | Against now | Saved | Against C |
| --- | --: | --: | --: |
| One search and one hash for `get` and `insert` | 0.88 and 0.88 | 2.5 to 2.7 ms | 1.35 and 1.36 |
| `split` uses texts again instead of making them | 0.97 and 0.96 | 0.7 to 0.9 ms | 1.48 |
| Both | 0.85 and 0.84 | 3.4 to 3.6 ms | 1.29 and 1.29 |

The second trial stands for texts that share the memory of their source. It makes no block for a
word and copies no bytes, but still counts each use. Texts that share memory would need a place for
their start and length as well, so they would probably save less. **They are not worth a plan of
their own for `words`.** One search for `get` and `insert` saves about three times as much. Only
both together came just below 1.30.

"Where `words` spends its time" estimated 4.6 ms for texts that share memory. With the runtime of
that time, `split` took 4.6 ms longer than the cutting in C. Now it takes 1.2 ms longer.

**Size.** `words` has 50,512 bytes after `strip -x` and C's has 34,032, which is 1.48 times as much.
At the base it had 50,576. The other eight programs are within 2% of C's size. Hello World has
33,704 bytes and C's 33,464. Loops with a joined check have part of their code twice. Generated
programs made of nothing but such loops got objects that are 38 and 44% larger than at the base.

**The compiler building itself.** A compiler built by our own backend builds the compiler to the
same bytes, twice in a row. The new one and the base's were timed in turns, with 11 and then with
21 runs:

| | Base | Now | Ratio |
| --- | --: | --: | --: |
| Both build the base's source | 312 and 308 ms | 301 and 295 ms | 0.96 and 0.96 |
| Each builds its own source | 311 and 309 ms | 319 and 317 ms | 1.02 and 1.03 |

So the new compiler is 4% faster at the same work, and the source has grown by 7%. The whole plan
was to cost at most 3%, and costs 2.5 and 2.7%. By the shortest runs it is 3.1%. The compiler
itself went from 1,160,240 to 1,209,856 bytes after `strip -x`, which is 4% more.

**Rites with many lines.** A rite with 2000 loops builds in 0.19 s, where the base took 30 s. One
with thousands of indexes in one loop takes 0.36 s instead of 4.0. Both are below their limit of 2 s.

**Floats.** Writing floats as text got faster, for example `1e300` from 600 to 29 ns, where C takes
309. These figures come from single operations, and no benchmark above has them. Some short
cases got slower. The remainder of the greatest float by the least takes 1.53 times as long as at
the base, `1e10 % 7` 1.38 times, writing numbers halfway between two texts 1.31 times, and
`10.25 % 3` 1.24 times. That last one takes 4.3 ns, 1.49 times as long as in C.

**What the plan left out.** A text does not keep its hash, because the trial in the section before
gained nothing. Lengths that are written only when a loop ends were built and measured, gained
nothing, and were taken out again. A loop that pushes to a vector keeps a check for each index of
that vector.
