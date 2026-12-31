#!/usr/bin/env python3
"""Check what a program from our own backend writes, reads and ends with.

The expected bytes are written here and not taken from a run. They say what the runtime in C
does, so that the runtime in Necrosis can be held to the same.

`native-backend.py --part cases` runs the same cases.

A NaN is `nan` everywhere, whatever its sign. The C library of Linux would write the sign."""

import argparse
import contextlib
import importlib.util
import math
import os
import platform
import pty
import random
import resource
import select
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time
from dataclasses import dataclass, field
from decimal import Decimal
from fractions import Fraction
from pathlib import Path

DEBUG = ([],)
BOTH = ([], ["--release"])
LIMIT = 60
# The C library of the system that runs the program gives these words, whatever the target.
BAD_BYTES = "Illegal byte sequence" if platform.system() == "Darwin" else "Invalid or incomplete multibyte or wide character"


@dataclass
class Case:
    name: str
    source: str
    stdout: bytes = b""
    stderr: bytes = b""
    code: int = 0
    stdin: bytes = b""
    args: tuple = ()
    env: dict = field(default_factory=dict)
    # "pipe", "file", "terminal" (output only), "typed" (input and output), "messages" (output
    # and standard error), "closed" or "full". For "slow" and "late", output and standard error
    # are pipes that do not block. The reader takes a little at a time, or starts after a second.
    output: str = "pipe"
    # What a terminal must show before the program gets any input.
    shown_first: bytes = b""
    modes: tuple = BOTH
    c_source: str = ""
    # The files in the folder that the program starts in. None makes a folder.
    files: dict = field(default_factory=dict)
    unreadable: tuple = ()
    # The file or folder of these that is the input, "closed" for none, or nothing for `stdin`.
    input: str = ""
    # What arrives one after another, with a pause before each: as the input, or in the pipe
    # with a name that `fed` gives.
    pieces: tuple = ()
    fed: str = ""
    # How many times the program runs on the same input. `stdout` ends with what is left of it.
    turns: int = 0
    # The most bytes that a file gets, if it is not zero.
    most_bytes: int = 0
    # Why there is no program, without the place.
    refused: str = ""


GRAFTS = """graft std::io;
graft std::env;
graft std::fmt;
graft std::collections::Map;
graft std::collections::Queue;
graft std::collections::Set;
graft std::collections::Vec;
"""
# Through a rite, so that the compiler cannot work out the result itself.
NUMBER = "rite n(value: int) -> int { return value; }\n"
LOWEST = "(-9223372036854775807 - 1)"
HIGHEST = "9223372036854775807"
OVERFLOW = b"lesion E299: arithmetic overflow\n"


def program(main, rites=""):
    return f"{GRAFTS}{rites}rite main() {{\n{main}\n}}\n"


def before(name, main, stderr, rites="", modes=BOTH):
    """A program that prints a line and then ends with a lesion."""
    return Case(name, program('io::println("before");\n' + main, NUMBER + rites),
                b"before\n", stderr, 1, modes=modes)


def ends():
    yield Case("end-normal", program('io::println("done");'), b"done\n")
    for name, value in (("end-result", "7"), ("end-result-past-byte", "256 + 7")):
        yield Case(name, f'{GRAFTS}rite main() -> int {{ io::println("seven"); return {value}; }}\n', b"seven\n", code=7)
    yield Case("end-err", f'{GRAFTS}rite main() -> Result[void, str] {{ io::println("before"); return Err("bad"); }}\n',
               b"before\n", b"lesion: bad\n", 1)
    yield before("end-panic", 'panic("it broke");', b"lesion: it broke\n")
    yield before("end-panic-empty", 'panic("");', b"lesion: \n")
    yield before("end-panic-nul", 'panic("a\\0b");', b"lesion: a\0b\n")
    yield before("end-panic-long", 'vessel mut long = "x"; for _ in 0..12 { long = long ++ long; } panic(long);',
                 b"lesion: " + b"x" * 4096 + b"\n")
    for name, operation in (("divide", "/"), ("rest", "%")):
        yield before(f"end-{name}-by-zero", f"io::println(n(1) {operation} n(0));", b"lesion: division by zero\n")
    for name, expression in (
        ("add", f"n({HIGHEST}) + n(1)"),
        ("sub", f"n({LOWEST}) - n(1)"),
        ("mul", "n(4294967296) * n(4294967296)"),
        ("div", f"n({LOWEST}) / n(-1)"),
    ):
        yield before(f"end-overflow-{name}", f"io::println({expression});", OVERFLOW, modes=DEBUG)
    yield before("end-index", "vessel mut cells: Vec[int] = Vec::new(); cells.push(1); io::println(cells[n(3)]);",
                 b"lesion: index out of bounds\n")
    for name, values, shown in (
        ("int", "n(1), n(2)", "got 1, expected 2"),
        ("bool", "n(1) == 1, n(1) == 2", "got 1, expected 0"),
        ("char", "'a', 'b'", "got 97, expected 98"),
        ("float", "0.1 + 0.2, 0.5", "got 0.30000000000000004, expected 0.5"),
        ("str", '"a" ++ "b", "ac"', "strings differ"),
        ("str-shorter", '"a" ++ "b", "abc"', "strings differ"),
        ("str-longer", '"ab" ++ "c", "ab"', "strings differ"),
        ("str-empty", '"a" ++ "b", ""', "strings differ"),
    ):
        yield before(f"end-assert-{name}", f"assert_eq({values});", f"lesion: assert_eq failed ({shown})\n".encode())
    lines = "".join(f"{i}\n" for i in range(100000)).encode()
    for output in ("pipe", "file"):
        # A lesion of the runtime's own, which takes another way out than `panic`.
        yield Case(f"end-after-many-lines-{output}", program("for i in 0..100000 { io::println(i); }\nio::println(n(1) / n(0));", NUMBER),
                   lines, b"lesion: division by zero\n", 1, output=output)


TAKE_CHAR = "#include <stdint.h>\n#include <stdio.h>\nint64_t take_char(void) { return getchar(); }\n"
# Each of these writes the number of bytes, then the bytes.
READ_RITES = """rite show(found: Result[str, str]) {
    match found {
        Ok(text) => { io::print(fmt::format("{}:", text.len())); io::print(text); },
        Err(why) => io::println(why),
    }
}
rite line() { show(io::read_line()); }
rite all() { show(io::read_all()); }
"""


