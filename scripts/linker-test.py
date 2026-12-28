#!/usr/bin/env python3
"""Test the parts of the linker in Necrosis, and whole links.

All tests run, or those named. A test of a part builds a probe: a program of its own
with tomes from compiler/src and a main tome from here.
"""

import argparse
import hashlib
from pathlib import Path
import random
import shutil
import subprocess
import sys
import tempfile
import time
import traceback

ROOT = Path(__file__).resolve().parent.parent
BUILDER = ROOT / "target/release/necrosis"
TESTS = {}


def test(run):
    """A test takes the options and an empty folder of its own, and raises if it fails."""
    TESTS[run.__name__] = run
    return run


def check(found, expected, what):
    if found != expected:
        raise AssertionError(f"{what}: {found!r}, not {expected!r}")


def run(command, **options):
    done = subprocess.run(command, capture_output=True, text=True, timeout=600, **options)
    if done.returncode != 0:
        raise AssertionError(f"{Path(command[0]).name} ended with {done.returncode}: {done.stdout}{done.stderr}")
    return done.stdout


def probe(directory, tomes, main):
    """Build a program from these tomes of the compiler and this main tome."""
    sources = directory / "probe/src"
    sources.mkdir(parents=True)
    (sources.parent / "Necrosis.toml").write_text('[project]\nname = "probe"\nversion = "0.1.0"\n')
    for tome in tomes:
        shutil.copy(ROOT / f"compiler/src/{tome}.nc", sources)
    (sources / "main.nc").write_text(main)
    run([BUILDER, "build", "--release", sources.parent])
    return sources.parent / "target/release/probe"


# Prints what `out` had before and then the digest, in hexadecimal.
DIGEST = """
graft std::collections::Vec;
graft std::env;
graft std::io;
graft sha256;

rite number(text: &str) -> int {
    return match text.parse() {
        Some(value) => value,
        None => -1,
    };
}

rite digit(value: int) -> str {
    return match "0123456789abcdef".slice(value, value + 1) {
        Some(found) => found,
        None => "?",
    };
}

rite main() -> Result[void, str] {
    vessel arguments = env::args();
    vessel mut bytes = Vec::new();
    io::read_bytes(arguments[0], &mut bytes)?;
    vessel mut out = Vec::new();
    out.push(90);
    sha256::digest(&bytes, number(&arguments[1]), number(&arguments[2]), &mut out);
    vessel mut text = "";
    for i in 0..out.len() {
        text = text ++ digit(out[i] / 16) ++ digit(out[i] % 16);
    }
    io::println(text);
    return Ok(());
}
"""
LENGTHS = (0, 1, 3, 55, 56, 63, 64, 65, 119, 120, 4096, 1_000_000)
ABC = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
# Four times what a million bytes may take, for a computer that is busy.
LIMIT = 0.2


@test
def sha256(options, directory):
    program = probe(directory, ["sha256"], DIGEST)
    path = directory / "bytes"

    def digest(start, end):
        return run([program, path, str(start), str(end)]).strip()

    def compare(data, start, end):
        path.write_bytes(data)
        expected = "5a" + hashlib.sha256(data[start:end]).hexdigest()
        check(digest(start, end), expected, f"bytes {start}..{end} of {len(data)}")

    compare(b"abc", 0, 3)
    check(digest(0, 3), "5a" + ABC, "abc")
    generator = random.Random(1)
    for length in LENGTHS:
        compare(generator.randbytes(length), 0, length)
    data = generator.randbytes(300)
    for end in (7, 8, 62, 63, 71, 135, 299):
        compare(data, 7, end)

    # Both runs start the program and read the file, so their difference is the digest.
    # The comparisons above were its first starts, which macOS checks.
    path.write_bytes(generator.randbytes(1_000_000))

    def fastest(end):
        times = []
        for _ in range(5):
            began = time.perf_counter()
            digest(0, end)
            times.append(time.perf_counter() - began)
        return min(times)

    taken = fastest(1_000_000) - fastest(0)
    if taken >= LIMIT:
        raise AssertionError(f"a million bytes took {taken * 1000:.1f} ms")
    return f"a million bytes in {taken * 1000:.1f} ms"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, default=ROOT / "compiler/target/release/necrosis")
    parser.add_argument("names", nargs="*", metavar="NAME", help=f"run only these of: {', '.join(TESTS)}")
    options = parser.parse_args()
    unknown = [name for name in options.names if name not in TESTS]
    if unknown:
        parser.error(f"no test is named {', '.join(unknown)}")
    options.compiler = options.compiler.resolve()

    passed = True
    for name in options.names or TESTS:
        with tempfile.TemporaryDirectory(prefix="necrosis-linker-") as folder:
            try:
                note = TESTS[name](options, Path(folder))
                print(f"{name}: passed" + (f", {note}" if note else ""), flush=True)
            except Exception as error:
                passed = False
                if not isinstance(error, AssertionError):
                    traceback.print_exc()
                print(f"{name}: FAILED: {error}", flush=True)
    return not passed


if __name__ == "__main__":
    sys.exit(main())
