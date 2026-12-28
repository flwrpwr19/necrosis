import importlib.util
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), SCRIPTS / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class CacheFoldersTest(unittest.TestCase):
    """The scripts start builds with a cache folder of their own."""

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.work = Path(directory.name)
        self.caches = []

    def run_nothing(self, command, **options):
        """Stands for `subprocess.run`: notes the cache folder of a build and makes no program but an empty one."""
        if "build" in command:
            cache = (options.get("env") or {}).get("NECROSIS_CACHE_DIR")
            self.assertIsNotNone(cache, f"{command} uses the cache of the user")
            self.assertTrue(Path(cache).is_relative_to(self.work), cache)
            self.caches.append(cache)
            release = options.get("cwd", self.work) / "target/release"
            release.mkdir(parents=True, exist_ok=True)
            (release / "recurrence").touch()
        return subprocess.CompletedProcess(command, 0, b"", b"")

    def assert_new_for_each_pair(self, pairs):
        """Each clean build has a cache that no build used before, and the rebuild after it has the same."""
        self.assertEqual(len(self.caches), 2 * pairs)
        self.assertEqual(self.caches[::2], self.caches[1::2])
        self.assertEqual(len(set(self.caches)), pairs)

    def test_each_clean_build_of_phase_3_finds_an_empty_cache(self):
        perf = load("phase3-perf")
        with patch.object(perf.subprocess, "run", self.run_nothing), patch.object(perf.shutil, "rmtree"):
            perf.incremental("necrosis", self.work)
        self.assert_new_for_each_pair(5)

    def test_each_cold_build_of_phase_7_finds_an_empty_cache(self):
        backends = load("phase7-backends")
        with patch.object(backends.subprocess, "run", self.run_nothing), patch("builtins.print"):
            backends.compare("necrosis", self.work, "Nothing", "", 3)
        self.assert_new_for_each_pair(6)

    def test_the_readme_benchmark_leaves_the_cache_of_the_user(self):
        benchmark = load("readme-benchmark")
        with patch.object(benchmark, "rustc", lambda: "rustc"), \
                patch.object(benchmark.subprocess, "run", self.run_nothing):
            benchmark.build(self.work, "hello")
        self.assertEqual(set(self.caches), {str(self.work / "cache")})

    def test_the_check_of_the_native_backend_leaves_the_cache_of_the_user(self):
        backend = load("native-backend")
        builds = backend.Builds.__new__(backend.Builds)
        builds.directory, builds.rust = self.work, Path("necrosis")
        with patch.object(backend.subprocess, "run", self.run_nothing):
            builds.reference(self.work / "hello.nc", [])
        self.assertEqual(self.caches, [str(self.work / "cache")])


if __name__ == "__main__":
    unittest.main()
