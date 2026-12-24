"""Compare programs from the native backend in Necrosis with the Rust compiler's.

Both builds of a program must print the same and end the same way, in debug and
release mode. The programs are the native goldens, written cases for the limits of
the machine code, and random ones. A golden that the backend refuses is counted, and
the script fails if fewer are compared than before.
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import platform
import random
import subprocess
import sys
import tempfile

import compiler_projects

ROOT = Path(__file__).resolve().parent.parent
RUNTIME = ROOT / "bootstrap/src/runtime.h"
LEAST_GOLDENS = 67
RANDOM_PROGRAMS = 60
MODES = ([], ["--release"])
# Prints the C runtime, which the bootstrap compiler keeps as lines of text.
RUNTIME_WRITER = r"""
#include <stdio.h>
#include "%s"
int main(void) {
    puts("#include <errno.h>\n#include <float.h>\n#include <inttypes.h>\n#include <math.h>\n"
         "#include <stddef.h>\n#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\n"
         "#include <string.h>\n#pragma STDC FP_CONTRACT OFF");
    for (size_t i = 0; i < sizeof runtime_lines / sizeof *runtime_lines; ++i) puts(runtime_lines[i]);
}
"""

LOWEST = "(-9223372036854775807 - 1)"
HIGHEST = "9223372036854775807"
# The language writes floats without an exponent.
LARGE = f"1{'0' * 308}.0"
SMALL = f"0.{'0' * 323}5"
# Each of these ends a debug build with a lesion.
OVERFLOWS = {
    "add": f"n({HIGHEST}) + n(1)",
    "add-low": f"n({LOWEST}) + n(-1)",
    "sub": f"n({LOWEST}) - n(1)",
    "sub-high": f"n({HIGHEST}) - n(-1)",
    "mul": "n(4294967296) * n(2147483648)",
    "mul-low": f"n({LOWEST}) * n(-1)",
    "mul-wide": "n(4294967296) * n(4294967296)",
    "div": f"n({LOWEST}) / n(-1)",
    "neg": f"-n({LOWEST})",
    "div-zero": "n(1) / n(0)",
    "rem-zero": "n(1) % n(0)",
}
NUMBER = "rite n(value: int) -> int { return value; }\n"


def written():
    cases = {
        f"overflow-{name}": f"{NUMBER}rite main() {{ io::println(1); io::println({text}); }}"
        for name, text in OVERFLOWS.items()
    }
    cases["products"] = NUMBER + "rite main() {\n" + "".join(
        f"io::println(n({left}) * n({right}));\n"
        for left, right in [
            (HIGHEST, 1), (HIGHEST, -1), (LOWEST, 1), (3037000499, 3037000499),
            (4294967296, -2147483648), (-4294967296, 2147483648), (LOWEST, 0),
        ]
    ) + "}"
    cases["constants"] = "rite main() {\n" + "".join(
        f"io::println({sign}{value});\n"
        for power in range(63) for value in (2**power - 1, 2**power, 2**power + 1) for sign in ("", "-")
    ) + f"io::println({LOWEST}); io::println(-1); io::println(281470681743360); }}"
    for count in (8, 9, 10, 17):
        names = [f"p{index}" for index in range(count)]
        parameters = ", ".join(f"{name}: {'float' if index % 3 == 2 else 'int'}" for index, name in enumerate(names))
        values = ", ".join(f"{index}.5" if index % 3 == 2 else str(index + 1) for index in range(count))
        inner = ", ".join("0.25" if index % 3 == 2 else f"p{index}" for index in range(count))
        cases[f"parameters-{count}"] = (
            f"rite all({parameters}) -> int {{\n"
            + "".join(f"io::println({name});\n" for name in names)
            + f"if p0 > 1 {{ return p0; }}\np0 = 2;\nreturn all({inner}) + p1;\n}}\n"
            + f"rite main() {{ io::println(all({values})); }}"
        ).replace("p0 = 2;\n", "vessel next = 2;\n").replace(f"all({inner})", f"all({inner.replace('p0', 'next', 1)})")
    # The places in this frame are too far for one instruction, and it has many pages.
    slots = 4300
    cases["large-frame"] = (
        "rite change(value: &mut int) { *value = *value + 1; }\nrite deep(n: int) -> int {\n"
        + "".join(f"vessel mut v{index} = n + {index};\nchange(&mut v{index});\n" for index in range(slots))
        + f"if n > 0 {{ return deep(n - 1) + v{slots - 1}; }}\nreturn v0 + v{slots - 1};\n}}\n"
        + "rite main() { io::println(deep(3)); }"
    )
    cases["texts"] = (
        'rite same(a: str, b: str) { io::println(a == b); io::println(a != b); io::println(a < b);\n'
        'io::println(a <= b); io::println(a > b); io::println(a >= b); io::println(a.len()); }\n'
        'rite main() { same("", ""); same("a", "b"); same("雪", "雪"); same("a\\nb", "a\\tb");\n'
        'same("quote \\" slash \\\\", "x"); same("{}", "}{"); same("ab", "abc"); io::print("a"); io::print("b\\n");\n'
        'io::eprintln("problem 🦠"); }'
    )
    cases["floats"] = "rite f(value: float) -> float { return value; }\nrite main() {\n" + "".join(
        f"io::println(f({left}) {operator} f({right}));\n"
        for left, right in [("1.5", "0.1"), ("-0.0", "0.0"), (LARGE, LARGE), (SMALL, "2.0"), ("0.0", "0.0")]
        for operator in ("+", "-", "*", "/", "%", "==", "!=", "<", "<=", ">", ">=")
    ) + "io::println(-f(0.0)); }"
    cases["references"] = (
        "rite swap(a: &mut int, b: &mut int) { vessel kept = *a; *a = *b; *b = kept; }\n"
        "rite text(a: &mut str) { *a = \"after\"; }\nrite read(a: &float) -> float { return *a * 2.0; }\n"
        "rite main() { vessel mut a = 1; vessel mut b = 2; swap(&mut a, &mut b); io::println(a); io::println(b);\n"
        'vessel mut t = "before"; text(&mut t); io::println(t); vessel f = 1.25; io::println(read(&f)); }'
    )
    cases["matches"] = (
        f"rite pick(n: int) -> int {{ match n {{ 0 => {{ return 10; }}, -1 => {{ return 20; }}, {HIGHEST} => {{ return 30; }},\n"
        "4294967296 => { return 40; }, other => { return other; }, } }\n"
        "rite letter(c: char) -> str { return match c { 'a' => \"first\", '🦠' => \"sick\", _ => \"other\", }; }\n"
        f"rite main() {{ io::println(pick(0)); io::println(pick(-1)); io::println(pick({HIGHEST})); io::println(pick(4294967296));\n"
        "io::println(pick(1)); io::println(letter('a')); io::println(letter('🦠')); io::println(letter('b')); }"
    )
    for status in (0, 1, 7, 255, 256, 263, -1):
        cases[f"status-{status}"] = f"rite main() -> int {{ io::println(3); return {status}; }}"
    cases["assertions"] = (
        "rite main() { assert_eq(1, 1); assert_eq(1.5, 1.5); assert_eq(\"a\", \"a\");\n"
        "assert_eq(true, true); assert_eq('a', 'a'); io::println(1); assert_eq(1, 2); }"
    )
    cases["endless"] = "rite down(n: int) -> int { return down(n + 1) + 1; }\nrite main() { io::println(down(0)); }"
    return cases


REFUSED = {
    "record": ("tissue P { x: int, }\nrite main() { vessel p = P { x: 1 }; io::println(p.x); }", "does not support"),
    "vector": ("graft std::collections::Vec;\nrite main() { vessel mut v = Vec::new(); v.push(1); io::println(v.len()); }", "does not support"),
    "joined": ('rite main() { io::println("a" ++ "b"); }', "does not support the operation str_concat"),
    "extern": ('extern "C" rite abs(n: int) -> int;\nrite main() { io::println(abs(-1)); }', "does not support external rites"),
    "no-main": ("rite other() { }", "there is no rite `main`"),
    "lesion": ("rite main() { io::println(missing); }", "with lesions"),
    "type": ('rite main() { vessel n: int = "a"; }', "with lesions"),
}


class Writer:
    """Random programs with every scalar operation."""

    TYPES = ("int", "float", "bool", "char", "str")

    def __init__(self, seed):
        self.random = random.Random(seed)
        self.rites = []

    def literal(self, ty):
        choose = self.random.choice
        if ty == "int":
            return f"({choose([0, 1, 2, 3, -1, -7, 10, 100, 65536, -65537, 2**31, 2**40 + 5, HIGHEST, LOWEST])})"
        if ty == "float":
            return f"({choose(['0.0', '1.0', '-2.5', '0.1', LARGE, '3.0', '-0.0'])})"
        if ty == "bool":
            return choose(["true", "false"])
        if ty == "char":
            return choose(["'a'", "'z'", "'é'", "'🦠'"])
        return choose(['""', '"a"', '"ab"', '"雪"', '"line\\n"'])

    def expression(self, ty, names, depth):
        known = [name for name, kind in names if kind == ty]
        if depth == 0 or self.random.random() < 0.15:
            return self.random.choice(known) if known and self.random.random() < 0.7 else self.literal(ty)
        value = lambda kind: self.expression(kind, names, depth - 1)
        callable_rites = [rite for rite in self.rites if rite[2] == ty]
        if callable_rites and self.random.random() < 0.3:
            name, parameters, _ = self.random.choice(callable_rites)
            return f"{name}({', '.join(value(kind) for kind in parameters)})"
        if ty == "bool":
            if self.random.random() < 0.2:
                return f"(!{value('bool')})"
            if self.random.random() < 0.3:
                return f"({value('bool')} {self.random.choice(['&&', '||'])} {value('bool')})"
            kind = self.random.choice(self.TYPES)
            operators = ["==", "!="] if kind == "bool" else ["==", "!=", "<", "<=", ">", ">="]
            return f"({value(kind)} {self.random.choice(operators)} {value(kind)})"
        if ty in ("int", "float"):
            if ty == "int" and self.random.random() < 0.1:
                return f"{value('str')}.len()"
            if self.random.random() < 0.1:
                return f"(-{value(ty)})"
            operator = self.random.choice(["+", "-", "*", "+", "-", "*", "/", "%"])
            # Most divisors are not zero, so that programs go on.
            right = "3" if ty == "int" and operator in "/%" and self.random.random() < 0.8 else value(ty)
            return f"({value(ty)} {operator} {right})"
        return f"(if {value('bool')} {{ {value(ty)} }} else {{ {value(ty)} }})"

    def program(self):
        lines = []
        for index in range(5):
            parameters = [self.random.choice(self.TYPES) for _ in range(self.random.randrange(1, 12))]
            names = [(f"a{place}", kind) for place, kind in enumerate(parameters)]
            result = self.random.choice(self.TYPES)
            lines.append(f"rite r{index}({', '.join(f'{name}: {kind}' for name, kind in names)}) -> {result} {{")
            for place in range(3):
                kind = self.random.choice(self.TYPES)
                lines.append(f"    vessel mut v{place} = {self.expression(kind, names, 2)};")
                names.append((f"v{place}", kind))
            lines.append(f"    for i in 0..{self.random.randrange(4)} {{")
            changed, kind = names[-1]
            lines.append(f"        if {self.expression('bool', names + [('i', 'int')], 1)} {{ continue; }}")
            lines.append(f"        {changed} = {self.expression(kind, names + [('i', 'int')], 2)};")
            lines.append("    }")
            # A vessel that is never read is a lesion.
            lines += [f"    io::println({name});" for name, _ in names[-3:]]
            lines.append(f"    return {self.expression(result, names, 2)};\n}}")
            self.rites.append((f"r{index}", parameters, result))
        lines.append("rite main() {")
        for name, parameters, _ in self.rites:
            for _ in range(3):
                lines.append(f"    io::println({name}({', '.join(self.literal(kind) for kind in parameters)}));")
        lines.append("}")
        return "\n".join(lines)


class Builds:
    def __init__(self, directory, rust, compiler):
        self.directory = directory
        self.rust = rust.resolve()
        self.compiler = compiler.resolve()
        writer = directory / "writer.c"
        writer.write_text(RUNTIME_WRITER % RUNTIME)
        subprocess.run(["cc", writer, "-o", directory / "writer"], check=True)
        source = directory / "runtime.c"
        source.write_bytes(subprocess.run([directory / "writer"], check=True, stdout=subprocess.PIPE).stdout)
        self.runtime = directory / "runtime.o"
        subprocess.run(["cc", "-std=c11", "-O2", "-c", source, "-o", self.runtime], check=True)

    def native(self, source, output, mode):
        """Why there is no program, or None."""
        folder = self.directory / f"{output.name}-tomes"
        folder.mkdir()
        project = {"program": [("tome", "main", source), *compiler_projects.standard_library()]}
        manifest = compiler_projects.manifest(folder, project)
        found = folder / "program.o"
        built = subprocess.run([self.compiler, "native", manifest, found, *mode], capture_output=True, text=True)
        if built.returncode:
            return built.stdout + built.stderr
        subprocess.run(["cc", found, self.runtime, "-lm", "-o", output], check=True)
        return None

    def reference(self, source, mode):
        built = subprocess.run([self.rust, "build", source, *mode], cwd=source.parent, capture_output=True, text=True)
        if built.returncode:
            raise RuntimeError(f"{source.name}: {built.stdout}{built.stderr}")
        return source.parent / "target" / ("release" if mode else "debug") / source.stem

    def compare(self, source):
        """The reason of a refusal, and the differences."""
        differences = []
        for mode in MODES:
            label = "release" if mode else "debug"
            program = self.directory / f"{source.stem}-{label}"
            refused = self.native(source, program, mode)
            if refused is not None:
                return refused, []
            expected, actual = (
                subprocess.run([path, "one"], capture_output=True, timeout=60, stdin=subprocess.DEVNULL)
                for path in (self.reference(source, mode), program)
            )
            for part in ("returncode", "stdout", "stderr"):
                if getattr(expected, part) != getattr(actual, part):
                    differences.append(
                        f"{source.stem} ({label}): {part} is {getattr(actual, part)!r}, not {getattr(expected, part)!r}"
                    )
        return None, differences


def golden_programs(directory):
    subprocess.run(
        ["cargo", "test", "--locked", "-q", "-p", "necrosis_driver", "--test", "native_goldens"],
        cwd=ROOT, env={**os.environ, "NECROSIS_CORPUS_DIR": str(directory)},
        check=True, stdout=subprocess.DEVNULL,
    )
    return sorted(directory.glob("*.nc"))


def save(directory, programs):
    directory.mkdir()
    paths = []
    for name, text in programs.items():
        paths.append(directory / f"{name}.nc")
        paths[-1].write_text(text)
    return paths


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust", type=Path, default=ROOT / "target/debug/necrosis")
    parser.add_argument("--compiler", type=Path, default=ROOT / "compiler/target/release/necrosis")
    parser.add_argument("--build", nargs=2, type=Path, metavar=("SOURCE", "OUTPUT"),
                        help="build one program with the native backend instead")
    parser.add_argument("--release", action="store_true", help="with --build, let arithmetic wrap")
    parser.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 2) // 2))
    arguments = parser.parse_args()
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        sys.exit("the native backend only writes programs for macOS on ARM64")

    with tempfile.TemporaryDirectory(prefix="necrosis-native-") as name:
        directory = Path(name)
        builds = Builds(directory, arguments.rust, arguments.compiler)
        if arguments.build:
            source, output = (path.resolve() for path in arguments.build)
            return builds.native(source, output, ["--release"] if arguments.release else [])

        goldens = directory / "golden"
        goldens.mkdir()
        groups = {
            "golden": golden_programs(goldens),
            "written": save(directory / "written", written()),
            "random": save(directory / "random", {f"random-{seed}": Writer(seed).program() for seed in range(RANDOM_PROGRAMS)}),
        }
        matched = True
        with ThreadPoolExecutor(arguments.jobs) as pool:
            for group, paths in groups.items():
                compared = 0
                for path, (refused, differences) in zip(paths, pool.map(builds.compare, paths)):
                    if refused is None:
                        compared += 1
                    elif group != "golden" or "native code does not support" not in refused:
                        differences = [f"{path.stem} is refused: {refused.strip()}"]
                    for difference in differences:
                        matched = False
                        print(difference)
                print(f"{group}: {compared} of {len(paths)} programs compared in debug and release mode")
                if group == "golden" and compared < LEAST_GOLDENS:
                    matched = False
                    print(f"at least {LEAST_GOLDENS} goldens must be compared")
        sources = save(directory / "refused", {name: text for name, (text, _) in REFUSED.items()})
        for path, (_, reason) in zip(sources, REFUSED.values()):
            refused = builds.native(path, directory / f"refused-{path.stem}", [])
            if refused is None or reason not in refused:
                matched = False
                print(f"{path.stem}: expected a refusal with {reason!r}, not {refused!r}")
        print(f"refused: {len(sources)} programs")
        return not matched


if __name__ == "__main__":
    sys.exit(main())
