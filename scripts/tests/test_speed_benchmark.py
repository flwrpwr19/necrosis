import importlib.util
from pathlib import Path
import sys
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / "speed-benchmark.py"
sys.path.insert(0, str(SCRIPT.parent))
spec = importlib.util.spec_from_file_location("speed_benchmark", SCRIPT)
speed = importlib.util.module_from_spec(spec)
spec.loader.exec_module(speed)


def against(**necrosis):
    return speed.ratios({name: {"Necrosis": value, "C": 100.0} for name, value in necrosis.items()})


class LimitsTest(unittest.TestCase):
    def test_a_ratio_at_the_limit_passes(self):
        self.assertEqual(speed.over_limits(against(a=150.0, b=80.0), "Necrosis", 1.5, 1.1), [])

    def test_each_program_and_the_whole_set_are_reported(self):
        self.assertEqual(speed.over_limits(against(a=151.0, b=100.0), "Necrosis", 1.5, 1.1),
                         ["a takes 1.51 times as long as C, over 1.50", "all take 1.23 times as long as C, over 1.10"])


if __name__ == "__main__":
    unittest.main()
