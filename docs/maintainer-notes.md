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
| `E901` | CLI or filesystem error |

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
