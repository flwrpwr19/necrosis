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
import struct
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


def run(command, timeout=600, **options):
    done = subprocess.run(command, capture_output=True, text=True, timeout=timeout, **options)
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


# Prints the rows of these objects and what `_main` reaches, or why they are refused.
REACHED = """
graft std::collections::Vec;
graft std::env;
graft std::fmt;
graft std::io;
graft macho_read;
graft reach;

rite print_rows(label: str, rows: &Vec[int], size: int) {
    for i in 0..rows.len() / size {
        vessel mut line = label;
        for field in 0..size {
            line = fmt::format("{} {}", line, rows[i * size + field]);
        }
        io::println(line);
    }
}

rite show(paths: &Vec[str]) -> Result[int, str] {
    vessel mut bytes = Vec::new();
    vessel mut parts = Vec::new();
    vessel mut symbols = Vec::new();
    vessel mut names = Vec::new();
    vessel mut fixes = Vec::new();
    vessel mut versions = Vec::new();
    for i in 0..paths.len() {
        vessel start = bytes.len();
        io::read_bytes(paths[i], &mut bytes)?;
        macho_read::read(&bytes, start, bytes.len(), i, &mut parts, &mut symbols, &mut names, &mut fixes, &mut versions)?;
    }
    vessel mut targets = Vec::new();
    vessel mut kept = Vec::new();
    vessel mut outside = Vec::new();
    reach::from_main(&parts, &symbols, &names, &fixes, &mut targets, &mut kept, &mut outside)?;
    print_rows("versions", &versions, 2);
    print_rows("part", &parts, macho_read::PART);
    print_rows("symbol", &symbols, macho_read::SYMBOL);
    print_rows("fix", &fixes, macho_read::FIX);
    print_rows("target", &targets, 1);
    print_rows("kept", &kept, 1);
    for i in 0..names.len() {
        io::println("name " ++ names[i]);
    }
    for i in 0..outside.len() {
        io::println("outside " ++ outside[i]);
    }
    return Ok(0);
}

rite main() {
    vessel paths = env::args();
    match show(&paths) {
        Ok(_) => {},
        Err(reason) => {
            io::println("refused " ++ reason);
        },
    }
}
"""
HELLO = 'graft std::io;\nrite main() { io::println("Hello, World!"); }\n'
TEXTS = """
graft std::collections::Map;
graft std::fmt;

rite main() {
    vessel mut ages = Map::new();
    for word in "one two three two".split(" ") {
        ages.insert(word.uppercase(), word.len());
    }
    match ages.get("TWO") {
        Some(age) => io::println(fmt::format("{} of {}", *age, ages.len())),
        None => {},
    }
}
"""
ROOMS = {"__TEXT,__text": 1, "__TEXT,__const": 2, "__TEXT,__literal4": 2, "__TEXT,__literal8": 2,
         "__TEXT,__literal16": 2, "__TEXT,__cstring": 3, "__DATA,__const": 4, "__DATA,__bss": 5,
         "__DATA,__common": 5}
# As `otool` has them. The longest has no space after it.
KINDS = {"UNSIGND": 0, "BR26": 2, "PAGE21": 3, "PAGOF12": 4, "GOTLDP": 5, "GOTLDPOFFalse": 6}


def reach(program, paths):
    """The rows for these objects, by their labels, or the reason of a refusal as a text."""
    found = {label: [] for label in ("versions", "part", "symbol", "fix", "target", "kept", "name", "outside")}
    for line in run([program, *paths], timeout=5).splitlines():
        label, rest = line.split(" ", 1)
        if label == "refused":
            return rest
        found[label].append(rest if label in ("name", "outside") else [int(word) for word in rest.split()])
    return found


def kept_parts(rows, paths):
    """What is kept, as one row for each part: its file, room, place in the file, size,
    alignment and remainder, its names, and its fixes with the name, file and place that
    each one means."""
    starts = [0]
    for path in paths:
        starts.append(starts[-1] + path.stat().st_size)
    names = {}
    for name, (part, offset, scope, _) in zip(rows["name"], rows["symbol"]):
        names.setdefault(part, []).append((offset, name))

    def meaning(symbol):
        target = rows["target"][symbol][0]
        if target < 0:
            return rows["outside"][-1 - target], None
        return rows["name"][target], rows["part"][rows["symbol"][target][0]][0]

    found = []
    for [part] in rows["kept"]:
        file, room, start, size, alignment, remainder, first, count = rows["part"][part]
        fixes = [(offset, kind, *meaning(symbol), addend)
                 for offset, kind, symbol, addend in rows["fix"][first:first + count]]
        found.append((file, room, 0 if room == 5 else start - starts[file], size, alignment, remainder,
                      sorted(names[part]), fixes))
    return found


