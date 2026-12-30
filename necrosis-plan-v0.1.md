# Necrosis Roadmap

Necrosis is a statically typed language for native desktop applications and websites, with built-in UI and motion. Source files use `.nc`. Version 1.0 targets stable web and native tooling. The roadmap ends with a release built without Rust. See the [language specification](necrosis-spec-v0.3.md).

## Current status

**Phase 4 is complete.** `v0.2.0-web` adds the surface compiler, a static HTML/CSS backend with WASM islands, the bundled anatomy components and motion showcase, and live preview with transfusion. Phase 5 has shipped native preview development to main. The native tag waits for its frame-time and startup targets, and the toolchain tag for the docs site and book.

Native rites can return records borrowing from their inputs. The checker tracks tuple and record fields separately, and a local record can replace a field's reference while retaining its sibling loans. Fixed arrays support mutable-reference elements. A constant index can move or replace a slot, and a runtime index can access the referent without moving the reference. Borrowed slices support shared references to integers, Booleans, and strings. Replacing a stored reference through an alias remains open.

## Global Constraints

- Performance gates (spec §9.9). The Phase 4 web release requires web island payloads below 50 KB gzipped. The Phase 5 native release requires 120 fps sustained animation on integrated GPUs, p95 input-to-pixels below 8 ms, and cold hello-window startup below 16 ms.
- Error output must follow the pathology report format (spec §7.3) — no exception, including lexer errors.
- Terminology (spec §1.3) is normative for all user-facing strings, docs, and CLI verbs (`rite`, `vessel`, `lesion`, `autopsy`, `culture`, `necrotize`, `debride`, `pathology`, `transfusion`, `surface`, `pulse`, `derived`, `ambient`, `token`, `skeleton`).
- Minimal surface area (spec §2.1): every feature must justify a new keyword. Defer: async/await, macros, async runtime.
- Fearless necrosis (spec §2.4): unused vessels are compile-time errors from Phase 1 onward — never a lint.
- Rust remains the bootstrap language during the migration. The standard library moves to `.nc` in Phase 7. No new runtime dependencies in `necrosis_syntax` or `necrosis_diags` (they must stay embeddable for the LSP and playground).
- Platform order: macOS ARM64 and Linux x64 first, WebAssembly for the web backend, then Windows x64 after self-hosting and Rust retirement.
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
| 7 | Cross-compile (§16.7) | **macOS ARM64 and Linux x64 first, WASM in Phase 4, Windows x64 after Phase 8** | The Windows port starts after the self-hosted compiler passes the Rust retirement gate and can bootstrap from audited non-Rust sources. |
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
│   ├── necrosis_codegen/       # Cranelift and LLVM backends; native runtime startup and lesions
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
| 4 · Web UI and motion | Released | `v0.2.0-web` · Ship the web backend, bundled UI library, motion, and live preview. |
| 5 · Native UI parity | Targets open | `v0.3.0-native-ui` · Run the same showcases natively and pass the GPU, input, and accessibility gates. |
| 6 · Toolchain | In progress | `v0.4.0-toolchain` · Ship the `.nc` formatter and the package and docs tools. |
| 7 · Editor tooling and 1.0 | Released | `v1.0.0-necrosis` · Editor support, standalone Wasm, MIR optimization, and the Field Notes showcase. |
| 8 · Self-hosting and Rust retirement | In progress | Rebuild the compiler in Necrosis, remove the remaining Rust dependencies, and pass a clean-room release build. |
| 9 · Windows x64 | Planned | After Phase 8, bootstrap and ship the self-hosted toolchain and native renderer on Windows x64. |


---

## Phase 0 — Bootstrap

- [x] **0.1 Lexer and parser.** Parse `.nc` files and the specification’s example corpus.
- [x] **0.2 Diagnostics.** Render source spans and pathology reports.
- [x] **0.3 CLI scaffold.** Create a project and check its syntax.

## Phase 1 — Core language

- [x] **1.1 Name resolution.** Resolve tomes, imports, and lexical bindings.
- [x] **1.2 Type inference.** Check functions and primitive operations.
- [x] **1.3 Ownership.** Track moves, immutable borrows, and supported field projections.
- [x] **1.4 Release checks.** Verify core examples, the cold check benchmark, and semantic fuzzing.

## Phase 2 — Type system

- [x] **2.1 Grafts and generics.** Check contracts, associated tissues, and bounded calls.
- [x] **2.2 Pattern matching.** Check constructor coverage, redundant arms, and missing patterns.
- [x] **2.3 Checked borrow regions.** Verify exclusive loans and method receiver borrows.
- [x] **2.4 Reactive expression checks.** Check pulse reads, writes, and effects in derived expressions.
- [x] **2.5 Release checks.** Verify the type-system demo, semantic fuzzing, and the workspace gate.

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

