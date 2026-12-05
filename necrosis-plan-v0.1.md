# Necrosis Roadmap

Necrosis is a statically typed language for native desktop applications and websites, with built-in UI and motion. Source files use `.nc`. Version 1.0 targets stable web and native tooling. The roadmap ends with a release built without Rust. See the [language specification](necrosis-spec-v0.3.md).

## Current status

**Phase 3 is complete, with seven of seven tasks done.** The latest tag is `v0.1.0-first-pulse`. It ships a native compiler, bundled standard library, lexical allocation runtime, and working `build`, `run`, and `test` commands. Native execution was verified on macOS ARM64 and in a Linux x64 guest. Phase 4 is next.

Native rites can return records borrowing from their inputs. The checker tracks tuple and record fields separately, and a local record can replace a field's reference while retaining its sibling loans. Fixed arrays support mutable-reference elements. A constant index can move or replace a slot, and a runtime index can access the referent without moving the reference. Borrowed slices support shared references to integers, Booleans, and strings. Replacing a stored reference through an alias remains open. [Phase 3 verification record](docs/superpowers/plans/2026-11-25-necrosis-phase-3-completion.md)

## Global Constraints

- Performance gates (spec §9.9, release-blocking): 120 fps sustained animation on integrated GPUs; input → pixels p95 < 8 ms; cold start hello window < 16 ms; web island payload < 50 KB gzipped.
- Error output must follow the pathology report format (spec §7.3) — no exception, including lexer errors.
- Terminology (spec §1.3) is normative for all user-facing strings, docs, and CLI verbs (`rite`, `vessel`, `lesion`, `autopsy`, `culture`, `necrotize`, `debride`, `pathology`, `transfusion`, `surface`, `pulse`, `derived`, `ambient`, `token`, `skeleton`).
- Minimal surface area (spec §2.1): every feature must justify a new keyword. Defer: async/await, macros, async runtime.
- Fearless necrosis (spec §2.4): unused vessels are compile-time errors from Phase 1 onward — never a lint.
- Rust remains the bootstrap language during the migration. The standard library moves to `.nc` in Phase 7. No new runtime dependencies in `necrosis_syntax` or `necrosis_diags` (they must stay embeddable for the LSP and playground).
- Platforms, in order: macOS ARM64, Linux x64, Windows x64, WebAssembly (spec §16.7 resolved below).
- Rust MSRV: 1.75. Crates are `#![deny(unsafe_code)]` except `necrosis_ui_gpu` and `necrosis_codegen` (documented `unsafe` only, with `// SAFETY:` comments).

---

## Resolution Log

Spec §16 open questions, resolved for planning. Each is revisitable; changes require a spec version bump.

| # | Question | Decision | Rationale |
|---|----------|----------|-----------|
| 1 | Backend (§16.1) | **Cranelift first, LLVM second** | Cranelift compiles fast (transfusion needs it), emits native + WASM with one API, far simpler to embed. LLVM added in Phase 7 for peak optimization only. Spec §12.1 "LLVM, initial" becomes "Cranelift, initial" in v0.3. |
| 2 | Bootstrap language (§16.2) | **Rust** | Ecosystem alignment: cranelift, wgpu, taffy, cosmic-text, salsa, wasm-bindgen are all first-class Rust. The ownership models share concepts that help with the port. |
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

## Release milestones

Each release requires its acceptance checks. Start the Rust dependency audit during Phase 3 and work on replacement components alongside the release phases as their interfaces become usable.

| Phase | Status | Release and exit gate |
|---|---|---|
| 0 · Bootstrap | Released | `v0.0.1-lexes` · Parser, diagnostics, and project scaffolding. |
| 1 · Core language | Released | `v0.0.2-types` · Name resolution, inference, and move checking. |
| 2 · Type system | Released | `v0.0.3-fulltype` · Grafts, pattern matching, and checked borrow regions. |
| 3 · Native programs | Released | `v0.1.0-first-pulse` · Native execution, standard library, and culture tests. |
| 4 · Web UI and motion | Planned | `v0.2.0-web` · Ship the web backend, bundled UI library, motion, and live preview. |
| 5 · Native UI parity | Planned | `v0.3.0-native-ui` · Run the same showcases natively and pass the GPU, input, and accessibility gates. |
| 6 · Toolchain and Windows | Planned | `v0.4.0-toolchain` · Ship the `.nc` formatter, package and docs tools, and Windows support. |
| 7 · Editor tooling and 1.0 | Planned | `v1.0.0-necrosis` · Ship editor support, finish the standard-library port, and pass the app and website conformance checks. |
| 8 · Self-hosting and Rust retirement | Planned | Rebuild the compiler in Necrosis, remove the remaining Rust dependencies, and pass a clean-room release build. |

