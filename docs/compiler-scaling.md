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
It proves line-local scratch can stay bounded on many-rite inputs. Its
structure scan does not exercise type checking, optimization, linking, or
incremental work. The next verification stage can process rite-local data
with compact IDs and retain a separate index for cross-rite signatures and
references. The full compiler has to earn its own memory and throughput
results under the [Phase 8 gate](../necrosis-plan-v0.1.md#phase-8--self-hosting-and-rust-retirement).
