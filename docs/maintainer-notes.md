# Necrosis maintainer notes

Run `./scripts/ci.sh` from the repository root. It checks formatting, runs Clippy with warnings treated as errors, and runs workspace tests. The pinned toolchain is in `rust-toolchain.toml`.

## Syntax fixtures

Positive `.nc` fixtures live in `crates/necrosis_syntax/tests/cases/positive/` and feed the parsed AST snapshot. After adding a valid example, run `cargo test -p necrosis_syntax --test ast_snapshot` and review the changed AST before accepting the snapshot. For invalid syntax, follow the [negative fixture recipe](../crates/necrosis_syntax/tests/cases/negative/README.md). Run `./demo/phase0.sh` to exercise the same pipeline from the CLI.

## Lesion codes

| Current code | Meaning |
| --- | --- |
| `E001` | Unterminated string, character, or block comment |
| `E002` | Unknown character |
| `E003` | Invalid syntax or literal value |
| `E004` | Malformed color literal |
| `E101` | Unresolved name |
| `E102` | Circular tome import |
| `E103` | Use before declaration |
| `E104` | Private name |
| `E105` | Duplicate declaration |
| `E201` | Invalid tissue constraint |
| `E202` | Invalid Copy derivation |
| `E205` | Missing record field |
| `E206` | Unknown record field |
| `E210` | Conflicting method or graft impl |
| `E211` | Invalid graft contract or implementation |
| `E212` | Ambiguous graft method |
| `E213` | Unmet or invalid generic graft bound |
| `E214` | Unsupported C ABI signature |
| `E299` | Native integer overflow |
| `E301` | Use after move |
| `E302` | Use before initialization |
| `E303` | Vessel was never read |
| `E304` | Conflict with a shared loan |
| `E305` | Conflict with an exclusive loan |
| `E306` | Reference outlives its lender |
| `E401` | Non-exhaustive match |
| `W402` | Unreachable match arm |
| `E403` | Derived expression uses effects or non-reactive mutable storage |
| `E407` | Pulse write outside a UI event or spawn callback |
| `E408` | Web entry or static web lowering error |
| `W8101` | The editor could not load the locked package graph from the local cache |
| `E901` | CLI or filesystem error |
| `E903` | Verification required for code generation is incomplete |
| `E904` | Source construct cannot be lowered to MIR |
| `E905` | Invalid lowered MIR |
| `E906` | Native entry, code generation, or linking error |

The roadmap reserves `E0xxx` for syntax, `E1xxx` for resolution, `E2xxx` for types, `E3xxx` for borrowing, `E4xxx` for patterns, reactivity, and surfaces, and `W8xxx` for design lints. Diagnostic wording uses the pathology format in the language spec.

## Phase 0 release

The syntax checker accepts all six §14 programs. The negative corpus checks
25 diagnostic codes and byte spans. The parser property test runs 512
generated cases in addition to the named syntax tests. The CLI demo checks a
generated project and verifies the failure exit status and rendered diagnostic
for a malformed tome.

The detailed Phase 0 plan makes fuzzing a local check. The release used
coverage-guided libFuzzer with stable Rust and LLVM instrumentation. The
two-minute smoke completed 3,313,428 executions, and a subsequent run on the
final parser source completed 250,000 executions. Both completed without
crashes. The nightly and AddressSanitizer run requires the toolchain described
in the [fuzzing guide](../fuzz/README.md).


## Phase 1 release

Use `./demo/phase1.sh` to see the multi-tome CLI check and its name, type,
and move diagnostics. The [core conformance tests](../crates/necrosis_check/tests/phase1.rs)
check the Phase 1 portions of spec §§3–5 with no deferred regions. The
ownership suite includes 45 negative goldens for diagnostic codes,
statement spans, and related locations. Phase 2 covers the examples
that require user-defined enums, bounded generics, destructuring,
`derive Copy`, or explicit lifetime regions.

Run the [check benchmark](perf/phase1.md) and the [semantic fuzz target](../fuzz/README.md)
before tagging compiler releases that change the semantic pipeline.

## Phase 2 release

Run `./demo/phase2.sh` for the graft and collection examples and the
non-exhaustive match diagnostic. The checker reports deferred ownership
for references in unsupported compound storage and indirect calls whose
return origin cannot be tracked. Surface layout and runtime affinity
analysis remain part of Phase 4.

## Phase 3 native verification

`./demo/phase3.sh` executes Hello World, Fibonacci, the generic filter,
library and integration cultures, and a `main` that returns `Err`.
`cargo test -p necrosis_driver --test native_goldens --test native_grafts --test std_cultures --test cli`
also checks C linking, graft dispatch, iterator adapters, bundled tomes,
incremental rebuilds, and the 80 native standard-library cultures.

Set `NECROSIS_DEBUG_LEAKS=1` when running a native executable to check
that all lexical owner regions and all counted values were released on
normal program exit. Strings, records, options, results, and unowned
collections carry a reference count. `crates/necrosis_codegen/src/counting.rs`
decides which values of a rite need counting, and `abi.rs` emits the counts. A
new intrinsic must state in `counting.rs` whether it keeps its arguments or
lends its result.

Run the native tests under AddressSanitizer and UndefinedBehaviorSanitizer
after changing the runtime or those rules:

```sh
CC="$PWD/scripts/cc-sanitize.sh" NECROSIS_DEBUG_LEAKS=1 \
  cargo test -p necrosis_codegen -p necrosis_driver
```

`python3 scripts/native-memory.py target/debug/necrosis` checks that peak
memory stays flat as allocation loops run longer.

Build the compiler with `cargo build --locked --release -p necrosis_driver`,
then run `python3 scripts/phase3-perf.py` to measure executable size, process
startup, and recompilation after editing one tome in the 10,000-line corpus.

## Native toolchain packages

Dispatch **Package native toolchains** from the Actions tab to build the
macOS ARM64 and Linux x64 archives for a commit. An archive holds `necrosis`
and beside it `necrosis-own`, the compiler for `--backend own`. Each job runs a
program built with the unpacked compiler, with Cranelift and with our own
backend, signs the archive's build provenance through GitHub and Sigstore, and
uploads the archive and signature bundle together.
Download both files from the workflow run’s Artifacts section. Packaging
is smoke-tested on macOS 15 and Ubuntu 24.04.
The qualified-release workflow also requires both packages before it creates
a tag. See the [qualification procedure](perf/phase5.md#reference-hardware-ci).

Verify a downloaded archive and bundle with the GitHub CLI. Set
`REVIEWED_SHA` to the full SHA you intend to use.

```sh
gh attestation verify necrosis-aarch64-apple-darwin.tar.gz \
  --bundle necrosis-aarch64-apple-darwin.sigstore.jsonl \
  --repo flwrpwr19/necrosis \
  --signer-workflow flwrpwr19/necrosis/.github/workflows/package-toolchain.yml \
  --source-ref refs/heads/main --source-digest "$REVIEWED_SHA"
```
