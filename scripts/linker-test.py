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
    """Build a program with our backend. Gives its object, the one of the runtime, and
    what the C compiler links them to."""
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
    check([path.name for path in found], ["tome-0.o", "tome-1.o"], "the objects")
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
        program, runtime = found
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
        # C's name is that of an entry that shares the streams and then calls the rite.
        own = next(name for start, name in calls if start == unused and name.startswith("_necrosis_rite_"))
        rite = next(place for place in starts if own in symbols[place])
        check((rite, own) in calls, True, f"that {own} calls itself")
        others = [place for place in starts if place not in (unused, rite)]
        check(any((place, name) in calls for place in others for name in symbols[place]), True,
              "that a rite that is used calls itself")
        main = next(place for place in starts if "_main" in symbols[place])
        check(any(name.startswith("_necrosis_rite_") for start, name in calls if start == main), True,
              "that main calls a rite")

        whole, dropped = folder / "whole", folder / "dropped"
        run(["cc", *found, "-o", whole])
        run(["cc", "-Wl,-dead_strip", *found, "-o", dropped])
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
    check([part[1:7] for part in states], [(5, 0, 320, 16, 0, [(0, "_necrosis_state")])], "the state")

    small = compiled(directory, "small", "int shared[4]; int main(void) { return shared[0]; }", "-fcommon")
    large = compiled(directory, "large", "int shared[9];", "-fcommon")
    defined = compiled(directory, "defined", "int shared[2];", "-fno-common")
    for paths, size in (((small, large), 36), ((large, small), 36), ((small, defined, large), 8),
                        ((defined, small), 8)):
        rows = reach(program, paths)
        parts = kept_parts(rows, paths)
        held = [symbol for symbol, name in enumerate(rows["name"]) if name == "_shared"]
        check(len(held), len(paths), "how many objects have the name")
        check(len({rows["target"][symbol][0] for symbol in held}), 1, "the symbols that the name means")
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
        return reach(program, [found[0], path])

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


@test
def versions(options, directory):
    """The version of a program is the greatest of all objects, in any order, and so is that of the kit."""
    program = probe(directory, ["macho_read", "reach"], REACHED)
    main = compiled(directory, "main", CALLS_ALL, "-mmacosx-version-min=11.0")
    shared = compiled(directory, "shared", "int shared(void) { return 1; }", "-mmacosx-version-min=13.0")
    data = bytearray(main.read_bytes())
    at = 32
    while struct.unpack_from("<I", data, at)[0] != 50:
        at += struct.unpack_from("<I", data, at + 4)[0]
    field(data, at + 16, 99 << 16)
    main.write_bytes(data)
    for paths in ((main, shared), (shared, main)):
        check(reach(program, paths)["versions"], [[13 << 16, 99 << 16]], f"the versions of {[path.stem for path in paths]}")


@test
def cut_code(options, directory):
    program = probe(directory, ["macho_read", "reach"], REACHED)
    path = compiled(directory, "main", "int main(void) { return 0; }")
    data = bytearray(path.read_bytes())
    [size] = struct.unpack_from("<Q", data, 32 + 72 + 40)
    for less in (1, 2, 3):
        field(data, 32 + 72 + 40, size - less, 8)
        path.write_bytes(data)
        check(reach(program, [path]), "the section __TEXT,__text with instructions between words",
              f"for code that is {less} bytes shorter")


# Has arguments, input, a map and a lesion.
WORDS = """
graft std::collections::Map;
graft std::env;
graft std::fmt;
graft std::io;

rite main() -> Result[void, str] {
    vessel arguments = env::args();
    vessel text = io::read_all()?;
    vessel mut lengths = Map::new();
    for word in text.trim().split(" ") {
        lengths.insert(word.uppercase(), word.len());
    }
    for i in 0..arguments.len() {
        match lengths.get(arguments[i]) {
            Some(length) => io::println(fmt::format("{} has {} of {}", arguments[i], *length, lengths.len())),
            None => io::println("no " ++ arguments[i]),
        }
    }
    io::eprintln(arguments[arguments.len()]);
    return Ok(());
}
"""
RITES = 3000


