"""The programs in benchmarks/, and how each is built in Necrosis, C and Rust."""
import functools
import math
import os
import platform
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PROGRAMS = ROOT / "benchmarks"
NAMES = ["calls", "sieve", "matrix", "numbers", "words", "points", "maze", "pieces", "trees"]


@functools.cache
def rustc():
    """The Rust compiler that this repository pins. Plain `rustc` in another directory can be a different version."""
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], cwd=ROOT, text=True).strip()
    return Path(sysroot) / "bin/rustc"


def commands(work, name, programs=PROGRAMS, strict=True):
    """For each language, the command that builds program `name` in `work`, and the program it makes.

    A strict build fails on a warning, which takes C a little longer."""
    necrosis = [ROOT / "target/release/necrosis", "build", "--release", "--backend"]
    # Both backends write to target/release beside the source, so each has a source of its own.
    source, own_source = work / f"{name}.nc", work / f"own/{name}.nc"
    own_source.parent.mkdir(exist_ok=True)
    for copy in (source, own_source):
        shutil.copyfile(programs / f"{name}.nc", copy)
    c, rs = (work / f"{name}-{ending}" for ending in ("c", "rust"))
    c_warnings = ["-Wall", "-Wextra", "-Werror"] if strict else []
    rust_warnings = ["-D", "warnings"] if strict else []
    return {
        "Necrosis": ([*necrosis, "llvm", source], work / f"target/release/{name}"),
        "Necrosis, own backend": ([*necrosis, "own", own_source], work / f"own/target/release/{name}"),
        "C": (["cc", "-std=c11", *c_warnings, "-O3", programs / f"{name}.c", "-o", c], c),
        "Rust": ([rustc(), *rust_warnings, "-C", "opt-level=3", programs / f"{name}.rs", "-o", rs], rs),
    }


def environment(cache):
    """The variables for a build that keeps what it makes in `cache`, not in the cache of the user."""
    return os.environ | {"NECROSIS_CACHE_DIR": str(cache),
                         "NECROSIS_OWN_COMPILER": str(ROOT / "compiler/target/release/necrosis")}


def build(work, name, programs=PROGRAMS):
    """Program `name` in each language."""
    outputs = {}
    for language, (command, program) in commands(work, name, programs).items():
        done = subprocess.run(command, cwd=work, capture_output=True, text=True, env=environment(work / "cache"))
        assert done.returncode == 0, f"{name} in {language}:\n{done.stdout}{done.stderr}"
        outputs[language] = program
    return outputs


def output(name, programs):
    """What program `name` prints, which has to be the same in every language."""
    printed = {language: subprocess.check_output([program], text=True) for language, program in programs.items()}
    assert len(set(printed.values())) == 1, f"{name} does not print the same: {printed}"
    return printed["C"]


def ratios(times):
    """For each language, its time over C's in each program, and their geometric mean."""
    found = {}
    for language in next(iter(times.values())):
        each = {name: measured[language] / measured["C"] for name, measured in times.items()}
        found[language] = each | {"all": math.exp(statistics.fmean(map(math.log, each.values())))}
    return found


def machine():
    if sys.platform == "darwin":
        return subprocess.check_output(["sysctl", "-n", "machdep.cpu.brand_string"], text=True).strip()
    for line in Path("/proc/cpuinfo").read_text().splitlines():
        if line.startswith("model name"):
            return line.split(":", 1)[1].strip()
    return platform.machine()


def system():
    return f"macOS {platform.mac_ver()[0]}" if sys.platform == "darwin" else platform.platform()


def tools():
    """The versions of the compilers of C and Rust."""
    return [subprocess.check_output([tool, "--version"], text=True).splitlines()[0] for tool in ("cc", rustc())]
