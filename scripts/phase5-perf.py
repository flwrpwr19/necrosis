#!/usr/bin/env python3
"""Measure native counter submissions, pulse-storm frames, and startup."""

import argparse
import json
import math
import os
from pathlib import Path
import platform
import re
import selectors
from subprocess import DEVNULL, PIPE, Popen, TimeoutExpired, run
import time

HELLO_STARTUP_LIMIT_MS = 16
FRAME_LIMIT_MS = 8
MIN_SUBMISSIONS_PER_SECOND = 120


def reading(output, pattern):
    matches = re.findall("^" + pattern + "$", output, re.MULTILINE)
    if len(matches) != 1:
        raise ValueError("expected one benchmark line matching " + pattern)
    return matches[0]


def positive(token):
    value = float(token)
    if not math.isfinite(value) or value <= 0:
        raise ValueError(f"invalid benchmark measurement: {token}")
    return value


def counter_metrics(output):
    refresh, warmup, samples = reading(
        output, r"monitor_millihertz=(Some\([0-9]+\)|None) warmup=([0-9]+) samples=([0-9]+)"
    )
    if (int(warmup), int(samples)) != (30, 240):
        raise ValueError("expected 240 counter frames after 30 warmup frames")
    rate, interval, frame = reading(
        output, r"fifo_submit_fps=(\S+) interval_p95_ms=(\S+) frame_p95_ms=(\S+)"
    )
    refresh_rate = None if refresh == "None" else int(refresh[5:-1])
    if refresh_rate == 0:
        raise ValueError("monitor refresh rate must be positive when available")
    return {
        "monitor_millihertz": refresh_rate,
        "warmup": int(warmup),
        "samples": int(samples),
        "submissions_per_second": positive(rate),
        "interval_p95_ms": positive(interval),
        "frame_p95_ms": positive(frame),
    }


def pulse_metrics(output, *, gpu):
    reading(output, "10000 distinct pulse writes per frame, 64 visible readers")
    mode = reading(output, r"(CPU layout, GPU drawing, and synchronous readback|"
                           r"CPU through layout and paint-list construction)")
    if mode.startswith("CPU layout, GPU") != gpu:
        raise ValueError("unexpected pulse-storm rendering mode")
    mount = reading(output, r"mount_ms=(\S+)")
    p50, p95 = reading(output, r"50 samples after warmup, p50 (\S+) ms, p95 (\S+) ms")
    median, tail = positive(p50), positive(p95)
    if median > tail:
        raise ValueError("pulse-storm p50 exceeds p95")
    return {
        "writes_per_frame": 10000,
        "visible_readers": 64,
        "samples": 50,
        "mount_ms": positive(mount),
        "p50_ms": median,
        "p95_ms": tail,
    }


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
    parser.add_argument(
        "--check-native", action="store_true",
        help="Require counter and CPU/GPU pulse-storm p95 under 8 ms, at least "
             "120 counter submissions/s, and every hello-window launch under 16 ms",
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
    within_budget = sum(0 < sample < HELLO_STARTUP_LIMIT_MS for sample in hello["samples_ms"])
    measurements = {}
    errors = {}
    for key, parse, output, options in [
        ("counter", counter_metrics, cadence, {}),
        ("pulse_storm_cpu", pulse_metrics, pulse_cpu, {"gpu": False}),
        ("pulse_storm_gpu_readback", pulse_metrics, pulse_gpu, {"gpu": True}),
    ]:
        try:
            measurements[key] = parse(output, **options)
        except ValueError as error:
            measurements[key] = None
            errors[key] = str(error)
            print(f"Invalid {key} reading: {error}")

    counter = measurements["counter"] or {}
    cpu = measurements["pulse_storm_cpu"] or {}
    gpu = measurements["pulse_storm_gpu_readback"] or {}
    checks = {
        "counter_frame_p95_under_8_ms": counter.get("frame_p95_ms", math.inf) < FRAME_LIMIT_MS,
        "counter_submissions_at_least_120_per_second":
            counter.get("submissions_per_second", 0) >= MIN_SUBMISSIONS_PER_SECOND,
        "pulse_storm_cpu_p95_under_8_ms": cpu.get("p95_ms", math.inf) < FRAME_LIMIT_MS,
        "pulse_storm_gpu_readback_p95_under_8_ms": gpu.get("p95_ms", math.inf) < FRAME_LIMIT_MS,
        "hello_window_startup_under_16_ms": within_budget == args.launches,
    }
    if args.report:
        evidence = {
            "platform": platform.platform(),
            "native_measurements": measurements,
            "measurement_errors": errors,
            "local_budget_checks": checks,
            "reference_macbook_air_verified": None,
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

    if args.check_native:
        for name, passed in checks.items():
            print(f"{name}: {'pass' if passed else 'fail'}")
        return int(not all(checks.values()))
    if args.check_startup:
        print(f"Hello-window startup under {HELLO_STARTUP_LIMIT_MS} ms in "
              f"{within_budget}/{args.launches} launches")
        return int(within_budget < args.launches)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
