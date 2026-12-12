# Rust dependency inventory

This Phase 3 baseline covers the working tree’s compiler, native runtime, fuzz workspace, and repository-defined build and release checks. The candidate replacements below follow the [self-hosting roadmap](../necrosis-plan-v0.1.md#phase-8--self-hosting-and-rust-retirement).

## Phase 6 toolchain additions

The formatter reuses the syntax crate, `tempfile`, and the existing property-test harness. The package resolver uses `semver` for version requirements, `toml_edit` for manifest and lockfile edits, and `rustix` for Unix file locking. It runs the system Git executable. The self-hosted toolchain needs compatible version selection, manifest editing, process execution, and file locking. The local Git fixtures exercise those interfaces offline.

## Resolved Cargo packages

| Scope | Local packages | Direct registry packages | Transitive-only registry packages | Registry total |
| --- | ---: | ---: | ---: | ---: |
| [Compiler workspace](../Cargo.lock), all targets | 11 | 11 | 109 | 120 |
| Compiler workspace, filtered to `aarch64-apple-darwin` | 11 | 11 | 72 | 83 |
| [Separate fuzz workspace](../fuzz/Cargo.lock), all targets | 8 | 1 | 10 | 11 |

Counts use resolved package names and versions. Direct means declared by a workspace member, including development dependencies. The fuzz workspace’s eight local packages include seven compiler packages reached through path dependencies. The compiler and fuzz counts overlap. These graphs cover build, development and target-specific dependencies and do not measure what is linked into a release binary.

| Direct registry packages | Used by | Migration task |
| --- | --- | --- |
| `cranelift-codegen`, `cranelift-frontend`, `cranelift-module`, `cranelift-native`, `cranelift-object` (all `0.104.3`) | `necrosis_codegen` consumes verified MIR and emits native objects | Keep a bootstrap bridge at verified MIR → native object. Prototype LLVM’s C API behind that boundary and check C ABI, golden programs, and incremental-build behavior before removing Cranelift. |
| `unicode-ident` `1.0.27` | `necrosis_syntax` uses Unicode XID start and continuation properties | Generate tables from versioned Unicode data for the ported lexer and check identifier and span parity. Coordinate the data version with runtime text. |
| `clap` `4.5.4` | `necrosis_driver` defines and parses CLI commands | Port argument parsing against the current command, help, and exit-status fixtures. |
| `tempfile` `3.8.1` | Driver and codegen stage native builds and tests, publish cache entries, and link objects | Provide platform-backed temporary files and directories with collision-safe creation, cleanup, and same-filesystem atomic publication. |
| `toml` `0.8.23` | Driver reads `Necrosis.toml` | Port manifest parsing and validation behind the existing manifest interface. Preserve accepted TOML and diagnostic behavior. |
| `insta` `1.34.0`, `proptest` `1.4.0` | Syntax snapshots and syntax/inference property tests | Port snapshot comparison and seeded generators with reproducible failures. Preserve the fixtures and coverage when removing the Rust test harnesses. |
| `libfuzzer-sys` `0.4.13` | Separate parser and checker fuzz workspace | Reuse the corpora and entry points through a C-compatible fuzz harness and sanitizer build, then remove the Rust wrapper and `cargo-fuzz` from active tooling. |

Transitive packages inherit the migration task of each direct dependency that reaches them. A package shared by multiple groups leaves the graph after all of its consumers move. The groups below count each transitive-only package once within its workspace. The lockfiles hold exact versions where one version is present.

| Compiler dependency groups | Count | Transitive-only packages |
| --- | ---: | --- |
| Cranelift | 32 | `ahash`, `anyhow`, `arbitrary`, `bumpalo`, `cranelift-bforest`, `cranelift-codegen-meta`, `cranelift-codegen-shared`, `cranelift-control`, `cranelift-entity`, `cranelift-isle`, `crc32fast`, `fallible-iterator`, `getrandom` `0.4.3`, `gimli`, `hashbrown` `0.13.2` and `0.14.5`, `js-sys`, `log`, `object`, `r-efi`, `regalloc2`, `rustc-hash`, `rustversion`, `slice-group-by`, `smallvec`, `stable_deref_trait`, `target-lexicon`, `version_check`, `wasm-bindgen`, `wasm-bindgen-macro`, `wasm-bindgen-macro-support`, `wasm-bindgen-shared` |
| Clap | 5 | `anstyle`, `clap_builder`, `clap_derive`, `clap_lex`, `heck` |
| Insta | 5 | `console`, `encode_unicode`, `linked-hash-map`, `similar`, `yaml-rust` |
| Proptest | 18 | `autocfg`, `bit-set`, `bit-vec`, `fnv`, `getrandom` `0.2.17`, `libm`, `num-traits`, `ppv-lite86`, `quick-error`, `rand`, `rand_chacha`, `rand_core`, `rand_xorshift`, `regex-syntax`, `rusty-fork`, `unarray`, `wait-timeout`, `wasi` |
| TOML | 7 | `serde`, `serde_core`, `serde_derive`, `serde_spanned`, `toml_datetime`, `toml_edit`, `winnow` |
| Cranelift, Clap, Proptest | 1 | `syn` `2.0.119` |
| Cranelift, Clap, Proptest, TOML | 2 | `proc-macro2`, `quote` |
| Cranelift, Insta | 1 | `once_cell` |
| Cranelift, Insta, Proptest, Tempfile | 1 | `libc` |
| Cranelift, Proptest | 2 | `zerocopy`, `zerocopy-derive` |
| Cranelift, Proptest, Tempfile | 1 | `cfg-if` |
| Cranelift, TOML | 5 | `equivalent`, `hashbrown` `0.15.5`, `indexmap`, `memchr`, `syn` `3.0.10` |
| Insta, Proptest | 1 | `lazy_static` |
| Insta, Proptest, Tempfile | 10 | `windows-sys` `0.59.0`, `windows-targets` `0.52.6`, and `windows_aarch64_gnullvm`, `windows_aarch64_msvc`, `windows_i686_gnu`, `windows_i686_gnullvm`, `windows_i686_msvc`, `windows_x86_64_gnu`, `windows_x86_64_gnullvm`, `windows_x86_64_msvc` at `0.52.6` |
| Proptest, Tempfile | 18 | `bitflags` `1.3.2` and `2.13.2`, `errno`, `fastrand`, `linux-raw-sys`, `redox_syscall`, `rustix`, `windows-link`, `windows-sys` `0.48.0` and `0.61.2`, `windows-targets` `0.48.5`, and `windows_aarch64_gnullvm`, `windows_aarch64_msvc`, `windows_i686_gnu`, `windows_i686_msvc`, `windows_x86_64_gnu`, `windows_x86_64_gnullvm`, `windows_x86_64_msvc` at `0.48.5` |

The fuzz graph adds nine transitive-only packages through `libfuzzer-sys` (`arbitrary`, `cc`, `cfg-if`, `find-msvc-tools`, `getrandom`, `jobserver`, `libc`, `r-efi`, `shlex`). Its tenth is `unicode-ident` via the local syntax crate and inherits the lexer migration task.

## Compiler, runtime, and tooling boundaries

| Boundary | Current implementation and migration task |
| --- | --- |
| Compiler stages | Port `necrosis_diags`, `necrosis_syntax`, `necrosis_resolve`, `necrosis_match`, `necrosis_infer`, `necrosis_borrow`, and `necrosis_check` against the parsing, diagnostics and semantic corpus. `necrosis_resolve` owns a [local query database](../crates/necrosis_resolve/src/query.rs). Port it behind its input, invalidation, and result interfaces. Begin the compiler handoff at `necrosis_ir` with a MIR reader and verifier, then migrate `necrosis_driver` and cut over `necrosis_codegen` through the native backend boundary. Carry the in-tree `necrosis_motion` behavior and fixtures forward behind the surface motion plan. These are the eleven Rust workspace members. |
| Native program runtime | [Codegen embeds C runtime sources and generated startup](../crates/necrosis_codegen/src/lib.rs) and invokes `$CC` or `cc` for C11 compilation and native linking. Preserve the generated-code/runtime ABI for startup, lexical allocation, lesions, text, collections, records and C interop. The [Rust `build.rs`](../crates/necrosis_codegen/build.rs) generates C whitespace and uppercase tables from Rust’s character data. Replace it with reproducible generation from versioned Unicode data and compare the emitted tables and text behavior. Audit compiler and program link manifests separately at cutover. |
| Standard library | The [bundled `.nc` tomes](../crates/necrosis_driver/stdlib) already provide surface APIs for I/O, collections, strings, formatting, options, results and iterators. Port remaining intrinsic-backed routines or document their platform ABI, and run the same cultures in both compiler generations. |
| Build, CI and release | [`rust-toolchain.toml`](../rust-toolchain.toml) pins `1.75`. The Ubuntu [CI workflow](../.github/workflows/ci.yml) installs stable and invokes [`scripts/ci.sh`](../scripts/ci.sh), which dispatches Cargo fmt, Clippy, and workspace tests without an explicit toolchain selector. The [maintainer notes](maintainer-notes.md) describe Cargo release builds, local fuzzing and the Python performance harness. Move these gates to the Necrosis compiler and audited bootstrap. Keep the native C toolchain and shell or Python harnesses where useful. The checked-in workflow covers CI checks. Release signing and publishing automation are roadmap work. |

## Roadmap dependencies and replacement boundaries

| Roadmap component | Boundary and retirement task |
| --- | --- |
| WebAssembly and browser glue (`web-sys`, `wasm-bindgen`) | Preserve the typed surface and invalidation plan → island module and DOM patch interface. Prototype a direct WebAssembly emitter and browser bindings. `wasm-bindgen` already appears through the target-specific Cranelift dependency graph. The compiler workspace has no direct browser glue dependency or island backend. |
| Native graphics (`wgpu` 0.19.4) | `necrosis_ui_gpu` owns the offscreen target and issues GPU commands from the shared paint list. Use the shared paint list for replacement comparisons and check headless goldens, damage handling and frame budgets. |
| Layout (vendored Taffy 0.7.7) | `necrosis_layout` keeps Taffy types behind its layout engine. Port layout to Necrosis and compare flex/grid, scroll, and breakpoint goldens. |
| Text (`cosmic-text` 0.12.1, `fontdb` 0.16.2) | `necrosis_ui_gpu::TextSystem` exposes font discovery and shaping through layout sizes and glyph runs. Keep rasterization behind that boundary and compare glyph placement and script coverage with the replacement. |
| Platform integration (`winit`) | Isolate window, input, frame scheduling and platform accessibility adapters from rendering and widget state. Verify events, focus, DPI changes and assistive technology on each supported platform. |
| Incrementality (Salsa-style) | Salsa describes the query design. The current resolver implements its own queries, and the workspace has no Salsa dependency. The resolver port supplies the reusable invalidation interface for watch and editor services. |
| Release and test tooling (Criterion and future editor/release tools) | Preserve fixture, benchmark, LSP protocol and signed-artifact contracts. Current checks use Rust harnesses and a Python benchmark. Inventory concrete editor and publishing dependencies when selected. |

## Verification and scope

`cargo +stable metadata --locked --format-version 1` reproduced both lockfile inventories. The host count uses `--filter-platform aarch64-apple-darwin`. With the pinned Cargo 1.75, all-target metadata for the root workspace stopped at the Edition 2024 manifest for `getrandom` `0.4.3`. The separate fuzz lockfile uses version 4, which Cargo 1.75 cannot read. These are metadata results. The retirement gate still requires source, build-tool and binary manifests for the actual release targets, plus the clean-runner bootstrap and compiler-generation comparisons in the roadmap.
