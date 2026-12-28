import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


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
        self.assertEqual(plain["Rust"][0][:3], [shared.rustc(), "-C", "opt-level=3"])

    def test_the_languages_keep_their_order(self):
        self.assertEqual(list(shared.commands(self.work, "hello")), ["Necrosis", "Necrosis, own backend", "C", "Rust"])

    def test_the_speed_benchmark_leaves_hello_out(self):
        self.assertNotIn("hello", shared.NAMES)
        self.assertEqual(len(shared.NAMES), 9)

    def test_our_own_backend_is_the_direct_command(self):
        found = shared.commands(self.work, "hello")
        command, program = found["Necrosis, own backend"]
        self.assertEqual(command, [shared.ROOT / "target/release/necrosis", "build", "--release", "--backend", "own",
                                   self.work / "own/hello.nc"])
        self.assertTrue(command[-1].is_file())
        self.assertEqual(program, self.work / "own/target/release/hello")
        self.assertNotEqual(program, found["Necrosis"][1])

    def test_builds_use_our_compiler_and_a_cache_of_their_own(self):
        seen = []

        def run(command, **options):
            seen.append(options["env"])
            return subprocess.CompletedProcess(command, 0, "", "")

        shared.rustc()  # This runs a command too, but only once.
        with patch.object(shared.subprocess, "run", run):
            shared.build(self.work, "hello")
        self.assertEqual(len(seen), 4)
        for environment in seen:
            self.assertEqual(environment["NECROSIS_CACHE_DIR"], str(self.work / "cache"))
            self.assertEqual(environment["NECROSIS_OWN_COMPILER"],
                             str(shared.ROOT / "compiler/target/release/necrosis"))
            self.assertEqual(environment["PATH"], os.environ["PATH"])

    def test_rust_is_the_recorded_version_in_every_directory(self):
        command, _ = shared.commands(self.work, "hello")["Rust"]
        found = subprocess.check_output([command[0], "--version"], cwd=self.work, text=True).strip()
        self.assertEqual(found, shared.tools()[1])
        self.assertIn("1.75", found)


if __name__ == "__main__":
    unittest.main()
