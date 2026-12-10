# Phase 4 verification

Local verification used Rust 1.75, Node 24, Chromium, and Binaryen on an Apple M5 Pro with a built-in 120 Hz display. The comparison point for the Rust test count is `v0.1.0-first-pulse`.

| Check | Result |
| --- | --- |
| `./scripts/ci.sh` | Formatting, Clippy, and all 1,051 Rust tests passed. The Phase 3 tag registers 849 Rust tests, a difference of 202. That increase includes 96 generated graph and write-set cases that now report independently in CI. |
| `WASM_OPT=wasm-opt node scripts/web-conformance.mjs` | Verified static output, independent island startup, custom press events, callback and text lowering, conditional widgets, keyboard and dialog behavior, and reloads. The checked island payloads stayed below 50 KB gzipped before and after `wasm-opt -Oz`. |
| `node scripts/web-motion.mjs` | Verified normal and reduced motion, spring retargeting, stagger, layout changes, focus, and exit cleanup. The complete showcase document compressed to 6,926 bytes. |
| `node scripts/web-motion.mjs --display` | Across two runs, visible Chromium averaged 119.9–120.0 animation callbacks/s. The compositor traces reported 90.8–100.4 presentations/s and p95 synthetic button release to presentation of 31.8–36.0 ms, with 25 inputs per run. |
| `node scripts/web-audit.mjs` | The compiled static, anatomy, and motion demos each scored 100 for performance, accessibility, and best practices. The static demo was script-free. |
| Website build | Astro builds passed for both root and `/necrosis/` deployment paths. |

The watch test applies eight stylesheet edits and measures from the source write through observation of the CSS change in Chromium. It keeps an idle HTTP connection open during the first edit. The slowest edit took 23.5 ms against the 100 ms target. It checks that a rename keeps the main element and pulse state, and that inserting a sibling keeps focus and text in an existing input. Other scenarios cover repeated component identities, invalid edits, and pulse type changes.

Across structural edits the compiler reuses surface plans whose syntax, source spans, resolved child sites, and reactive dependencies match. The watcher still validates the whole project and assembles fresh HTML. Matching Wasm modules and compatible unchanged DOM nodes are reused.

Chromium tests inspect its accessibility tree and drive real keyboard and pointer input. Manual screen-reader verification remains open.

## Browser hardware measurements and Phase 5 gates

- Chromium's presentation sample fell below 120 fps and its synthetic input-to-presentation p95 exceeded 8 ms. The trace covers synthetic inputs through Chromium's compositor. Physical input and panel latency remain unmeasured.
- A cold hello-window measurement below 16 ms requires the native window backend.

In a diagnostic comparison on the same display, 25 button releases in the showcase reached Chromium's render-scheduled marker in 0.21 ms at p95 and presentation in 29.04 ms. A plain HTML button that only changes its background color reached presentation in 21.81 ms at p95 across 25 releases. The control exceeded the 8 ms target without a Necrosis runtime. Most of the measured showcase delay accrued after Chromium scheduled rendering.

The approved `v0.2.0-web` release uses the verified web checks above. The native UI release still requires 120 fps sustained animation, p95 input-to-pixels below 8 ms, and cold hello-window startup below 16 ms.
