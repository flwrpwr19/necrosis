#!/usr/bin/env python3
"""Test the parts of the linker in Necrosis, and whole links.

All tests run, or those named. A test of a part builds a probe: a program of its own
with tomes from compiler/src and a main tome from here.
"""

import argparse
import hashlib
import os
from pathlib import Path
import random
import re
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


# Keeps the objects that the driver has the C compiler link, in the folder `KEPT`.
KEEPER = """#!/bin/sh
for argument in "$@"; do
    case "$argument" in
        */tome-*.o) cp "$argument" "$KEPT" ;;
    esac
done
exec cc "$@"
"""


def objects(options, directory, source, *mode):
    """Build a program with our backend. Gives its object, both of its runtime, and what it is
    linked to."""
    kept = directory / "objects"
    kept.mkdir(parents=True)
    keeper = directory / "keeper"
    keeper.write_text(KEEPER)
    keeper.chmod(0o700)
    (directory / "program.nc").write_text(source)
    environment = {**os.environ, "CC": str(keeper), "KEPT": str(kept),
                   "NECROSIS_OWN_COMPILER": str(options.compiler),
                   "NECROSIS_CACHE_DIR": str(directory / "cache")}
    run([BUILDER, "build", "program.nc", "--backend", "own", *mode], cwd=directory, env=environment)
    found = sorted(kept.iterdir())
    check([path.name for path in found], ["tome-0.o", "tome-1.o", "tome-2.o"], "the objects")
    return found, directory / "target" / ("release" if mode else "debug") / "program"


def code_symbols(path):
    """The names in the code of an object or program, by address."""
    found = {}
    for line in run(["nm", "-n", path]).splitlines():
        parts = line.split()
        if len(parts) == 3 and parts[1] in "tT":
            found.setdefault(int(parts[0], 16), []).append(parts[2])
    return found


def fixes(path):
    """Where an object needs which kind of address, and of what."""
    found = {}
    for line in run(["otool", "-rv", path]).splitlines():
        parts = line.split()
        if re.fullmatch("[0-9a-f]{8}", parts[0]):
            found.setdefault(int(parts[0], 16), []).append((parts[4], parts[-1]))
    return found


def code_words(path):
    words = {}
    for line in run(["otool", "-t", path]).splitlines():
        parts = line.split()
        if re.fullmatch("[0-9a-f]{16}", parts[0]):
            for place, word in enumerate(parts[1:]):
                words[int(parts[0], 16) + place * 4] = int(word, 16)
    return words


def check_separate(path):
    """Each rite of this object can move: only relocations go from one to another, and
    nothing runs on from its end."""
    header = run(["otool", "-hv", path])
    if "SUBSECTIONS_VIA_SYMBOLS" not in header:
        raise AssertionError(f"{path.name} has no flag SUBSECTIONS_VIA_SYMBOLS: {header}")
    symbols, places, words = code_symbols(path), fixes(path), code_words(path)
    check(min(symbols), 0, "the first symbol")
    starts = sorted(symbols)
    for start, end in zip(starts, starts[1:] + [max(words) + 4]):
        rite = symbols[start][0]
        for at in range(start, end, 4):
            word = words[at]
            if word >> 26 in (0b000101, 0b100101):
                distance, bits = word % 2**26, 26
            elif word >> 24 == 0b01010100 or word >> 25 == 0b1011010:
                distance, bits = (word >> 5) % 2**19, 19
            else:
                continue
            kinds = [kind for kind, _ in places.get(at, [])]
            if kinds:
                check((kinds, distance), (["BR26"], 0), f"the call at {at:#x} in {rite}")
                continue
            to = at + (distance - (2**bits if distance >> (bits - 1) else 0)) * 4
            if word >> 31 and bits == 26 or not start <= to < end:
                raise AssertionError(f"{path.name}: {rite} goes from {at:#x} to {to:#x} without a relocation")
        # A jump, a return or a stop.
        last = words[end - 4]
        if last >> 26 != 0b000101 and last not in (0xD65F03C0, 0xD4200020):
            raise AssertionError(f"{path.name}: {rite} runs on from its end, after {last:08x}")


# `unused` is as large as the others, and calls and is called like them.
DROPPABLE = """
graft std::collections::Vec;
graft std::fmt;

rite count(n: int) -> int {
    if n <= 0 {
        return 0;
    }
    io::println(fmt::format("count {}", n));
    return count(n - 1) + count(n - 2) + 1;
}

rite even(n: int) -> bool {
    if n == 0 {
        return true;
    }
    return odd(n - 1);
}

rite odd(n: int) -> bool {
    if n == 0 {
        return false;
    }
    return even(n - 1);
}

extern "C" rite unused_in_c(n: int) -> int {
    io::println("nothing prints this");
    if n <= 0 {
        return count(3);
    }
    return unused_in_c(n - 1) + unused_in_c(n - 2);
}

// In a release, the code for an index without an item comes last and does not come back.
rite sum(items: &Vec[int]) -> int {
    vessel mut total = 0;
    for i in 0..items.len() {
        total = total + items[i] * items[items[i] - 1];
    }
    return total;
}

rite main() {
    io::println(count(3));
    io::println(even(7));
    vessel mut numbers = Vec::new();
    for i in 1..4 {
        numbers.push(i);
    }
    io::println(numbers[count(1)]);
    io::println(sum(&numbers));
}
"""
PRINTED = "count 3\ncount 2\ncount 1\ncount 1\n4\nfalse\ncount 1\n2\n14\n"


@test
def droppable(options, directory):
    for mode in ([], ["--release"]):
        folder = directory / ("release" if mode else "debug")
        found, built = objects(options, folder, DROPPABLE, *mode)
        program, _, runtime = found
        check_separate(program)
        check_separate(runtime)

        # Which rites call which, from their relocations alone.
        symbols = code_symbols(program)
        starts = sorted(symbols)
        calls = set()
        for at, targets in fixes(program).items():
            start = max(place for place in starts if place <= at)
            calls |= {(start, name) for kind, name in targets if kind == "BR26"}
        unused = next(place for place in starts if "_unused_in_c" in symbols[place])
        own = next(name for name in symbols[unused] if name != "_unused_in_c")
        check((unused, own) in calls, True, f"that {own} calls itself")
        others = [place for place in starts if place != unused]
        check(any((place, name) in calls for place in others for name in symbols[place]), True,
              "that a rite that is used calls itself")
        check(any(name.startswith("_necrosis_rite_") for start, name in calls if start == 0), True,
              "that main calls a rite")

        whole, dropped = folder / "whole", folder / "dropped"
        run(["cc", *found, "-lm", "-o", whole])
        run(["cc", "-Wl,-dead_strip", *found, "-lm", "-o", dropped])
        for path, is_there in ((whole, True), (dropped, False), (built, False)):
            names = [name for listed in code_symbols(path).values() for name in listed]
            check("_unused_in_c" in names, is_there, f"the unused rite in {path.name}")
            check(b"nothing prints this" in path.read_bytes(), is_there, f"its text in {path.name}")
            check(run([path]), PRINTED, f"what {path.name} prints")
    return f"{whole.stat().st_size} bytes become {dropped.stat().st_size}"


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