def many_rites():
    """A program with many rites, of which each calls the next."""
    lines = ["graft std::io;"]
    for number in range(RITES):
        lines.append(f"rite step_{number}(n: int) -> int {{\n    if n < 0 {{\n        return {number};\n    }}\n"
                     f"    return step_{number + 1}(n * 3 % 1000) + {number};\n}}")
    lines.append(f"rite step_{RITES}(n: int) -> int {{\n    return n;\n}}")
    lines.append("rite main() {\n    io::println(step_0(7));\n}")
    return "\n\n".join(lines) + "\n"


# Pointers on more than two pages, to places in constants and to system names, and zeroed
# bytes with a large alignment.
PLACES = 6000
PIECES = """
#include <stdio.h>
#include <string.h>
static const int values[%d] = { %s };
static const int *const table[] = { %s };
static unsigned long (*const measures[])(const char *) = { strlen, strlen };
static _Alignas(4096) int zeroed[3000];
int shared[5];
int main(int count, char **words) {
    long sum = 0;
    for (int i = 0; i < %d; ++i) {
        zeroed[i %% 3000] += *table[i] * count;
        sum += zeroed[i / 2] + i;
    }
    shared[count %% 5] = count;
    printf("%%ld %%d %%lu %%lu %%s\\n", sum, shared[count %% 5], (unsigned long)zeroed %% 4096,
           measures[count %% 2](words[count - 1]), memchr("some text", 't', 9) ? "found" : "missing");
    return 3;
}
""" % (PLACES, ", ".join(str(place * 7 % 1000) for place in range(PLACES)),
       ", ".join(f"values + {place}" for place in range(PLACES)), PLACES)


def linked(options, output, paths):
    """Link objects with our linker. The driver makes a program executable, and here we do."""
    run([options.compiler, "link", output, *paths])
    output.chmod(0o755)
    return output


def programs(options, directory):
    """Objects of some programs, by a name, with the arguments and the input for a run."""
    for title, source, mode, arguments, given in (
            ("hello", HELLO, [], [], ""), ("hello_release", HELLO, ["--release"], [], ""),
            ("words", WORDS, [], ["TWO", "four", "THREE"], "one two three two\n"),
            ("words_release", WORDS, ["--release"], ["TWO"], "two\n"),
            ("rites", many_rites(), [], [], "")):
        found, _ = objects(options, directory / title, source, *mode)
        yield title, found, arguments, given
    folder = directory / "pieces"
    folder.mkdir()
    for flag in ("-O0", "-O2"):
        yield "pieces" + flag, [compiled(folder, "pieces" + flag, PIECES, "-fcommon", flag)], ["some", "words"], ""


def behaviour(path, arguments, given):
    done = subprocess.run([path, *arguments], input=given, capture_output=True, text=True, timeout=60)
    return done.returncode, done.stdout, done.stderr


@test
def links(options, directory):
    codes = {}
    for title, paths, arguments, given in programs(options, directory):
        ours = linked(options, directory / f"{title}-ours", paths)
        theirs = directory / f"{title}-theirs"
        run(["cc", *paths, "-o", theirs])
        expected = behaviour(theirs, arguments, given)
        check(behaviour(ours, arguments, given), expected, f"what {title} does")
        codes[title] = expected[0]
        if title == "rites":
            size = int(sections_of(ours)["__TEXT,__text"]["size"], 16)
            check(size > 16384, True, f"that {size} bytes of code are more than a page")
            check(sum("_necrosis_rite_" in name for found in code_symbols(ours).values() for name in found) >= RITES, True,
                  "that all rites have a symbol")
        elif title == "words":
            check("index out of bounds" in expected[2], True, "that words has a lesion")
    check((codes["hello"], codes["words"] != 0, codes["pieces-O2"]), (0, True, 3), "the exit codes")


