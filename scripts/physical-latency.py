#!/usr/bin/env python3
"""Analyze first-visible input and display frames from a constant-rate camera recording."""

import argparse
import csv
from decimal import Decimal, InvalidOperation
import json
from pathlib import Path

LIMIT_MS = Decimal(8)


def analyze(stream, fps):
    if not fps.is_finite() or fps <= 0:
        raise ValueError("camera frame rate must be positive and finite")
    rows = csv.DictReader(stream)
    columns = ["input_frame", "pixel_frame"]
    if rows.fieldnames != columns:
        raise ValueError("expected CSV header input_frame,pixel_frame")
    frame_deltas = []
    previous_pixel = -1
    for row in rows:
        try:
            if set(row) != set(columns):
                raise ValueError
            start, end = (int(row[c]) for c in columns)
        except (ValueError, TypeError) as error:
            raise ValueError(f"line {rows.line_num}: expected two frame numbers") from error
        if start <= previous_pixel or end < start:
            raise ValueError(f"line {rows.line_num}: expected ordered, non-overlapping input and pixel frames")
        frame_deltas.append(end - start)
        previous_pixel = end
    if not frame_deltas:
        raise ValueError("capture contains no samples")

    ordered = sorted(frame_deltas)
    p95_frames = ordered[(95 * len(ordered) + 99) // 100 - 1]
    # Either event could occur anywhere in the interval before its observed frame.
    upper_ms = Decimal((p95_frames + 1) * 1000) / fps
    return {
        "camera_fps": str(fps),
        "samples": len(ordered),
        "latency_frames": frame_deltas,
        "p95_ms": float(Decimal(p95_frames * 1000) / fps),
        "p95_upper_ms": float(upper_ms),
        "limit_ms": float(LIMIT_MS),
        "within_budget": (p95_frames + 1) * 1000 < LIMIT_MS * fps,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=Path)
    parser.add_argument("--fps", required=True, help="recorded camera frames per second")
    parser.add_argument("--report", type=Path, help="write JSON including sample frame counts")
    parser.add_argument("--check", action="store_true", help="require the p95 upper bound to be below 8 ms")
    args = parser.parse_args()
    try:
        with args.capture.open(encoding="utf-8-sig", newline="") as stream:
            result = analyze(stream, Decimal(args.fps))
        if args.report:
            args.report.write_text(json.dumps(result, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    except (OSError, ValueError, InvalidOperation, csv.Error) as error:
        parser.error(str(error))
    print(f"{result['samples']} samples, input-to-pixels p95 {result['p95_ms']:.3f} ms, "
          f"frame-quantized upper bound {result['p95_upper_ms']:.3f} ms")
    return int(args.check and not result["within_budget"])


if __name__ == "__main__":
    raise SystemExit(main())
