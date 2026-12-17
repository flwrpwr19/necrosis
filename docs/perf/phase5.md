# Phase 5 native performance

Release builds used Rust 1.75.0 on a MacBook Pro (Mac17,9), with an Apple M5
Pro, a 16-core integrated GPU, 24 GB of memory, and macOS 27.2.1 (26B131).
The benchmark window was on the built-in display, which winit reported at
120 Hz. The Phase 5 reference MacBook Air still needs a run.

| Workload | Samples | Observed |
| --- | ---: | --- |
| Checked counter, FIFO window | 240 after 30 warmup | 119.958 submissions/s, 8.751 ms p95 between submissions |
| Counter update through FIFO submission | 240 after 30 warmup | 8.623 ms p95 |
| 10,000 distinct pulse writes and 64 readers, through CPU paint list | 50 after 5 warmup | 1.762 ms p50, 1.873 ms p95 |
| Same pulse storm through offscreen GPU drawing and synchronous readback | 50 after 5 warmup | 3.617 ms p50, 6.119 ms p95 |
| Hello window launch to first frame submission | 10 fresh processes | 162.019 ms min, 167.780 ms p50, 460.152 ms p95 |
| Checked counter preview launch to first frame submission | 10 fresh processes | 186.960 ms min, 195.391 ms p50, 605.295 ms p95 |

## Startup follow-up

Submitting the first frame on winit's resume event avoids waiting for the
first queued redraw. In a comparison on the same Mac, 16 fresh processes
per path and workload alternated between the previous binary and the
resume-event binary. The checked preview used default pulse seeds in
both builds.

| Workload | Previous min / p50 / p95 | Resume event min / p50 / p95 |
| --- | --- | --- |
| Hello window to first submission | 120.633 / 160.321 / 1196.082 ms | 101.897 / 110.207 / 548.651 ms |
| Checked preview to first submission | 188.680 / 209.172 / 791.099 ms | 146.862 / 159.209 / 562.712 ms |

A separate five-launch timing trace found 83–115 ms through event-loop
and window creation and another 3–7 ms for GPU setup. Startup remains above
the 16 ms gate even in the fastest launch.

## Retained presentation follow-up

The window renderer now submits retained painting and presentation together,
and reuses the presentation binding until the retained texture changes size.
Three alternating runs per build used 240 measured counter frames per run.
The previous build recorded 119.964–119.968 submissions/s and 8.572–8.711 ms
frame p95. The new build recorded 119.963–119.994 submissions/s and
8.565–8.648 ms frame p95. Both ran near the 120 Hz display cadence. These
runs show no clear reduction in frame p95 and do not measure physical
input-to-pixels latency.

## Text layout follow-up

Each text system now retains up to 128 short shaping layouts. Widget
measurement reads the layout without building paint commands, and paint
reuses the layout with the current position and color.

Three paired runs of the 10,000-pulse workload on the M5 Pro used 50
samples per build and run. The figures below are ranges across runs.

| Measurement | Previous build | Cached layout and measurement-only path |
| --- | --- | --- |
| CPU p50 | 1.647–1.668 ms | 1.437–1.516 ms |
| CPU p95 | 1.710–1.743 ms | 1.520–2.255 ms |
| GPU draw and synchronous readback p50, including CPU work | 3.357–3.450 ms | 3.121–3.307 ms |
| Same workload p95 | 3.531–4.724 ms | 4.359–4.511 ms |

The typical frame cost fell. The p95 ranges do not establish a consistent
tail-latency improvement.

## Large surface mount follow-up

The runtime now stores direct routes only for paths a mounted plan reads.
Native seed validation also indexes tissue fields for the duration of a
mount. In five paired release runs on the M5 Pro, the 10,000-pulse surface
with 64 visible readers mounted in a median of **2.805 ms**, down from
**316.720 ms**. Timing starts after checking and lowering the source and
ends before text-system setup or window creation.

Across the five runs, median CPU frame p50 fell from 1.386 to 1.034 ms and
median CPU frame p95 fell from 1.459 to 1.277 ms. This workload measures
sparse readers. Surfaces that read every pulse retain their routes.

## Dense surface mount follow-up

The runtime indexes concrete paths for binding and rebinding. The index
shares each path with its pulse's write route. Native mounting also builds
a temporary index of element and condition regions instead of scanning
the entire dependency plan for each node.

