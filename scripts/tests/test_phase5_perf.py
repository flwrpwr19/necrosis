import contextlib
import importlib.util
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch


SCRIPT = Path(__file__).resolve().parents[1] / "phase5-perf.py"
spec = importlib.util.spec_from_file_location("phase5_perf", SCRIPT)
perf = importlib.util.module_from_spec(spec)
spec.loader.exec_module(perf)

COUNTER = """monitor_millihertz=Some(120000) warmup=30 samples=240
fifo_submit_fps=120.000 interval_p95_ms=8.201 frame_p95_ms=7.999
"""
CPU = """mount_ms=2.500
10000 distinct pulse writes per frame, 64 visible readers
CPU through layout and paint-list construction
50 samples after warmup, p50 1.010 ms, p95 7.999 ms
"""
GPU = CPU.replace("CPU through layout and paint-list construction",
                  "CPU layout, GPU drawing, and synchronous readback")


class NativeReportTest(unittest.TestCase):
    def collect(self, *flags, counter=COUNTER, cpu=CPU, gpu=GPU, hello_ms=15.999):
        with tempfile.TemporaryDirectory() as directory:
            report = Path(directory) / "report.json"
            argv = [str(SCRIPT), "--report", str(report), "--launches", "2", *flags]
            with patch.object(sys, "argv", argv), patch.object(
                perf, "measure", side_effect=[counter, cpu, gpu]
            ), patch.object(perf, "startup", side_effect=[1, hello_ms, 100, 110]), \
                    contextlib.redirect_stdout(io.StringIO()):
                status = perf.main()
            return status, json.loads(report.read_text())

    def test_structured_measurements_and_raw_output(self):
        status, report = self.collect("--check-native")
        self.assertEqual(status, 0)
        self.assertTrue(all(report["local_budget_checks"].values()))
        self.assertEqual(report["measurement_errors"], {})
        self.assertEqual(report["counter_submission"], COUNTER)
        self.assertEqual(report["pulse_storm_cpu"], CPU)
        self.assertEqual(report["pulse_storm_gpu_readback"], GPU)
        counter = report["native_measurements"]["counter"]
        self.assertEqual(counter, dict(monitor_millihertz=120000, warmup=30, samples=240,
                                       submissions_per_second=120, interval_p95_ms=8.201,
                                       frame_p95_ms=7.999))
        gpu = report["native_measurements"]["pulse_storm_gpu_readback"]
        self.assertEqual(gpu, dict(writes_per_frame=10000, visible_readers=64, samples=50,
                                   mount_ms=2.5, p50_ms=1.01, p95_ms=7.999))
        self.assertIsNone(report["reference_macbook_air_verified"])
        self.assertIsNone(report["input_to_pixels_p95_ms"])

    def test_each_local_budget_fails_independently_at_the_boundary(self):
        for field, value in [
            ("counter", COUNTER.replace("120.000", "119.999")),
            ("counter", COUNTER.replace("7.999", "8.000")),
            ("cpu", CPU.replace("7.999", "8.000")),
            ("gpu", GPU.replace("7.999", "8.000")),
            ("hello_ms", 16),
        ]:
            with self.subTest(field=field, value=value):
                status, report = self.collect("--check-native", **{field: value})
                self.assertEqual(status, 1)
                self.assertEqual(list(report["local_budget_checks"].values()).count(False), 1)

    def test_invalid_readings_fail_closed_with_diagnostics(self):
        for field, output, metric in [
            ("counter", "", "counter"),
            ("counter", COUNTER.replace("samples=240", "samples=0"), "counter"),
            ("counter", COUNTER + COUNTER, "counter"),
            ("counter", COUNTER.replace("8.201", "0"), "counter"),
            ("counter", COUNTER.replace("120.000", "NaN"), "counter"),
            ("cpu", CPU.replace("7.999", "inf"), "pulse_storm_cpu"),
            ("cpu", CPU.replace("1.010", "9"), "pulse_storm_cpu"),
            ("gpu", GPU.replace("1.010", "-1"), "pulse_storm_gpu_readback"),
            ("gpu", CPU, "pulse_storm_gpu_readback"),
        ]:
            with self.subTest(field=field, output=output):
                status, report = self.collect("--check-native", **{field: output})
                self.assertEqual(status, 1)
                self.assertIsNone(report["native_measurements"][metric])
                self.assertIn(metric, report["measurement_errors"])

    def test_startup_only_and_observation_modes(self):
        status, report = self.collect("--check-startup", counter="")
        self.assertEqual(status, 0)
        self.assertIn("counter", report["measurement_errors"])
        self.assertEqual(self.collect("--check-startup", hello_ms=16)[0], 1)
        self.assertEqual(self.collect(cpu="", hello_ms=17)[0], 0)

    def test_unknown_monitor(self):
        self.assertIsNone(perf.counter_metrics(
            COUNTER.replace("Some(120000)", "None"))["monitor_millihertz"])


if __name__ == "__main__":
    unittest.main()
