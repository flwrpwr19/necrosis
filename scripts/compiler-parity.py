#!/usr/bin/env python3
"""Compare each stage of the compiler in compiler/ with the Rust compiler.

Prints how many corpus programs match, per stage, and fails if any differs.
"""

import argparse
import os
from pathlib import Path
import random
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent.parent
STAGES = ["tokens"]
SOURCES = ["bootstrap/src", "compiler/src", "crates", "demo", "showcase/src"]
DOCUMENTS = ["necrosis-spec-v0.3.md", "docs/usage.md"]
# Joined at random, these reach the lexer's error paths and its longest matches.
PIECES = """
rite vessel when token as in mutant _x é 变量 x̂ ' " \\ \\" \\' 'a' '\\n' 'ab "text" "é🦠" #fff #ffffff #ff #
# / // /// /* */ /** & && &mut &mutx &mu &'a &'a' & 'a | || + ++ - -> = == => ! != < <= > >= . .. ..= ...
: :: ; , ? ~ % * ( ) [ ] { } 0 12 1_000 1.5 1. 1..2 12px 12pxx 1.5ms 3ms_ 3msé @ $ ` ^ 🦠 £ \u00b7 \u200b \ufeff \0
""".split() + [" ", "\n", "\r\n", "\r", "\t", "\u00a0", "\u2028", "\u3000", "\x0b", "\x85", "/// doc\r\n", "///  two\n"]


def save(directory, name, text):
    path = directory / f"{name}.nc"
    path.write_bytes(text.encode())
    return path


def golden_programs(directory):
    """The native tests write their programs instead of running them."""
    subprocess.run(
        ["cargo", "test", "--locked", "-q", "-p", "necrosis_driver", "--test", "native_goldens"],
        cwd=ROOT, env={**os.environ, "NECROSIS_CORPUS_DIR": str(directory)},
        check=True, stdout=subprocess.DEVNULL,
    )
    return sorted(directory.glob("*.nc"))


def documented_programs(directory):
    fences = [
        fence
        for document in DOCUMENTS
        for fence in re.findall(r"^```necrosis\n(.*?)^```", (ROOT / document).read_text(), re.M | re.S)
    ]
    return [save(directory, f"example-{index}", text) for index, text in enumerate(fences)]


def malformed_text(directory):
    generator = random.Random(8)
    return [
        save(directory, f"malformed-{index}", "".join(generator.choices(PIECES, k=60)))
        for index in range(400)
    ]


def unicode_edges(directory):
    """Both sides of every range edge, alone and inside a word."""
    tables = re.findall(r'return "([0-9a-f]+)"', (ROOT / "compiler/src/unicode.nc").read_text())
    edges = {int(table[at:at + 5], 16) + step
             for table in tables for at in range(0, len(table), 5) for step in (-1, 0, 1)}
    scalars = [chr(edge) for edge in sorted(edges) if edge < 0x110000 and not 0xD800 <= edge < 0xE000]
    return [save(directory, "unicode-edges", "".join(f"{scalar} a{scalar}b\n" for scalar in scalars))]


def corpus(directory):
    def folder(name):
        path = directory / name
        path.mkdir()
        return path

    return {
        "source files": sorted(
            path for source in SOURCES for path in (ROOT / source).rglob("*.nc")
            if "target" not in path.relative_to(ROOT).parts
        ),
        "native goldens": golden_programs(folder("goldens")),
        "documentation": documented_programs(folder("documentation")),
        "malformed text": malformed_text(folder("malformed")),
        "Unicode edges": unicode_edges(folder("unicode")),
    }


def dump(command, paths):
    output = subprocess.run([*command, *paths], check=True, stdout=subprocess.PIPE, timeout=60).stdout
    # A source line cannot start a line of the dump, so this only finds headers.
    sections = re.split(rb"^file (.*)\n", output, flags=re.M)[1:]
    return dict(zip((os.fsdecode(name) for name in sections[::2]), sections[1::2]))


def first_difference(expected, actual):
    left, right = expected.split(b"\n"), actual.split(b"\n")
    for line, (wanted, found) in enumerate(zip(left, right), 1):
        if wanted != found:
            return line, wanted, found
    return min(len(left), len(right)), b"<%d lines>" % len(left), b"<%d lines>" % len(right)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust", type=Path, default=ROOT / "target/debug/necrosis")
    parser.add_argument("--compiler", type=Path, default=ROOT / "compiler/target/release/necrosis")
    arguments = parser.parse_args()

    failed = False
    with tempfile.TemporaryDirectory() as directory:
        groups = corpus(Path(directory))
        for stage in STAGES:
            for group, paths in groups.items():
                if not paths:
                    sys.exit(f"no programs in the corpus group: {group}")
                names = [str(path) for path in paths]
                expected = dump([arguments.rust, "dump", stage], names)
                actual = dump([arguments.compiler, stage], names)
                if set(expected) != set(names):
                    sys.exit(f"{stage}: the Rust dump does not list every program")
                different = [name for name in names if expected[name] != actual.get(name)]
                print(f"{stage}: {group}: {len(names) - len(different)} of {len(names)} match")
                for name in different[:3]:
                    line, wanted, found = first_difference(expected[name], actual.get(name, b""))
                    print(f"  {name}, dump line {line}\n    Rust:     {wanted!r}\n    Necrosis: {found!r}")
                failed |= bool(different)
    return failed


if __name__ == "__main__":
    sys.exit(main())
