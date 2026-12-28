import contextlib
import importlib.util
import io
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch


SCRIPT = Path(__file__).resolve().parents[1] / "footprint-benchmark.py"
sys.path.insert(0, str(SCRIPT.parent))
spec = importlib.util.spec_from_file_location("footprint_benchmark", SCRIPT)
footprint = importlib.util.module_from_spec(spec)
spec.loader.exec_module(footprint)


def among(necrosis, c, rust):
    return {"Necrosis": necrosis, "C": c, "Rust": rust}


class VerdictTest(unittest.TestCase):
    def test_ahead_means_better_than_both(self):
        self.assertEqual(footprint.verdict(among(90, 100, 120), "Necrosis"), "ahead")
        self.assertEqual(footprint.verdict(among(110, 100, 120), "Necrosis"), "behind")
        self.assertEqual(footprint.verdict(among(110, 120, 100), "Necrosis"), "behind")

    def test_less_than_a_hundredth_is_level(self):
        self.assertEqual(footprint.verdict(among(160_000, 159_968, 160_128), "Necrosis"), "level")
        self.assertEqual(footprint.verdict(among(99.5, 100, 120), "Necrosis"), "level")

    def test_one_level_program_keeps_a_metric_from_being_reached(self):
        self.assertTrue(footprint.reached({"a": among(90, 100, 120)}, "Necrosis"))
        self.assertFalse(footprint.reached({"a": among(90, 100, 120), "b": among(100, 100, 120)}, "Necrosis"))

    def test_the_table_says_where_each_backend_stands(self):
        text = footprint.table({"a": among(90, 100, 120), "b": among(100, 100, 120)}, "kB")
        self.assertIn("| `a` | 90 kB (0.90) | 100 kB (1.00) | 120 kB (1.20) |", text)
        self.assertIn("Necrosis: ahead of both in 1 of 2 programs, level in 1.", text)

    def test_the_table_names_verdicts_near_a_limit(self):
        text = footprint.table({"a": among(98, 100, 120), "b": among(50, 100, 120)}, "kB")
        self.assertIn("Close to a limit: `a`.", text)
        self.assertNotIn("Close", footprint.table({"b": among(50, 100, 120)}, "kB"))

    def test_only_a_whole_run_says_reached(self):
        ahead = {"a": among(90, 100, 120)}
        self.assertIn("Reached", footprint.table(ahead, "kB"))
        self.assertNotIn("Reached", footprint.table(ahead, "kB", whole=False))


@unittest.skipUnless(sys.platform == "darwin", "measures only on macOS")
class MeasureTest(unittest.TestCase):
    def test_peak_memory_is_in_bytes(self):
        self.assertGreater(footprint.peak_memory(Path("/usr/bin/true")), 500_000)

    def test_a_program_that_fails_is_not_measured(self):
        for measure in (footprint.peak_memory, lambda program: footprint.starts({"C": program}, 1)):
            with self.assertRaisesRegex(RuntimeError, "false ended with 1"):
                measure(Path("/usr/bin/false"))

    def test_a_failed_start_names_the_language(self):
        with self.assertRaisesRegex(RuntimeError, "^Rust: false ended with 1"):
            footprint.starts({"C": Path("/usr/bin/true"), "Rust": Path("/usr/bin/false")}, 1)

    def test_a_program_that_a_signal_ends_is_not_measured(self):
        with tempfile.TemporaryDirectory() as directory:
            program = Path(directory, "crash")
            program.write_text("#!/bin/sh\nkill -SEGV $$\n")
            program.chmod(0o755)
            with self.assertRaisesRegex(RuntimeError, "crash ended with -11"):
                footprint.peak_memory(program)


class BuildTest(unittest.TestCase):
    def test_the_large_program_grows_with_its_rites(self):
        texts = footprint.large(400)
        self.assertEqual(texts["nc"].count("rite step"), 400)
        self.assertEqual(texts["c"].count("static int64_t step"), 400)
        self.assertEqual(texts["rs"].count("fn step"), 400)

    def test_each_build_has_a_new_directory(self):
        seen, folders = [], []

        def own(source, output):
            seen.append(output)

        def timed(command, directory):
            folders.append(directory)
            return 1.0

        with tempfile.TemporaryDirectory() as work, patch.object(footprint, "timed", timed):
            footprint.build_times(Path(work), "hello", own, 3)
        self.assertEqual(len({output.parent for output in seen}), 4)
        self.assertEqual(len({output.name for output in seen}), 4)
        self.assertEqual(len(folders), 16)
        self.assertEqual(set(folders), {output.parent for output in seen})

    def test_our_own_backend_is_timed_as_the_command_that_people_run(self):
        def timed(command, directory):
            return 500.0 if "--build" in command else 100.0

        with tempfile.TemporaryDirectory() as work, patch.object(footprint, "timed", timed):
            found = footprint.build_times(Path(work), "hello", lambda source, output: None, 1)
        self.assertEqual(found["Necrosis, own backend"], 500.0)
        self.assertLess(found[footprint.READY], 100.0)
        self.assertFalse(footprint.reached({"hello": found}, "Necrosis, own backend"))

    def test_a_refused_build_is_not_a_fast_one(self):
        with tempfile.TemporaryDirectory() as work, self.assertRaisesRegex(RuntimeError, "E201"):
            footprint.build_times(Path(work), "hello", lambda source, output: "E201 0 14 37", 1)
        with tempfile.TemporaryDirectory() as work, self.assertRaisesRegex(RuntimeError, "no such thing"):
            footprint.timed([sys.executable, "-c", "raise SystemExit('no such thing')"], Path(work))


class OptionsTest(unittest.TestCase):
    def test_a_record_has_every_program_and_metric(self):
        for arguments in (["--record", "abc", "calls"], ["--record", "abc", "--metric", "size"]):
            with self.assertRaises(SystemExit) as stopped, contextlib.redirect_stderr(io.StringIO()) as said:
                footprint.main(arguments)
            self.assertEqual(stopped.exception.code, 2)
            self.assertIn("--record measures every program", said.getvalue())

    def test_a_metric_that_a_program_does_not_have_is_refused(self):
        with self.assertRaises(SystemExit) as stopped, contextlib.redirect_stderr(io.StringIO()):
            footprint.main(["trees", "--metric", "start"])
        self.assertEqual(stopped.exception.code, 2)

    def test_linux_is_refused(self):
        with patch.object(footprint.sys, "platform", "linux"), self.assertRaisesRegex(SystemExit, "only on macOS"):
            footprint.main([])


if __name__ == "__main__":
    unittest.main()