@test
def accepted(options, directory):
    for title, paths, arguments, given in programs(options, directory):
        path = linked(options, directory / f"{title}-ours", paths)
        before = behaviour(path, arguments, given)
        run(["codesign", "--verify", "--strict", path])
        run(["dyld_info", "-validate_only", path])
        check("_main" in run(["nm", path]), True, f"that {title} has a symbol for main")
        run(["otool", "-l", path])
        signed = subprocess.run(["codesign", "-dv", path], capture_output=True, text=True, timeout=60)
        check("(adhoc,linker-signed)" in signed.stderr, True, f"the signature of {title}, {signed.stderr!r}")

        stripped = directory / f"{title}-stripped"
        shutil.copy(path, stripped)
        run(["strip", "-x", stripped])
        run(["codesign", "--verify", "--strict", stripped])
        check(behaviour(stripped, arguments, given), before, f"what {title} does after strip")


def ranges(path, others=()):
    """The names of the symbols of a program that are local, external and undefined, by the
    ranges in `LC_DYSYMTAB`, where local ones may have `others` as their sort."""
    data = path.read_bytes()
    tables = {}
    at = 32
    for _ in range(struct.unpack_from("<I", data, 16)[0]):
        command, size = struct.unpack_from("<2I", data, at)
        tables[command] = struct.unpack_from(f"<{(size - 8) // 4}I", data, at + 8)
        at += size
    symbols, count, names, _ = tables[2]
    rows = []
    for place in range(symbols, symbols + count * 16, 16):
        name, sort = struct.unpack_from("<IB", data, place)
        rows.append((data[names + name:data.index(0, names + name)].decode(), sort))
    local, local_count, external, external_count, undefined, undefined_count = tables[11][:6]
    check((local, external, undefined, undefined + undefined_count),
          (0, local_count, local_count + external_count, count), "the ranges, which have all symbols in order")
    found = []
    for start, end, sorts in ((local, external, (14, *others)), (external, undefined, (15,)), (undefined, count, (1,))):
        check({sort for _, sort in rows[start:end]} <= set(sorts), True, f"that {rows[start:end]} have the sorts {sorts}")
        found.append([name for name, _ in rows[start:end]])
    return found


@test
def names(options, directory):
    """Others only see `_main`. The other names stay for debuggers, up to `strip -x`."""
    for title, paths, _, _ in programs(options, directory):
        path = linked(options, directory / f"{title}-ours", paths)
        local, external, undefined = ranges(path)
        check(external, ["_main"], f"the external names of {title}")
        check(sorted(undefined), sorted(run(["nm", "-u", path]).split()), f"the undefined names of {title}")
        if not title.startswith("pieces"):
            check("_necrosis_rt_print_str" in local or title == "rites", True, f"that {title} has the names of the runtime")
            check(any(name.startswith("_necrosis_rite_") for name in local), True, f"that {title} has the names of its rites")
        run(["strip", "-x", path])
        # `strip` leaves an entry of its own for debuggers, which it calls `radr://5614542`.
        local, external, _ = ranges(path, (60,))
        check((set(local) - {"radr://5614542"}, external), (set(), ["_main"]), f"the names of {title} after strip")


# What our Hello World has after `strip -x`. The one in C has 33,464 bytes, and that stays the
# goal. The code of both fits into the same pages of 16 kB. The 256 bytes more are names: ours
# asks the system for `__error`, `__poll_nocancel`, `__write_nocancel`, `fwrite`, `isatty`,
# `malloc` and `memcpy`, and each takes about 50 bytes in the tables of the program. Each has
# its use when Hello World prints: for the terminal, a full pipe, an interrupted write, and
# the streams of C. So none of them can go without a loss.
SMALLEST = 33_720