def order():
    yield Case(
        "order-output-with-c",
        program('io::println("one");\nshout(2);\nio::println("three");', 'extern "C" rite shout(n: int);\n'),
        b"one\nc 2\nthree\n",
        c_source='#include <stdint.h>\n#include <stdio.h>\nvoid shout(int64_t n) { printf("c %d\\n", (int)n); }\n',
    )
    # Lines around the 512 bytes that are written at once.
    yield Case("order-long-lines-with-c", program("""vessel mut long = "x"; for _ in 0..9 { long = long ++ long; }
for less in 0..3 { match long.slice(0, 510 + less) { Some(line) => io::println(line), None => io::println("none"), } shout(less); }""",
                                                  'extern "C" rite shout(n: int);\n'),
               b"".join(b"x" * (510 + less) + b"\n(%d)" % less for less in range(3)),
               c_source='#include <stdint.h>\n#include <stdio.h>\nvoid shout(int64_t n) { printf("(%d)", (int)n); }\n')
    rites = """extern "C" rite take_char() -> int;
rite line() { match io::read_line() { Ok(text) => io::print(text), Err(why) => io::println(why), } }
"""
    # C ends the program, and its `exit` writes what both sides have printed.
    yield Case(
        "order-exit-in-c",
        program('io::println("one");\nleave(2);\nio::println("three");', 'extern "C" rite leave(n: int);\n'),
        b"one\nc 2\n",
        code=5,
        c_source='#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\nvoid leave(int64_t n) { printf("c %d\\n", (int)n); exit(5); }\n',
    )
    # Zero bytes, texts without any, and what is longer than a buffer, all between C's own.
    yield Case(
        "order-texts-with-c",
        program("""io::print("a\\0b"); shout(1); io::print(""); shout(2); io::println("\\0"); shout(3); io::println("");
io::print("\\0\\0"); io::println(-7); io::println('\\0'); shout(4); io::println(true); io::println(1.5); shout(5);
vessel mut long = "x\\0"; for _ in 0..17 { long = long ++ long; } io::print(long); shout(6);""", 'extern "C" rite shout(n: int);\n'),
        b"a\0b(1)(2)\0\n(3)\n\0\0-7\n\0\n(4)true\n1.5\n(5)" + b"x\0" * (1 << 17) + b"(6)",
        c_source='#include <stdint.h>\n#include <stdio.h>\nvoid shout(int64_t n) { printf("(%d)", (int)n); }\n',
    )
    yield Case(
        "order-input-with-c",
        program("line();\nio::println(take_char());\nline();", rites),
        b"ab\n99\nd\n",
        stdin=b"ab\ncd\n",
        c_source=TAKE_CHAR,
    )
    # C has read ahead, and its bytes come first. Then nobody has any left.
    yield Case("order-all-input-with-c", program("io::println(take_char());\nall();\nall();\nline();\nio::println(take_char());",
                                                 READ_RITES + 'extern "C" rite take_char() -> int;\n'),
               b"97\n100004:b\n" + b"x" * 100000 + b"\n\0" + b"0:0:-1\n", stdin=b"ab\n" + b"x" * 100000 + b"\n\0", c_source=TAKE_CHAR)
    for name, more, shown in (("closed", {"input": "closed"}, "Bad file descriptor"),
                              ("folder", {"input": "folder", "files": {"folder": None}}, "Is a directory")):
        yield Case(f"order-input-{name}-with-c", program("line();\nall();\nio::println(take_char());",
                                                         READ_RITES + 'extern "C" rite take_char() -> int;\n'),
                   f"{shown}\n{shown}\n-1\n".encode(), c_source=TAKE_CHAR, **more)
    # The C library asks this one whether it is a terminal, which leaves an error behind.
    yield Case("order-input-none-with-c", program("line();\nall();", READ_RITES + 'extern "C" rite take_char() -> int;\n'),
               b"0:0:", c_source=TAKE_CHAR, input="/dev/null")
    # An error that C code has left on the stream comes with the end of the input. It has the last
    # number that a call left, or a general one, and `read_all` counts only its own calls.
    spoil = READ_RITES + 'extern "C" rite spoil(number: int);\n'
    general, missing = "Input/output error\n", "No such file or directory\n"
    for name, reads, shown in (("line", "line(); spoil(0); line(); line();", f"2:a\n2:b\n{general}"),
                               ("line-number", "spoil(2); line(); line(); spoil(2); line();", f"2:a\n2:b\n{missing}"),
                               ("all", "line(); spoil(0); all();", f"2:a\n{general}"),
                               ("all-number", "line(); spoil(2); all(); all();", f"2:a\n{general * 2}")):
        yield Case(f"order-error-{name}-with-c", program(reads, spoil), shown.encode(), stdin=b"a\nb\n", c_source="""#include <errno.h>
#include <stdint.h>
#include <stdio.h>
/* This stream is not for writing. */
void spoil(int64_t number) { fputc('x', stdin); errno = (int)number; }
""")
    # One signal comes after a part of the input, and the rest of it only with that signal.
    yield Case("order-one-signal-with-c", program("start_signal();\nall();", READ_RITES + 'extern "C" rite start_signal();\n'), b"2:ab",
               c_source="""#include <signal.h>
#include <stddef.h>
#include <sys/time.h>
#include <unistd.h>
static int ends[2];
static void on_alarm(int number) { (void)number; (void)!write(ends[1], "b", 1); close(ends[1]); }
void start_signal(void) {
    (void)!pipe(ends);
    (void)!write(ends[1], "a", 1);
    dup2(ends[0], 0);
    struct sigaction action = {.sa_handler = on_alarm};
    sigaction(SIGALRM, &action, NULL);
    struct itimerval once = {{0, 0}, {0, 100000}};
    setitimer(ITIMER_REAL, &once, NULL);
}
""")
    # A signal comes while each of the reads waits, and the C library does not start it again.
    yield Case("order-signals-with-c", program("start_signals();\nline();\nline();\nall();", READ_RITES + 'extern "C" rite start_signals();\n'),
               b"4:abc\n2:d\n4:e\nfg", pieces=(b"ab", b"c\nd", b"\ne", b"\nf", b"g"),
               c_source="""#include <signal.h>
#include <stddef.h>
#include <sys/time.h>
static void on_alarm(int number) { (void)number; }
void start_signals(void) {
    struct sigaction action = {.sa_handler = on_alarm};
    sigaction(SIGALRM, &action, NULL);
    struct itimerval often = {{0, 5000}, {0, 5000}};
    setitimer(ITIMER_REAL, &often, NULL);
}
""")

    # C code runs before and after `main`, and calls rites that print and read. The program calls
    # C code too, or only C calls the program.
    around = """#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
int64_t say(int64_t);
int64_t twice(int64_t n) { return n * 2; }
static void last(void) { say(98); printf("c last\\n"); say(99); }
__attribute__((constructor)) static void first(void) { say(1); printf("c first\\n"); say(2); atexit(last); }
"""
    long_text = 'vessel mut long = "x"; for _ in 0..{} {{ long = long ++ long; }} io::println(long); '
    for calls, declared, call, called in (("both-ways", 'extern "C" rite twice(n: int) -> int;\n', "io::println(twice(21)); ", b"42\n"),
                                          ("from-c", "", "", b"")):
        for length, more, printed in (("short", "", b""), ("long", long_text.format(10), b"x" * 1024 + b"\n"),
                                      ("largest", long_text.format(17), b"x" * (1 << 17) + b"\n")):
            said = {number: printed + b"%d\n" % number for number in (1, 2, 98, 99)}
            for output in ("pipe", "file", "terminal"):
                yield Case(f"order-around-main-{calls}-{length}-{output}",
                           program(f'{call}io::println("main");', f'{declared}extern "C" rite say(n: int) -> int {{ {more}io::println(n); return n; }}\n'),
                           said[1] + b"c first\n" + said[2] + called + b"main\n" + said[98] + b"c last\n" + said[99], output=output, c_source=around)
    # More input than one line is there when the first line is read, and `main` reads what is left.
    yield Case("order-input-before-main", program("line();\nall();", READ_RITES + 'extern "C" rite take() { line(); }\n'),
               b"2:a\nc b\n1:\n4:c\nd\n", stdin=b"a\nb\nc\nd\n", c_source="""#include <stdio.h>
void take(void);
__attribute__((constructor)) static void first(void) { take(); printf("c %c\\n", getchar()); }
""")
    # More arguments than fit into registers come through both times, when the streams are shared
    # by this call and when they already are.
    yield Case("order-many-before-main",
               program("again();", 'extern "C" rite again();\nextern "C" rite many(' + ", ".join(f"{name}: int" for name in "abcdefghij") + ") -> int { "
                       + " ".join(f"io::println({name});" for name in "abcdefghij") + " return j - a; }\n"),
               (b"".join(b"%d\n" % number for number in range(1, 11)) + b"c 9\n") * 3, c_source=f"""#include <stdint.h>
#include <stdio.h>
int64_t many({", ".join(["int64_t"] * 10)});
void again(void) {{ printf("c %d\\n", (int)many(1, 2, 3, 4, 5, 6, 7, 8, 9, 10)); }}
__attribute__((constructor)) static void first(void) {{ again(); again(); }}
""")
    yield Case("order-exit-before-main", program('io::println("main");', 'extern "C" rite say(n: int) { io::println(n); }\n'), b"1\n", code=5,
               c_source="""#include <stdint.h>
#include <stdlib.h>
void say(int64_t);
__attribute__((constructor)) static void first(void) { say(1); exit(5); }
""")


def names():
    """C code with functions that have the names of the system's, which the runtime must not call."""
    declared = 'extern "C" rite write(value: int) -> int;\n'
    rite = "#include <stdint.h>\nint64_t write(int64_t value) { return value * 2; }\n"
    # The rite that the program calls is another one, and it calls the function.
    helper = "#include <stdint.h>\nint64_t write(int64_t value) { return value * 2; }\nint64_t twice(int64_t value) { return write(value); }\n"
    for kind, name, more, source in (("rite", "write", declared, rite),
                                     ("helper", "twice", declared.replace("write", "twice"), helper)):
        yield Case(f"names-write-{kind}-panic", program(f'io::println({name}(21));\npanic("it broke");', more),
                   b"42\n", b"lesion: it broke\n", 1, c_source=source)
        yield Case(f"names-write-{kind}-message", program(f'io::println({name}(21));\nio::eprintln("careful");\nio::println(1);', more),
                   b"42\n1\n", b"careful\n", c_source=source)
    # The same for everything that reads and writes files, and this C code spoils them all.
    declares = 'extern "C" rite NAME(value: int) -> int;\n'
    spoiled = "#include <stdint.h>\n" + "".join(f"int64_t {name}(int64_t value) {{ return value * 2; }}\n" for name in ("read", "open", "close", "creat"))
    uses = """io::println(NAME(21)); line(); all();
put("made", "text"); text("made");
vessel mut values: Vec[int] = Vec::new(); bytes("made", &mut values); put_bytes("made", &values); text("none"); io::println(NAME(4));"""
    for name in ("read", "open", "close", "creat", "helper"):
        source = spoiled + ("int64_t helper(int64_t value) { return creat(close(open(read(value)))) / 8; }\n" if name == "helper" else "")
        yield Case(f"names-{name}", program(uses.replace("NAME", name), READ_RITES + FILE_RITES + declares.replace("NAME", name)),
                   b"42\n3:ab\n2:cdwritten\n4\n4\nwritten\nNo such file or directory\n8\n", stdin=b"ab\ncd", c_source=source)
    # The runtime prints without this one, too.
    yield Case("names-putchar-helper", program('io::println(twice(21));\nio::println("end");', declared.replace("write", "twice")), b"42\nend\n",
               c_source="#include <stdint.h>\nint putchar(int value) { return value * 2; }\nint64_t twice(int64_t value) { return putchar((int)value); }\n")
    # A program may still use the one of the system.
    yield Case("names-write-of-system", program("io::println(write(1, 0, 0));", 'extern "C" rite write(file: int, address: int, count: int) -> int;\n'),
               b"0\n")