Five paired M5 Pro release runs mounted a checked surface with 10,000
pulse paths and 10,000 text readers. Median mount time fell from
**332.291 ms to 13.116 ms**. The new times ranged from 12.076 to 31.086 ms.
Median process peak memory footprint rose from 62.3 to 63.8 MiB.
Timing covers mounting after source checking and lowering, before the
first layout or window creation. Memory covers the entire process.

Run `target/release/examples/pulse_storm --dense-mount` after building the
example to reproduce the workload.

## Measurement notes

The cadence benchmark mutates the counter on each redraw and requires the
retained renderer to repaint. Frame work includes the pulse update, layout,
paint, surface acquisition, and submission. The FIFO path can spend part of
that time waiting on the display. The output measures submission times.
Input-to-pixels latency and scanout cadence need a separate measurement.
A repeat run during development averaged 79.968 submissions/s while
its p95 interval was 8.681 ms. Sustained cadence was variable.

Each startup sample launches a new process without clearing OS caches. The
hello window opens a winit window, creates the Metal device and surface,
and draws a gradient. The preview also checks the Necrosis source, mounts
the counter, and loads fonts. Timing stops when the process reports its
first successful submission.

The pulse storm met the 8 ms budget on this machine. The counter ran at
approximately the display refresh rate in the recorded run, with measured
frame p95 above 8 ms. Even the fastest hello-window startup exceeded the
16 ms gate.
The reference hardware, physical input-to-pixels measurement, and cold
startup gate remain open for the native release.

The workspace registers 1,301 Rust tests with
`cargo test --locked --workspace -- --list`. That is 250 above the 1,051
recorded for [Phase 4](phase4.md), meeting the Phase 5 test-count gate.
The final batch added 14 widget accessibility tests and 14 checked native
surface tests for accessible names, focus, and controlled callbacks.

## Release verification follow-up

The [automated macOS accessibility smoke test](../a11y.md) passed with the
debug and release native preview. The manual VoiceOver check remains open.

A fresh M5 Pro release run measured 119.483 counter submissions/s over
240 frames after 30 warmup frames on the built-in 120 Hz display. The p95
was 8.622 ms between submissions and 8.587 ms for counter update through
submission. The pulse storm measured 1.551 ms CPU p95 and 4.178 ms p95
through offscreen GPU draw and readback over 50 frames each.

Over 10 fresh processes per workload, hello-window startup measured
111.787 ms minimum, 118.479 ms median, and 219.335 ms p95. The checked
preview measured 156.647 ms minimum, 158.791 ms median, and 3,345.955 ms p95.
These are times through first submission. The 16 ms cold-start gate is
still open, as are physical input-to-pixels and the reference MacBook Air run.

## Overlapping font discovery

A five-launch trace found 33–53 ms of host font discovery in four launches
and 164 ms in one outlier. The CLI now starts font discovery on a worker
while the window thread creates the event loop, window, and GPU renderer.
The preview joins the worker before laying out its first frame.

On the same M5 Pro, 12 paired release launches alternated between sequential
and overlapping discovery after one warmup launch per binary. Both used
the checked counter with the same seeds. The OS cache was left intact.

| To first submission | Sequential | Overlapping |
| --- | ---: | ---: |
| Minimum | 141.274 ms | 116.196 ms |
| Median | 148.519 ms | 124.071 ms |
| p95 | 164.450 ms | 141.445 ms |

The median fell by 16.5%. This change benefits checked preview startup.
The gradient-only hello window does not discover host fonts.

## Hello-window startup breakdown

Run `target/release/examples/window --trace-startup` to time the release
example from entry into Rust main through its first successful submission.
The process-launch benchmark above also includes time before main.

In ten fresh M5 Pro processes, event-loop creation took 45.9–77.1 ms,
window creation took 42.9–58.1 ms, and renderer setup took 2.8–4.8 ms.
Event dispatch and the first draw took another 14.4–19.7 ms. Median time
from main to first submission was 116.5 ms. Even the fastest event-loop
creation exceeded the entire 16 ms budget.

A six-launch experiment delayed showing the window until the resume event.
Median time from main to submission was 122.0 ms. This provided no evidence
of a startup improvement, so the shipped example retains its visibility timing.

## Native AppKit control