- [x] **4.1 Token resolution.** Dotted token paths, typed literals, named appearance variants, and exported theme tomes. The CLI bundles the default theme. `E404` reports unknown tokens and suggests a visible path within two edits. Conformance tests cover the §9.4 declarations, theme visibility, and style references.
- [x] **4.2 Surface typing + ambient.** Property tables: `std::ui` widget set declares (prop name → tissue) tables; checker resolves bare `name: value;` statements against the enclosing element's table (`E405 unknown property `colour` — did you mean `color`?`), child-type rules (widget child sets), prop arguments checked like calls. `style` attribute sugar expands to its token's properties. Ambient per spec §9.3: typed provide (`ambient scheme: Scheme = ... { ... }`) scopes an entry to a subtree; reads (`ambient(scheme).foreground`) resolve to the nearest provider, missing provider = `E406 no provider for ambient `scheme``; providers form a static tree computed per surface instance. `derived` dependency capture (reads inside interpolation too — spec §9.2). Tests: spec §9.1-9.5 examples + 40 negatives.
  - Built-in widget checks cover property and argument types, callback types, and leaf children. Custom surfaces check their declared parameters in child elements and constructor calls. `ui::show` accepts a constructed surface or a zero-argument surface constructor. The checker expands `style` references into a token's literal properties and appearance variants.
  - Ambient reads resolve to the nearest provider through nested child surfaces, including across tomes. The checker records possible provider sites and reports a missing provider or conflicting provider types across construction paths.
  - The checker records direct reads of pulses, `derived` values, and ambient providers in derived initializers, widget arguments and properties, child-surface arguments, `when` guards, and ambient initializers. Pulse paths preserve dotted fields, literal indexes, runtime indexes, and range slices. Immutable surface-local aliases of parameters preserve the original pulse path, including through alias chains. Indirect calls and aliases whose origins cannot be resolved still invalidate conservatively.
  - The CLI conformance tests check the spec's surface examples with the bundled theme and inspect pulse and inherited ambient dependencies. The semantic suite covers 40 negative cases across pulse effects, widget and surface typing, interpolation, and ambient scope.
- [x] **4.3 Reactivity lowering.** `necrosis_react`: per-surface dependency graph (pulse → regions), invalidation masks, and write coalescing (spec §9.2). A generated test compares transitive readers with an independent oracle. The shared frame interface is ready for the islands and native backends.
  - `necrosis_react` lowers typed surfaces into reusable plans. Each instance can batch pulse writes and ambient changes into an ordered region mask with one layout and paint request. Generated surface tests compare transitive invalidation with an independent oracle. Inspect compiled plans with `necrosis check --reactivity`.
  - The runtime binds inherited ambient providers from the child construction site, including through intermediate surfaces that never read the provider. It forwards invalidations in ancestor-first order and removes subscriptions and queued work when a subtree unmounts.
  - `Runtime::render_frame` applies dirty regions through a backend interface and requests one layout and paint for a frame that affects rendering. The shared interface is tested with mounted instances. Browser event wiring and the native renderer belong to Tasks 4.5 and 5.6.
- [x] **4.4 DOM/CSS emitter.** `necrosis_web` emits semantic HTML, CSS custom properties for design tokens and dark variants, and container queries for width conditions. The driver tests compare emitted HTML with a golden fixture. The static demo ships without scripts.
  - `necrosis build --web` emits a self-contained `target/web/index.html` for statically evaluable surfaces. It handles nested components, initial pulse values, interpolation, styles, dark-mode tokens, native buttons and labeled inputs, and width-based container queries. With `[web] media-query-fallback = true`, viewport rules also emit media queries for browsers that lack container-query support. Component-relative rules retain their container scope.
  - Static expressions support arrays, indexing, range slicing, scoped immutable bindings, and `match` over literals, tuples, records, and enum variants. Direct and imported rites can compute values with static expressions, immutable bindings, and a final return. The evaluator bounds recursion and reports unsupported effects at their source. Loops and general rite execution remain open.
  - Chromium conformance checks the generated widget semantics and width-query boundaries. Lighthouse requires script-free output and enforces performance ≥ 95 and accessibility and best practices at 100. The Astro site builds in CI for both root and subpath deployments.