Earlier implementation records cover [Phase 0](docs/superpowers/plans/2026-11-08-necrosis-phase-0.md), [Phase 1](docs/superpowers/plans/2026-11-23-necrosis-phase-1-release.md), and [Phase 2](docs/superpowers/plans/2026-11-24-necrosis-phase-2-completion.md).

---

## Phase 3 — std + Codegen: Programs Run

**Objective:** First execution. Cranelift backend, runtime, and enough std to write real programs. This resolves the spec milestone gap (spec §13 had no codegen phase before std); the Resolution Log records Cranelift-first.

**Exit demo:** `necrosis run` executes the spec's Fibonacci and filter examples; `necrosis test` runs `culture` blocks; a `main` returning `Err` prints `lesion: division by zero` and exits 1.

**Design-open?** Yes — MIR shape + runtime ABI. brainstorming (Task 3.1) before planning.

**Parallelizable:** std tomes (3.5) vs codegen (3.2-3.4) are disjoint — parallel agents allowed.

### Tasks

- [x] **3.1 MIR.** `necrosis_ir`: SSA-like per spec §12 ("simplified, SSA-like"): blocks, assigns, borrows erased to raw ops + lifetime regions attached, calls, aggregates, switches. Builder + a `dot` dumper (`NECROSIS_DUMP_MIR=1 necrosis build` writes `.dot` files). Round-trip tests: MIR prints and re-parses (verification of the verifier).
  - Verified MIR covers control flow, typed collections, records, tuples, enum payloads, and concrete generic specialization. Native rites can return records whose borrows come from their inputs. Source analysis tracks tuple, record, and fixed mutable-reference array slot moves and loans independently. MIR tracks constant field indices, combines possible origins for a dynamic index, and rejects returning a loan from the current frame. Call summaries still retain the union of possible input loans. Reference writes through aliases remain deferred.
- [x] **3.2 Cranelift backend.** `necrosis_codegen`: function lowering (straightline, calls via a simple frame layout), statics for fossils, vtable-free graft dispatch (witness tables, speculative devirt in Phase 7), panic = call `necrosis_rt::lesion_exit(LesionRecord*)`. Target: macOS ARM64 + Linux x64. Tests: run 50 positive golden programs, assert stdout/exit codes (`tests/cases/positive/*.nc` + `.out` files).
  - Native generation links Cranelift objects, emits literal fossils as statics, and specializes bounded rites to concrete graft witnesses. More than 100 native source goldens run on macOS ARM64. An x86-64 Linux guest in QEMU executed generated programs, cultures, and both directions of the integer C ABI.
