import importlib.util
from pathlib import Path
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / "float-powers.py"
spec = importlib.util.spec_from_file_location("float_powers", SCRIPT)
powers = importlib.util.module_from_spec(spec)
spec.loader.exec_module(powers)


class PowersTest(unittest.TestCase):
    def test_the_runtime_has_the_calculated_table(self):
        self.assertEqual(powers.POWERS.read_text(), powers.text())


if __name__ == "__main__":
    unittest.main()