def printing():
    # Everything that has a rite of its own to print it, with and without the end of a line.
    yield Case("print-kinds", program("""io::println(n(0)); io::println(n(-7)); io::println(n(1234567890));
io::println(LOWEST); io::println(HIGHEST);
io::println(n(1) == 1); io::println(n(1) == 2);
io::println('a'); io::println('\\0'); io::println('é'); io::println('€'); io::println('😀');
io::println(""); io::print(""); io::print("a\\nb"); io::print("\\0"); io::println("é");
io::println(0.1 + 0.2); io::println(-1.5);""".replace("LOWEST", LOWEST).replace("HIGHEST", HIGHEST), NUMBER),
               ("0\n-7\n1234567890\n-9223372036854775808\n9223372036854775807\ntrue\nfalse\n"
                "a\n\0\né\n€\n😀\n\na\nb\0é\n0.30000000000000004\n-1.5\n").encode())
    # Around the size of the buffer, with a text that is larger than all of it.
    sizes = (65535, 1, 65536, 2, 65537, 200000, 3)
    yield Case("print-large", program("".join(f"show({size});\n" for size in sizes), """rite show(size: int) {
    vessel mut line = "x";
    while line.len() * 2 <= size { line = line ++ line; }
    match line.slice(0, size - line.len()) { Some(rest) => io::print(line ++ rest), None => io::print("none"), }
    io::println(size);
}
"""), b"".join(b"x" * size + f"{size}\n".encode() for size in sizes))
    # The runtime calls `write` of the system, and this rite must not take its place.
    yield Case("print-name-taken", GRAFTS + """extern "C" rite write(file: int, address: int, count: int) -> int { return count; }
rite main() { io::println(write(1, 2, 3)); }
""", refused="native code does not support `write` as the name of this rite in C")


def bits_of(value):
    return struct.unpack("<Q", struct.pack("<d", value))[0]


