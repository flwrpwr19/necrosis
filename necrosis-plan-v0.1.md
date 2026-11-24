# Necrosis Build Plan — Master Roadmap (v0.1)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement phase tasks task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Plan grain:** This is the master roadmap. Each phase below is executed from its own detailed TDD plan (written with the writing-plans skill into `docs/superpowers/plans/YYYY-MM-DD-necrosis-phase-N.md` immediately before that phase starts). This document fixes scope, interfaces, gates, and tooling; the per-phase plans fix 2-5 minute steps.

**Goal:** Build Necrosis, a Rust-inspired programming language for native desktop applications and websites. The language combines a systems-language core with first-class UI (Section 9 of the spec). Version 1.0 targets self-hosting and ships native GPU and web backends.

**Architecture:** Query-based incremental compiler (salsa-style) written in Rust, lowering `.nc` source through lexer → parser → resolution → HM inference → borrow check → reactivity lowering → MIR → two backends: Cranelift (native + WASM) and a DOM/CSS web emitter. Native UI via a wgpu tile renderer and a Taffy-backed layout engine (`skeleton`).

**Tech Stack:** Rust 2021 (bootstrap), clap (CLI), salsa (incrementality), cranelift (codegen), winit + wgpu (native UI), taffy (layout), cosmic-text (shaping), web-sys/wasm-bindgen (web islands), insta (snapshots), proptest + cargo-fuzz (robustness), criterion (perf gates).

**Spec:** `necrosis-spec-v0.2.md` — the plan argues from the spec; executors read both. Where this plan resolves a spec open question, the Resolution Log below records it, and the spec gets a v0.3 update in Phase 0 Task 1.

---

## How to Use This Plan

Every phase runs the same loop:

1. **Isolate** — using-git-worktrees: branch per phase (`phase/N-<name>`).
2. **Design** — brainstorming for any subsystem whose design is still open (see "Design-open?" per phase). Closed designs skip straight to planning.
3. **Plan** — writing-plans: write the phase's detailed TDD plan, self-review it, get human sign-off.
4. **Execute** — subagent-driven-development (fresh subagent per task, two-stage review) or executing-plans (inline batches with checkpoints). Use dispatching-parallel-agents only for tasks touching disjoint crates (declared per phase below).
5. **Verify** — verification-before-completion at every task and at phase gates. systematic-debugging on any failure — never patch symptoms.
6. **Review** — requesting-code-review after each task cluster; receiving-code-review discipline when applying feedback.
7. **Land** — finishing-a-development-branch: merge to main, tag, update the changelog.
8. **Persist** — record new build/test commands and conventions in memory + (once they stabilize) a project skill via writing-skills (Phase 0 Task 8 creates `necrosis-dev`).

**Commits:** every task ends in a commit (Conventional Commits: `feat(lexer): ...`). Phase gates require a green `cargo ci` (see Global Constraints).

---

## Global Constraints

Copied verbatim from the spec; every task implicitly inherits these.

- Performance gates (spec §9.9, release-blocking): 120 fps sustained animation on integrated GPUs; input → pixels p95 < 8 ms; cold start hello window < 16 ms; web island payload < 50 KB gzipped.
- Error output must follow the pathology report format (spec §7.3) — no exception, including lexer errors.
- Terminology (spec §1.3) is normative for all user-facing strings, docs, and CLI verbs (`rite`, `vessel`, `lesion`, `autopsy`, `culture`, `necrotize`, `debride`, `pathology`, `transfusion`, `surface`, `pulse`, `derived`, `ambient`, `token`, `skeleton`).
- Minimal surface area (spec §2.1): every feature must justify a new keyword. Defer: async/await, macros, async runtime.
- Fearless necrosis (spec §2.4): unused vessels are compile-time errors from Phase 1 onward — never a lint.
- Bootstrap language is Rust; std tomes migrate to `.nc` per Phase 7. No new runtime dependencies in `necrosis_syntax` or `necrosis_diags` (they must stay embeddable for the LSP and playground).
- Platforms, in order: macOS ARM64, Linux x64, Windows x64, WebAssembly (spec §16.7 resolved below).
- Rust MSRV: 1.75. Crates are `#![deny(unsafe_code)]` except `necrosis_ui_gpu` and `necrosis_codegen` (documented `unsafe` only, with `// SAFETY:` comments).

---

## Resolution Log

Spec §16 open questions, resolved for planning. Each is revisitable; changes require a spec version bump.

| # | Question | Decision | Rationale |
|---|----------|----------|-----------|
| 1 | Backend (§16.1) | **Cranelift first, LLVM second** | Cranelift compiles fast (transfusion needs it), emits native + WASM with one API, far simpler to embed. LLVM added in Phase 7 for peak optimization only. Spec §12.1 "LLVM, initial" becomes "Cranelift, initial" in v0.3. |
| 2 | Bootstrap language (§16.2) | **Rust** | Ecosystem alignment: cranelift, wgpu, taffy, cosmic-text, salsa, wasm-bindgen are all first-class Rust. Ownership model matches Necrosis 1:1, easing eventual self-hosting. |
| 3 | Package registry (§16.3) | **Git-based (Go model) first** | `Necrosis.toml` points at git repos + semver ranges. Self-hosted registry deferred to post-1.0. `necrosis add gh:user/repo` works day one. |
| 4 | Async (§16.4) | **Defer past 1.0** | UI needs `spawn`-onto-UI-thread and a small worker pool, not full async. `pulse` covers reactivity. Revisit with real workload data. |
| 5 | FFI (§16.5) | **`extern "C"` minimal, Phase 3** | Both directions (call C, export `extern "C" rite`). No automatic binding generation in v0.x. |
| 6 | Macros (§16.6) | **Defer to Phase 8+** | First-class surfaces remove the #1 macro use case (UI DSL). Hygienic token-based macros only if a real need survives Phase 5. |
| 7 | Cross-compile (§16.7) | **macOS ARM64 + Linux x64 first, Windows x64 in Phase 6, WASM in Phase 4** | Developer-reality ordering; WASM early because the web backend depends on it. |
| 8 | (new) Compiler framework | **Query-based incrementality from Phase 1** (salsa-style) | Transfusion (hot reload), LSP, and preview all require incremental queries. Retrofitting incrementality is a famous dead end; building it in from the first resolver is cheaper. |
| 9 | (new) Text stack | **cosmic-text** for shaping/layout in the native renderer | Best-in-class shaping, bidi, emoji; pure Rust; used by multiple production Rust UIs. |
| 10 | (new) Layout engine | **Vendor Taffy inside `necrosis_layout`** | Taffy is MIT, flexbox+grid complete, used by Dioxus/Bevy/Zulip. `skeleton` = Necrosis property model + `when` conditions in front of Taffy. Never expose Taffy types in public APIs. |