def sections_of(path):
    """The sections of an object, with their fields from `otool -l`."""
    found = {}
    for block in run(["otool", "-l", path]).split("Section\n")[1:]:
        fields = dict(line.split(None, 1) for line in block.split("Load command")[0].splitlines())
        found[fields["segname"] + "," + fields["sectname"]] = fields
    return found


def expected_parts(paths):
    """The same rows as `kept_parts` and the names that are outside, from `nm` and `otool`."""
    parts, meanings, outside = {}, {}, set()
    for file, path in enumerate(paths):
        sections = sections_of(path)
        symbols = {}
        own = {}
        for line in run(["nm", "-m", path]).splitlines():
            place, title, name = re.fullmatch(r"([0-9a-f]*) *\(([^)]*)\) .*?(\S+)", line).groups()
            is_own = "non-external" in line
            if title == "undefined":
                continue
            if title == "common":
                key, rank = (file, title, name), int(place, 16)
                parts[key] = [file, 5, 0, rank, 16, 0, [(0, name)], []]
            elif title in ROOMS:
                symbols.setdefault(title, {}).setdefault(int(place, 16), []).append(name)
                key, rank = (file, title, int(place, 16)), 2**63
            else:
                continue
            if is_own:
                own[name] = key
            elif rank > meanings.get(name, (0,))[0]:
                meanings[name] = rank, key
        for title, places in symbols.items():
            section = sections[title]
            base, size = int(section["addr"], 16), int(section["size"], 16)
            alignment = 2**int(section["align"].split("^")[1].split()[0])
            starts = sorted(places)
            for start, end in zip(starts, starts[1:] + [base + size]):
                room = ROOMS[title]
                at = 0 if room == 5 else int(section["offset"]) + start - base
                parts[file, title, start] = [file, room, at, end - start, alignment, start % alignment,
                                             sorted((0, name) for name in places[start]), []]
        title, addend, data = None, 0, path.read_bytes()
        for line in run(["otool", "-rv", path]).splitlines():
            words = line.replace("?( 3)", "quad").split()
            if line.startswith("Relocation information"):
                title = words[2].strip("()")
            elif title in ROOMS and re.fullmatch("[0-9a-f]{8}", words[0]):
                place = int(words[0], 16) + int(sections[title]["addr"], 16)
                if words[4] == "ADDEND":
                    addend = int(words[-1], 16)
                    continue
                if words[4] == "UNSIGND":
                    at = int(sections[title]["offset"]) + int(words[0], 16)
                    [addend] = struct.unpack_from("<q", data, at)
                start = max(start for start in symbols[title] if start <= place)
                target = own.get(words[-1], words[-1])
                parts[file, title, start][7].append((place - start, KINDS[words[4]], target, addend))
                addend = 0

    kept, waiting = set(), [meanings["_main"][1]]
    while waiting:
        key = waiting.pop()
        if key in kept:
            continue
        kept.add(key)
        for place, (offset, kind, target, addend) in enumerate(parts[key][7]):
            if isinstance(target, str) and target not in meanings:
                outside.add(target)
                parts[key][7][place] = (offset, kind, target, None, addend)
                continue
            to = meanings[target][1] if isinstance(target, str) else target
            waiting.append(to)
            name = target if isinstance(target, str) else next(n for n in parts[to][6])[1]
            parts[key][7][place] = (offset, kind, name, to[0], addend)
        parts[key][7].sort()
    return sorted(tuple(parts[key]) for key in kept), sorted(outside, key=str.encode)


def with_first_names(parts):
    """These parts in one order, where each fix means the first name at its target."""
    first = {}
    for part in parts:
        for _, name in part[6]:
            first[part[0], name] = part[6][0][1]
    return sorted((*part[:7], [(offset, kind, first.get((file, name), name), file, addend)
                               for offset, kind, name, file, addend in part[7]]) for part in parts)


@test
def reached(options, directory):
    program = probe(directory, ["macho_read", "reach"], REACHED)
    counts = []
    for title, source in (("hello", HELLO), ("texts", TEXTS)):
        for mode in ([], ["--release"]):
            found, _ = objects(options, directory / (title + "".join(mode)), source, *mode)
            rows = reach(program, found)
            if isinstance(rows, str):
                raise AssertionError(f"{title} is refused: {rows}")
            kept = kept_parts(rows, found)
            expected, outside = expected_parts(found)
            check(with_first_names(kept), with_first_names(expected), f"the parts of {title}")
            check(rows["outside"], outside, f"the system names of {title}")
            check(rows["kept"], sorted(rows["kept"]), f"the order of the parts of {title}")
            names = {name for part in kept for _, name in part[6]}
            check("_necrosis_rt_map_insert" in names, title == "texts", f"that {title} has a map")
            check("_necrosis_rt_c_map_insert" in names and title == "hello", False, "that hello has the map of C")
            counts.append(f"{title} {len(kept)} of {len(rows['part'])}")
    return ", ".join(counts)


