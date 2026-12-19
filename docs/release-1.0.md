# Necrosis 1.0 release record

The specification conformance suite executes every complete `.nc` program
printed in the current specification. Console and C examples check their
output, the file example checks the resulting bytes, and surface examples
check generated HTML. Chromium separately verifies the Field Notes app,
its packaged component, browser islands, and transfusion.

The native audit covers IEEE 754 float arithmetic and comparisons, Unicode
characters, records, vectors, and `Option` and `Result` payloads. The
specification uses float fields in its runnable copy example and tests
float result propagation as a complete program. Native regression tests
exercise both Cranelift and LLVM. The standalone Wasm ABI has its own
documented type and operation limits.

## Compatibility policy at 1.0

The `v1.0.0-necrosis` tag starts the stability commitment for public surfaces,
design tokens, and the bundled standard library. Existing documented
surface and widget calls, token names and types, and exported standard
library signatures and semantics remain source-compatible within 1.x.
Minor releases can add compatible APIs or deprecate existing ones. Removing
an API or changing a documented contract incompatibly requires a major
version.

## Tag qualification

The tag workflow runs hosted CI and verifies both signed native toolchain
archives for the reviewed SHA. Its 1.0 candidate rejects open audit items.
MacBook Air performance and manual reference-hardware checks remain
scheduled for Phase 10.

- [x] Run the 14 complete specification programs as printed.
- [x] Document the 1.0 compatibility policy and the current standalone ABI.
- [x] Resolve the native float conformance gap and rerun the specification
  and standard-library suites.

The [qualification run](https://github.com/flwrpwr19/necrosis/actions/runs/50476352253)
verified both signed archives and created `v1.0.0-necrosis` at
`7d2a6d41149fe4dea56438f11b8c9aed0ce57d64`.