@test
def small(options, directory):
    sizes = []
    for mode in ([], ["--release"]):
        folder = directory / ("release" if mode else "debug")
        found, _ = objects(options, folder, HELLO, *mode)
        path = linked(options, folder / "ours", found)
        run(["strip", "-x", path])
        sizes.append(path.stat().st_size)
    check(max(sizes) <= SMALLEST, True, f"that {sizes} bytes are at most {SMALLEST}")
    return f"{max(sizes)} bytes"


@test
def driver(options, directory):
    """The driver has our compiler link a program, to the same one as from its objects."""
    for mode in ([], ["--release"]):
        folder = directory / ("release" if mode else "debug")
        found, built = objects(options, folder, DROPPABLE, *mode)
        theirs = built.read_bytes()
        environment = {**os.environ, "NECROSIS_OWN_COMPILER": str(options.compiler),
                       "NECROSIS_CACHE_DIR": str(folder / "cache")}
        # With one, the C compiler links.
        environment.pop("CC", None)
        run([BUILDER, "build", "program.nc", "--backend", "own", *mode], cwd=folder, env=environment)
        ours = linked(options, folder / "ours", found)
        check(built.read_bytes() == theirs, False, "that the C compiler gives the same program")
        check(built.read_bytes() == ours.read_bytes(), True, "that the driver gives the same program")
        check(behaviour(built, [], ""), (0, PRINTED, ""), "what it does")

    output = directory / "output"
    for more in (["--runtime", "--link", "a.o"], ["--link", "a.o", "--runtime"], ["--link"],
                 ["--target", "x86_64-unknown-linux-gnu", "--link", "a.o"],
                 ["--link", "a.o", "--target", "x86_64-unknown-linux-gnu"]):
        done = subprocess.run([options.compiler, "native", "missing", output, *more], capture_output=True, text=True, timeout=60)
        check((done.returncode, "--link OBJECT" in done.stderr), (2, True), f"the exit code and usage for {more}")


def uuid(path):
    return re.search(r"uuid (\S+)", run(["otool", "-l", path])).group(1)


@test
def system(options, directory):
    """Programs run from macOS 12 on. The kit is newer: for one before 13, macOS runs them slower."""
    found, _ = objects(options, directory, HELLO)
    commands = run(["otool", "-l", linked(options, directory / "ours", found)])
    check(re.findall(r"^ +(minos|sdk) (\S+)$", commands, re.M), [("minos", "12.0"), ("sdk", "13.0")], "the system and the kit")


@test
def same(options, directory):
    hello, _ = objects(options, directory / "hello", HELLO)
    other, _ = objects(options, directory / "other", HELLO.replace("World", "There"))
    first = linked(options, directory / "first", hello)
    second = linked(options, directory / "second", hello)
    third = linked(options, directory / "third", other)
    check(first.read_bytes() == second.read_bytes(), True, "that two links give the same bytes")
    check(uuid(first) != uuid(third), True, "that another program has another UUID")


@test
def known(options, directory):
    """Our list has every system name that the runtime uses."""
    text = (ROOT / "compiler/src/link.nc").read_text()
    listed = {"_" + name for name in re.search(r'SYSTEM_NAMES: str = "([^"]*)"', text).group(1).split(" ")}
    found, _ = objects(options, directory / "hello", HELLO)
    used = set(run(["nm", "-u", found[1]]).split())
    check(sorted(used - listed - {"_necrosis_state"}), [], "the names that are not in the list")
    return f"{len(used & listed)} of {len(listed)} names are used"


@test
def declared(options, directory):
    """A program can declare a rite of the system itself."""
    source = 'extern "C" rite labs(n: int) -> int;\nrite main() { io::println(labs(-3)); }\n'
    found, _ = objects(options, directory / "program", source)
    check(behaviour(linked(options, directory / "ours", found), [], ""), (0, "3\n", ""), "what it does")