- [x] **4.5 WASM islands.** Compile pulse-reading regions to WASM with browser bindings. Each island boots independently, receives custom events, and patches its own DOM (spec §9.8). Enforce a compressed payload below 50 KB per island after `wasm-opt -Oz`.
  - Chromium verifies that an island can start and respond while a different island's Wasm is still loading. Button callbacks can use scalar locals, branches, loops, and early returns, and can write several integer pulses atomically in source order. A surface can forward a captured callback through a typed parameter.
  - The browser updates computed text, string formatting, disabled controls, reactive branches, and supported conditional styles in place. CI checks compressed payload sizes before and after Binaryen optimization. General-purpose string computation and reactive input callbacks are outside the supported lowering subset.
- [x] **4.6 Transfusion v1.** `necrosis watch` publishes CSS over SSE without rerunning semantic checks for supported literal edits. Chromium verifies stylesheet reload latency, retained form values, pulse preservation through stable renames and reordered instances, and reset lesions after a type change.
  - Structural edits reuse matching surface plans and Wasm modules. Plans invalidate when their syntax, source spans, resolved child declaration sites, or reactive dependencies change. The watcher validates the project and assembles the preview document before the browser patches changed nodes. It keeps the last valid page after a failed build and polls incomplete HTTP requests alongside file changes.
- [x] **4.7 `necrosis preview --web`.** Serve the static page, islands, and SSE over loopback. Print the actual address and launch the default browser. Use `--no-open` to serve without launching. Chromium conformance checks browser-launch arguments, island boot, and live edits.
- [x] **4.8 UI library.** Ship typed layout, form, and overlay components in `std::ui` and the first branded components and recipes in `std::ui::anatomy`.
  - The bundled anatomy library includes the composable `Cavity`, labeled `Field`, reactive `Clamp`, and modal `Membrane`. Chromium verifies native list and dialog semantics in its accessibility tree, keyboard and pointer operation, inert modal backgrounds, and focus restoration. Dialog triggers use browser support for HTML invoker commands. A manual screen-reader pass has yet to be recorded.
- [x] **4.9 Motion.** Surface syntax covers transitions, keyframes, springs, timelines, staggering, and layout changes through the shared motion plan. The anatomy showcase passes browser checks for retained focus, interruption and retargeting, exit cleanup, and reduced motion. The visible Chromium run records callback cadence, compositor presentation rate, and synthetic input-to-presentation latency. The browser measurements provide a baseline for Phase 5.
- [x] **4.10 Gate.** Tag `v0.2.0-web` on the verified web checks for functionality, accessibility, payload size, transfusion latency, and the Lighthouse audit. Browser presentation measurements are recorded as a baseline. The sustained frame-rate, input-to-pixels, and cold hello-window targets remain binding for the Phase 5 native release. [Phase 4 verification record](docs/perf/phase4.md)

**Acceptance gates:** spec §9.1-§9.8 web-relevant examples emitted and browser-verified; island budget enforced; ≥ 200 new tests; transfusion preserves state in scripted scenarios.

**Hands off to Phase 5:** typed surface tree, invalidation and motion plans, property tables, token model, and the web-tested component contracts.

---

## Phase 5 — Native GPU Renderer and UI Library Parity

**Objective:** Ship the native GPU renderer with the same bundled component and motion contracts as the web release. Re-estimate the phase after validating native widget and motion parity.

**Exit demo:** The counter app runs native at 120 fps on an Apple Silicon Mac (integrated GPU) with frame p95 < 8 ms; `necrosis preview` shows native and browser side-by-side, both live under transfusion.

**Design-open?** Yes — renderer architecture (tile/batch model, text atlas) gets brainstorming; widget visual design of the default theme uses design-taste-frontend + high-end-visual-design as taste guides (Necrosis brand: clinical, Grid Rot palette).

**Parallelizable:** skeleton/layout (5.2) vs renderer core (5.3) meet at a `LayoutTree` interface fixed in 5.1 — parallel agents allowed after that interface is committed.

### Tasks

