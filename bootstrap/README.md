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

The reader validates MIR v1 tissue spellings and keeps distinct primitive,
aggregate, reference, and owner types. It checks local loads and stores,
arithmetic, comparisons, branches, returns, and the definition and
dominance of every temporary. It resolves direct calls in either declaration
order and verifies argument and result types. It also checks reference
loads and stores, owner and payload types for take, read, and drop, and
the integer-or-void signature and block shape of external C declarations.
It verifies that local reads follow initialization on every path, including
after local owners are taken or dropped. It also checks owned temporary
availability after stores, calls, and drops, and rejects duplicate owner
arguments in direct calls. It checks all 67 intrinsic signatures and the
owned collection and vector operation signatures, including types derived
from collection receivers. The reader detects returns of references to the
current frame, including references copied through local slots or joined
across branches and loops. Direct calls use return-origin summaries, including
for recursive calls. The reader checks that every possible record receiving
a stack reference was allocated in the current rite. It follows field writes
to reference projections and local-record returns, including dynamic indices,
branches, and loops. Direct-call summaries carry borrows through reference
and record parameters and results. A record returned by another rite keeps
its loans and is still treated as a foreign allocation for reference writes.

Differential tests exercise generated MIR, including the reader's own
output, and check that both verifiers reject malformed fixtures in the
shared subset.

## Native C prototype

Set `NECROSIS_BOOTSTRAP_EMIT_C=1` to verify a MIR stream and emit C11.

```sh
target/debug/necrosis build --release bootstrap
target/debug/necrosis mir crates/necrosis_syntax/tests/cases/positive/fib.nc \
  | NECROSIS_BOOTSTRAP_EMIT_C=1 bootstrap/target/release/mir-reader > /tmp/necrosis-fib.c
clang -std=c11 -O2 /tmp/necrosis-fib.c -lm -o /tmp/necrosis-fib
/tmp/necrosis-fib
```

The prototype lowers integers, Booleans, binary64 floats, Unicode
characters, strings, mutable references, records, `Option`, `Result`, and
vectors to C11. It supports owned scalars, strings, records, variants, and
vectors, including moves and cleanup on return. It implements branches,
loops, switches, direct and recursive calls, string formatting, and output.
A parameterless `main` can return `void`, `int`, or `Result`. Link with
`-lm` for floating-point remainder.

The MIR handoff marks C exports with an optional `c_export` token at the
end of a rite header. C imports and exports accept `int` parameters and
return `int` or `void`. Link the generated file with any C sources or
objects needed by the program. The emitter stages C output until lowering
succeeds. The regular `necrosis build` and `necrosis run` commands use
the existing backend.

### Compile source with the C seed front end

The seed accepts integer, Boolean, string, binary64 float, and Unicode
character expressions. It supports local variables, scalar fossils, direct
calls and recursion, explicit returns, control flow, scalar output,
literal formatting, and integer or void C imports and exports. Mutable
reference parameters can be dereferenced and reborrowed for a call.

```sh
target/debug/necrosis build --release bootstrap
NECROSIS_BOOTSTRAP_SOURCE=1 NECROSIS_BOOTSTRAP_EMIT_C=1 \
  bootstrap/target/release/mir-reader \
  < crates/necrosis_syntax/tests/cases/positive/fib.nc > /tmp/necrosis-source-fib.c
clang -std=c11 -O2 /tmp/necrosis-source-fib.c -lm -o /tmp/necrosis-source-fib
/tmp/necrosis-source-fib
```

Set `NECROSIS_BOOTSTRAP_EMIT_MIR=1` in place of C output to inspect the
verified MIR. The seed indexes rite signatures before lowering bodies and
uses one scratch file for instruction emission and branch patching.
Seekable source files replay in place, and pipes use a temporary file.
The test suite compiles Fibonacci from source with both the initial and
the second-generation bootstrap executables and compares the emitted C.

### Rebuild the bootstrap executable from Necrosis source

Set `NECROSIS_BOOTSTRAP_MODULE_DIR` to resolve flat `graft module::member;`
imports from sibling `module.nc` files. A graft requires an `expose`
declaration in its target module. The root source is read from standard
input, and the seed indexes the reachable graph before lowering bodies.

```sh
target/debug/necrosis build --release bootstrap
export NECROSIS_BOOTSTRAP_SOURCE=1 NECROSIS_BOOTSTRAP_EMIT_C=1
export NECROSIS_BOOTSTRAP_MODULE_DIR=bootstrap/src
work=$(mktemp -d)
bootstrap/target/release/mir-reader < bootstrap/src/main.nc > "$work/stage1.c"
clang -std=c11 -O2 "$work/stage1.c" bootstrap/src/stream.c \
  bootstrap/src/source.c -lm -o "$work/stage1"
"$work/stage1" < bootstrap/src/main.nc > "$work/stage2.c"
cmp "$work/stage1.c" "$work/stage2.c"
clang -std=c11 -O2 "$work/stage2.c" bootstrap/src/stream.c \
  bootstrap/src/source.c -lm -o "$work/stage2"
"$work/stage2" < bootstrap/src/main.nc > "$work/stage3.c"
cmp "$work/stage2.c" "$work/stage3.c"
unset NECROSIS_BOOTSTRAP_SOURCE NECROSIS_BOOTSTRAP_EMIT_C NECROSIS_BOOTSTRAP_MODULE_DIR
```

