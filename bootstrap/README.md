# Necrosis bootstrap

This project is the first Necrosis-written reader for the compiler's
versioned textual MIR. It reads a canonical MIR stream from standard input
and reports the rite and block counts after checking the file envelope,
source spans, instruction arity, terminators, branch targets, and a subset
of the typed MIR rules.

```sh
cargo build --locked -p necrosis_driver
target/debug/necrosis build --release bootstrap
target/debug/necrosis mir bootstrap > /tmp/necrosis-bootstrap.mir
target/debug/necrosis mir --verify /tmp/necrosis-bootstrap.mir
bootstrap/target/release/mir-reader < /tmp/necrosis-bootstrap.mir
```

The reader verifies primitive operand syntax and types, local slot bounds
for loads and stores, and primitive arithmetic, comparisons, branches,
and returns. It checks that every declared temporary has exactly one
definition. It resolves direct rite calls in either declaration order and
checks argument count, primitive types, and result shape. Aggregate,
reference, and owner tissues use a shared opaque category. The reader rejects unreachable blocks and uses dominator intervals to
check that every temporary read follows its definition on all paths.
Rust still verifies exact aggregate types, intrinsic signatures, local
initialization, and ownership, including values consumed along a path.

Differential tests exercise generated MIR, including the reader's own
output, and check that both verifiers reject malformed fixtures in the
shared subset.

## Reader throughput and memory

The MIR validation rules are in Necrosis. A small C transport reuses a line
buffer and a field-offset array. The compiler reads field categories and
numbers by index, with no C pointers escaping into Necrosis. Scratch grows
with the widest input line and largest rite slot table. The table uses
one byte per local or temporary and is reused across rites. The reader does
not retain a typed program.

The first pass indexes signatures. The second checks bodies and calls.
Each signature has a 16-byte descriptor and one byte per parameter and
return tissue. Lookup uses sorted symbol IDs, so sparse IDs do not grow
the table. Regular files are rewound. Pipes are replayed from an anonymous
temporary file, which uses disk space proportional to input size.

```sh
target/debug/necrosis build --release bootstrap
python3 scripts/phase8-mir-perf.py --max-growth-mib 4 --chain-blocks 100000
```

The harness verifies output counts and reports wall time, throughput, and
peak RSS at three input sizes. Each rite makes one direct call. Linux CI runs the scaling check. It allows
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

With the typed checks enabled, the same five-trial workload stayed at
1.56 MiB peak RSS across all three input sizes. The 100,000-rite workload
took 134.12 ms median. After adding call verification, the call-bearing
100,000-rite workload (26,777,786 bytes) took 255.10 ms median at
4.31 MiB peak RSS on the same host.

After adding dominance checks, the 100,000-rite workload took 282.41 ms
median at 4.31 MiB peak RSS. A separate 100,000-block chain within one rite
took 55.26 ms median at 18.23 MiB peak RSS. The CFG, temporary definitions,
and uses stay in reusable scratch sized to the largest rite. Iterative
dominator construction may take additional passes on more complex graphs.
The compiler's separate memory gate covers clean and incremental builds
and combined peak RSS across the full process tree. See the
[scaling design](../docs/compiler-scaling.md).