---

## Workspace File Structure

Locked here; per-phase plans may add files inside these boundaries but not rename them.

```
necrosis/
├── Cargo.toml                  # workspace; [workspace.lints] clippy/rustc
├── rust-toolchain.toml         # MSRV 1.75
├── .github/workflows/ci.yml    # fmt, clippy, test, fuzz-smoke, bench-gate
├── crates/
│   ├── necrosis_driver/        # `necrosis` CLI: new, build, run, check, watch, preview, test, lint, fmt, doc, add, clean
│   ├── necrosis_syntax/        # lexer, parser, AST, spans (zero deps)
│   ├── necrosis_diags/         # Lesion, SourceMap, severity, pathology renderer (zero deps)
│   ├── necrosis_resolve/       # tome graph, scoping, symbol tables, cycle detection
│   ├── necrosis_infer/         # HM inference (union-find), graft bounds, coherence
│   ├── necrosis_borrow/        # moves, initialization, borrows, region inference
│   ├── necrosis_match/         # pattern exhaustiveness + usefulness (Maranget)
│   ├── necrosis_react/         # pulse/derived dependency graph, invalidation masks
│   ├── necrosis_ir/            # MIR (SSA-like), optimization passes
│   ├── necrosis_codegen/       # Cranelift backend; runtime startup + panic/lesion unwinding
│   ├── necrosis_web/           # typed surface tree → HTML + CSS; WASM island emitter
│   ├── necrosis_layout/        # skeleton: property model, `when` conditions, Taffy bridge
│   ├── necrosis_ui_gpu/        # wgpu renderer: tiles, glyph atlas, damage tracking, widgets
│   ├── necrosis_lint/          # autopsy: core lints + design lints (contrast, labels, tokens, targets)
│   ├── necrosis_fmt/           # necrotize formatter
│   ├── necrosis_testf/         # culture test runner + harness tissue
│   ├── necrosis_doc/           # pathology doc generator
│   ├── necrosis_pkg/           # debride: Necrosis.toml, git deps, lockfile, cache
│   ├── necrosis_lsp/           # LSP server (Phase 7)
│   └── necrosis_testing/       # shared test utilities (golden harness, headless render)
├── std/                        # std tomes; Rust intrinsics until Phase 7, then .nc
│   ├── io/, collections/, str/, ui/, text/, ...
├── tests/
│   ├── cases/                  # golden .nc programs: positive (compile+run) and negative (lesion) cases
│   ├── lesions/                # expected pathology reports, one .md per case
│   ├── web/                    # golden HTML/CSS snapshots
│   └── ui/                     # layout goldens + headless render goldens
├── benches/                    # criterion: compile speed, runtime, frame-time harness
└── docs/                       # pathology site sources (Phase 6); superpowers/ for specs+plans
```

Dependency direction (enforced by `cargo deny` ban rules): `syntax → diags`; `resolve/infer/borrow/match/react → syntax+diags`; `ir → all front halves`; `codegen/web/ui_gpu → ir`; driver → everything. No cycles, no back-edges.

---

## Timeline Overview

Effort units are spec weeks (1 focused human-week ≈ 40h). Multiply by 1.5 as realistic buffer. Releases are tagged at phase gates.

| Phase | Name | Effort | Release at gate |
|-------|------|--------|-----------------|
| 0 | Bootstrap: lexer, parser, AST, CLI, repo | 2 w | `v0.0.1-lexes` |
| 1 | Core: resolve, infer, primitives, moves | 2 w | `v0.0.2-types` |
| 2 | Type system: structs, enums, generics, grafts, patterns, regions | 2 w | `v0.0.3-fulltype` |
| 3 | std + Cranelift codegen: programs run | 2 w | `v0.1.0-first-pulse` |
| 4 | Surface semantics, web backend, UI library, and motion | 4 w planned before launch scope change | `v0.2.0-web` |
| 5 | Native GPU renderer and UI library parity | 4 w planned before launch scope change | `v0.3.0-native-ui` |
| 6 | Polish: toolchain verbs, Windows, perf gates | 2 w | `v0.4.0-toolchain` |
| 7 | Editor services + optimization + dogfood | ongoing | `v0.5.0` → `v1.0.0-necrosis` |
| 8+ | Horizon: self-hosting, macros, async, mobile, registry | — | post-1.0 |

---

## Phase 0 — Bootstrap (2 weeks)

**Objective:** Every `.nc` file in the spec parses; every syntax error is a pathology report; `necrosis new` scaffolds a project.

**Exit demo:** `necrosis new hello && necrosis check hello/src/main.nc` prints "0 lesions, 1 tome" for the spec's hello-world, and prints a formatted lesion for 20 seeded-broken variants in `tests/cases/negative/`.

**Design-open?** No — spec §15 grammar is final. Skip brainstorming.

**Parallelizable:** lexer and CLI scaffold are disjoint after Task 1 — dispatching-parallel-agents allowed there.

### Tasks

