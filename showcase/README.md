# Field Notes

Field Notes keeps a session tally of clear and flagged observations. Open the
generated app, enter a session name, and record observations with the two
buttons. Reset clears all three tallies. The session lives in the page and
is discarded on a fresh load.

```sh
cargo build --locked -p necrosis_driver
target/debug/necrosis build --web showcase
target/debug/necrosis doc showcase
target/debug/necrosis watch --web showcase
```

The Astro build publishes the Necrosis project site at `showcase/index.html`,
the app at `showcase/app.html`, and the Pathology reference at
`showcase/reference/index.html`. The landing page and app are both generated
from the tomes in `src/`.

```sh
cargo run --locked -p necrosis_driver --features native-preview -- \
  preview --native --surface FieldNotes showcase
```

Add `--no-open` for a headless native mount check. The Chromium conformance
script publishes the same Field Notes component to a temporary tagged Git
repo, installs it with `debride`, verifies the pinned revision, and exercises
the rebuilt app after the package source goes offline.

On the local Apple Silicon host, the app weighed 6,907 bytes gzipped. The
median of five warm web builds was 9.5 ms. The timings measure compiler
invocation and page generation. Reference hardware qualification remains
scheduled for Phase 10.
