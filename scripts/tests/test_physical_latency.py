import importlib.util
from decimal import Decimal
from io import StringIO
from pathlib import Path
import unittest


spec = importlib.util.spec_from_file_location("latency", Path(__file__).resolve().parents[1] / "physical-latency.py")
latency = importlib.util.module_from_spec(spec)
spec.loader.exec_module(latency)


def capture(rows, rate="1000"):
    return latency.analyze(StringIO("input_frame,pixel_frame\n" + rows), Decimal(rate))


class PhysicalLatency(unittest.TestCase):
    def test_quantization_adds_one_frame_to_the_upper_bound(self):
        result = capture("0,2\n10,13\n", "500")
        self.assertEqual(result["latency_frames"], [2, 3])
        self.assertEqual(result["p95_ms"], 6)
        self.assertEqual(result["p95_upper_ms"], 8)
        self.assertFalse(result["within_budget"])

    def test_nearest_rank_uses_all_trials_including_slow_samples(self):
        rows = "".join(f"{i * 30},{i * 30 + (20 if i == 7 else 4)}\n" for i in range(20))
        self.assertEqual(capture(rows)["p95_ms"], 4)
        self.assertEqual(capture(rows + "600,620\n")["p95_ms"], 20)

    def test_same_frame_has_nonzero_uncertainty(self):
        result = capture("0,0", "240")
        self.assertEqual(result["p95_ms"], 0)
        self.assertAlmostEqual(result["p95_upper_ms"], 1000 / 240)
        self.assertTrue(result["within_budget"])

    def test_rejects_missing_and_misordered_measurements(self):
        for rows in ["", "1,", "2,1", "-1,2", "1,2\n2,4", "1,2,3", "1.2,3"]:
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                capture(rows)

    def test_rejects_invalid_rate(self):
        for rate in ["NaN", "Infinity", "-1", "0"]:
            with self.subTest(rate=rate), self.assertRaises(ValueError):
                capture("0,1", rate)

    def test_header_must_name_the_observed_events(self):
        with self.assertRaisesRegex(ValueError, "header"):
            latency.analyze(StringIO("fps,frame\n1,2"), Decimal(1000))
