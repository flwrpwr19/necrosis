# Scaling the self-hosted compiler

Build time, peak compiler memory, and generated-program performance have
separate budgets. A smaller compiler heap only counts as progress when
the same workload passes conformance and produces equivalent output.

| Boundary | Design constraint | Measurement |
| --- | --- | --- |
| Source and MIR input | Reuse input scratch. Intern names and types. Store compact IDs and source offsets in nodes so neighboring stages can reference data without duplicating source text. | Scale single large modules and many small modules separately. Record bytes processed per second, peak RSS, and incremental cost per edited module. |
| Semantic analysis | Cache documented module interfaces and explicit dependency edges. Recheck changed bodies and their dependents. Use stable IDs inside an unchanged module and account for cyclic dependency groups. | Change an implementation, a public signature, and a shared type in separate trials. Record recomputed modules, elapsed time, cache hits, and memory. |
| MIR and code generation | Lower and optimize on demand. Use pass-local scratch and bound the number of live MIR bodies and object-emission jobs. Keep cache keys sensitive to content, public interfaces, target, profile, and compiler version. | Record the live-body and object-cache high-water marks. Benchmark cold, no-op, single-body, and interface-changing builds on the same source tree. |
| Scheduling | Choose concurrency from both worker count and memory budget. Provide a low-memory path with bounded ready work and bounded retained caches. | Measure the whole compiler and linker process tree at matched worker counts. Verify the published no-swap cap on the largest reference workload. |
| Generated applications | Preserve fast default builds. Give release builds explicit budgets for inlining and whole-program optimization. Validate optimization against the same program outputs on both backends during migration. | Track executable size, startup, and representative CPU workloads. Track web payload and browser responsiveness and desktop frame and input latency on their own workloads. |

The first implementation is the [bootstrap MIR reader](../bootstrap/README.md).
It reuses line and rite scratch, represents MIR v1 tissues as fixed-width IDs,
and retains a sorted index for cross-rite signatures. It measures both
many small rites and one large control-flow graph. Those workloads cover
the MIR reader and verifier. The full compiler has to earn its own memory
and throughput results under the
[Phase 8 gate](../necrosis-plan-v0.1.md#phase-8--self-hosting-and-rust-retirement).

The Rust verifier's availability analysis retains local and temporary state
for each reachable block. That storage grows with the product of block and
slot counts. The bootstrap reader uses dominance for temporary availability
and records definitions, reads, and clears for locals and owned temporaries
in a sparse event list. A single block table is reused across slots. Reads
of a slot with one initializing write and no clears use dominance. Slots
with multiple writes or clears can require a backward graph walk per slot,
reusing visits across reads. Memory grows with
the sum of graph and event sizes, while worst-case work can still grow with
their product. The large-rite gate includes 10,000 locals read in the final
block and 5,000 owned temporary lifetimes.

Reference returns use a rite-local dependency graph. Loads trace back to
reaching stores, with one shared entry node per visited block and reference
local. Definite initialization is checked first. Graph nodes are allocated
on demand in rites that return a mutable reference or a local record. Each
such rite retains a bitset of possible returned parameters. New bits queue only direct callers
for replay from their recorded source offsets. The worklist converges for
recursive calls because bits only accumulate. At most one rite body graph
is live. Record writes reuse the reaching-store graph to check allocation
origins. Two flags propagate along reversed edges, one for current-rite
allocations and one for foreign origins. A write requires at least one
current-rite origin and zero foreign origins. The graph is traversed once
per flag, so writes through related aliases share work. Field projections
index reference writes by allocation site and follow matching writes that
can reach the projection. Dynamic indices match any field. The verifier
reuses block marks and traverses predecessors at most once per projection
that needs them. Memory for field data grows with the indexed writes and
the dependencies they produce. A record argument is queried at the call
site for all its loans. A returned record keeps its loans in a separate
graph node so it remains a foreign allocation for reference-write checks.
The summaries retain parameter origins at the same granularity as the
Rust verifier.

The native prototype replays verified MIR and lowers integers, Booleans,
binary64 floats, and Unicode characters to C11. Mutable scalar references
are emitted as C pointers to the original scalar slots. Strings carry
their byte length through calls and slots, and string literals are decoded
in the reused MIR line buffer. The emitter writes escaped literal bytes
directly to the staged C source. It emits forward declarations from the signature index and
streams each rite into a temporary output file. This keeps emitted source
off the heap and lets a whole-program lowering failure leave stdout empty.
The host C compiler compiles and links the prototype; end-to-end compiler
and linker memory remains a separate Phase 8 measurement.

C imports and exports lower to wrappers that preserve signed 64-bit
arguments and results. The emitted file links against ordinary C objects.
The emitted file embeds the runtime that `necrosis build` links, so records,
variants, strings, and collections share its layouts and reference counts.
Before each rite, the emitter reads ahead to find temporaries whose last use is
in the block that defines them. They need no cleanup slot. This uses one small
record per temporary and is reused between rites. Owned slots clear on move,
release displaced values, and clean up on return.

The bootstrap compiles its full two-module Necrosis source through the C
seed front end and the native verifier. Two successive C-built generations
produce identical C from that source. The C-only build starts from a
checked-in generated C seed whose translation is checked at each rebuild.
The memory gate for the full release toolchain remains open.

The seed indexes rite signatures, scalar fossils, and exposed imports
across the reachable module graph, then lowers one body at a time. It
reuses token and slot storage, reads one module file at a time, and patches
fixed-width branch targets in a rite-local spill file. The generated MIR
goes through the same verifier as MIR input.
