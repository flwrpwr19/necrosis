"""The programs in benchmarks/, and how each is built in Necrosis, C and Rust."""
import functools
import math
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
    rust = ROOT / "target/release/necrosis"
    source = work / f"{name}.nc"
    shutil.copyfile(programs / f"{name}.nc", source)
    own, c, rs = (work / f"{name}-{ending}" for ending in ("own", "c", "rust"))
    c_warnings = ["-Wall", "-Wextra", "-Werror"] if strict else []
    rust_warnings = ["-D", "warnings"] if strict else []
    return {
        "Necrosis": ([rust, "build", "--release", "--backend", "llvm", source], work / f"target/release/{name}"),
        "Necrosis, own backend": ([sys.executable, ROOT / "scripts/native-backend.py", "--rust", rust, "--release",
                                   "--build", source, own], own),
        "C": (["cc", "-std=c11", *c_warnings, "-O3", programs / f"{name}.c", "-o", c], c),
        "Rust": ([rustc(), *rust_warnings, "-C", "opt-level=3", programs / f"{name}.rs", "-o", rs], rs),
    }


def build(work, name, programs=PROGRAMS):
    """Program `name` in each language."""
    outputs = {}
    for language, (command, program) in commands(work, name, programs).items():
        done = subprocess.run(command, cwd=work, capture_output=True, text=True)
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