- [ ] **0.1 Repo scaffold.** `git init`; workspace `Cargo.toml` with `workspace.lints` (clippy: `warn(clippy::all, clippy::pedantic)`, rustc: `deny(unused_must_use)`); `rust-toolchain.toml`; CI yaml running `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`, `cargo bench --no-run`. Create all crates from the file-structure section as empty lib crates with one test each (CI green from commit one). Spec v0.3 update: apply Resolution Log (§12.1 backend wording, §16 answers). Commit: `chore: scaffold necrosis workspace`.
- [ ] **0.2 SourceMap + Lesion.** `necrosis_diags`: `SourceMap` (file id, line/col from byte offset, O(1) line lookup via monotonic offset table), `Lesion { severity, code, span, message, cause: Option, reckoning: Vec<Span>, prognosis: Option }`, `Renderer` emitting spec §7.3 format with `^` carets, color via `anstyle` (driver-level only). Tests: `renders_pathology_format`, `multiline_caret`, `reckoning_stack_order`. Codes: `E0xxx` syntax, `E1xxx` resolve, `E2xxx` types, `E3xxx` borrow, `E4xxx` patterns/reactivity/surface semantics, `W8xxx` autopsy.
- [ ] **0.3 Lexer.** `necrosis_syntax::lexer`: keywords from spec §15 (rite, vessel, mut, tissue, graft, expose, fossil, surface, token, derived, ambient, when, impl, for, in, while, if, else, match, return, break, continue, as, true, false), the full operator set including `++ -> => :: .. ..= & &mut ~`, literals per grammar (`int_lit`, `float_lit`, `str_lit` with `\n \t \" \\ \{` escapes, `char_lit`, `color_lit` `#RGB|#RRGGBB`, `length_lit` `px`, `duration_lit` `ms`), line/block/`///` doc comments (doc comments yield `DocComment` tokens with the text payload — Phase 6 needs them), unicode identifiers (XID_Start/XID_Continue via `unicode-ident`). Error recovery: one bad char = one lesion, lexing continues. Tests: round-trip property test (`proptest`: token stream re-renders to source modulo whitespace), 40 golden token cases, 10 negative cases each asserting the exact lesion code.
- [ ] **0.4 AST + spans.** `necrosis_syntax::ast`: one enum per spec §15 nonterminal that carries children (`TomeItem`, `Stmt`, `Expr`, `Pattern`, `SurfaceItem`, ...), every node wrapped in `Spanned<T>`; root type `Tome` (list of `TomeItem`). `Debug` rendering doubles as snapshot format. Test: AST snapshot for the spec's own §14 examples (they are the golden corpus — copy all 7 into `tests/cases/positive/`).
- [ ] **0.5 Parser.** `necrosis_syntax::parser`: recursive descent + precedence climbing (`||` < `&&` < `==,!=` < `<,>,<=,>=` < `+,-,++` < `*,/,%` < unary `!,-,&,&mut,~` < postfix call/index/field/method). Error recovery via follow-set synchronization: statement level recovers at `;`, tome-item level at the next keyword. Targets: every test in `tests/cases/` produces either a clean AST or ≥1 lesion — never a panic. Tests: all spec §14 examples parse; 25 negative cases assert (code, span); `cargo fuzz` target `fuzz_parse` run 5 min in CI (smoke level).
- [ ] **0.6 Pathology report integration.** Parser errors route through `necrosis_diags::Renderer`. Golden test: `tests/lesions/syntax/*.md` snapshots, reviewed by hand for clinical tone (spec §2.5). Add `tests/cases/negative/README.md` documenting how to add a negative case (source + expected code + span).
- [ ] **0.7 CLI scaffold.** `necrosis_driver` with clap: `new` (writes `Necrosis.toml` per spec §11.1 + `src/main.nc` hello + `assets/` + `tests/`), `build`, `run`, `check` (check = parse only for now, prints lesion summary line `N lesions, M tomes`), `clean`. `new` is tested by building the scaffold in a tempdir and running `check` on it. Commit cadence: one commit per verb.
- [ ] **0.8 Project skill + memory.** Run writing-skills: create project skill `necrosis-dev` (build: `cargo ci` = fmt+clippy+test; add-case recipe; lesion-code registry) in the project skills directory per Crush convention, and store the same in memory. This skill is updated at each phase gate.
- [ ] **0.9 Gate.** verification-before-completion checklist: full CI green; `necrosis check` demo scripted in `demo/phase0.sh`; tag `v0.0.1-lexes`; requesting-code-review on the whole phase diff; finishing-a-development-branch.

**Acceptance gates:** 0 clippy/fmt violations; ≥ 400 lexer/parser tests green; fuzz smoke clean; every spec §14 example parses; pathology snapshot review signed off.

**Hands off to Phase 1:** `Span`, `Lesion`, `Ast`, parser entry `parse_tome(src: &str) -> (Tome, Vec<Lesion>)`.

---

## Phase 1 — Core (2 weeks)

**Objective:** Name resolution, HM inference, and move/initialization checking over functions, vessels, primitives — checked, not yet executed.

**Exit demo:** `necrosis check` on a roughly 300-line project reports `E101` for unresolved names, `E201` for type mismatches, and `E301` for use after move. The move diagnostic points to the earlier statement in its reckoning.

**Design-open?** Partially — HM inference + query architecture interplay. Run brainstorming (short) on Task 1.2 before planning.

**Parallelizable:** resolve and infer are sequential (infer consumes resolve). Borrow after infer. No parallel dispatch.

### Tasks

