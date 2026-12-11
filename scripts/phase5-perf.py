#!/usr/bin/env python3
"""Measure Phase 5 counter cadence and process launch to first native submission."""

import argparse
import os
from pathlib import Path
import selectors
from subprocess import DEVNULL, PIPE, Popen, TimeoutExpired, run
import time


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
    print(
        f"{name}, {len(timings)} fresh processes: "
        f"p50 {percentile(timings, 50):.3f} ms, "
        f"p95 {percentile(timings, 95):.3f} ms, "
        f"min {min(timings):.3f} ms"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", type=Path, default=Path("target/release"))
    parser.add_argument("--launches", type=int, default=10)
    args = parser.parse_args()
    if args.launches < 1:
        parser.error("--launches must be positive")

    target = args.target.resolve()
    source = Path(__file__).resolve().parent.parent / "demo" / "phase5-native.nc"
    run([str(target / "examples/native_cadence")], check=True, timeout=45)
    run([str(target / "examples/pulse_storm")], check=True, timeout=30)
    run([str(target / "examples/pulse_storm"), "--gpu"], check=True, timeout=30)
    report_startup(
        "hello-window launch", [str(target / "examples/window"), "--startup"],
        b"Hello window ready", args.launches, exits=True,
    )
    command = [
        str(target / "necrosis"),
        "preview", "--native", str(source), "--surface", "CounterView",
        "--pulse", "model.count=0", "--pulse", "model.name=Ada", "--no-color",
    ]
    report_startup("preview launch", command, b"Native preview ready", args.launches)


if __name__ == "__main__":
    main()