- [x] **5.1 Interfaces first.** The `necrosis_layout` crate provides a stable-ID `LayoutTree` with resolved styles and parent-local measurements, and viewport-space `Paint` commands for quads, glyph runs, and nested clips. Rust doc tests exercise both interfaces.
- [x] **5.2 Skeleton.** `necrosis_layout` maps Row, Column, Grid, Scroll, Overlay, and Spacer to vendored Taffy. The retained tree keeps caches for unaffected nodes and invalidates ancestor measurements when inputs change. Resolved `when` rules follow parent content widths. The tests cover 40 geometry cases, breakpoint boundaries and cycles, and incremental measurement. Native widget integration follows in 5.5–5.6.
- [x] **5.3 Renderer core.** `necrosis_ui_gpu`: wgpu device/surface lifecycle, tile-based retained renderer with damage tracking (spec §9.8), rounded-rect + blur + gradient shaders, clip stacks, DPI changes. Frame loop driven by winit; render-on-damage, not render-on-clock. Headless render tests compare GPU readback against PNG references with a three-level tolerance per color channel. Linux CI uses Mesa Vulkan.
  - The offscreen wgpu renderer draws rounded quads and nested clips at the supplied DPI scale. It retains the color target, skips clean frames, and repaints damaged tiles when quads change. Pixel readback tests cover clipping, resize, and retained tiles. Two-stop linear gradients interpolate in premultiplied linear light and participate in tile damage tracking. Rounded quads can use a soft edge, with tile damage extending to the full halo. The winit example presents the retained target, reuses it on clean redraws, and handles resize and DPI events. The window smoke test runs with an X11 virtual display in Linux CI. Full-frame PNG references cover nested clips, retained tiles after movement, a gradient at 2× DPI, and the halo after moving a blurred quad.
- [x] **5.4 Text.** cosmic-text integration: fontdb, shaping, bidi, glyph atlas (rasterize on demand, LRU), `type.*` token styles → font/size/leading. Goldens: shaping snapshots per script (Latin, CJK, RTL, emoji).
  - Native text shaping loads host or supplied fonts and produces positioned glyph runs and line measurements. Tests use a bundled font subset for Latin wrapping and Hebrew bidirectional positioning. Glyphs rasterize on demand at the device scale. The CPU cache retains up to 4 MiB of bitmap data and 4,096 entries, evicting the least recently used entries first. The offscreen and window renderers cache grayscale masks and color glyphs in separate GPU atlases across repaints. Each atlas grows on demand up to 4096 × 4096 pixels. When it repacks, it reserves space for the current scene and retains recently used entries where they fit. Glyphs follow paint order, nested clips, and tile damage. GPU readback covers COLR v0 layers and embedded PNG glyphs with run opacity. Native shaping consumes checked typography tokens from style shorthand, applying the family, logical size, face weight, and leading with per-field appearance overrides. Bundled fonts make the shaping snapshots independent of installed fonts. The snapshots cover Latin word wrapping, Japanese fallback and wrapping, Hebrew with embedded digits, and color emoji with a ZWJ sequence.
- [x] **5.5 Widgets.** Text, Button, Row, Column, Grid, Scroll, Overlay, Input (single-line; IME deferred per open question §16.8), focus model, hit testing, keyboard. State lives in pulses; widgets are surfaces. Tests: interaction simulations (synthetic events → state + paint assertions).
  - The native widget tree lays out and paints Text, Button, Input, Row, Column, Grid, Scroll, and Overlay. It handles clipped hit testing, pointer and keyboard activation, focus traversal, scroll clamping, and grapheme-aware single-line editing. A checked surface can lower these built-ins, layout tokens, and typography shorthand into that tree. The native counter executes checked button and input callbacks and keeps controlled values in mounted pulse cells. Native child surfaces accept forwarded pulse paths, scalar literals, and callbacks. Multiple instances can share the same pulse or bind to separate state. Callbacks support pulse assignments, conditionals, and early void returns. Single-line inputs place the visual caret using shaped glyph advances for bidirectional text. Native widgets render bundled colors, typography, radii, and input placeholders. IME remains deferred.
- [x] **5.6 Reactivity wiring.** Consume `necrosis_react` invalidation masks: pulse write → dirty regions → coalesced relayout/repaint within the frame budget. Bench: 10k-pulse storm frame < 8 ms p95 (criterion, recorded per commit).
  - The native mount consumes the shared runtime's dirty-region masks, refreshes affected widget bindings, and coalesces queued writes into one layout and paint list. The pulse burst example writes 10,000 distinct cells per frame with 64 visible readers. On an Apple M5 Pro over 50 release samples, p95 was 1.873 ms through CPU paint-list construction and 6.119 ms including offscreen GPU drawing and synchronous readback. Reference-hardware presentation remains part of 5.11.
  - Reusing short text layouts and skipping paint construction during measurement lowered typical CPU time for the pulse burst by about 12% in three paired runs. The p95 varied across runs. [Phase 5 performance record](docs/perf/phase5.md)
  - Omitting routes for unread paths and indexing tissue fields reduced median mount time for the pulse burst from 316.720 to 2.805 ms in five paired runs. This measures mounting after source checking and lowering, before window creation.
  - Indexing routed paths and widget source regions reduced median mount time from 332.291 to 13.116 ms for a surface with 10,000 pulse paths and 10,000 readers. Median process peak memory footprint rose from 62.3 to 63.8 MiB. [Phase 5 performance record](docs/perf/phase5.md)