def assembled(directory, name, lines, word=None):
    """An object with this code, whose rites can move. With `word`, a pair, the first of these
    words in it becomes the second."""
    path = directory / f"{name}.o"
    source = [".build_version macos, 12, 0", ".text", ".globl _main", ".p2align 2", *lines, ".subsections_via_symbols"]
    run(["cc", "-x", "assembler", "-c", "-", "-o", path], input="\n".join(source) + "\n")
    if word:
        before, after = (struct.pack("<I", value) for value in word)
        data = path.read_bytes()
        section = sections_of(path)["__TEXT,__text"]
        start, size = int(section["offset"]), int(section["size"], 16)
        code = data[start:start + size]
        check(code.count(before), 1, f"how often {name} has the word {word[0]:#x}")
        path.write_bytes(data[:start] + code.replace(before, after) + data[start + size:])
    return path


CONSTANT = [".section __TEXT,__const", ".p2align 3", ".long 7", "_number: .quad 7"]


@test
def runs_on(options, directory):
    """Code that goes on after its end needs the code that came next in its object."""
    ends = ["_g:", "ret"]
    unused = ["_f:", "mov w0, #5", *ends]
    # In all of these, nothing uses `_f`, unless `_main` does.
    refused = {
        "plain": ["_main:", "mov w0, #0", *unused],
        "nop": ["_main:", "ret", "nop", *unused],
        "conditional": ["_main:", "ret", "1: mov w0, #3", "cbz w0, 1b", *unused],
        "equal": ["_main:", "ret", "1: mov w0, #3", "b.eq 1b", *unused],
        "last": ["_f:", "ret", "_main:", "mov w0, #0"],
        "last_symbol": ["_main:", "mov w0, #0", "_end:"],
        "other_section": ["_main:", "mov w0, #0", *CONSTANT],
        "used": ["_main:", "b _h", *unused, "_h:", "mov w0, #0", "_unused:", "ret"],
    }
    for name, lines in refused.items():
        path = assembled(directory, name, lines)
        done = subprocess.run([options.compiler, "link", directory / name, path], capture_output=True, text=True, timeout=60)
        culprit = "_h" if name == "used" else "_main"
        check((done.returncode, f"the code of {culprit}, which runs on" in done.stderr), (3, True), f"that {name} is refused, with {done.stderr!r}")
    # The next one is there, or nothing goes on. The exit code shows that the right code ran.
    accepted = {
        "kept": (["_main:", "cbz wzr, 1f", "bl _f", "1: mov w0, #0", "_f:", "mov w0, #5", "ret"], 5),
        "jump": (["_main:", "b _g", "_f:", "ret", "_g:", "mov w0, #7", "ret"], 7),
        "register": (["_main:", "mov w0, #8", "br x30", *unused], 8),
        "trap": (["_main:", "mov w0, #9", "ret", "brk #1", *unused], 9),
        "zeros": (["_main:", "mov w0, #10", "ret", ".long 0", *unused], 10),
        "call": (["_main:", "mov w0, #11", "ret", "bl _g", *unused], 11),
        "call_register": (["_main:", "mov w0, #12", "ret", "blr x8", *unused], 12),
    }
    for name, (lines, code) in accepted.items():
        path = assembled(directory, name, lines)
        program = linked(options, directory / name, [path])
        check(behaviour(program, [], ""), (code, "", ""), f"what {name} does")


# Where the linker starts each rite, at a multiple of this.
LINE = 64


