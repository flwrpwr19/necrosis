# Necrosis 1.0 readiness

The specification conformance suite executes every complete `.nc` program
printed in the current specification. Console and C examples check their
output, the file example checks the resulting bytes, and surface examples
check generated HTML. Chromium separately verifies the Field Notes app,
its packaged component, browser islands, and transfusion.

The spec also contains short syntax and design examples. Running the
complete programs does not establish support for every feature described
by those fragments. The audit reproduced a concrete native gap in §3 and
§5.2. The type checker accepts a record with `float` fields, but native MIR
returns E904 when a program constructs it. The runnable ownership example
uses integer fields to demonstrate copying and reads both bindings. Native mounting
now resolves surface-local `derived` declarations, and the Field Notes
app uses one to compute its clear count from the two source pulses.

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

- [x] Run the 13 complete specification programs as printed.
- [x] Document the 1.0 compatibility policy and the current standalone ABI.
- [ ] Close the native `float` gap and repeat the audit against the final
  public language and standard-library coverage.