- [x] **1.1 Query foundation.** Introduce the salsa-style query system (`necrosis_resolve::query`): inputs = file texts; queries = `parse(file)`, `tome_graph()`, `symbols(tome)`. All later phases add queries, never ad-hoc passes. Test: editing file B invalidates only queries touching B (invalidation-count test with a counting query cell).
- [x] **1.2 Name resolution.** Tome import graph (cycle = `E102 circular tome import`), lexical scoping with shadowing, use-before-declaration (`E103`), `graft`/`expose` visibility (private-by-default per spec §4.1), `as` renames. Produce `necrosis_resolve::Resolved` (AST + symbol ids + visibility table). Tests: 30 positive/negative pairs incl. diamond imports and re-exports (spec §4.1 `expose graft`).
- [x] **1.3 HM inference.** `necrosis_infer`: union-find type vars with occur check, let-polymorphism with value restriction, primitives + `pulse[T]` + tuples + arrays/slices. Mismatch diagnostics report expected and found tissues, a prognosis, and the declaration site when available. Tests: 60 inference cases (positive programs type to expected skeleton; negatives assert code+span); property test: annotation-stripped well-typed programs re-infer identically.
- [x] **1.4 Primitives + operators.** Full operator table typing per spec grammar (incl. `++` str/Vec concat, `..`/`..=` ranges as first-class values). Document the overflow policy in `docs/arithmetic.md`. Phase 3 implements the runtime behavior when code generation is available.
- [x] **1.5 Moves + initialization.** `necrosis_borrow` (part 1): every non-`Copy` use is a move (`~str`, `~Vec`, structs by default; `derive Copy` handled Phase 2); use-after-move = `E301 vessel was moved` with reckoning to the move; definite initialization (`vessel uninit` spec §4.3 → `E302 vessel was uninitiated`); unused vessel = `E303 vessel was never read` (fearless necrosis, spec §2.4) with `prognosis: prefix with _ to acknowledge decay`. Tests: 45 negative goldens and positive coverage for §5 core ownership. `derive Copy` and explicit lifetime syntax are tracked in Phase 2.
- [x] **1.6 Local borrow checking.** A loan of a named vessel or field remains active through the holder’s last use. Shared-loan conflicts report `E304`, exclusive-loan conflicts report `E305`, and escaping local loans report `E306`. Diagnostics show the conflicting use and the origin. Phase 2 extends the CFG analysis to compound and interprocedural regions, including the explicit lifetime example in §5.3.
- [x] **1.7 Check pipeline integration.** `necrosis check` = parse → resolve → infer → borrow, lesions deduped and sorted by span, summary line printed. `demo/phase1.sh` runs the exit demo. Bench: cold `check` on 10k lines < 200 ms. Run the dependency-free benchmark in `necrosis_check` and record its baseline.
- [x] **1.8 Gate.** CI green; tag `v0.0.2-types`; code review + branch finish per loop.

**Acceptance gates:** The Phase 1 core examples from spec §§3–5 check without diagnostics or deferred analysis. The end-to-end conformance suite covers primitive and compound tissues, aliases, functions, vessels, fossils, imports, control flow, and local ownership and borrowing. Syntax and semantics explicitly assigned to Phase 2 remain Phase 2 conformance cases. At least 150 new tests pass, the check-time baseline meets its budget, and the five-minute `fuzz_check` smoke produces zero crashes.

**Scope reconciliation:** §§3–5 also show user-defined tagged unions, bounded generics, destructuring, `derive Copy`, and explicit lifetime syntax. Those examples belong to the Phase 2 type-system and region milestones. Indexed loans conservatively overlap the collection. Temporaries and references embedded in values can still defer ownership analysis, which `necrosis check` reports.

**Hands off to Phase 2:** `Resolved`, `Ty` (type representation), `BorrowOutcome`, CFG.

---

## Phase 2 — Type System Completion (2 weeks)

**Objective:** Structs, enums, generics with graft bounds, exhaustive pattern matching, mutable borrows, region inference.

**Exit demo:** spec §6 `Drawable`/`Point` and §8.2-8.3 `Vec`/`Map` programs check clean; a 12-arm match with one missing variant yields `E401 match not exhaustive: missing `Err(str)`` with the exact missing pattern in the message.

**Design-open?** No — grafts follow spec §6. Skip brainstorming; go straight to writing-plans.

**Parallelizable:** match exhaustiveness (Task 2.3) is disjoint from borrow regions (Task 2.5) — parallel agents allowed.

### Tasks

- [x] **2.1 Structs + enums.** Field ordering, `Copy` derivation rules (spec §5.2: all fields `Copy`), struct literals with type-checked field sets (`E205 missing field `y``, `E206 unknown field`), enum constructors as paths (`Ok`, `Err` usable bare or `Result::Ok`).
- [x] **2.2 Generics + graft bounds.** `[T]` params, `[T: Ord]` bounds, graft associated tissues (spec §6 `graft Iterator { tissue Item; }`), coherence: one impl per (graft, tissue) pair per tome (`E210 conflicting impl`), blanket impls allowed but flagged for review in docs. Method resolution: inherent → graft, by bound.
  - The checker resolves inherent methods, concrete and blanket graft impls, and calls through generic bounds. It checks associated tissues and rejects overlapping impls within a tome.
- [x] **2.3 Pattern matching.** `necrosis_match`: Maranget usefulness for exhaustiveness + redundancy (`E401 not exhaustive` renders the missing pattern; `W402 arm unreachable`). Literal, tuple, struct, nested constructor, `_`, binding patterns per grammar. Tests: 35 cases incl. the classic boolean-matrix suite.
- [x] **2.4 `match` as expression.** Arms yield values (spec grammar `match_expr`), type unification across arms, fallthrough `never` tissue honored (diverging arms).
- [x] **2.5 Mutable borrows + regions.** `&mut T` exclusive (spec §3.3 rules verbatim), two-phase borrows for method receivers, region inference over the Phase 1 CFG (`E306 borrow outlives lender` with regions rendered as line ranges). Tests: all spec §3.3/§5 examples + 25 new negatives.
- [x] **2.6 `derived`/`pulse` type rules.** Types land in Phase 1 inference; here: `derived` bodies may only read pulses and immutables (writing in a derived = `E403 derived caused side effects`), `pulse` writes require UI affinity or `spawn` (affinity check lands Phase 4; phase 2 enforces the type rules only). Coordinate with Phase 4 planning.
- [x] **2.7 Gate.** tag `v0.0.3-fulltype`; review loop.