@test
def lines(options, directory):
    """Each rite starts a line, so that its speed does not depend on the code before it."""
    def places(path):
        return {name: place for place, found in code_symbols(path).items() for name in found}

    for title, paths, _, _ in programs(options, directory):
        found = places(linked(options, directory / f"{title}-ours", paths))
        check([name for name, place in found.items() if place % LINE], [], f"the names in {title} inside of a line")
    # What `_main` runs on into has to come right after it.
    code = ["_main:", "cbz wzr, 1f", "bl _f", "1: mov w0, #0", "_f:", "mov w0, #5", "ret", "_g:", "ret"]
    found = places(linked(options, directory / "on", [assembled(directory, "on", code)]))
    check((found["_main"] % LINE, found["_f"] - found["_main"]), (0, 12), "the places of code that runs on")
    # A part keeps the distance from its alignment, if it had one.
    code = [".p2align 4", "_g:", "nop", "ret", "_main:", "b _g"]
    found = places(linked(options, directory / "distance", [assembled(directory, "distance", code)]))
    check((found["_g"] % LINE, found["_main"] % LINE), (0, 8), "the places in aligned code")
    # The same with the alignment of a line and more, where `_f` is dropped.
    for power in (6, 7, 8):
        size = 1 << power
        code = [f".p2align {power}", "_f:", "nop", "ret", "_main:", "b _g", "_g:", "ret"]
        found = places(linked(options, directory / f"alone{power}", [assembled(directory, f"alone{power}", code)]))
        check(("_f" in found, found["_main"] % size, found["_g"] % size), (False, 8, 12), f"the places in code aligned to {size}")
        # `_main` runs on into `_h`, which jumps to `_g`.
        code = [f".p2align {power}", "_f:", "nop", "ret", "_main:", "cbz wzr, 1f", "bl _h", "1: mov w0, #0", "_h:", "mov w0, #5", "b _g", "_g:", "ret"]
        path = linked(options, directory / f"on{power}", [assembled(directory, f"on{power}", code)])
        found = places(path)
        check(("_f" in found, found["_main"] % size, found["_h"] - found["_main"], found["_g"] % size), (False, 8, 12, 28), f"the places of code aligned to {size} that runs on")
        check(behaviour(path, [], ""), (5, "", ""), f"what code aligned to {size} does")