- [x] **5.7 Accessibility.** Role tree → platform APIs (NSAccessibility first, AT-SPI next phase); `label:` enforcement wired to autopsy; VoiceOver smoke test checklist in `docs/a11y.md`.
  - Native preview exposes the visible widget tree, focus, and input values to macOS through NSAccessibility. Assistive button activation uses the same pulse transactions as pointer and keyboard input, and disabled controls reject activation. The VoiceOver checklist is in [docs/a11y.md](docs/a11y.md).
- [x] **5.8 Design lints.** `necrosis_lint`: contrast (WCAG relative luminance; token pairs checked at definition per spec §9.7 — `W801 contrast 3.9:1 < 4.5:1 for token.ink on token.paper`), labels, off-token raw values, hit-target size. `autopsy --strict` promotes to errors. Tests: each lint has positive/negative goldens with exact message snapshots.
  - `necrosis autopsy` (alias `lint`) reports missing or blank literal labels for built-in Input, Button, and Dialog. It also checks literal token-pair contrast, suggests matching tokens for raw values, and flags explicitly undersized hit targets. Strict mode promotes findings to errors. Goldens cover exact wording and passing cases.
- [x] **5.9 `necrosis preview` (native + web).** Both live under transfusion (spec §9.11).
  - The optional `native-preview` driver feature opens a checked surface in a winit window. Native preview checks source edits on a background worker, retains the last good frame through errors, and preserves compatible pulse values by path and type. `preview --native --web` also serves the browser view from the same project and stops the loopback server when the native window closes. The two views maintain independent state. The combined smoke test verifies web reload notifications and native replacement after an invalid source edit.
- [x] **5.10 Native motion parity.** Run the web showcase's surfaces on native. Verify the same component states, interrupted springs, staggered sequences, layout transitions, and reduced-motion behavior.
  - Native and web preview run the same Showcase source. Native tests verify pulse-driven spring reversal, delayed reveals, layout interpolation, and reduced-motion sampling. The macOS preview reads the system preference at launch.
- [ ] **5.11 Gate.** Before tagging `v0.3.0-native-ui`, meet the frame-time and startup targets on an available Apple Silicon Mac and pass a manual VoiceOver check. Record the measurements in `docs/perf/phase5.md`.
  - The M5 Pro run recorded 119.958 submissions/s and 8.623 ms p95 through submission. Submitting the first frame on resume lowered median hello-window startup from 160.321 to 110.207 ms in an interleaved comparison. The 8 ms and 16 ms budgets remain unmet. A manual VoiceOver pass remains open. [Phase 5 performance record](docs/perf/phase5.md)
  - Combining the retained paint and presentation submissions kept cadence near 120 submissions/s on the M5 Pro. Across three runs, frame p95 was 8.565–8.648 ms.
  - The test-count gate is met. Phase 5 added 250 tests. The final 28 cover widget accessibility and assistive callbacks on checked native surfaces.
  - The automated macOS accessibility smoke test passed on the M5 Pro. It checks roles, names, focus, keyboard edits, and assistive button actions across live reload. [Accessibility checklist](docs/a11y.md)
  - Overlapping host font discovery with window and GPU setup reduced median checked-preview startup from 148.519 to 124.071 ms in 12 paired M5 Pro launches. The hello-window startup gate remains open. [Phase 5 performance record](docs/perf/phase5.md)
  - The benchmark runner can save individual launch times and exit unsuccessfully when a hello-window sample reaches 16 ms. The latest M5 Pro run recorded zero of ten launches under the target. [Phase 5 performance record](docs/perf/phase5.md)

**Acceptance gates:** 120 fps + < 8 ms p95 + < 16 ms cold start on target hardware (M-series iGPU); ≥ 250 new tests; headless goldens green in CI; a11y smoke pass.

**Hands off to Phase 6:** native backend, skeleton, widget set, lint framework.

---

## Phase 6 — Polish: Toolchain and Gates

**Objective:** Implement the toolchain commands from spec §10 and enforce the performance release gates in CI.

**Exit demo:** `necrosis new site && necrosis build --web && necrosis preview` produces a themed site; `necrosis doc` renders pathology pages; `necrosis fmt` idempotent on the entire corpus; all gates pass on macOS ARM64 and Linux x64.

**Design-open?** Yes — docs site look: use design-taste-frontend/industrial-brutalist-ui (clinical- terminal aesthetic fits the brand) when building it; marketing copy passes stop-slop review.

**Parallelizable:** fmt/doc/pkg/testf are four disjoint crates — dispatching-parallel-agents ideal here.

### Tasks

