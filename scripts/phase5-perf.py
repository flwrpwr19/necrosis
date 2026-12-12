#!/usr/bin/env python3
"""Measure Phase 5 counter cadence and process launch to first native submission."""

import argparse
import json
import os
from pathlib import Path
import platform
import selectors
from subprocess import DEVNULL, PIPE, Popen, TimeoutExpired, run
import time

HELLO_STARTUP_LIMIT_MS = 16


def startup(command, marker, exits):
    start = time.perf_counter()
    with Popen(command, stdin=DEVNULL, stdout=DEVNULL, stderr=PIPE) as process:
        try:
            with selectors.DefaultSelector() as events:
                events.register(process.stderr, selectors.EVENT_READ)
                output = b""
                deadline = start + 15
                while time.perf_counter() < deadline:
                    if not events.select(max(0, deadline - time.perf_counter())):
                        break
                    data = os.read(process.stderr.fileno(), 4096)
                    if not data:
                        break
                    output = (output + data)[-8192:]
                    if marker in output:
                        elapsed = (time.perf_counter() - start) * 1000
                        if exits and process.wait(timeout=2) != 0:
                            raise RuntimeError("Hello window failed after submitting its first frame")
                        return elapsed
            raise RuntimeError(f"Preview did not submit a frame: {output.decode(errors='replace')}")
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=2)
                except TimeoutExpired:
                    process.kill()
                    process.wait()


def percentile(samples, percentage):
    ordered = sorted(samples)
    return ordered[(len(ordered) * percentage + 99) // 100 - 1]


def report_startup(name, command, marker, launches, *, exits=False):
    timings = [startup(command, marker, exits) for _ in range(launches)]
    stats = {
        "samples_ms": timings,
        "min_ms": min(timings),
        "p50_ms": percentile(timings, 50),
        "p95_ms": percentile(timings, 95),
    }
    print(
        f"{name}, {len(timings)} fresh processes: "
        f"p50 {stats['p50_ms']:.3f} ms, "
        f"p95 {stats['p95_ms']:.3f} ms, "
        f"min {stats['min_ms']:.3f} ms"
    )
    return stats


def measure(command, timeout):
    output = run(command, check=True, timeout=timeout, text=True, stdout=PIPE).stdout
    print(output, end="", flush=True)
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", type=Path, default=Path("target/release"))
    parser.add_argument("--launches", type=int, default=10)
    parser.add_argument("--report", type=Path, help="Write measurements to a JSON file")
    parser.add_argument(
        "--check-startup", action="store_true",
        help="Exit 1 if any hello-window startup measures 16 ms or more",
    )
    args = parser.parse_args()
    if args.launches < 1:
        parser.error("--launches must be positive")

    target = args.target.resolve()
    source = Path(__file__).resolve().parent.parent / "demo" / "phase5-native.nc"
    cadence = measure([str(target / "examples/native_cadence")], timeout=45)
    pulse_cpu = measure([str(target / "examples/pulse_storm")], timeout=30)
    pulse_gpu = measure([str(target / "examples/pulse_storm"), "--gpu"], timeout=30)
    hello = report_startup(
        "hello-window launch", [str(target / "examples/window"), "--startup"],
        b"Hello window ready", args.launches, exits=True,
    )
    command = [
        str(target / "necrosis"),
        "preview", "--native", str(source), "--surface", "CounterView",
        "--pulse", "model.count=0", "--pulse", "model.name=Ada", "--no-color",
    ]
    preview = report_startup("preview launch", command, b"Native preview ready", args.launches)
    within_budget = sum(sample < HELLO_STARTUP_LIMIT_MS for sample in hello["samples_ms"])
    if args.report:
        evidence = {
            "platform": platform.platform(),
            "binary_directory": str(target),
            "counter_submission": cadence,
            "pulse_storm_cpu": pulse_cpu,
            "pulse_storm_gpu_readback": pulse_gpu,
            "hello_window_to_first_submission": hello,
            "checked_preview_to_first_submission": preview,
            "hello_window_startup_limit_ms": HELLO_STARTUP_LIMIT_MS,
            "hello_window_samples_within_budget": within_budget,
            "input_to_pixels_p95_ms": None,
        }
        args.report.write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")

    if args.check_startup:
        print(f"Hello-window startup under {HELLO_STARTUP_LIMIT_MS} ms in "
              f"{within_budget}/{args.launches} launches")
        return int(within_budget < args.launches)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
