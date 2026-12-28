from pathlib import Path
import sys
import tempfile
import unittest


sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import benchmark_programs as shared


class CommandsTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.work = Path(directory.name)

    def test_strict_builds_refuse_warnings_and_others_do_not(self):
        strict = shared.commands(self.work, "hello")
        plain = shared.commands(self.work, "hello", strict=False)
        self.assertIn("-Werror", strict["C"][0])
        self.assertEqual(plain["C"][0][:3], ["cc", "-std=c11", "-O3"])
        self.assertEqual(plain["Rust"][0][:3], ["rustc", "-C", "opt-level=3"])

    def test_the_languages_keep_their_order(self):
        self.assertEqual(list(shared.commands(self.work, "hello")), ["Necrosis", "Necrosis, own backend", "C", "Rust"])

    def test_the_speed_benchmark_leaves_hello_out(self):
        self.assertNotIn("hello", shared.NAMES)
        self.assertEqual(len(shared.NAMES), 9)


if __name__ == "__main__":
    unittest.main()