def compiled(directory, name, source, *flags):
    """An object that the C compiler makes from this source."""
    path = directory / f"{name}.o"
    run(["cc", "-x", "c", "-c", "-", "-o", path, *flags], input=source)
    return path


CALLS_ALL = "int shared(void); int main(void) { return shared(); }"


@test
def common(options, directory):
    program = probe(directory, ["macho_read", "reach"], REACHED)
    found, _ = objects(options, directory / "state", TEXTS)
    rows = reach(program, found)
    states = [part for part in kept_parts(rows, found) if (0, "_necrosis_state") in part[6]]
    check([part[1:7] for part in states], [(5, 0, 208, 16, 0, [(0, "_necrosis_state")])], "the state")
    held = [symbol for symbol, name in enumerate(rows["name"]) if name == "_necrosis_state"]
    check(len(held) > 1, True, "that more than one object has the state")
    check(len({rows["target"][symbol][0] for symbol in held}), 1, "the symbols that the state means")

    small = compiled(directory, "small", "int shared[4]; int main(void) { return shared[0]; }", "-fcommon")
    large = compiled(directory, "large", "int shared[9];", "-fcommon")
    defined = compiled(directory, "defined", "int shared[2];", "-fno-common")
    for paths, size in (((small, large), 36), ((large, small), 36), ((small, defined, large), 8),
                        ((defined, small), 8)):
        parts = kept_parts(reach(program, paths), paths)
        check([part[3] for part in parts if (0, "_shared") in part[6]], [size],
              f"the sizes in {[path.stem for path in paths]}")


@test
def meanings(options, directory):
    """What names mean across objects, and what is no error."""
    program = probe(directory, ["macho_read", "reach"], REACHED)
    main = compiled(directory, "main", CALLS_ALL)
    shared = compiled(directory, "shared", "int shared(void) { return 1; }"
                      "int nowhere(void); int dropped(void) { return nowhere(); }")
    own = compiled(directory, "own", "static int shared(void) { return 2; } int (*const pointer)(void) = shared;")
    rows = reach(program, [main, own, shared])
    check(rows["outside"], [], "the names outside, where only a dropped rite uses one")
    check([part[0] for part in kept_parts(rows, [main, own, shared])], [0, 2], "the files that are used")
    check(reach(program, [main])["outside"], ["_shared"], "the names outside")
    order = compiled(directory, "order", "int b(void), a(void), B(void), ab(void);"
                     "int main(void) { return b() + a() + B() + ab() + b(); }")
    check(reach(program, [order])["outside"], ["_B", "_a", "_ab", "_b"], "the order of the names outside")

    # Without the flag, a section is one part.
    whole = compiled(directory, "whole", "int unused(void) { return 1; } int main(void) { return 0; }")
    check(len(reach(program, [whole])["part"]), 2, "the parts of an object that can be cut")
    data = bytearray(whole.read_bytes())
    data[24:28] = bytes(4)
    whole.write_bytes(data)
    rows = reach(program, [whole])
    check(len(rows["part"]), 1, "the parts of an object that cannot be cut")
    check([row[1] > 0 for row, name in zip(rows["symbol"], rows["name"]) if name == "_main"], [True],
          "that main has a place in its part")

    # An addend with a sign, and one in a pointer.
    source = "extern char all[]; char *const at = all - 24; static int own[9];" \
             "void set(int at) { own[at] = 1; } int main(void) { return own[5]; }"
    added = compiled(directory, "added", source, "-O2")
    data = bytearray(added.read_bytes())
    first = int(sections_of(added)["__TEXT,__text"]["reloff"])
    count = int(sections_of(added)["__TEXT,__text"]["nreloc"])
    changed = 0
    for at in range(first, first + count * 8, 8):
        if data[at + 7] >> 4 == 10:
            field(data, at + 4, 2**24 - 4096, 3)
            changed += 1
    added.write_bytes(data)
    addends = [addend for _, kind, _, addend in reach(program, [added])["fix"] if addend != 0]
    check((changed > 0, sorted(addends)), (True, [-4096] * changed + [-24]), "the addends")

    again = compiled(directory, "again", "int shared(void) { return 3; }")
    check(reach(program, [main, shared, again]), "two definitions of _shared", "for two definitions")
    check(reach(program, [shared]), "no definition of _main", "without a main")
    check(reach(program, []), "no definition of _main", "without objects")