@test
def hidden(options, directory):
    """The assembler gives no relocation to a jump to a label of its own, even if that is in
    another part. The linker cannot see where such a jump goes after the parts move."""
    # `_f` is dropped, and `Lx` with it.
    after = ["ret", "_f:", "mov w0, #5", "ret", ".p2align 4", "Lx: ret", ".long 0, 0, 0"]
    uses = {
        "b": "b Lx", "bl": "bl Lx", "equal": "b.eq Lx", "consistent": ".inst 0x54000090",
        "zero": "cbz w0, Lx", "zero_long": "cbz x0, Lx", "not_zero": "cbnz w0, Lx", "not_zero_long": "cbnz x0, Lx",
        "bit": "tbz w0, #3, Lx", "bit_long": "tbz x0, #40, Lx", "not_bit": "tbnz w0, #3, Lx", "not_bit_long": "tbnz x0, #40, Lx",
        "address": "adr x0, Lx", "odd_address": ".inst 0x70000060", "page": ".inst 0x90000000",
        "load": "ldr w0, Lx", "load_long": "ldr x0, Lx", "load_signed": "ldrsw x0, Lx", "prefetch": "prfm pldl1keep, Lx",
        "load_single": "ldr s0, Lx", "load_double": "ldr d0, Lx", "load_quad": "ldr q0, Lx",
        # `cbgt` and `cbge`, `cbbgt` and `cbhgt`, and `cbgt` and `cbne` with a number. Not every
        # assembler knows them.
        "compare": ".inst 0x74010080", "compare_long": ".inst 0xf4210080", "compare_byte": ".inst 0x74018080", "compare_half": ".inst 0x7401c080",
        "compare_number": ".inst 0x75028080", "compare_number_long": ".inst 0xf5c08080",
    }
    # `retaasppc`, `retabsppc`, `autiasppc` and `autibsppc` only have places before them.
    signed = {"return_a": "0x5500003f", "return_b": "0x5520003f", "check_a": "0xf380003f", "check_b": "0xf3a0003f"}
    refused = {name: ["_main:", use, *after] for name, use in uses.items()}
    refused |= {
        # Right at the end of its part, and right before the start.
        "at_end": ["_main:", "cbz w0, Lx", "ret", "Lx:", "_f:", "ret"],
        "before": ["_f:", "mov w0, #5", "Lx: ret", "_main:", "cbz w0, Lx", "ret"],
        # The first half of what it loads is in its part.
        "half": ["_main:", "ldr x0, Lx", "ret", "Lx: .long 1", "_f:", "ret"],
        # The same place in the program as in the object, but the linker need not know.
        "kept": ["_main:", "cbz wzr, Lx", "bl _f", "ret", "_f:", "mov w0, #5", "Lx: ret"],
        # The instruction before it has a relocation, and the one after it.
        "between": ["_main:", "bl _g", "cbz w0, Lx", "bl _g", *after, "_g:", "ret"],
        "compare_before": ["_f:", "mov w0, #5", "Lx: ret", "_main:", ".inst 0x74013fe0", "ret"],
    }
    refused |= {name: ["_f:", "mov w0, #5", "Lx: ret", "_main:", f".inst {word}", "ret"] for name, word in signed.items()}
    wrong = []
    for name, lines in refused.items():
        path = assembled(directory, name, lines)
        done = subprocess.run([options.compiler, "link", directory / name, path], capture_output=True, text=True, timeout=60)
        if (done.returncode, "the code of _main, which uses a place outside of it without a relocation" in done.stderr) != (3, True):
            wrong.append((name, done.returncode, done.stderr))
    check(wrong, [], "what is not refused for this reason")

    # Within the part, forwards and backwards, `_f` is dropped too. Each wrong turn stops.
    dropped = ["_f:", "ret"]
    jumps = ["b {}", "cmp w9, #1; b.eq {}", "cbz wzr, {}", "cbz xzr, {}", "cbnz w9, {}", "cbnz x9, {}",
             "tbz w9, #3, {}", "tbz x9, #40, {}", "tbnz w9, #0, {}", "adr x10, {}; br x10", "bl {}"]
    code = ["_main:", "mov x11, x30", "mov x9, #1"]
    for number, jump in enumerate(jumps):
        code += [f"b Lstart{number}", "brk #1", f"Lback{number}: b Ldone{number}", "brk #1",
                 f"Lstart{number}:", *jump.format(f"Lforth{number}").split("; "), "brk #1",
                 f"Lforth{number}:", *jump.format(f"Lback{number}").split("; "), "brk #1", f"Ldone{number}:"]
    code += ["mov w0, #6", "ret x11"]
    # The last bytes of the part are the last that these load.
    values = [".p2align 4", "Lvalue: .long 7, 0, 0, 0"]
    loads = ["ldr w0, Lvalue", "ldr x1, Lvalue", "ldrsw x2, Lvalue", "prfm pldl1keep, Lvalue", "ldr s0, Lvalue", "ldr d1, Lvalue", "ldr q2, Lvalue",
             "add w0, w0, w1", "add w0, w0, w2", *(f"fmov w1, s{number}\nadd w0, w0, w1" for number in range(3)), "ret"]
    accepted = {
        "jumps": ([*dropped, *code, "_h:", "ret"], 6),
        "loads_forth": (["_main:", *loads, *values, *dropped], 42),
        "loads_back": ([*dropped, ".p2align 4", "_main:", "b Lstart", *values, "Lstart:", *loads, "_h:", "ret"], 42),
    }
    # Not every processor has these, so they do not run. Each has its place in the part.
    newer = [".inst 0x7401ffe0", ".inst 0x75028060", *(f".inst {word}" for word in signed.values())]
    accepted["newer"] = ([*dropped, "_main:", "mov w0, #6", "ret", "nop", *newer, "ret", "_h:", "ret"], 6)
    for name, (lines, result) in accepted.items():
        path = assembled(directory, name, lines)
        check(behaviour(linked(options, directory / name, [path]), [], ""), (result, "", ""), f"what {name} does")
    return f"{len(refused)} programs refused"


def signature_at(path):
    """Where the signature of a program is, which is how many bytes are before it."""
    found = re.search(r"cmd LC_CODE_SIGNATURE\s+cmdsize 16\s+dataoff (\d+)", run(["otool", "-l", path]))
    return int(found.group(1))