**Acceptance gates:** spec §6 + §8 examples clean; ≥ 180 new tests; exhaustiveness messages contain the concrete missing pattern (asserted in goldens).

**Release:** `v0.0.3-fulltype`. See the [Phase 2 verification record](docs/superpowers/plans/2026-11-24-necrosis-phase-2-completion.md).

**Hands off to Phase 3:** typed `Resolved` and borrow-verified CFGs for supported functions. Compound reference storage and indirect reference-returning calls without a tracked origin remain explicitly deferred.

---

## Phase 3 — std + Codegen: Programs Run (2 weeks)

**Objective:** First execution. Cranelift backend, runtime, and enough std to write real programs. This resolves the spec milestone gap (spec §13 had no codegen phase before std); the Resolution Log records Cranelift-first.

**Exit demo:** `necrosis run` executes the spec's Fibonacci and filter examples; `necrosis test` runs `culture` blocks; a `main` returning `Err` prints `lesion: division by zero` and exits 1.

**Design-open?** Yes — MIR shape + runtime ABI. brainstorming (Task 3.1) before planning.

**Parallelizable:** std tomes (3.5) vs codegen (3.2-3.4) are disjoint — parallel agents allowed.

### Tasks

- [ ] **3.1 MIR.** `necrosis_ir`: SSA-like per spec §12 ("simplified, SSA-like"): blocks, assigns, borrows erased to raw ops + lifetime regions attached, calls, aggregates, switches. Builder + a `dot` dumper (`NECROSIS_DUMP_MIR=1 necrosis build` writes `.dot` files). Round-trip tests: MIR prints and re-parses (verification of the verifier).
- [ ] **3.2 Cranelift backend.** `necrosis_codegen`: function lowering (straightline, calls via a simple frame layout), statics for fossils, vtable-free graft dispatch (witness tables, speculative devirt in Phase 7), panic = call `necrosis_rt::lesion_exit(LesionRecord*)`. Target: macOS ARM64 + Linux x64. Tests: run 50 positive golden programs, assert stdout/exit codes (`tests/cases/positive/*.nc` + `.out` files).
- [ ] **3.3 Runtime.** `necrosis_rt` (inside codegen crate): startup, stack growth, bump allocator for `~` (regions freed at scope exit; leak detector in debug), `panic` → lesion-formatted stderr + exit 1, `extern "C"` ABI (Resolution Log #5) both directions with a C test compiled by cc crate.
- [ ] **3.4 `necrosis build/run/test` wired.** `build` produces `target/debug/<cyst>`; `run` = build + exec; incremental: reuse query system — only re-codegen changed tomes; assert incremental rebuild < 30% of clean build on the 10k-line bench corpus.
- [ ] **3.5 std tomes (Rust-backed intrinsics).** Per spec §8.1: io (println/eprintln/read_line/read_to_string/write), fmt (display + `{}` interpolation), collections (Vec, Map, Set, Queue), str (len, slice, split, trim, parse, uppercase), option/result/iter (Iterator graft with map/filter/for-impl). Implemented as intrinsics + `.nc` wrappers (migration to pure `.nc` in Phase 7). Tests: 80 std unit cultures + every spec §8/§13/§14 example as goldens.
- [ ] **3.6 Culture test framework.** `necrosis test`: `culture` blocks in tomes + `tests/` integration tomes; assertion macros `assert_eq!`-style without macros (generic `rite assert_eq[T: Eq](got: T, want: T)`); output: `culture: 42 passed, 0 lesions`. Filter `--lib`.
- [ ] **3.7 Gate.** tag `v0.1.0-first-pulse` (first runnable release); review loop; update `necrosis-dev` skill.

**Acceptance gates:** spec §13-§14 runnable examples all pass; ≥ 130 new tests; hello binary < 1 MB, cold `main` < 5 ms (bench); no std intrinsic exposed without a golden test.

**Hands off to Phase 4:** MIR, working `build`/`run`; web backend targets MIR? No — web backend consumes the typed surface tree directly (decided in Task 4.2); MIR is native-only for now.

---

## Phase 4 — Surface Semantics, Web Backend, UI Library, and Motion

**Objective:** Ship the first app-ready web release with the surface compiler, bundled `std::ui` components, the mature Grid Rot anatomy library, and the motion contract in spec §9.12–§9.13. Build transfusion for live iteration. Re-estimate the phase after the component and motion prototypes.

**Exit demo:** `necrosis build --web` on a token-themed counter site emits static HTML+CSS that scores 100/100 on Lighthouse best-practices, no JS except the counter island (< 50 KB gz total); `necrosis watch` edits a `token` value and the browser updates < 100 ms with pulse state intact.

**Design-open?** Yes — two items: (a) invalidation plan data structure, (b) DOM/CSS mapping rules (how surfaces, `when`, style props map to elements/classes/custom properties). brainstorming both before planning; use design-taste-frontend when defining the default theme emission (this is a real front-end artifact).

**Parallelizable:** web emitter (4.3-4.5) vs transfusion (4.6) disjoint after 4.2 — parallel agents allowed.

### Tasks

- [ ] **4.1 Token resolution.** `token` table: dotted paths, typed values (`color`, `length`, `text_style`, `duration` literals from Phase 0 lexer), appearance variants (`{ dark = ...; }`), `expose token` for theme tomes. `E404 unknown token `token.space.xl`` with did-you-mean (Levenshtein ≤ 2). Tests: all spec §9.4 examples.
- [ ] **4.2 Surface typing + ambient.** Property tables: `std::ui` widget set declares (prop name → tissue) tables; checker resolves bare `name: value;` statements against the enclosing element's table (`E405 unknown property `colour` — did you mean `color`?`), child-type rules (widget child sets), prop arguments checked like calls. `style` attribute sugar expands to its token's properties. Ambient per spec §9.3: typed provide (`ambient scheme: Scheme = ... { ... }`) scopes an entry to a subtree; reads (`ambient(scheme).foreground`) resolve to the nearest provider, missing provider = `E406 no provider for ambient `scheme``; providers form a static tree computed per surface instance. `derived` dependency capture (reads inside interpolation too — spec §9.2). Tests: spec §9.1-9.5 examples + 40 negatives.
- [ ] **4.3 Reactivity lowering.** `necrosis_react`: per-surface dependency graph (pulse → regions), invalidation masks, write-coalescing plan (spec §9.2: one layout, one paint per frame). Property test: any pulse write's dependents == transitive readers computed independently by an oracle over the surface tree. This plan is consumed by both backends (islands and native) — it is the phase's most important artifact.
- [ ] **4.4 DOM/CSS emitter.** `necrosis_web`: semantic tree → HTML (role-preserving per spec §9.7: widget roles become ARIA), tokens → CSS custom properties (`--n-ink`, `--n-paper`...) with `@media (prefers-color-scheme: dark)` variant emission, `when` blocks → container queries (fallback: media queries flag in `Necrosis.toml`), static rendering by default. Golden snapshots in `tests/web/` (insta) reviewed for idiomatic, readable HTML — a human should want to read the emitted source. Lighthouse CI job on the demo site (budget: performance ≥ 95, no blocking JS).
- [ ] **4.5 WASM islands.** Pulse-reading regions compile to WASM (cranelift wasm target) + web-sys glue; island protocol: custom-event in, targeted DOM patch out; islands boot independently, no hydration (spec §9.8). Budget gate in CI: `wasm-opt -Oz` + gzip < 50 KB per island (fails build over budget). Tests: headless browser test (playwright or web-sys test harness) driving the counter island.
- [ ] **4.6 Transfusion v1.** `necrosis watch`: file-watch → incremental queries → token/style-only edits patch live web preview via SSE (no recompile path: < 100 ms); surface edits rebuild islands and hot-swap; pulse state preserved by (tissue, field-name) key per spec §9.10, mismatch = lesion in watch UI, process keeps running. Tests: scripted edit sequences against watch server (state survives rename-stable edits; state reset reported on type change).
- [ ] **4.7 `necrosis preview --web`.** Local server: static + islands + SSE. Browser open, ports logged in pathology voice (`specimen available at http://localhost:8917`).
- [ ] **4.8 UI library.** Ship typed layout, form, and overlay components in `std::ui` and the first branded components and recipes in `std::ui::anatomy`. Verify keyboard, focus, and assistive-technology behavior in the browser.
- [ ] **4.9 Motion.** Prototype surface motion syntax and lower transitions, keyframes, springs, timelines, staggering, and layout changes into the shared surface plan. Test interruption, retargeting, and reduced motion. Build the anatomy showcase against the real library and measure it against §9.9.
- [ ] **4.10 Gate.** Tag `v0.2.0-web` after the bundled component and motion showcase passes accessibility, performance, and functional checks. Keep the compiler preview milestones ahead of this release.

**Acceptance gates:** spec §9.1-§9.8 web-relevant examples emitted and browser-verified; island budget enforced; ≥ 200 new tests; transfusion preserves state in scripted scenarios.

**Hands off to Phase 5:** typed surface tree, invalidation and motion plans, property tables, token model, and the web-tested component contracts.

---

## Phase 5 — Native GPU Renderer and UI Library Parity

**Objective:** Ship the native GPU renderer with the same bundled component and motion contracts as the web release. Re-estimate the phase after validating native widget and motion parity.

**Exit demo:** The counter app runs native at 120 fps on an M-series MacBook Air (integrated GPU) with frame p95 < 8 ms; `necrosis preview` shows native and browser side-by-side, both live under transfusion.

**Design-open?** Yes — renderer architecture (tile/batch model, text atlas) gets brainstorming; widget visual design of the default theme uses design-taste-frontend + high-end-visual-design as taste guides (Necrosis brand: clinical, Grid Rot palette).

**Parallelizable:** skeleton/layout (5.2) vs renderer core (5.3) meet at a `LayoutTree` interface fixed in 5.1 — parallel agents allowed after that interface is committed.

### Tasks

- [ ] **5.1 Interfaces first.** Commit `LayoutTree` (node, style props, measured sizes) and `Paint` (draw list: quads, glyphs, clips) types with doc tests. Both teams code against these. This is the phase's keystone commit.
- [ ] **5.2 skeleton.** `necrosis_layout`: Necrosis property model (Row/Column/Grid/Scroll/Overlay/Spacer, gap/align/justify, `when` conditions evaluated on size change) in front of vendored Taffy; incremental relayout (only dirty subtrees). Golden tests: 40 layout trees → measured boxes; `when` breakpoint transitions.
- [ ] **5.3 Renderer core.** `necrosis_ui_gpu`: wgpu device/surface lifecycle, tile-based retained renderer with damage tracking (spec §9.8), rounded-rect + blur + gradient shaders, clip stacks, DPI changes. Frame loop driven by winit; render-on-damage, not render-on-clock. Tests: headless render goldens (`tests/ui/`: render scene → PNG readback → pixel-compare with tolerance) on CI SwiftShader/llvmpipe.
- [ ] **5.4 Text.** cosmic-text integration: fontdb, shaping, bidi, glyph atlas (rasterize on demand, LRU), `type.*` token styles → font/size/leading. Goldens: shaping snapshots per script (Latin, CJK, RTL, emoji).
- [ ] **5.5 Widgets.** Text, Button, Row, Column, Grid, Scroll, Overlay, Input (single-line; IME deferred per open question §16.8), focus model, hit testing, keyboard. State lives in pulses; widgets are surfaces. Tests: interaction simulations (synthetic events → state + paint assertions).
- [ ] **5.6 Reactivity wiring.** Consume `necrosis_react` invalidation masks: pulse write → dirty regions → coalesced relayout/repaint within the frame budget. Bench: 10k-pulse storm frame < 8 ms p95 (criterion, recorded per commit).
- [ ] **5.7 Accessibility.** Role tree → platform APIs (NSAccessibility first, AT-SPI next phase); `label:` enforcement wired to autopsy; VoiceOver smoke test checklist in `docs/a11y.md`.
- [ ] **5.8 Design lints.** `necrosis_lint`: contrast (WCAG relative luminance; token pairs checked at definition per spec §9.7 — `W801 contrast 3.9:1 < 4.5:1 for token.ink on token.paper`), labels, off-token raw values, hit-target size. `autopsy --strict` promotes to errors. Tests: each lint has positive/negative goldens with exact message snapshots.
- [ ] **5.9 `necrosis preview` (native + web).** Both live under transfusion (spec §9.11).
- [ ] **5.10 Native motion parity.** Run the web showcase's surfaces on native. Verify the same component states, interrupted springs, staggered sequences, layout transitions, and reduced-motion behavior.
- [ ] **5.11 Gate.** Tag `v0.3.0-native-ui` after native UI and motion parity. Measure the showcase on integrated GPU hardware and record the results in `docs/perf/phase5.md`.

**Acceptance gates:** 120 fps + < 8 ms p95 + < 16 ms cold start on target hardware (M-series iGPU); ≥ 250 new tests; headless goldens green in CI; a11y smoke pass.

**Hands off to Phase 6:** native backend, skeleton, widget set, lint framework.

---

## Phase 6 — Polish: Toolchain + Windows + Gates (2 weeks)

**Objective:** The toolchain verbs from spec §10 all exist and are pleasant; Windows ships; performance gates become CI-enforced release criteria.

**Exit demo:** `necrosis new site && necrosis build --web && necrosis preview` produces a themed site; `necrosis doc` renders pathology pages; `necrosis fmt` idempotent on the entire corpus; all gates green on Windows x64.

**Design-open?** Yes — docs site look: use design-taste-frontend/industrial-brutalist-ui (clinical- terminal aesthetic fits the brand) when building it; marketing copy passes stop-slop review.

**Parallelizable:** fmt/doc/pkg/testf are four disjoint crates — dispatching-parallel-agents ideal here.

### Tasks

- [ ] **6.1 necrotize (fmt).** `necrosis_fmt`: spec-styled canonical formatting (4-space, trailing commas like spec examples, surface bodies prop-then-children). Idempotency property test over corpus + fuzz inputs; diff-noise check on std.
- [ ] **6.2 pathology (doc).** `necrosis doc`: `///` comments → HTML pages, surfaces/tokens rendered with live previews (web backend of the surface itself — docs show the real component). Test: build docs for std, assert key symbols present.
- [ ] **6.3 debride (pkg).** `necrosis_pkg`: Necrosis.toml parse/validate, git-based deps (Resolution Log #3), `Necrosis.lock`, content-addressed cache, `add/remove/update`, semver compat check. Tests: against local git fixtures (no network in CI).
- [ ] **6.4 culture hardening.** Test naming, filters, fixtures, `necrosis test --lib`, timing report. JUnit XML output for CI integrations.
- [ ] **6.5 Windows x64.** CI matrix + fixes; renderer path (wgpu/DX12) verified; goldens normalized (fonts: bundle a default Necrosis font so text goldens are cross-platform stable — also a brand decision, flag for design pass).
- [ ] **6.6 Gates in CI.** Frame-time, input-latency, cold-start benches run on a pinned CI runner; failures block release tags (spec §9.9 "release gates, not aspirations").
- [ ] **6.7 Docs site + book.** Pathology site: language tour, UI guide, std reference. Copy reviewed with stop-slop. Site itself built with the web backend (dogfood).
- [ ] **6.8 Gate.** tag `v0.4.0-toolchain`; full review loop; `necrosis-dev` skill refresh.

**Acceptance gates:** every spec §10 command implemented and documented; ≥ 150 new tests; three-platform CI green; gates enforced in CI.

---

## Phase 7 — Editor Services, Optimization, Dogfood (ongoing, ~3 months to 1.0)

**Objective:** LSP, LLVM pass, cross-compilation, core WASM, and the proof: build a real product in Necrosis.

**Exit demo:** The Necrosis website, docs, and a showcase app (e.g., a clinical note-taking tool fitting the brand) are built *in* Necrosis, dogfooding surfaces, tokens, transfusion, debride. VS Code + editor support via LSP: completions for property tables and tokens (compiler-known!), inline contrast linting.

**Design-open?** Yes — LSP feature set and dogfood app choice each get brainstorming; the dogfood app UI uses impeccable/design-taste-frontend for quality and redesign-existing-projects if re-skinning an existing layout.

### Tasks

- [ ] **7.1 LSP.** `necrosis_lsp` on the query system: diagnostics, hover (types + token values), completions (props from tables, tokens from scope, graft methods), go-to-def/references, rename (surfaces, tokens, vessels), code actions (`prefix with _`, add missing field, apply contrast fix). Property tables make completions exact — this is a headline feature; market it.
- [ ] **7.2 LLVM pass (optional backend).** `--backend llvm` for release builds; A/B benches vs Cranelift recorded; keep Cranelift default for dev (transfusion speed).
- [ ] **7.3 Cross-compilation.** Target triples per Resolution Log #7; cibuildwheel-style release automation; signed artifacts.
- [ ] **7.4 Core WASM target.** Non-UI necrosis to WASM for tooling/filters; shared with islands runtime.
- [ ] **7.5 Graft devirtualization + MIR opts.** Inlining, const-fold, DCE (spec §12.2); bench suite regression-tracked.
- [ ] **7.6 Dogfood app + site.** Built in-repo under `showcase/`; every perf gate measured on it; issues feed the 1.0 list. Marketing copy: stop-slop pass.
- [ ] **7.7 1.0 gate.** Spec conformance audit (every spec example runs); docs complete; semver stability pledge for surface/token/std APIs; tag `v1.0.0-necrosis`.

---

## Phase 8+ — Post-1.0 Horizon

Sequenced by demand signals from the dogfood app; each is its own brainstorm → spec → plan cycle.

1. **Self-hosting** — rewrite compiler in Necrosis (ownership maps 1:1 from Rust; MIR/codegen first, syntax last). Track as a long-running branch with differential testing: both compilers must emit identical MIR for the corpus.
2. **Hygienic macros** (§16.6 revisited) — only if Phase 5-7 produced repeated patterns surfaces can't express.
3. **async/await** (§16.4 revisited) — driven by real network-heavy workloads in the dogfood app.
4. **Mobile backends** — iOS/Android via native GPU renderer (wgpu supports both); voice: platform webviews are a non-goal.
5. **WebGPU canvas backend** (spec §9.8 future row) — pixel-identical web target for app-like products; DOM stays default.
6. **Self-hosted registry** — debride index with build-caching; only after adoption exists.
7. **Text editing at depth** — multi-line Input, IME (§16.8), collaborative editing primitives.
8. **Advanced motion** — shader effects and more complex choreography build on the launch motion contract.

---

## Agent Skill Matrix

Per-phase mapping (names are the exact available skills). "Loop skills" apply to every phase automatically.

| Phase | Design | Planning | Execution | Domain-specific | Verification/Review |
|-------|--------|----------|-----------|-----------------|---------------------|
| Loop (all) | — | writing-plans (per-phase detailed plan) | test-driven-development, subagent-driven-development or executing-plans | systematic-debugging (any failure), dispatching-parallel-agents (declared tasks only) | verification-before-completion, requesting-code-review, receiving-code-review, using-git-worktrees, finishing-a-development-branch |
| 0 Bootstrap | — (grammar final) | writing-plans | TDD + subagent-driven | writing-skills (create `necrosis-dev`), find-skills (gap check) | loop skills |
| 1 Core | brainstorming (query system) | writing-plans | TDD + subagent-driven | — | loop skills |
| 2 Types | — | writing-plans | TDD; parallel: match ∥ regions | — | loop skills |
| 3 std+codegen | brainstorming (MIR, runtime ABI) | writing-plans | TDD; parallel: std ∥ codegen | — | loop skills |
| 4 Surface+web | brainstorming (invalidation, DOM mapping); design-taste-frontend (default theme) | writing-plans | TDD; parallel: web ∥ transfusion | stop-slop (lesion/docs copy) | loop skills |
| 5 std::ui+GPU | brainstorming (renderer); design-taste-frontend, high-end-visual-design (default widget theme) | writing-plans | TDD; parallel: skeleton ∥ renderer (after 5.1 interface commit) | minimalist-ui or industrial-brutalist-ui (brand direction call at design time) | loop skills |
| 6 Polish | design-taste-frontend + stop-slop (docs site); industrial-brutalist-ui candidate for site aesthetic | writing-plans | TDD; parallel: fmt ∥ doc ∥ pkg ∥ testf | — | loop skills |
| 7 LSP+dogfood | brainstorming (LSP set, dogfood app); impeccable, design-taste-frontend (app), redesign-existing-projects (if re-skinning) | writing-plans | TDD + subagent-driven; orchestration skill for long multi-worker runs | imagegen-frontend-web (site art direction, if imagery needed) | loop skills |
| 8+ Horizon | brainstorming each | writing-plans each | per-cycle | as relevant | loop skills |

Environment-specific (when working in Orca): orchestration for supervised multi-agent DAGs, orca-cli for worktree/terminal control, orca-computer-use only for GUI-only verification (e.g., VoiceOver smoke on 5.7).

---

## Testing Strategy

- **Golden corpus:** `tests/cases/` positive (compile + run + `.out` compare) and negative (lesion code + span + message snapshot in `tests/lesions/`). Every spec code block is in the corpus — spec drift becomes a test failure.
- **Snapshot tests:** insta for AST, HTML/CSS, lesion rendering. Snapshots reviewed by humans; tone lints on lesion text (clinical voice).
- **Property tests:** lexer round-trip, inference determinism, react-dependency oracle, fmt idempotency.
- **Fuzzing:** `fuzz_parse`, `fuzz_check` in CI smoke (5 min), nightly long runs.
- **UI goldens:** headless wgpu readback pixel-compare (tolerance) + layout box goldens; deterministic via bundled font.
- **Performance:** criterion benches; budgets = spec §9.9 gates; bench-gate job blocks release tags.
- **Browser:** headless drive of islands (counter click-path) in CI.
- **Differential (Phase 8+):** bootstrap vs self-hosted compiler MIR equality.

---

## Risk Register

| Risk | Impact | Mitigation |
|------|--------|------------|
| Borrow checker scope creep (lifetime regions) | Phase 2-3 slip | NLL-lite first (Phase 1 CFG), full regions only where errors demand; borrow spec errors are lesions with spans, tested incrementally |
| GPU renderer cross-platform pain (DX12/Metal/Vulkan) | Phase 5 slip | wgpu abstraction; headless SwiftShader goldens in CI from day one of Phase 5; hardware matrix only at gate |
| Island size budget missed | Web story weakened | Budget CI job from Phase 4 Task 4.5; no std::ui code in islands (islands link only react + web-sys glue) |
| Incremental-compiler framework mistakes | Everything slows | Query system lands Phase 1 Task 1.1 before consumers exist; invalidation-count tests are permanent |
| Scope creep (macros, async requested early) | 1.0 never ships | Resolution Log is the contract; new asks go through spec versioning, not ad-hoc features |
| Text/IME depth | Endless tail | Single-line Input in Phase 5; IME is a tracked open question (§16.8), not a silent promise |
| Solo/agent bandwidth | Schedule stretch | 1.5x buffer in timeline; phases end in releasable states so pauses are safe |

---

## Next Actions (start of Phase 0)

1. Run writing-plans for Phase 0 → `docs/superpowers/plans/2026-11-08-necrosis-phase-0.md` (bite-sized TDD steps for tasks 0.1-0.9).
2. Human approves that plan.
3. using-git-worktrees → `phase/0-bootstrap`, execute via subagent-driven-development.