Across 12 fresh processes on the M5 Pro, a minimal Objective-C program spent
44.3–74.7 ms in `[NSApplication sharedApplication]` and another 23.1–35.9 ms
constructing a buffered, titled NSWindow. The control stops before displaying
the window. It isolates the AppKit calls used during startup without loading
winit, the Necrosis renderer, or a GPU device. The application call alone
exceeded 16 ms in every sample on this machine.

```sh
xcrun clang -O2 -fobjc-arc -framework AppKit scripts/appkit-startup.m -o /tmp/necrosis-appkit-startup
for i in $(seq 1 12); do /tmp/necrosis-appkit-startup; done
```

A second experiment launched identical copies of the Necrosis hello-window
executable directly, one standalone and one inside a minimal macOS app bundle.
After one warmup per copy, 12 paired launches alternated order. Median time
from Rust main to first submission was 117.9 ms standalone and 131.5 ms
bundled. Packaging the binary did not improve this workload.

## Release measurement report

The collector runs all five workloads. Its flags are:

| Flag | Effect |
| --- | --- |
| `--target DIRECTORY` | Read release binaries from this directory (default `target/release`). |
| `--launches N` | Start N fresh processes for each startup workload (default 10, minimum 1). |
| `--report FILE` | Write JSON with raw benchmark output, startup samples, parsed `native_measurements`, `measurement_errors`, and individual `local_budget_checks`. |
| `--check-startup` | Require every hello-window launch to reach first submission in less than 16 ms. |
| `--check-native` | Apply the startup check and require counter frame p95, CPU pulse-storm p95, and GPU pulse-storm p95 each below 8 ms, plus at least 120 FIFO counter submissions/s. |

With either check enabled, a failed budget returns status 1 after the
report is written. A missing or invalid benchmark reading appears as
`null` with a diagnostic and fails the corresponding check. Without check
flags, the collector records budget misses without changing the exit status.
A benchmark process failure or timeout aborts collection. Frame and rate
comparisons use the examples’ reported precision of three decimal places.

The counter interval p95 describes the spacing of submissions. The frame
p95 times work from counter update through submission. The startup samples
include OS cache effects. The report leaves physical `input_to_pixels_p95_ms`
and `reference_macbook_air_verified` unset. Those require separate physical
input/display evidence and a run on the specified hardware, respectively.

On the M5 Pro, the checked run measured 119.944 counter submissions/s and
0 of 10 hello-window launches under 16 ms. The fastest launch took
117.724 ms, and p95 was 524.688 ms.

## Reproduce

Run from the workspace root in a graphical session with the target display
active.

```sh
cargo build --locked --release -p necrosis_ui_gpu --features window \
  --example window --example native_cadence --example pulse_storm
cargo build --locked --release -p necrosis_driver --features native-preview
python3 scripts/phase5-perf.py
python3 scripts/phase5-perf.py --report /tmp/necrosis-phase5.json --check-native
```

## Reference hardware CI

MacBook Air qualification is scheduled after the Windows x64 version ships. Hosted macOS and Linux CI continue to check development builds. The release tags below still require reference evidence.

The **Native reference hardware** workflow runs on the `necrosis-reference-air` macOS ARM64 runner. It builds the checked-out commit, measures the native workloads with an active display, and evaluates the matching physical input capture. The job fails when a measurement misses its budget or the capture is missing. Each run archives the commit, machine model, chip, OS version, raw frame pairs and reports.

On that runner, `NECROSIS_REFERENCE_CAPTURES` points to a directory outside the checkout. Store the CSV and its capture rate as `<commit>/input-to-pixels.csv` and `<commit>/camera-fps.txt`. The [capture guide](input-to-pixels.md) describes the observations behind each row. Dispatch **Native reference hardware** on `main` to collect evidence without creating a tag. Run the self-hosted runner inside a graphical login session with the reference display active.

To publish `v0.3.0-native-ui` or `v0.4.0-toolchain`, complete the milestone checklist and [manual VoiceOver pass](../a11y.md) for the candidate commit, then dispatch **Tag qualified release** on `main`. Enter the full reviewed commit SHA and confirm the manual review in the dispatch form. If main has advanced, the candidate check stops before qualification starts. The workflow reruns hosted CI and hardware qualification and builds signed toolchain packages from the dispatch SHA. Only the final job can write a tag, and it creates the tag at that SHA after all three jobs succeed. A failed check or unavailable runner leaves the candidate untagged. Direct tag pushes require separate GitHub repository rules to enforce the same restriction across all writers.