The integration suite checks the source-derived MIR with both verifiers,
requires byte-identical C over the two rebuilds, and compiles and runs
Fibonacci using the second generation. The first seed executable still
comes from the Rust toolchain. The seed source subset covers the bootstrap
compiler's source. General source with higher-level module forms, generics,
aggregates, and reference or ownership patterns outside call-scoped mutable
parameters uses the Rust front end.

Measured with a C-built generation on macOS ARM64, using five runs per
fixture from opening source through verified C output. Peak RSS excludes
Clang and the linker.

| Source workload | Median wall time | Peak RSS |
| --- | ---: | ---: |
| Bootstrap's two modules | 13.94 ms | 1.94 MiB |
| One file with 25,001 scalar rites | 373.44 ms | 6.61 MiB |
| Root grafting 2,000 one-rite modules | 80.24 ms | 2.44 MiB |

### Rebuild the bootstrap executable from MIR

```sh
target/debug/necrosis mir bootstrap > /tmp/necrosis-bootstrap.mir
NECROSIS_BOOTSTRAP_EMIT_C=1 bootstrap/target/release/mir-reader \
  < /tmp/necrosis-bootstrap.mir > /tmp/necrosis-bootstrap.c
clang -std=c11 -O2 /tmp/necrosis-bootstrap.c bootstrap/src/stream.c \
  bootstrap/src/source.c \
  -lm -o /tmp/necrosis-bootstrap
NECROSIS_BOOTSTRAP_EMIT_C=1 /tmp/necrosis-bootstrap \
  < /tmp/necrosis-bootstrap.mir > /tmp/necrosis-bootstrap-rebuilt.c
cmp /tmp/necrosis-bootstrap.c /tmp/necrosis-bootstrap-rebuilt.c
```

The integration suite builds two generations from the emitted C, compares
their generated C byte for byte, and verifies a separate MIR fixture with
the second executable. This route uses Rust to generate MIR as an
independent test of the native reader and emitter.

On macOS ARM64, the C-built reader verified 100,000 rites in 321 ms median
at 3.83 MiB peak RSS across five runs. The 100,000-block workload took
66 ms median and peaked at 23.98 MiB against the 32 MiB gate.

On macOS ARM64, verifying and emitting 25,001 scalar rites took 230.28 ms
median and 2.42 MiB peak RSS over five runs. This measures the bootstrap
process through C output. Clang runs separately.

## Reader throughput and memory

Necrosis drives MIR validation. The C support layer reuses a line buffer and
a field-offset array and holds the intrinsic signature table next to the
compact tissue encoding. The compiler reads field categories and numbers by
index, with no C pointers escaping into Necrosis. Scratch grows
with the widest input line and largest rite slot table. The table uses
two bytes per local or temporary and is reused across rites. The reader does
not retain a typed program.

The first pass indexes signatures. The second checks bodies and calls.
Each signature has a 16-byte descriptor and two bytes per parameter and
return tissue. Lookup uses sorted symbol IDs, so sparse IDs do not grow
the table. Ordered input requires no sorting. Regular files are rewound. Pipes are replayed from an anonymous
temporary file, which uses disk space proportional to input size.

```sh
target/debug/necrosis build --release bootstrap
python3 scripts/phase8-mir-perf.py --max-growth-mib 4 --chain-blocks 100000 --max-chain-rss-mib 32
```

The harness verifies output counts and reports wall time, throughput, and
peak RSS at three input sizes. Each rite makes one direct call. Linux CI
permits up to 4 MiB of RSS growth above the smallest workload and caps
peak RSS for a separate rite with 100,000 blocks, 120,000 temporaries,
and 10,000 locals at 32 MiB. Each block after the first uses its
predecessor's temporary. The final block reads every local. The chain
also creates, reads, and drops 5,000 owned temporaries.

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

With exact tissue IDs and the ordered-signature fast path, the 100,000-rite
workload took 320.06 ms and 3.81 MiB peak RSS on macOS ARM64. The preceding
reader took 298.20 ms and 4.31 MiB in the same five-trial comparison.
The chain with one temporary per block took 59.83 ms and 21.31 MiB.

With definite local initialization enabled, the 100,000-rite workload
took 311.70 ms at 3.81 MiB. The larger chain with 10,000 locals took
63.02 ms at 21.89 MiB across five trials on macOS ARM64.
After adding owned-temporary checking, the expanded chain took 69.48 ms
at 24.02 MiB. The 100,000-rite workload remained at 311.70 ms and 3.81 MiB
in that run. With intrinsic checks enabled, the expanded chain took
78.81 ms at 27.09 MiB. The 100,000-rite workload took 324.36 ms at 3.81 MiB.

The compiler's separate memory gate covers clean and incremental builds
and combined peak RSS across the full process tree. See the
[scaling design](../docs/compiler-scaling.md).

A separate 30,000-rite forward call chain, in which each rite returns a
reference from the next, took 96.80 ms median and 4.78 MiB peak RSS over
five runs on macOS ARM64.

A separate rite with 50,000 aliases of a local record and one reference
write through each alias took 54.75 ms median and 23.86 MiB peak RSS over
five runs on macOS ARM64.

A rite with 10,000 separate local records, each with a reference write and
projection, took 17.61 ms median and 6.56 MiB peak RSS over five runs on
macOS ARM64.