@test
def whole_pages(options, directory):
    """A program that is exactly some pages long before its signature, by the length of its names."""
    def program(more):
        names = [f"f{number}_" + "x" * (more // 5 + (number < more % 5)) for number in range(5)]
        source = "".join(f"int {name}(void) {{ return {number}; }}\n" for number, name in enumerate(names))
        source += "int main(void) { return " + " + ".join(f"{name}()" for name in names) + "; }"
        return linked(options, directory / "program", [compiled(directory, "main", source)])

    more = -signature_at(program(0)) % 4096
    path = program(more)
    check((more > 0, signature_at(path) % 4096), (True, 0), "the bytes before the signature after whole pages")
    run(["codesign", "--verify", "--strict", path])
    check(behaviour(path, [], ""), (10, "", ""), "what it does")
    return f"{signature_at(path)} bytes"


@test
def refused(options, directory):
    output = directory / "output"
    main = compiled(directory, "main", "int main(void) { return 0; }")
    nowhere = compiled(directory, "nowhere", "int nowhere(void); int main(void) { return nowhere(); }")
    old = compiled(directory, "old", "int main(void) { return 0; }", "-mmacosx-version-min=11.0")
    far = compiled(directory, "far", "#include <string.h>\nvoid *const pointer = (char *)memcpy - 8;"
                   "int main(void) { return *(void *const volatile *)&pointer != 0; }")
    unfit = assembled(directory, "unfit", ["_main:", "bl _g", "ret", "_g:", "ret"], (0x94000000, 0xD503201F))
    unfit_page = assembled(directory, "unfit_page", ["_main:", "adrp x0, _number@PAGE", "ret", *CONSTANT], (0x90000000, 0xD503201F))
    misaligned = assembled(directory, "misaligned", ["_main:", "adrp x0, _number@PAGE", "ldr x0, [x0, _number@PAGEOFF]", "ret", *CONSTANT])
    beyond = assembled(directory, "beyond", ["_main:", "adrp x0, _number@PAGE+100", "ret", *CONSTANT])
    no_code = assembled(directory, "no_code", ["_main:", "bl _number", "ret", *CONSTANT])
    missing = directory / "missing.o"

    def link_to(output, *paths):
        done = subprocess.run([options.compiler, "link", output, *paths], capture_output=True, text=True, timeout=60)
        return done.returncode, done.stderr

    def link(*paths):
        return link_to(output, *paths)

    cases = (([nowhere], 3, "_nowhere"), ([old], 3, "macOS 12"), ([far], 3, "_memcpy"), ([main, main], 3, "_main"),
             ([Path(__file__)], 3, "no object"), ([main, missing], 1, "missing.o: "), ([], 2, "usage"),
             ([unfit], 3, f"the instruction {0xD503201F}, which does not fit its relocation to _g"),
             ([unfit_page], 3, f"the instruction {0xD503201F}, which does not fit its relocation to _number"),
             ([misaligned], 3, f"the instruction {0xF9400000}, which does not fit its relocation to _number"),
             ([beyond], 3, "an address outside of _number"),
             ([no_code], 3, "a jump to _number, which is no code"))
    for before in (None, b"what was there"):
        if before is not None:
            output.write_bytes(before)
        for paths, code, reason in cases:
            names = [path.name for path in paths]
            found, said = link(*paths)
            check(found, code, f"the exit code for {names}, with {said!r}")
            check(reason in said and said != "", True, f"that {reason!r} is the reason for {names}, with {said!r}")
            check(output.read_bytes() if output.exists() else None, before, f"the output after {names}")
    # No file can be made in the place of a folder.
    for paths, code in (([main], 4), ([main, main], 3)):
        found, said = link_to(directory, *paths)
        check(found, code, f"the exit code for a folder as the output, with {said!r}")
        check(said != "", True, "that there is a reason")
    check(link(main), (0, ""), "a program that needs nothing")
    output.chmod(0o755)
    check(behaviour(output, [], ""), (0, "", ""), "what it does")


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