- [x] **6.1 necrotize (fmt).** `necrosis_fmt`: spec-styled canonical formatting (4-space, trailing commas like spec examples, surface bodies prop-then-children). Idempotency property test over corpus + fuzz inputs; diff-noise check on std.
- [x] **6.2 pathology (doc).** `necrosis doc`: `///` comments → HTML pages, surfaces/tokens rendered with live previews (web backend of the surface itself — docs show the real component). Test: build docs for std, assert key symbols present.
- [x] **6.3 debride (pkg).** `necrosis_pkg`: Necrosis.toml parse/validate, git-based deps (Resolution Log #3), `Necrosis.lock`, content-addressed cache, `add/remove/update`, semver compat check. Tests: against local git fixtures (no network in CI).
- [x] **6.4 culture hardening.** The CLI lists module-qualified culture names and supports substring and exact filters, isolated fixture copies, library-only selection, per-culture timings, and JUnit XML reports.
- [ ] **6.5 Gates in CI.** Hosted CI fails when compiled programs exceed their speed and size limits against C, and a failure blocks release tags. The native UI's frame time and startup are measured on an available Mac and gate only the native release (5.11).
  - Hosted CI builds the benchmark programs in every language and compares what they print. It does not enforce the limits yet.
  - A [camera capture guide](docs/perf/input-to-pixels.md) and CSV analyzer calculate physical input-to-pixels p95 and a frame-quantization upper bound from observed input and display frames. Use it when a high-speed camera is available; no release requires it. The tag workflow requires hosted CI, both signed packages, and confirmation of manual review for the candidate SHA.
- [x] **6.6 Docs site + book.** Pathology site: language tour, UI guide, std reference.
  - The book has 27 chapters: 16 on the language, 8 on user interfaces, and 3 for reference. Their text compiles from Necrosis surfaces. The site build runs or compiles the samples, compares each result with a stored expectation, and checks every link inside the site.
  - The generated standard-library reference leaves out methods and widgets. The library chapter covers them.
- [ ] **6.7 Gate.** tag `v0.4.0-toolchain`; full review loop; `necrosis-dev` skill refresh.
- [ ] **6.8 Whole site in Necrosis.** Build the rest of the website with the web backend. Astro still supplies the homepage, contents, specification and roadmap pages, the navigation, and the frames around code samples.

The Phase 6 workspace suite reached 1,507 passing tests, up from 1,301 at the Phase 5 baseline. The native compiler conformance suite runs 133 programs under both debug and release profiles. Each run checks the executable’s output. Additional profile tests exercise overflow, zero divisors, named binaries, and linking C sources.

**Acceptance gates:** every spec §10 command implemented and documented, ≥ 150 new tests, macOS ARM64 and Linux x64 CI pass.

---

## Phase 7 — Editor Services, Optimization, Dogfood

**Objective:** LSP, LLVM pass, cross-compilation, core WASM, and the proof: build a real product in Necrosis.

**Exit demo:** The Necrosis website, docs, and a showcase app (e.g., a clinical note-taking tool fitting the brand) are built *in* Necrosis, dogfooding surfaces, tokens, transfusion, debride. VS Code + editor support via LSP: completions for property tables and tokens (compiler-known!), inline contrast linting.

**Design-open?** Yes — LSP feature set and dogfood app choice each get brainstorming; the dogfood app UI uses impeccable/design-taste-frontend for quality and redesign-existing-projects if re-skinning an existing layout.

### Tasks

- [x] **7.1 LSP.** `necrosis_lsp` on the query system: diagnostics, hover (types + token values), completions (props from tables, tokens from scope, graft methods), go-to-def/references, rename (surfaces, tokens, vessels), code actions (`prefix with _`, add missing field, apply contrast fix). Property tables make completions exact — this is a headline feature; market it.
  - `necrosis lsp` now serves live diagnostics, document outlines, and formatting over standard I/O. It checks unsaved buffers together with saved sibling tomes and the bundled standard library. Edits refresh dependent diagnostics in the native, web, and test targets. The editor checks locked Git dependencies from the local cache, including development dependencies for tests. Go-to-definition follows resolved names across open buffers, project tomes, and cached packages. Hover shows inferred binding types, signatures, documentation comments, and declared design token values. Find References follows bindings through imports and unsaved buffers within the active target. Rename validates edits to surfaces, design tokens, and vessels across native, web, and test targets.
  - Completion covers built-in widget properties, visible design tokens, and applicable graft methods. Code actions handle unused vessels, missing record fields with literal defaults, and contrast warnings that can be fixed by editing a color literal.
- [x] **7.2 LLVM pass (optional backend).** `--backend llvm` for release builds; A/B benches vs Cranelift recorded; keep Cranelift default for dev (transfusion speed).
  - Release builds can select the LLVM backend via Clang. Both backends share MIR lowering rules and the native runtime. The release output suite runs against LLVM on macOS ARM64 and Linux x64. [Backend measurements](docs/perf/phase7.md) record build time, runtime and binary size.
- [x] **7.3 Cross-compilation.** Target triples per Resolution Log #7; cibuildwheel-style release automation; signed artifacts.
  - Native builds accept the macOS ARM64 and Linux x64 triples. Both backends can emit objects for either destination, and cross-linking takes a target C compiler driver. Target-specific caches and output directories keep builds separate. The packaging workflow builds, smoke-tests, and signs a toolchain archive for each target. Hosted macOS and Linux jobs verified both signed archives. Release qualification requires the two packages before tagging.
- [x] **7.4 Core WASM target.** Non-UI necrosis to WASM for tooling/filters; shared with islands runtime.
  - Standalone filters accept scalar and UTF-8 input, slice at checked byte boundaries, and use arena-backed integer vectors. The binary encoder is shared with browser islands. The supported standalone ABI is documented in [Usage](docs/usage.md#standalone-webassembly).
- [x] **7.5 Graft devirtualization + MIR opts.** Inlining, const-fold, DCE (spec §12.2); bench suite regression-tracked.
  - Graft specialization resolves concrete witnesses before MIR emission. The native release and standalone Wasm pipelines inline short scalar rites, fold wrapping arithmetic, and remove unreachable blocks and unused pure values. Tests inspect the optimized graph and preserve divide-by-zero traps. [Backend measurements](docs/perf/phase7.md)
- [x] **7.6 Dogfood app + site.** Built in-repo under `showcase/`. Measure it on available hardware and use the results to drive the 1.0 work. Marketing copy: stop-slop pass.
  - Field Notes ships a Necrosis project site, reactive web app, and generated reference. Chromium tests the packaged app after `debride` resolves and caches a tagged component. The app stays below the whole-page 50 KB gzip budget. [Showcase](showcase/README.md)
- [x] **7.7 1.0 gate.** Spec conformance audit (every spec example runs); docs complete; semver stability pledge for surface/token/std APIs; tag `v1.0.0-necrosis`.
  - CI passed all 14 complete specification programs. GitHub verified the signed macOS ARM64 and Linux x64 packages and tagged candidate `7d2a6d4`. [Release record](docs/release-1.0.md)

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
| **Agent support** | Make Necrosis easy for coding agents, as soon as the compiler builds programs without a C compiler. The section on agent support lists the work. | A fresh agent with only `necrosis.md` installs the toolchain and completes a fixed set of tasks. |
| **No C** | Remove the C that is left, in this order: the runtime of our own backend, the C linker on Linux, the backends that need a C compiler, and the generated C that starts a new machine. Calling C from Necrosis stays, and so does the system's library. | A clean computer without a C compiler builds the toolchain, passes its tests, and builds and runs programs on macOS and Linux. |
| **Compiler memory budget** | **Build a RAM-efficient self-hosted toolchain.** Bound parallel work and caches, release pass-local memory promptly, and provide a low-memory build mode. | Compare peak combined RSS of the driver, compiler, linker, and children against pinned Cargo and rustc on paired workloads with matching outputs, optimization, debug settings, and worker counts. The self-hosted toolchain must use less peak RAM on every reference clean and incremental build, with a target of half the Rust baseline on the largest reference build. Record elapsed time and the margin below Rust, and prove the full reference build completes under a published low-memory cap without swap. Set explicit per-workload budgets from the measured Rust baseline before retiring Rust. |
| **Rust retirement** | **Retire Rust.** Remove the Rust bootstrap from the active tree and ship the first release with no Rust requirement or Rust-built components. | Build from audited non-Rust bootstrap sources on clean runners, without opaque seed binaries or cached Rust artifacts. Verify the compiler, CLI, standard library, runtime, native UI and web builds, editor tooling, and release pipeline. The source and binary dependency manifests account for all shipped components. |

The [bootstrap project](bootstrap/README.md) checks MIR structure in Necrosis
using a reusable input buffer. `necrosis mir` emits the handoff format.
Differential tests check generated MIR, including the reader's own output,
against the Rust verifier. The reader checks exact MIR tissue types and
temporary definitions with a reusable rite-local slot table. A compact
signature index resolves direct calls across rites. Rite-local dominance
checks verify reachability and temporary availability. The reader checks
reference and owner slot types, C declaration shape, and local initialization
across control-flow paths, including uses of moved or dropped temporary
owners. It validates intrinsic and owned-operation signatures and tracks
frame borrows through local slots and direct calls to reference returns.
It verifies allocation origins before writing references into record fields
and follows those writes to projections and returns, including through
record arguments and results. The native prototype lowers every verified
instruction and intrinsic to C11 and embeds the native runtime. The MIR
handoff preserves C export metadata and the emitter generates both import
and export wrappers. The
[C-only bootstrap build](bootstrap/README.md#build-the-compiler-with-only-a-c-compiler)
starts from checked-in generated C of this reader and of the compiler in
Necrosis. It translates the current source of both until a compiler writes
exactly the C that it was built from, from a clean source archive. Rust retirement still requires the release dependency audit,
full front-end and toolchain parity, and qualification under the
[memory and throughput gates](docs/compiler-scaling.md).

The retirement gate covers Necrosis’s active sources, build and test infrastructure, and shipped artifacts, including transitive libraries. It allows a documented non-Rust toolchain and platform SDKs. Historical Rust releases remain in the Git history.

The [compiler in Necrosis](compiler/README.md) has its lexer, its parser, name
resolution, type checking, the check of moves and borrows, and lowering to MIR for projects without surfaces or design tokens.
`scripts/compiler-parity.py` checks in CI that its tokens, syntax trees, symbols,
types, borrows, MIR and lesions match the Rust compiler's over source files, native goldens,
documentation examples, whole projects, and malformed and damaged programs.
It compiles itself through the C backend, without Rust.

Its own native backend replaces the C step. It writes object files for macOS on ARM64 and
Linux on x64, and the compiler rebuilds itself through it with identical object files.
`scripts/native-backend.py` compares its programs with the Rust compiler's. It keeps
values in registers. The runtime of its programs is in Necrosis, in `runtime/`. On macOS our
own linker makes the programs, and on Linux `cc` still links them. The generated C stays
as the seed for a new machine until the *No C* milestone.
Surfaces and design tokens follow.

The first replacement candidates are the native backend in Necrosis, a direct WebAssembly emitter, Necrosis implementations of layout and incremental queries, and non-Rust graphics and text libraries behind platform interfaces. Verify each candidate against the existing compatibility, accessibility, and performance checks on available hardware before making it the default. The clean-room bootstrap target is a small, audited C seed compiler that can build the first Necrosis compiler from source. Test the seed on every supported build host before removing the Rust bootstrap. The *No C* milestone then replaces this seed.

### Agent support

Starts when our own backend, runtime and linker replace the C compiler on macOS and Linux, so that the installation steps are short and stay the same. People use the same commands and messages.

- [ ] **`necrosis.md`.** One file for agents, in the repository and at a fixed address on the website: install and check the toolchain, start a project, the build, test and format loop, the syntax that differs from other languages, common mistakes with their corrections, and what does not build yet. The site build runs its commands and samples, as it does for the book.
- [ ] **Install without questions.** One command per platform that asks nothing, checks what it downloads, and can run twice. It needs the release downloads of Phase 6.
- [ ] **Reports for programs.** `--json` for `check`, `build`, `run`, `test` and `autopsy`: code, file, position, message, and a correction where one is known. Fixed exit statuses, documented. Today only `test --junit` writes a report for programs.
- [ ] **`necrosis explain E904`.** The cause of a lesion, a small program that has it, and the corrected program, without a network.
- [ ] **Documentation as text.** Each book chapter and the standard-library reference as Markdown, an index at `llms.txt`, and the same text from the command line for the installed version.
- [ ] **New projects are ready.** `necrosis new` writes a short `AGENTS.md` that names the commands and points to the installed documentation.
- [ ] **Measure it.** A fixed set of tasks, given to a fresh agent that has only `necrosis.md`: record how many it completes, and its attempts and tokens per task. Repeat it for each release, and correct the language, messages or text where agents fail.

## Phase 9 — Windows x64

Start after Phase 8 ships the self-hosted Necrosis compiler, retires Rust, and verifies a clean bootstrap from audited non-Rust sources.

- [ ] **9.1 Bootstrap and toolchain.** Build from source on a clean Windows x64 runner and pass the compiler, CLI, standard library, and native execution suites.
- [ ] **9.2 Native UI and release.** Verify the renderer, accessibility, input, and performance gates. Normalize platform-sensitive golden tests and include Windows artifacts in the release pipeline.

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

1. Extend WASM islands to computed regions and general callbacks, then finish the incremental transfusion and latency gates.
2. Use the [baseline Rust dependency inventory](docs/rust-dependency-inventory.md) for compiler and library replacement work.