def field(data, at, value, size=4):
    data[at:at + size] = value.to_bytes(size, "little")


@test
def damaged(options, directory):
    program = probe(directory, ["macho_read", "reach"], REACHED)
    found, _ = objects(options, directory / "hello", HELLO)
    whole = found[1].read_bytes()
    path = directory / "damaged.o"

    def result(data):
        path.write_bytes(data)
        return reach(program, [found[0], path, found[2]])

    check(isinstance(result(whole), dict), True, "that the whole object is read")
    for size in (0, 3, 31, 100, len(whole) // 2, len(whole) - 1):
        result(whole[:size])
    for size in (0, 3, 31, 100, len(whole) // 2):
        check(isinstance(result(whole[:size]), str), True, f"that {size} bytes are refused")

    # The commands, and then the relocations, symbols and names, which come after the bytes.
    sections = sections_of(found[1])
    tables = int(sections["__TEXT,__text"]["reloff"])
    generator = random.Random(1)
    refused = 0
    for start, end in ((0, 1000), (tables, len(whole))):
        for _ in range(200):
            data = bytearray(whole)
            for _ in range(4):
                data[generator.randrange(start, end)] = generator.randrange(256)
            refused += isinstance(result(data), str)

    # The first section is that of the code. Its row is after the header and the segment.
    code, first = 32 + 72, tables
    commands = whole.index(struct.pack("<II", 2, 24), 32)
    symbols, count, names, size = struct.unpack_from("<4I", whole, commands + 8)
    cases = (
        ("the alignment", code + 52, 63, 4), ("the size", code + 40, 2**63, 8),
        ("the address", code + 32, 2**64 - 4, 8), ("the place", code + 48, 2**32 - 1, 4),
        ("the relocations", code + 60, 2**32 - 1, 4), ("the sections", 32 + 64, 2**32 - 1, 4),
        ("the commands", 16, 2**32 - 1, 4), ("the size of the commands", 20, 2**32 - 1, 4),
        ("an empty command", 32 + 4, 0, 4), ("the symbols", commands + 12, 2**32 - 1, 4),
        ("the names", commands + 20, 2**32 - 1, 4), ("the size of the names", commands + 20, size // 2, 4),
        ("the name of a symbol", symbols, size, 4), ("the section of a symbol", symbols + 5, 200, 1),
        ("the place of a symbol", symbols + 8, 2**63, 8), ("the place of a relocation", first, 2**31, 4),
        ("a relocation twice", first, struct.unpack_from("<I", whole, first + 8)[0], 4),
        ("the symbol of a relocation", first + 4, 2**24 - 1, 3),
        ("two sections in one place", code + 80 + 48, struct.unpack_from("<I", whole, code + 48)[0], 4),
    )
    for title, at, value, width in cases:
        data = bytearray(whole)
        field(data, at, value, width)
        check(isinstance(result(data), str), True, f"that {title} is refused")
    # The last name goes on to the end of the object.
    data = bytearray(whole)
    data[names + size - 8:names + size] = b"a" * 8
    field(data, symbols, size - 4)
    check(result(data), "a name without an end, or a very long one", "for a name without an end")
    return f"{refused} of 400 refused"


@test
def strange(options, directory):
    program = probe(directory, ["macho_read", "reach"], REACHED)
    cases = (
        ("data", "int number = 5; int main(void) { return number++; }", "__DATA,__data"),
        ("thread", "_Thread_local int number = 5; int main(void) { return number++; }", "__DATA,__thread"),
        ("weak", "__attribute__((weak)) int other(void) { return 1; } int main(void) { return other(); }", "_other"),
        ("weak_name", "__attribute__((weak)) int other(void); int main(void) { return other && other(); }", "_other"),
        ("address", "int main(int count, char **words) { char text[9]; return text[count] = words[0][0]; }",
         "__", "-fsanitize=address"),
        ("start", "int main(void) { return 0; } __attribute__((constructor)) static void start(void) {}", "__DATA,__mod_init_func"),
        ("used", "int main(void) { return 0; } __attribute__((used)) static void found_by_name(void) {}", "_found_by_name"),
        ("hidden", "__attribute__((visibility(\"hidden\"))) int other(void) { return 1; } int main(void) { return other(); }", "_other"),
        ("letters", "int \u00e4(void) { return 1; } int main(void) { return \u00e4(); }", "a name with the byte 195"),
    )
    for name, source, expected, *flags in cases:
        reason = reach(program, [compiled(directory, name, source, *flags)])
        check(isinstance(reason, str) and expected in reason, True, f"that {name} is refused for {expected}, with {reason!r}")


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