- [x] **3.3 Runtime.** `necrosis_rt` (inside codegen crate): startup, stack growth, bump allocator for `~` (regions freed at scope exit; leak detector in debug), `panic` → lesion-formatted stderr + exit 1, `extern "C"` ABI (Resolution Log #5) both directions with a C test compiled by cc crate.
  - Startup, stack probes, runtime lesions, and integer C ABI calls in both directions work. Explicitly owned native values use bump regions that transfer between rites and release their storage at lexical scope exit. These include integers, Booleans, strings, Vec, Map, Set, Queue, records, tuples, enums, Option, and Result with supported payloads. The debug leak check runs with `NECROSIS_DEBUG_LEAKS=1`.
- [x] **3.4 `necrosis build/run/test` wired.** `build` produces `target/debug/<cyst>`; `run` = build + exec; incremental: reuse query system — only re-codegen changed tomes; assert incremental rebuild < 30% of clean build on the 10k-line bench corpus.
  - The CLI honors the manifest's default binary and publishes native artifacts atomically. Stable native symbols let unchanged tomes reuse their objects when rites or tomes are added. The linker receives the entry tome and the tomes its object depends on. The 10,000-line benchmark measured a 51 ms median rebuild and a 182 ms median clean build across five trials on macOS ARM64, a 27.8% ratio.
- [x] **3.5 std tomes.** Native intrinsics and bundled `.nc` tomes supply I/O, formatting, Vec, Map, Set, Queue, strings, Option, Result, and iterators. The `Iterator` graft supports `next`, `for`, and the `std::iter::map` and `std::iter::filter` rites. Test the 80 standard-library cultures and the Phase 3 examples as native programs.
  - Native vectors, queues, and map values support integers, Booleans, strings, records, tuples, enums, Option, and Result values with supported payloads. Native map keys and set elements accept integers, Booleans, and strings. Standard tomes ship with the CLI. The UI examples belong to Phases 4 and 5.
- [x] **3.6 Culture test framework.** `necrosis test` discovers `culture` blocks in application and integration tomes, runs each in its own process, and summarizes any lesions. `--lib` excludes integration tomes. `assert_eq` checks its Eq bound and runs for int, bool, and str.
- [x] **3.7 Gate.** tag `v0.1.0-first-pulse` (first runnable release); review loop; update `necrosis-dev` skill.

**Acceptance gates:** spec §13-§14 runnable examples all pass; ≥ 130 new tests; hello binary < 1 MB, cold `main` < 5 ms (bench); no std intrinsic exposed without a golden test.

The workspace gate passed on pinned and stable Rust with 849 tests on each toolchain, including 132 native goldens. The native exit demo passed on macOS ARM64, and the Linux x64 smoke test covered native execution, cultures, C interop, and compound borrows. On macOS ARM64, Hello World measured 95,416 bytes and 2.13 ms median startup across 15 fresh processes. The 10,000-line corpus rebuilt in 28.3% of the median clean build time.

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

## Phase 6 — Polish: Toolchain + Windows + Gates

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

## Phase 7 — Editor Services, Optimization, Dogfood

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

## Phase 8 — Self-hosting and Rust retirement

Start the dependency audit during Phase 3. Run the standard-library port, compiler port, and replacement prototypes in parallel where their interfaces allow. Keep the Rust compiler available for differential testing until the replacement passes the same corpus, diagnostics, and release checks.

| Milestone | Deliverable | Exit check |
|---|---|---|
| Dependency audit | The [baseline inventory](docs/rust-dependency-inventory.md) maps compiler, fuzz, runtime, tooling, and planned UI dependencies to migration tasks. | Audit the source, build-tool, and binary dependency manifests again when selecting and shipping replacements. |
| Compiler stages | Port standard-library routines and bring up a Necrosis-written MIR reader, verifier, and compiler driver. Keep the existing backend behind a temporary bridge. | The bootstrap and new stages agree on the shared MIR corpus, diagnostics, and native execution fixtures. |
| Front-end parity | Finish the Necrosis front end and standard-library port. Prototype non-Rust replacements for the remaining backend and platform bridges. | The new front end matches the bootstrap corpus. Replacement prototypes cover native code generation, web output, and the desktop showcase. |
| Self-hosting | Self-host the compiler. Use the Necrosis-built compiler to rebuild itself and make it the default release path. | Two successive compiler generations pass the conformance corpus and emit equivalent normalized MIR and release artifacts. Audit any Rust libraries still used by the self-hosted build. |
| Build and dependency cutover | Switch release builds to the replacement backend and platform stack. Remove Rust from active tooling, packaging, and CI. | A clean CI runner builds and tests the toolchain and showcases for the supported native and web targets without installing Rust or Cargo. Verify the full dependency and link manifests. |
| **Rust retirement** | **Retire Rust.** Remove the Rust bootstrap from the active tree and ship the first release with no Rust requirement or Rust-built components. | Build from audited non-Rust bootstrap sources on clean runners, without opaque seed binaries or cached Rust artifacts. Verify the compiler, CLI, standard library, runtime, native UI and web builds, editor tooling, and release pipeline. The source and binary dependency manifests account for all shipped components. |

The retirement gate covers Necrosis’s active sources, build and test infrastructure, and shipped artifacts, including transitive libraries. It allows a documented non-Rust toolchain and platform SDKs. Historical Rust releases remain in the Git history.

The first replacement candidates are LLVM’s C API for native code generation, a direct WebAssembly emitter, Necrosis implementations of layout and incremental queries, and non-Rust graphics and text libraries behind platform interfaces. Verify each candidate against the existing compatibility, accessibility, and performance gates before making it the default. The clean-room bootstrap target is a small, audited C seed compiler that can build the first Necrosis compiler from source. Test the seed on every supported build host before removing the Rust bootstrap.

## Post-1.0 backlog

Prioritize macros, async, mobile backends, a WebGPU canvas target, a hosted registry, deeper text editing, and advanced motion based on what the showcase apps need and the work left to retire Rust.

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
- **Differential (self-hosting track):** bootstrap vs self-hosted compiler MIR equality.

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

## Next release work

1. Start Phase 4 with token resolution and surface typing.
2. Use the [baseline Rust dependency inventory](docs/rust-dependency-inventory.md) for compiler and library replacement work.
