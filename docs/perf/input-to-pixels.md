# Measuring physical input-to-pixels latency

Record the native counter on the reference MacBook Air with a constant-rate high-speed camera. Include a hardware indicator driven by the input switch and the screen region containing the count in the same shot. Place the indicator at the same image height as the observed pixels to reduce rolling-shutter offset. Record the camera rate, exposure, display mode, machine, build commit, and input device alongside the original footage.

For each isolated press, enter the first frame with a visible indicator transition and the first frame with the corresponding changed display pixels. Use the camera’s capture rate, even if the file plays back in slow motion. Start each trial after the preceding response is visible. Record missed responses separately. A recording with dropped frames or unmatched presses needs investigation before it can support a release decision.

Save the pairs under the CSV header `input_frame,pixel_frame`. For a 1,000 fps recording, use the following command.

```sh
python3 scripts/physical-latency.py capture.csv --fps 1000 --report latency.json --check
```

The tool reports the nearest-rank p95 and an upper bound that adds one camera frame for sampling uncertainty. The check requires that upper bound to be below 8 ms. Exposure, sensor timing, and input-indicator alignment can add systematic error beyond this bound. Record those limitations with the result. Retain the sample count, footage and CSV with the release evidence.