def nearest_to_half(factor, whole, least, most):
    """Numbers from least to most for which `number * factor / whole` has a fraction next to a half.

    A number and that fraction less a half are a point, and all points are a lattice. In its
    shortest basis only a few lines can cross the range, and on each the points next to where the
    distance is zero are the nearest."""
    size = most - least + 1
    # A point has four parts: both places, scaled so that the range is about as wide as high, the
    # number, and how often `whole` was taken away.
    one, other = (4 * whole, factor % whole * size * size, 1), (0, whole * size * size, 0)
    while True:
        length = one[0] ** 2 + one[1] ** 2
        times = (2 * (one[0] * other[0] + one[1] * other[1]) + length) // (2 * length)
        other = tuple(b - times * a for a, b in zip(one, other))
        if other[0] ** 2 + other[1] ** 2 >= length:
            break
        one, other = other, one
    middle, half = (least + most) * 2 * whole, whole * size * size // 2
    line = (one[0] * half - one[1] * middle) // (one[0] * other[1] - one[1] * other[0])
    for j in range(line - 2, line + 4):
        if one[1]:
            near = (half - j * other[1]) // one[1]
        else:
            near = ((least + most) // 2 - j * other[2]) // one[2]
        ends = [near]
        if one[2]:
            ends += [(end - j * other[2]) // one[2] for end in (least, most)]
            near = min(max(near, min(ends[1:])), max(ends[1:]))
        for i in range(near - 1, near + 3):
            number = i * one[2] + j * other[2]
            if least <= number <= most:
                yield number


def near_halves():
    """Floats next to the middle of two texts with 17 digits, nearest first, and some in the
    middle. Each comes with its distance to it, in units of the last digit."""
    found = {}
    for exponent in range(-1074, 972):
        unit = Fraction(2) ** exponent
        least = 1 if exponent == -1074 else 2**52
        # The place of the first digit, or one less.
        first = math.floor((exponent + least.bit_length() - 1) * math.log10(2)) - 1
        while Fraction(10) ** first < unit * 2**53:
            scaled = unit * Fraction(10) ** (16 - first)
            low = max(least, math.ceil(10**16 / scaled))
            high = min(2**53 - 1, math.ceil(10**17 / scaled) - 1)
            if low <= high:
                for number in nearest_to_half(scaled.numerator, scaled.denominator, low, high):
                    found[math.ldexp(number, exponent)] = abs(number * scaled % 1 - Fraction(1, 2))
            first += 1
    near = sorted((distance, value) for value, distance in found.items() if distance)
    return near, [value for value, distance in found.items() if not distance]


def hard_floats():
    values = [float(f"1e{power}") for power in range(-323, 309)]
    values += [math.ldexp(1, power) for power in range(-1074, 1024)]
    values = [next_to for value in values for next_to in (math.nextafter(value, 0), value, math.nextafter(value, math.inf))]
    values += [sys.float_info.min - 5e-324, sys.float_info.max]
    near, middle = near_halves()
    values += [value for _, value in near[:400]] + middle
    return values + [-value for value in values[::7]]


def far_pairs():
    """Pairs for the remainder: exponents far from each other, and divisors with few bits."""
    least, greatest = 5e-324, sys.float_info.max
    pairs = [(1e300, 3.0), (1e302, 3.0), (greatest, least), (greatest, 3 * least), (greatest, sys.float_info.min), (greatest, math.nextafter(2.0, 1.0)),
             (sys.float_info.min, least), (1e300, 1e-300), (1.0, greatest), (greatest, greatest), (2.0**1000, 3 * 2.0**990)]
    chance = random.Random(8)
    for turn in range(3000):
        # The exponents are up to 70 apart in half of the pairs, so that the zeros at the end of
        # the divisor are sometimes more than those and sometimes fewer.
        exponent = chance.randrange(-1074, 971)
        more = chance.randrange(70) if turn % 2 else chance.randrange(2045)
        few = chance.randrange(1, 54)
        right = math.ldexp(chance.randrange(1, 2**few) << chance.randrange(54 - few), exponent)
        pairs.append((math.ldexp(chance.randrange(2**52, 2**53), min(exponent + more, 971)), right))
    return [(left, right) for left, right in pairs for left, right in ((left, right), (-left, right), (left, -right), (-left, -right))]


# The program gets its floats from C, as Necrosis has no exponents in numbers.
SHOWN_FLOATS = """#include <stddef.h>
#include <stdint.h>
void necrosis_rt_print_float(uint64_t bits);
uint64_t necrosis_rt_float_rem(uint64_t left, uint64_t right);
static const uint64_t FLOATS[][2] = {%s};
void show(void) {
    for (size_t i = 0; i < sizeof FLOATS / sizeof *FLOATS; i++) {
        necrosis_rt_print_float(%s);
    }
}
"""


def shown_floats(name, rows, shown, expected):
    rows = ",".join("{" + ",".join(f"UINT64_C({bits_of(value)})" for value in row) + "}" for row in rows)
    return Case(name, 'extern "C" rite show();\nrite main() { show(); }\n', "".join(f"{value:.17g}\n" for value in expected).encode(),
                c_source=SHOWN_FLOATS % (rows, shown))


def floats():
    # The sign of `0.0 / 0.0` depends on the processor, so both signs are always here.
    rites = "rite f(value: float) -> float { return value; }\nrite nan() -> float { return f(0.0) / f(0.0); }\n"
    # `fmt::format` takes no float, so printing and a failed `assert_eq` are all that shows one.
    yield Case("float-nan", program("io::println(nan()); io::println(-nan());\n"
                                    "io::println(f(1.0) % f(0.0)); io::println(-(f(1.0) % f(0.0)));", rites), b"nan\n" * 4)
    for name, values, shown in (
        ("nan", "nan(), nan()", "got nan, expected nan"),
        ("nan-signs", "-nan(), nan()", "got nan, expected nan"),
        ("nan-left", "-nan(), 0.5", "got nan, expected 0.5"),
        ("nan-right", "f(-0.0), -nan()", "got -0, expected nan"),
        ("infinite", "f(1.0) / f(0.0), f(-1.0) / f(0.0)", "got inf, expected -inf"),
        ("long", "f(-1.0) / f(3000000000000.0), f(-2.0) / f(3000000000000.0)",
         "got -3.3333333333333334e-13, expected -6.6666666666666669e-13"),
    ):
        yield before(f"float-assert-{name}", f"assert_eq({values});", f"lesion: assert_eq failed ({shown})\n".encode(), rites)
    yield Case("float-assert-zeros", program('assert_eq(f(0.0), f(-0.0)); assert_eq(f(1.5), 1.5); io::println("equal");', rites), b"equal\n")
    # The least size without an exponent and the largest one, and those next to them.
    yield Case("float-texts", program("".join(f'io::println(f({value})); io::println(f(-{value}));\n' for value in (
        "0.0", "0.0001", "0.00001", "99999999999999984.0", "100000000000000000.0", "1234567.0", "0.1")), rites),
               "".join(f"{text}\n-{text}\n" for text in (
                   "0", "0.0001", "1.0000000000000001e-05", "99999999999999984", "1e+17", "1234567", "0.10000000000000001")).encode())
    yield Case("float-rest", program("io::println(f(-7.5) % f(2.0)); io::println(f(7.5) % f(-2.0)); io::println(f(-4.0) % f(2.0));\n"
                                     "io::println(f(1.5) % (f(1.0) / f(0.0)));", rites), b"-1.5\n1.5\n-0\n1.5\n")
    values = hard_floats()
    yield shown_floats("float-hard", [(value, 0.0) for value in values], "FLOATS[i][0]", values)
    pairs = far_pairs()
    yield shown_floats("rem-far", pairs, "necrosis_rt_float_rem(FLOATS[i][0], FLOATS[i][1])", [math.fmod(*pair) for pair in pairs])


def converted(name, kind, method, values, expected):
    """Converts values that come from a vector, so that no compiler can know them."""
    pushes = "".join(f"values.push({value});\n" for value in values)
    rites = f"rite at(values: &Vec[{kind}], index: int) -> {kind} {{ return values[index]; }}\n"
    return Case(name, program(
        f"vessel mut values: Vec[{kind}] = Vec::new();\n{pushes}"
        f"for index in 0..values.len() {{ io::println(at(&values, index).{method}()); }}", rites),
        "".join(f"{value}\n" for value in expected).encode())


def conversions():
    chance = random.Random(9)
    whole = [edge + near for edge in (0, 2**31, 2**32, 2**52, 2**53, 2**54, 2**62, 2**63 - 4) for near in range(-3, 4)]
    # Halfway between two floats, and one next to that.
    whole += [2**62 + 2**9 + near for near in (-1, 0, 1)] + [2**62 + 3 * 2**9 + near for near in (-1, 0, 1)]
    whole += [chance.randrange(2**chance.randrange(1, 63)) for _ in range(60)]
    whole = [value for number in whole for value in (number, -number)] + [-2**63]
    yield converted("convert-to-float", "int", "to_float", [f"({value})" for value in whole],
                    [f"{float(value):.17g}" for value in whole])
    values = [0.0, 0.5, 1.0, 1e300, 1e19, 5e-324, *(chance.uniform(0, 2.0**chance.randrange(66)) for _ in range(60))]
    for power in (0, 31, 32, 52, 53, 62, 63, 64):
        values += [math.nextafter(2.0**power, 0), 2.0**power, math.nextafter(2.0**power, math.inf)]
    values = [value for number in values for value in (number, -number)]

    def cut(value):
        return min(max(int(value), -2**63), 2**63 - 1)

    def text(value):
        digits = format(Decimal(value), "f")
        return f"({digits if '.' in digits else digits + '.0'})"

    yield converted("convert-to-int", "float", "to_int",
                    [*map(text, values), "(1.0 / 0.0)", "(-1.0 / 0.0)", "(0.0 / 0.0)", "(-(0.0 / 0.0))"],
                    [*map(cut, values), 2**63 - 1, -2**63, 0, 0])


# Bytes that make no text, and what is wrong with them.
BROKEN = (
    # A byte that goes on with nothing, and one that nothing goes on with.
    ([65, 128], 1, "not UTF-8"), ([128], 0, "not UTF-8"), ([195, 164, 164], 2, "not UTF-8"),
    ([65, 195], 1, "not UTF-8"), ([195, 65], 0, "not UTF-8"), ([226, 130], 0, "not UTF-8"), ([226, 130, 65], 0, "not UTF-8"),
    ([240, 159, 166], 0, "not UTF-8"), ([240, 159, 166, 195], 0, "not UTF-8"), ([240, 65, 166, 180], 0, "not UTF-8"),
    # More bytes than the character needs.
    ([192, 175], 0, "not UTF-8"), ([193, 191], 0, "not UTF-8"), ([224, 128, 175], 0, "not UTF-8"),
    ([224, 159, 191], 0, "not UTF-8"), ([240, 143, 191, 191], 0, "not UTF-8"),
    # Halves of pairs, and what comes after the last character.
    ([65, 66, 237, 160, 128], 2, "not UTF-8"), ([237, 191, 191], 0, "not UTF-8"), ([244, 144, 128, 128], 0, "not UTF-8"),
    ([245, 128, 128, 128], 0, "not UTF-8"), ([255], 0, "not UTF-8"),
    # Only the first one counts, and a place can need more than one digit.
    ([128, 65, 255], 0, "not UTF-8"), ([97] * 12 + [195, 164, 200], 14, "not UTF-8"), ([97] * 1000 + [255], 1000, "not UTF-8"),
    # No bytes at all, which counts before the rest.
    ([65, 256], 1, "not between 0 and 255"), ([-1], 0, "not between 0 and 255"), ([2**63 - 1], 0, "not between 0 and 255"),
    ([65, -2**63 + 1], 1, "not between 0 and 255"), ([128, 65, 321], 2, "not between 0 and 255"), ([195, 256], 1, "not between 0 and 255"),
    ([97] * 100 + [300, 300], 100, "not between 0 and 255"),
)


def bytes_to_texts():
    """Texts from numbers that a program puts into a vector one by one."""
    rites = """rite show(bytes: &Vec[int]) {
    match std::str::from_bytes(bytes) {
        Ok(text) => io::println(fmt::format("{}:{}.", text.len(), text)),
        Err(why) => io::println(why),
    }
}
"""

    def shown(lists):
        lines = ["vessel mut bytes: Vec[int] = Vec::new();"]
        for numbers in lists:
            lines += ["bytes = Vec::new();", *(f"bytes.push({number});" for number in numbers), "show(&bytes);"]
        return program("\n".join(lines), rites)

    # A zero, and the first and last characters of each length.
    texts = ["", "Hä🦴", "a\0b", "\x7f\x80\u07ff\u0800\ud7ff\ue000\uffff\U00010000\U0010ffff", "abcdefgh" * 40 + "ä"]
    yield Case("text_from_bytes", shown(list(text.encode()) for text in texts),
               "".join(f"{len(text.encode())}:{text}.\n" for text in texts).encode())
    yield Case("broken_utf8_is_an_error", shown(numbers for numbers, _, _ in BROKEN),
               "".join(f"byte {place} is {what}\n" for _, place, what in BROKEN).encode())


def terminal():
    echo = 'match io::read_line() { Ok(text) => io::print(text), Err(why) => io::println(why), }'
    yield Case("terminal-line-before-input", program('io::println("ready");\n' + echo),
               b"ready\nlei\n", stdin=b"lei\n", output="terminal", shown_first=b"ready\n")
    yield Case("terminal-prompt", program('io::print("name? ");\n' + echo),
               b"name? lei\n", stdin=b"lei\n", output="typed", shown_first=b"name? ")
    # A line that waits for more output comes after the message.
    yield Case("terminal-line-at-once", program('io::println("one");\nio::eprintln("two");\nio::println("three");'),
               b"one\ntwo\nthree\n", output="messages")
    # The end that is typed is one for good, whatever comes after it.
    ended = "line();\nline();\nline();\nall();"
    yield Case("terminal-end-of-line-input", program('io::print("? ");\n' + ended, READ_RITES), b"? 2:a\n0:0:0:",
               stdin=b"a\n\x04b\n", output="typed", shown_first=b"? ")
    yield Case("terminal-end-of-all-input", program('io::print("? ");\nall();\nline();\nall();', READ_RITES), b"? 5:a\nbc\n0:0:",
               stdin=b"a\nbc\n\x04d\n\x04", output="typed", shown_first=b"? ")
    # A question before each answer, also if the input is no terminal.
    asks = 'io::print("1? "); line(); io::print("2? "); line(); io::print("3? "); all();'
    for output in ("terminal", "typed"):
        yield Case(f"terminal-questions-{output}", program(asks, READ_RITES), b"1? 2:a\n2? 2:b\n3? 2:c\n",
                   stdin=b"a\nb\nc\n" + b"\x04" * (output == "typed"), output=output, shown_first=b"1? ")
    # Only what follows the last newline waits.
    yield Case("terminal-newline-inside", program('io::print("a\\nb\\nc"); io::eprintln("two"); io::print("d\\n"); io::eprintln("three");'),
               b"a\nb\ntwo\ncd\nthree\n", output="messages")


def waiting():
    """Pipes that do not block, and get full."""
    lines = "".join(f"{i}\n" for i in range(60000)).encode()
    for output in ("slow", "late"):
        yield Case(f"waiting-output-{output}", program("for i in 0..60000 { io::println(i); }"), lines, output=output)
        yield Case(f"waiting-message-{output}", program('vessel mut long = "x"; for _ in 0..18 { long = long ++ long; } panic(long);'),
                   b"", b"lesion: " + b"x" * (1 << 18) + b"\n", 1, output=output)


def reading():
    # Each read writes the number of bytes, then the bytes. At the end of input a line is empty.
    lines = program("""for i in 0..3 {
    match io::read_line() {
        Ok(text) => { io::print(fmt::format("{}:", text.len())); io::print(text); },
        Err(why) => io::println(why),
    }
}""")
    long = b"x" * (1 << 20) + b"\n"
    for name, given, expected in (
        ("empty", b"", b"0:0:0:"),
        ("no-newline", b"abc", b"3:abc0:0:"),
        ("crlf", b"a\r\nb\n", b"3:a\r\n2:b\n0:"),
        ("empty-line", b"\nx\n", b"1:\n2:x\n0:"),
        ("long-line", long, b"1048577:" + long + b"0:0:"),
        ("nul", b"a\0b\n", b"4:a\0b\n0:0:"),
        ("not-utf8", b"\xff\xfe\nok\n", f"{BAD_BYTES}\n3:ok\n0:".encode()),
    ):
        yield Case(f"read-{name}", lines, expected, stdin=given)
    rest = program("""line();
all();
all();
line();""", """rite line() {
    match io::read_line() {
        Ok(text) => { io::print(fmt::format("{}:", text.len())); io::print(text); },
        Err(why) => io::println(why),
    }
}
rite all() {
    match io::read_all() {
        Ok(text) => { io::print(fmt::format("{}:", text.len())); io::print(text); },
        Err(why) => io::println(why),
    }
}
""")
    yield Case("read-all-after-line", rest, b"6:first\n12:second\nthird0:0:", stdin=b"first\nsecond\nthird")
    yield Case("read-all-not-utf8", rest, b"2:a\nstandard input is not valid UTF-8\n0:0:", stdin=b"a\n\xff")
    # Lines that end around the end of the buffer, and characters that are on both sides of it.
    for size in (65534, 65535, 65536, 65537, 131071, 131072):
        given = b"x" * (size - 1) + b"\nab\n"
        yield Case(f"read-line-of-{size}", lines, b"%d:" % size + given[:size] + b"3:ab\n0:", stdin=given)
        yield Case(f"read-all-of-{size}", rest, b"2:a\n%d:" % size + given[:size] + b"0:0:", stdin=b"a\n" + given[:size])
    for less in range(1, 5):
        wide = b"x" * (65536 - less) + "😀é".encode() + b"\n"
        yield Case(f"read-line-wide-{less}", lines, b"%d:" % len(wide) + wide + b"3:ab\n0:", stdin=wide + b"ab\n")
        yield Case(f"read-all-wide-{less}", rest, b"3:ab\n%d:" % len(wide) + wide + b"0:0:", stdin=b"ab\n" + wide)
        # The rest of the line is gone too.
        yield Case(f"read-line-wide-wrong-{less}", lines, f"{BAD_BYTES}\n3:ab\n0:".encode(),
                   stdin=b"x" * (65536 - less) + b"\xf0\x9f\x98\n" + b"ab\n")
    two = program("line();\nline();\nall();\nall();", READ_RITES)
    yield Case("read-pieces", two, "3:ab\n3:é\n9:x\r\n😀\0\0".encode() + b"0:",
               pieces=(b"a", b"b", b"\n\xc3", b"\xa9\n", b"x\r", b"\n\xf0\x9f", b"\x98\x80\0\0"))
    # The file gets longer after its end was read, which nobody hears of.
    longer = 'match io::write("given", "a\\nb\\nc\\n") { Ok(_) => io::print("longer "), Err(why) => io::println(why), }'
    for kind in ("line", "all"):
        yield Case(f"read-longer-after-{kind}", program(f"line();\n{kind}();\n{longer}\nline();\nall();", READ_RITES),
                   b"2:a\n0:longer 0:0:", files={"given": b"a\n"}, input="given")
    # The file gets longer before that, so the rest belongs to it.
    yield Case("read-longer-before-end", program(f"line();\n{longer}\nall();\nline();", READ_RITES),
               b"2:a\nlonger 4:b\nc\n0:", files={"given": b"a\n"}, input="given")
    for name, more, shown in (("closed", {"input": "closed"}, "Bad file descriptor"),
                              ("folder", {"input": "folder", "files": {"folder": None}}, "Is a directory")):
        yield Case(f"read-{name}", program("line();\nall();\nline();", READ_RITES), f"{shown}\n".encode() * 3, **more)
    yield Case("read-none", program("line();\nall();", READ_RITES), b"0:0:", input="/dev/null")


FILE_RITES = """rite text(path: str) {
    match io::read_to_string(path) {
        Ok(found) => io::println(found.len()),
        Err(why) => io::println(why),
    }
}
rite put(path: str, contents: str) {
    match io::write(path, contents) {
        Ok(_) => io::println("written"),
        Err(why) => io::println(why),
    }
}
rite bytes(path: str, values: &mut Vec[int]) {
    match io::read_bytes(path, &mut *values) {
        Ok(_) => io::println(values.len()),
        Err(why) => io::println(why),
    }
}
rite put_bytes(path: str, values: &Vec[int]) {
    match io::write_bytes(path, values) {
        Ok(_) => io::println("written"),
        Err(why) => io::println(why),
    }
}
"""


def sharing():
    """Input that a program does not use is there for the next one, if the input is a file."""
    first = 'match io::read_line() { Ok(text) => { io::print(text); if text == "two\\n" { END } }, Err(why) => io::println(why), }'
    given = b"one\ntwo\nthree\nfour"
    for name, end, message in (
        ("return", "return;", b""),
        ("panic", 'panic("it broke");', b"lesion: it broke\n"),
        ("divide", "io::println(n(1) / n(0));", b"lesion: division by zero\n"),
        ("index", "vessel cells: Vec[int] = Vec::new(); io::println(cells[n(3)]);", b"lesion: index out of bounds\n"),
        ("assert", "assert_eq(n(1), n(2));", b"lesion: assert_eq failed (got 1, expected 2)\n"),
        ("assert-str", 'assert_eq(text, "one");', b"lesion: assert_eq failed (strings differ)\n"),
    ):
        yield Case(f"sharing-{name}", program(first.replace("END", end), NUMBER), given, message, 1 if message else 0, stdin=given, turns=2)
    yield Case("sharing-err", f"{GRAFTS}rite main() -> Result[void, str] {{ {first.replace('END', 'return Err(text);')} return Ok(()); }}\n",
               given, b"lesion: two\n\n", 1, stdin=given, turns=2)
    yield Case("sharing-result", f"{GRAFTS}rite main() -> int {{ {first.replace('END', 'return 7;')} return 0; }}\n",
               given, code=7, stdin=given, turns=2)
    # Nothing is left for the second one, whose line is empty.
    yield Case("sharing-all", program("line();\nall();", READ_RITES), b"4:one\n14:two\nthree\nfour0:0:", stdin=given, turns=2)
    yield Case("sharing-end", program("line();\nline();\nline();", READ_RITES), b"2:a\n1:b0:0:0:0:", stdin=b"a\nb", turns=2)
    # Lines that need more than one buffer, and more than one buffer that is left.
    long = b"x" * 70000 + b"\n"
    yield Case("sharing-large", program("line();\nline();", READ_RITES), (b"70001:" + long) * 4 + long * 3, stdin=long * 7, turns=2)
    yield Case("sharing-not-utf8", program("line();", READ_RITES), f"{BAD_BYTES}\n2:b\nc".encode(), stdin=b"\xff\nb\nc", turns=2)
    # A pipe cannot take back what a program has read.
    yield Case("sharing-pipe", program("line();", READ_RITES), b"4:one\n0:", pieces=(given,), turns=2)
    yield Case("sharing-with-c", program("line();\nio::println(take_char());", READ_RITES + 'extern "C" rite take_char() -> int;\n'),
               b"4:one\n116\n3:wo\n116\nhree\nfour", stdin=given, c_source=TAKE_CHAR, turns=2)


def file_case(name, main, stdout, **more):
    return Case(f"file-{name}", program(main, FILE_RITES), stdout, **more)


def files():
    every = "".join(f"{i}\n" for i in range(256)).encode()
    yield file_case("write-and-read", """put("made", "one é\\n");
match io::read_to_string("made") {
    Ok(found) => io::print(found),
    Err(why) => io::println(why),
}
put("made", "two");
text("made");""", "written\none é\nwritten\n3\n".encode())
    yield file_case("every-byte", """vessel mut values: Vec[int] = Vec::new();
for i in 0..256 { values.push(i); }
put_bytes("made", &values);
vessel mut back: Vec[int] = Vec::new();
bytes("made", &mut back);
for i in 0..back.len() { io::println(back[i]); }
vessel mut given: Vec[int] = Vec::new();
bytes("given", &mut given);
for i in 0..given.len() { io::println(given[i]); }
text("given");""", b"written\n256\n" + every + b"256\n" + every + b"file is not valid UTF-8\n",
                    files={"given": bytes(range(256))})
    yield file_case("byte-outside", """vessel mut values: Vec[int] = Vec::new();
values.push(256);
put_bytes("kept", &values);
values[0] = -1;
put_bytes("kept", &values);
text("kept");""", b"byte 256 is outside 0 to 255\nbyte -1 is outside 0 to 255\n4\n", files={"kept": b"kept"})
    missing = "No such file or directory\n"
    yield file_case("missing", """text("none");
vessel mut values: Vec[int] = Vec::new();
values.push(1);
bytes("none", &mut values);
io::println(values.len());
put("none/made", "x");""", f"{missing}{missing}1\n{missing}".encode())
    folder = "Is a directory\n"
    yield file_case("folder", """text("folder");
vessel mut values: Vec[int] = Vec::new();
values.push(1);
bytes("folder", &mut values);
io::println(values.len());
put("folder", "x");""", f"{folder}{folder}1\n{folder}".encode(), files={"folder": None})
    if os.geteuid() != 0:
        denied = "Permission denied\n"
        yield file_case("no-permission", """text("closed");
vessel mut values: Vec[int] = Vec::new();
bytes("closed", &mut values);
put("closed", "x");""", (denied * 3).encode(), files={"closed": b"secret"}, unreadable=("closed",))
    invalid = "Invalid argument\n"
    yield file_case("nul-in-path", """text("a\\0b");
vessel mut values: Vec[int] = Vec::new();
bytes("a\\0b", &mut values);
put("a\\0b", "x");""", (invalid * 3).encode())
    yield file_case("empty", """text("empty");
vessel mut values: Vec[int] = Vec::new();
bytes("empty", &mut values);
put("made", "");
text("made");
put_bytes("bytes", &values);
text("bytes");""", b"0\n0\nwritten\n0\nwritten\n0\n", files={"empty": b""})
    yield file_case("path-empty", """text("");
vessel mut values: Vec[int] = Vec::new();
bytes("", &mut values);
put("", "x");
put_bytes("", &values);""", (missing * 4).encode())
    yield file_case("path-long", 'vessel mut long = "x"; for _ in 0..11 { long = long ++ long; } text(long); put(long, "x"); text("é/ü");',
                    f"File name too long\nFile name too long\n{missing}".encode())
    # A large text has a zero at its end too. The variable has macOS fill new memory.
    yield file_case("path-from-file", """match io::read_to_string("path") {
    Ok(path) => text(path),
    Err(why) => io::println(why),
}""", b"5\n", files={"path": b"./" * 200 + b"found", "found": b"found"}, env={"MallocScribble": "1"})
    yield file_case("path-not-ascii", """put("é ü", "x"); text("é ü");""", b"written\n1\n")
    # A file that has no place for all of it keeps the first part.
    yield file_case("too-large", """vessel mut long = "x"; for _ in 0..17 { long = long ++ long; }
put("made", long); text("made");
vessel mut values: Vec[int] = Vec::new(); for _ in 0..5000 { values.push(7); }
put_bytes("bytes", &values); text("bytes"); put("small", "x");""", b"File too large\n4096\nFile too large\n4096\nwritten\n",
                    most_bytes=4096)
    # All may read and write a new file, unless the mask of the user says otherwise.
    yield Case("file-mode", program("""set_mask(0); put("open", "x"); io::println(mode(0)); set_mask(18); put("made", "x"); io::println(mode(1));
vessel values: Vec[int] = Vec::new(); put_bytes("bytes", &values); io::println(mode(2)); put("open", "y"); io::println(mode(0));""",
                                    FILE_RITES + 'extern "C" rite set_mask(mask: int);\nextern "C" rite mode(file: int) -> int;\n'),
               b"written\n438\nwritten\n420\nwritten\n420\nwritten\n438\n",
               c_source="""#include <stdint.h>
#include <sys/stat.h>
void set_mask(int64_t mask) { umask((mode_t)mask); }
int64_t mode(int64_t file) { struct stat found; return stat(((const char *[]){"open", "made", "bytes"})[file], &found) ? -1 : found.st_mode & 0777; }
""")
    # A pipe with a name gives the file in pieces, the last one with half a character.
    fed = (b"a" * 5000, b"\xc3", b"\xa9" + b"b" * 70000, b"c")
    yield file_case("pieces", 'text("pipe");', b"75003\n", pieces=fed, fed="pipe")
    yield file_case("pieces-not-utf8", 'text("pipe");', b"file is not valid UTF-8\n", pieces=(*fed, b"\xc3"), fed="pipe")
    yield file_case("pieces-bytes", """vessel mut values: Vec[int] = Vec::new(); values.push(-5);
bytes("pipe", &mut values); io::println(values[0]); io::println(values[5001]); io::println(values[75003]);""", b"75004\n-5\n195\n99\n",
                    pieces=fed, fed="pipe")
    # Around the size of the memory for the first read.
    sizes = (65535, 65536, 65537, 131072)
    yield file_case("sizes", "".join(f'text("{size}"); vessel mut of_{size}: Vec[int] = Vec::new(); bytes("{size}", &mut of_{size});\n' for size in sizes),
                    "".join(f"{size}\n{size}\n" for size in sizes).encode(), files={str(size): b"x" * size for size in sizes})
    size = 5 * (1 << 20)
    # The sum of the bytes shows that they are the ones that were written.
    total = sum(i % 251 for i in range(size))
    yield file_case("five-megabytes", f"""vessel mut values: Vec[int] = Vec::new();
for i in 0..{size} {{ values.push(i % 251); }}
put_bytes("made", &values);
vessel mut back: Vec[int] = Vec::new();
bytes("made", &mut back);
vessel mut total = 0;
for i in 0..back.len() {{ total = total + back[i]; }}
io::println(total);
text("given");""", f"written\n{size}\n{total}\n{size}\n".encode(), files={"given": b"a" * size})


def arguments():
    source = program("""io::println("start");
vessel args = env::args();
io::println(args.len());
for i in 0..args.len() { io::println(fmt::format("{}:{}", args[i].len(), args[i])); }""")
    yield Case("args-none", source, b"start\n0\n")
    yield Case("args-empty", source, b"start\n1\n0:\n", args=("",))
    yield Case("args-utf8", source, "start\n2\n2:é\n9:two words\n".encode(), args=("é", "two words"))
    yield Case("args-not-utf8", source, b"start\n", b"lesion: command-line argument is not valid UTF-8\n", 1,
               args=("a", b"\xff"))


def lost_output():
    source = program('for i in 0..10000 { io::println(i); }\nio::eprintln("done");')
    yield Case("output-closed", source, stderr=b"done\n", output="closed")
    if platform.system() == "Linux":
        yield Case("output-full", source, stderr=b"done\n", output="full")


def owner(kind, main, rites, expected):
    return Case(f"owner-{kind}", program(main, rites), expected.encode(), env={"NECROSIS_DEBUG_LEAKS": "1"})


def owners():
    """Each kind of owned value, made, read, changed, dropped, returned and moved."""
    for kind, tissue, first, second, shown in (
        ("int", "int", "1", "42", "42"),
        ("float", "float", "1.5", "2.5", "2.5"),
        ("bool", "bool", "true", "false", "false"),
        ("char", "char", "'a'", "'é'", "é"),
    ):
        yield owner(kind, f"""vessel mut value = make();
*value = {second};
vessel kept = value;
io::println(*kept);
take(kept);
vessel mut again = make();
again = make();
io::println(*again == {first});""", f"""rite make() -> ~{tissue} {{ vessel made = ~{first}; return made; }}
rite take(value: ~{tissue}) {{ io::println(*value); }}
""", f"{shown}\n{shown}\ntrue\n")
    yield owner("str", """vessel mut value = make(1);
value = ~(*value ++ "+");
vessel kept = value;
io::println(*kept);
take(kept);""", """rite make(n: int) -> ~str { vessel made = ~fmt::format("made {}", n); return made; }
rite take(value: ~str) { io::println(*value); }
""", "made 1+\nmade 1+\n")
    yield owner("vec", """vessel mut items = make();
items.push("o" ++ "ld");
(*items)[0] = "fi" ++ "rst";
vessel kept = items;
take(kept);""", """rite make() -> ~Vec[str] { vessel mut made: ~Vec[str] = ~Vec::new(); made.push("o" ++ "ne"); return made; }
rite take(items: ~Vec[str]) { for i in 0..items.len() { io::println((*items)[i]); } }
""", "first\nold\n")
    yield owner("map", """vessel mut values = make();
values.insert(2, "t" ++ "wo");
(*values).insert(1, "upd" ++ "ated");
vessel kept = values;
take(kept);""", """rite make() -> ~Map[int, str] { vessel mut made: ~Map[int, str] = ~Map::new(); made.insert(1, "o" ++ "ne"); return made; }
rite take(values: ~Map[int, str]) {
    io::println(values.len());
    match values.get(1) { Some(found) => io::println(*found), None => io::println("none"), }
    match values.get(2) { Some(found) => io::println(*found), None => io::println("none"), }
}
""", "2\nupdated\ntwo\n")
    yield owner("set", """vessel mut seen = make();
io::println(seen.insert("t" ++ "wo"));
io::println(seen.insert("o" ++ "ne"));
vessel kept = seen;
take(kept);""", """rite make() -> ~Set[str] { vessel mut made: ~Set[str] = ~Set::new(); vessel _new = made.insert("o" ++ "ne"); return made; }
rite take(seen: ~Set[str]) { io::println(seen.contains("two")); io::println(seen.len()); }
""", "true\nfalse\ntrue\n2\n")
    yield owner("queue", """vessel mut line = make();
line.push("t" ++ "wo");
match line.pop() { Some(found) => io::println(found), None => io::println("none"), }
vessel kept = line;
take(kept);""", """rite make() -> ~Queue[str] { vessel mut made: ~Queue[str] = ~Queue::new(); made.push("o" ++ "ne"); return made; }
rite take(line: ~Queue[str]) {
    match (*line).peek() { Some(found) => io::println(*found), None => io::println("none"), }
    io::println(line.len());
}
""", "one\ntwo\n1\n")
    yield owner("option", """vessel mut value = make();
take(value);
vessel mut other = make();
other = ~None;
vessel kept = other;
take(kept);
vessel text = ~Some("t" ++ "ext");
keep(text);
io::println("done");""", """rite make() -> ~Option[int] { vessel made: ~Option[int] = ~Some(7); return made; }
rite take(value: ~Option[int]) { match *value { Some(found) => io::println(found), None => io::println("none"), } }
rite keep(text: ~Option[str]) {}
""", "7\nnone\ndone\n")
    # In an owner, an option of these has an object of its own, and elsewhere it is the value
    # itself. `kept` outlives the owner that it is from.
    for kind, tissue, value, show in (
        ("str", "str", 't ++ "xt"', "io::println(found);"),
        ("record", "Count", 'Count { value: 42, name: t ++ "xt" }', "io::println(found.name);"),
        ("result", "Result[str, str]", 'Err(t ++ "xt")', "match found { Ok(_) => io::println(\"ok\"), Err(why) => io::println(why), }"),
    ):
        yield owner(f"option-{kind}", """vessel mut value = make("te");
match *value { Some(found) => show(found), None => io::println("none"), }
match *value { Some(found) => show(found), None => io::println("none"), }
vessel mut kept = *value;
take(back(value));
take(kept);
value = make("ne");
*value = None;
match *value { Some(found) => show(found), None => io::println("none"), }
match *value { Some(found) => show(found), None => io::println("none"), }
kept = *value;
take(back(value));
take(kept);""", f"""tissue Count {{ value: int, name: str, }}
derive Copy for Count;
rite make(t: str) -> ~Option[{tissue}] {{ vessel made: ~Option[{tissue}] = ~Some({value}); return made; }}
rite back(value: ~Option[{tissue}]) -> Option[{tissue}] {{ return *value; }}
rite show(found: {tissue}) {{ {show} }}
rite take(value: Option[{tissue}]) {{ match value {{ Some(found) => show(found), None => io::println("none"), }} }}
""", "text\n" * 4 + "none\n" * 4)
    # The option inside is the text itself or none, and only the outer one has an object.
    yield owner("option-option", """vessel mut value = make("te");
show(*value);
show(*value);
vessel mut kept = *value;
take(value);
show(kept);
value = ~Some(None);
show(*value);
kept = *value;
take(value);
show(kept);
value = make("ne");
*value = None;
show(*value);
kept = *value;
take(value);
show(kept);""", """rite make(t: str) -> ~Option[Option[str]] { vessel made: ~Option[Option[str]] = ~Some(Some(t ++ "xt")); return made; }
rite take(value: ~Option[Option[str]]) { show(*value); }
rite show(value: Option[Option[str]]) {
    match value {
        Some(inner) => match inner { Some(text) => io::println(text), None => io::println("some none"), },
        None => io::println("none"),
    }
}
""", "text\n" * 4 + "some none\n" * 3 + "none\n" * 3)
    yield owner("result", """vessel mut value = make();
take(value);
vessel mut other = make();
other = ~Err("no" ++ "pe");
vessel kept = other;
take(kept);""", """rite make() -> ~Result[str, str] { vessel made: ~Result[str, str] = ~Ok("y" ++ "es"); return made; }
rite take(value: ~Result[str, str]) { match *value { Ok(found) => io::println(found), Err(why) => io::println(why), } }
""", "yes\nnope\n")
    yield owner("record", """vessel mut item = make();
(*item).value = 42;
vessel kept = item;
take(kept);""", """tissue Count { value: int, name: str, }
rite make() -> ~Count { vessel made = ~(Count { value: 1, name: "co" ++ "unt" }); return made; }
rite take(item: ~Count) { io::println(item.value); io::println(item.name); }
""", "42\ncount\n")


def cases():
    return [case for group in (ends, order, names, printing, floats, conversions, bytes_to_texts, terminal, waiting, reading, sharing, files, arguments, lost_output, owners) for case in group()]


def on_terminal(command, case, folder, env):
    """Run with a terminal as output, and as input or standard error if the case says so. Gives stdout, stderr and the exit code."""
    master, slave = pty.openpty()
    # Without these, the terminal changes the bytes and writes the input back.
    modes = termios.tcgetattr(slave)
    modes[1] &= ~termios.OPOST
    modes[3] &= ~termios.ECHO
    termios.tcsetattr(slave, termios.TCSANOW, modes)
    typed = case.output == "typed"
    child = subprocess.Popen(command, cwd=folder, env=env, stdin=slave if typed else subprocess.PIPE,
                             stdout=slave, stderr=slave if case.output == "messages" else subprocess.PIPE)
    shown = b""

    def read(wait):
        nonlocal shown
        if not select.select([master], [], [], wait)[0]:
            return False
        shown += os.read(master, 65536)
        return True

    try:
        deadline = time.monotonic() + 10
        while case.shown_first not in shown and time.monotonic() < deadline:
            read(0.1)
        early = case.shown_first in shown
        if typed:
            os.write(master, case.stdin)
        else:
            # A program that has ended reads nothing. What it showed and its exit code tell why.
            with contextlib.suppress(BrokenPipeError):
                child.stdin.write(case.stdin)
            with contextlib.suppress(BrokenPipeError):
                child.stdin.close()
        deadline = time.monotonic() + LIMIT
        while child.poll() is None:
            if time.monotonic() > deadline:
                raise subprocess.TimeoutExpired(command, LIMIT)
            read(0.1)
        # The slave stays open until here, as macOS drops unread output when it closes.
        while read(0.1):
            pass
        errors = child.stderr.read() if child.stderr else b""
    finally:
        if child.poll() is None:
            child.kill()
            child.wait()
        os.close(slave)
        os.close(master)
    if not early:
        errors += b"(not shown before the input)"
    return shown, errors, child.returncode


def without_blocking(command, case, folder, env):
    """Run with pipes that do not block. Gives stdout, stderr and the exit code."""
    pipes = [os.pipe(), os.pipe()]
    for _, end in pipes:
        os.set_blocking(end, False)
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    child = subprocess.Popen(command, cwd=folder, env=env, stdin=subprocess.DEVNULL, stdout=pipes[0][1], stderr=pipes[1][1])
    for _, end in pipes:
        os.close(end)
    if case.output == "late":
        time.sleep(1)
    found = {start: b"" for start, _ in pipes}
    still = set(found)
    deadline = time.monotonic() + LIMIT
    try:
        while still:
            for start in select.select(list(still), [], [], max(0, deadline - time.monotonic()))[0]:
                some = os.read(start, 4096 if case.output == "slow" else 65536)
                found[start] += some
                if not some:
                    still.remove(start)
            if case.output == "slow":
                time.sleep(0.0005)
            if time.monotonic() > deadline:
                raise subprocess.TimeoutExpired(command, LIMIT)
        code = child.wait(LIMIT)
    finally:
        if child.poll() is None:
            child.kill()
            child.wait()
        for start in found:
            os.close(start)
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    busy = after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime
    errors = found[pipes[1][0]]
    # One that asks again and again works for the whole second.
    if case.output == "late" and busy > 0.5:
        errors += b"(works while it waits)"
    return found[pipes[0][0]], errors, code


def feed(place, pieces):
    """Write these one after another to an open file or a pipe with a name."""
    try:
        with os.fdopen(place, "wb", 0) if isinstance(place, int) else open(place, "wb", 0) as file:
            for piece in pieces:
                time.sleep(0.03)
                file.write(piece)
    except BrokenPipeError:
        pass


def run_one(path, case, folder, env):
    for name, data in case.files.items():
        if data is None:
            (folder / name).mkdir()
        else:
            (folder / name).write_bytes(data)
    for name in case.unreadable:
        (folder / name).chmod(0)
    command = [str(path), *case.args]
    if case.output in ("terminal", "typed", "messages"):
        return on_terminal(command, case, folder, env)
    if case.output in ("slow", "late"):
        return without_blocking(command, case, folder, env)
    options = {"cwd": folder, "env": env, "input": case.stdin, "timeout": LIMIT}
    if case.output == "file":
        with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as errors:
            done = subprocess.run(command, stdout=out, stderr=errors, **options)
            out.seek(0)
            errors.seek(0)
            return out.read(), errors.read(), done.returncode
    if case.output == "full":
        with open("/dev/full", "wb") as full:
            done = subprocess.run(command, stdout=full, stderr=subprocess.PIPE, **options)
        return b"", done.stderr, done.returncode
    if case.output == "closed":
        command = ["/bin/sh", "-c", 'exec "$0" "$@" >&-', *command]
    if case.most_bytes:
        # Without the signal, which would end the program. Shells count in blocks of different sizes.
        limits = ("import os, resource, signal, sys; signal.signal(signal.SIGXFSZ, signal.SIG_IGN); "
                  f"resource.setrlimit(resource.RLIMIT_FSIZE, ({case.most_bytes}, {case.most_bytes})); os.execv(sys.argv[1], sys.argv[1:])")
        command = [sys.executable, "-c", limits, *command]
    if case.input == "closed":
        command = ["/bin/sh", "-c", 'exec "$0" "$@" <&-', *command]
    elif case.input or case.turns and not case.pieces:
        if not case.input:
            (folder / "input").write_bytes(case.stdin)
        options["stdin"] = os.open(folder / (case.input or "input"), os.O_RDONLY)
        del options["input"]
    feeder = None
    if case.pieces:
        if case.fed:
            place = folder / case.fed
            os.mkfifo(place)
        else:
            options["stdin"], place = os.pipe()
            del options["input"]
            os.set_inheritable(place, False)
        feeder = threading.Thread(target=feed, args=(place, case.pieces), daemon=True)
        feeder.start()
    try:
        done = subprocess.run(command, capture_output=True, **options)
        for _ in range(case.turns - 1):
            again = subprocess.run(command, capture_output=True, **options)
            done = subprocess.CompletedProcess(command, again.returncode, done.stdout + again.stdout, done.stderr + again.stderr)
        while case.turns and (rest := os.read(options["stdin"], 65536)):
            done.stdout += rest
    finally:
        if "stdin" in options:
            os.close(options["stdin"])
    if feeder:
        feeder.join(LIMIT)
    return done.stdout, done.stderr, done.returncode


def difference(what, found, expected):
    if found == expected:
        return None
    if isinstance(found, int):
        return f"{what} is {found}, not {expected}"
    # The bytes around the first difference, as some outputs are large.
    at = next((i for i, (a, b) in enumerate(zip(found, expected)) if a != b), min(len(found), len(expected)))
    start = max(0, at - 20)
    return (f"{what} differs at byte {at} of {len(found)}, expected {len(expected)}: "
            f"{found[start:at + 40]!r}, not {expected[start:at + 40]!r}")


def run(builds, only=None):
    """What differs, a line for each case, mode and part of the result."""
    chosen = [case for case in cases() if only in (None, case.name)]
    if not chosen:
        return [f"there is no case {only}"]
    if only is None:
        if platform.system() != "Linux":
            print("cases: output-full is skipped, as only Linux itself has /dev/full")
        if os.geteuid() == 0:
            print("cases: file-no-permission is skipped, as the root user may read any file")
    env = {name: value for name, value in os.environ.items() if name != "NECROSIS_DEBUG_LEAKS"}
    if builds.sanitize:
        # Some cases end with a lesion while values are alive.
        env["ASAN_OPTIONS"] = "detect_leaks=0"
    problems = []
    # Cases that share a program share its build.
    built = {}
    directory = Path(tempfile.mkdtemp(prefix="cases-", dir=builds.directory))
    for number, case in enumerate(chosen):
        for mode in case.modes:
            label = f"{case.name} ({'release' if mode else 'debug'})"
            key = (case.source, case.c_source, tuple(mode))
            if key not in built:
                stem = f"case-{number}-{'release' if mode else 'debug'}"
                source = directory / f"{stem}.nc"
                source.write_text(case.source)
                c_sources = []
                if case.c_source:
                    c_sources.append(source.with_suffix(".c"))
                    c_sources[0].write_text(case.c_source)
                output = directory / stem
                built[key] = (builds.native([source], output, mode, c_sources=c_sources), output)
            refused, path = built[key]
            if case.refused:
                if refused is None or not refused.strip().endswith(f": {case.refused}"):
                    problems.append(f"{label}: is {'not refused' if refused is None else f'refused: {refused.strip()}'}")
                continue
            if refused is not None:
                problems.append(f"{label}: is refused: {refused.strip()}")
                continue
            folder = Path(tempfile.mkdtemp(dir=directory))
            try:
                stdout, stderr, code = run_one(path, case, folder, {**env, **case.env})
            except subprocess.TimeoutExpired:
                problems.append(f"{label}: takes more than {LIMIT} seconds")
                continue
            for found in (difference("stdout", stdout, case.stdout), difference("stderr", stderr, case.stderr),
                          difference("the exit code", code, case.code)):
                if found:
                    problems.append(f"{label}: {found}")
    print(f"cases: {len(chosen)} cases, {builds.count_linked()}")
    return problems


def native_backend():
    """The script that builds programs, whose name has a hyphen."""
    spec = importlib.util.spec_from_file_location("native_backend", Path(__file__).with_name("native-backend.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main():
    backend = native_backend()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, default=backend.ROOT / "compiler/target/release/necrosis")
    parser.add_argument("--only", metavar="NAME", help="run only this case")
    parser.add_argument("--target", choices=(backend.MAC, backend.LINUX), help="the processor and system of the programs")
    arguments = parser.parse_args()
    target, linker = backend.choose(arguments.target)
    with tempfile.TemporaryDirectory(prefix="necrosis-cases-") as name:
        builds = backend.Builds(Path(name), backend.ROOT / "target/debug/necrosis", arguments.compiler,
                                False, target, linker)
        problems = run(builds, arguments.only)
    for problem in problems:
        print(problem)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
