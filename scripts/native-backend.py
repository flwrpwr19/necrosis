"""Compare programs from the native backend in Necrosis with the Rust compiler's.

Both builds of a program must print the same and end the same way, in debug and
release mode. The programs are the native goldens, written cases for the limits of
the machine code, and random ones, and none of them may leak. The compiler and the MIR
reader must also build themselves: the compiler that the backend makes has to write the
same objects as the one that made it.

On macOS with ARM64, our own linker makes the programs, and one that it refuses is a
failure. The C compiler still links the programs with C sources and those of `memory`,
which are in C. `--linker cc` has it link all of them. The output counts what each has
linked.

The runtime of the programs is the one in Necrosis. The checks of its memory also run on
the one in C, which the other backends have.

Programs for Linux on x64 also run on a Mac: they become programs for macOS on x64, for
Rosetta to run.
"""

import argparse
import importlib.util
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import decimal
import heapq
from itertools import zip_longest
import math
import os
from pathlib import Path
import platform
import random
import re
import struct
import subprocess
import sys
import tempfile

import compiler_projects
import elf_for_rosetta

ROOT = Path(__file__).resolve().parent.parent
RUNTIME = ROOT / "bootstrap/src/runtime.h"
RUNTIME_TOMES = ROOT / "runtime/src"
MEMORY_RITES = ROOT / "scripts/native-memory-rites.c"
FIXTURES = ROOT / "crates/necrosis_driver/tests/fixtures"
# Programs whose values hold lists and maps, and what they print. The last one nests so many
# that a release which calls itself needs more than the stack they get.
HOLDS_COLLECTIONS = {
    "lists_in_records": "2\nsecond\n1\n5\n2\n2\nnone\n4\n1\n",
    "lists_in_payloads": "3\nno list\nno list\n30\n9\n21\n1\n2\n15\n1\n8\n7\n3\n5\n6\n1\n2\n6\n5\n3\n",
    "deep_tree": "done\n",
}
SMALL_STACK = ["sh", "-c", 'ulimit -s 512 && exec "$0"']
DEBUG_MEMORY = ROOT / "scripts/debug-memory.c"
RANDOM_PROGRAMS = 60
MAC = "aarch64-apple-darwin"
LINUX = "x86_64-unknown-linux-gnu"
# The targets whose programs a system can run, with its own first.
TARGETS = {("Darwin", "arm64"): (MAC, LINUX), ("Linux", "x86_64"): (LINUX,)}
MODES = ([], ["--release"])
# The tome of the runtime for each system. The others graft it as `system`.
SYSTEM_TOMES = {MAC: "system_macos", LINUX: "system_linux"}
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

# The rites on memory of the runtime in Necrosis, for the checks of the one in C.
C_MEMORY_ACCESS = """
int64_t necrosis_rt_object_new(int64_t size, int64_t kind) {
    return (int64_t)(uintptr_t)object_alloc((size_t)size, (ObjectKind)kind);
}
int64_t necrosis_rt_block_take(int64_t size) { return (int64_t)(uintptr_t)block_alloc((size_t)size); }
void necrosis_rt_block_give(int64_t address, int64_t size) { block_free((void *)(uintptr_t)address, (size_t)size); }
int64_t necrosis_rt_block_resize(int64_t address, int64_t old, int64_t new) {
    int64_t resized = necrosis_rt_block_take(new);
    if (address) {
        memcpy((void *)(uintptr_t)resized, (void *)(uintptr_t)address, (size_t)old);
        necrosis_rt_block_give(address, old);
    }
    return resized;
}
void necrosis_rt_retain_tagged(int64_t tag, int64_t bits) { retain_payload(tag, (uint64_t)bits); }
void necrosis_rt_release_tagged(int64_t tag, int64_t bits) { release_payload(tag, (uint64_t)bits); }
void necrosis_rt_release_inside(int64_t value, int64_t kind) {
    release_inside((void *)(uintptr_t)value, (ObjectKind)kind);
}
int64_t live(void) { return live_object_count(); }
"""
# The checks of memory compare our `first_broken` with the one in C, which says what a text is.
TEXT_ACCESS = """
int c_is_utf8(const unsigned char *data, size_t length) { return valid_utf8(data, length); }
"""
# What else the checks of memory need of the runtime in C. They do not look for a lesion by its
# number there, as only the one in Necrosis has numbers.
WHOLE_C_ACCESS = """
_Alignas(8) char necrosis_state[320];
void necrosis_rt_flush(void) { fflush(stdout); }
_Noreturn void necrosis_rt_exit(int64_t code) { exit((int)code); }
void necrosis_rt_memory_lesion(int64_t number) { (void)number; abort(); }
void *necrosis_rt_new_text(int64_t length) { return string_alloc((size_t)length); }
int64_t necrosis_rt_region_take(int64_t region, int64_t size) {
    return (int64_t)(uintptr_t)allocate_in_region((Region *)(uintptr_t)region, (size_t)size);
}
void necrosis_rt_region_give(int64_t region) { release_region((Region *)(uintptr_t)region); }
"""
# What the programs find in the folder `files`, which is where they run.
FILES = {"bytes": bytes(range(256)) * 300, "empty": b""}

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
# What the runtime must not be called for: these are a few steps in the code itself.
IN_PLACE = {
    "float-pairs": [f"float_{name}" for name in ("add", "sub", "mul", "div", "neg", "eq", "ne", "lt", "le", "gt", "ge")],
    "items": ["vec_len", "float_add", "float_mul"],
    "pushes": ["queue_len"],
}
# What a program must only call the runtime for when a collection is full.
SKIPPED_CALLS = {"pushes": ["queue_push", "vec_push_bits"]}
OBJECTS = ["option_wrap", "option_none", "option_is_some", "option_payload", "record_new", "record_set", "record_get"]
# What a release program must not call the runtime for, as its options and records are numbers.
COLLECTION_OPTIONS = ["vec_get", "vec_get_tagged", "vec_pop", "vec_pop_tagged", "map_get", "queue_pop", "queue_pop_tagged", "queue_peek", "queue_peek_tagged"]
WITHOUT_OBJECTS = {"placed": OBJECTS, "placed-wide": OBJECTS, "found": OBJECTS + COLLECTION_OPTIONS, "inlined": OBJECTS, "pushes": ["queue_take"]}
# The rites, by the order of a program, that return early within so many instructions on ARM64.
# The ones of `seldom` need eleven of them for the rest by 7.
RETURNS_SOON = {"early": [(0, 5)], "seldom": [(5, 23), (6, 22), (7, 23)]}
# The rites, by the order of a program, whose loops load nothing from the stack in release mode
# on ARM64, as their collections are in registers.
HELD_IN_REGISTERS = {"homes": [1]}
# What the rites, by the order of a program, must not call the runtime for in release mode on ARM64.
CALLS_NONE = {"objects": [(0, OBJECTS), (1, OBJECTS + ["retain", "release", "clean_up"])]}
# The rites of the runtime, by their tome, that must have copies of others on ARM64.
CALLS_NONE_RUNTIME = {
    "maps": [("find", ["find_number", "find_text"]), ("find_text", ["necrosis_rt_str_equal"]), ("put_new", ["find_number", "start_of_number"]),
             ("necrosis_rt_map_insert", ["necrosis_rt_retain_tagged"])],
    "counts": [("necrosis_rt_retain_tagged", ["necrosis_rt_retain"]), ("necrosis_rt_release_tagged", ["necrosis_rt_release"])],
}
# The rites of the runtime that need no frame on ARM64, as each of their calls is the last one.
WITHOUT_FRAME = ["necrosis_rt_map_insert", "necrosis_rt_release", "necrosis_rt_release_tagged", "necrosis_rt_object_new",
                 *(f"necrosis_rt_{name}" for name in ("vec_push", "str_vec_push", "vec_index", "str_vec_index", "queue_peek", "option_int", "result_int", "str_byte_at"))]
# Where the compiler and the runtime have the place of C's output stream in the memory of the runtime.
STREAM_TOMES = (ROOT / "compiler/src/machine.nc", RUNTIME_TOMES / "memory.nc")
# How the table of powers writes floats, against the exact way. The program in C takes a million
# random floats, and prints how many texts differ, and whether the table can write nearly all.
WRITES_FLOATS = ("write_with_powers", "write_exactly")
FLOATS_BOTH_WAYS = """#include <inttypes.h>
#include <stdio.h>
#include <string.h>
int64_t write_with_powers(char *, int64_t, int64_t);
int64_t write_exactly(char *, int64_t, int64_t);
int main(void) {
    uint64_t state = 8;
    int different = 0, undecided = 0;
    for (int turn = 0; turn < 1000000; turn++) {
        state = state * 6364136223846793005u + 1442695040888963407u;
        uint64_t bits = state ^ state >> 32;
        int64_t first = INT64_C(1) << 52, mantissa = bits % first, exponent = bits >> 52 & 2047;
        if (exponent == 2047 || (exponent == 0 && mantissa == 0)) continue;
        if (exponent == 0) exponent = 1; else mantissa += first;
        exponent -= 1075;
        char exact[64] = {0}, table[64] = {0};
        int64_t length = write_exactly(exact, mantissa, exponent) - (int64_t)exact;
        while (mantissa < first) mantissa *= 2, exponent--;
        int64_t end = write_with_powers(table, mantissa, exponent);
        if (end == 0) undecided++;
        else if (end - (int64_t)table != length || memcmp(exact, table, sizeof exact)) different++;
    }
    printf("%d different, %s\\n", different, undecided <= 1000 ? "nearly all decided" : "too many undecided");
}
"""

# Rites that the runtime gets for a test, and a program in C that gives them one address twice.
WRITTEN_TWICE = """graft memory;

expose extern "C" rite necrosis_rt_loads_again(first: int, second: int) -> int {
    vessel before = memory::load(first, 0);
    memory::store(second, 0, before + 1);
    return before * 1000 + memory::load(first, 0);
}

rite add_to(address: int) {
    memory::store_four(address, 0, memory::load_four(address, 0) + 1);
}

expose extern "C" rite necrosis_rt_loads_after_copy(first: int, second: int) -> int {
    vessel before = memory::load_four(first, 0);
    add_to(second);
    return before * 1000 + memory::load_four(first, 0);
}

expose extern "C" rite necrosis_rt_stores_again(first: int, second: int) -> int {
    memory::store_byte(first, 0, 5);
    vessel between = memory::load_byte(second, 0);
    memory::store_byte(first, 0, 6);
    return between * 1000 + memory::load_byte(second, 0);
}
""", """#include <inttypes.h>
#include <stdio.h>
int64_t necrosis_rt_loads_again(int64_t *, int64_t *);
int64_t necrosis_rt_loads_after_copy(int64_t *, int64_t *);
int64_t necrosis_rt_stores_again(int64_t *, int64_t *);
int main(void) {
    int64_t cell = 7;
    printf("%" PRId64 " ", necrosis_rt_loads_again(&cell, &cell));
    printf("%" PRId64 " ", necrosis_rt_loads_after_copy(&cell, &cell));
    printf("%" PRId64 "\\n", necrosis_rt_stores_again(&cell, &cell));
}
""", "7008 8009 5006\n"
# How often rites, by the order of a program, call themselves in release mode on ARM64. A last
# call that is a loop does not count, and one that has to stay a call does.
CALLS_ITSELF = {
    "last-calls": [
        (0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (8, 0), (9, 1), (10, 1), (11, 1),
    ],
    "last-calls-more": [
        (1, 0), (2, 2), (3, 1), (4, 1), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 1), (11, 2), (12, 1),
        (14, 0), (15, 0), (16, 0), (17, 1), (18, 0),
        (19, 0), (20, 0), (22, 0), (23, 0),
    ],
    "last-wraps": [(0, 0), (1, 2)],
    "early": [(0, 1)],
}
# The sizes of the divisors of `divided`, which has one rite for each of them, then one for each
# of their negatives, and at last one for `LOWEST`.
DIVISORS = [
    1, 2, 3, 5, 7, 10, 64, 641, 1000003, 4294967296,
    4611686018427387904, 4611686018427387905, 9223372036854775807,
]
# How often rites, by the order of a program, divide in release mode on ARM64. The ones of
# `divided` have a loop with checks of the bounds and one without. Each divides not at all by a
# constant of 2 to 2^62, once for the quotient and the remainder by a larger one, and twice by
# -1 and by what is no constant. Rite 10 of `repeated` has two such loops as well, and leaves
# them for a division of its own in two places, as nothing uses what a loop has made behind it.
DIVISIONS = {
    "divided": [
        *((rite, 0 if 2 <= size <= 2**62 else 2) for rite, size in enumerate(DIVISORS)),
        *((rite, 0 if 2 <= size <= 2**62 else 2) for rite, size in enumerate(DIVISORS[1:], len(DIVISORS) + 1)),
        (len(DIVISORS), 4),
        (2 * len(DIVISORS), 4),
    ],
    "repeated": [
        (0, 0), (1, 1), (2, 2), (3, 2), (4, 1), (6, 3), (7, 0), (8, 2), (9, 2), (10, 4), (11, 3), (12, 1), (13, 1),
        (14, 2), (15, 1), (16, 2),
    ],
}
# How often rites, by the order of a program, take the upper half of a product in release mode
# on ARM64: once for each quotient by a constant.
QUOTIENTS = {"repeated": [(0, 1), (3, 1)]}
# How often rites, by the order of a program, write a truth value in release mode on ARM64. A
# result that only decides where to go needs none. Rites 5, 6, 8 and 9 keep results: each side
# that knows one writes it, and rite 8 also calculates one of its own.
DIRECT = {"branches": [(1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (6, 1), (7, 0), (8, 3), (9, 1)]}
# How many moves between registers, and accesses of the stack, the longest loop of a rite has
# in release mode on ARM64. The search of a maze needs two moves for each of its four pushes,
# and only keeps values on the stack for which there is no register. The cell is not one. Most
# of the loop is there twice, with one check for all indexes and with one for each, and both
# count: these are eight moves in each.
MOVES = {"maze-turn": [(0, 16, 17)]}
# How many loads with a fixed offset, which are those of fields, the loops of rites have in
# release mode on ARM64. The ones of `fields` load them only after a collection has grown,
# and those of its rite 2 are there twice, as the indexes around one value have one check.
FIELD_LOADS = {"fields": [(0, 0), (1, 3), (2, 32)], "continues": [(0, 4), (1, 4)], "loops-shapes": [(0, 9), (1, 44), (2, 2)]}
# How often rites, by the order of a program, load the kind of an object in release mode on
# ARM64: once for each `match`.
TESTS_ONCE = {"objects": [(1, 2)]}
# Programs that are only the same in release mode, as their numbers wrap.
ONLY_RELEASE = ["last-wraps"]
# Programs with no larger frames in release mode than in debug mode, on ARM64.
SMALL_FRAMES = ["seldom"]
# The last loop of each program with the lesion of an index, on a vector of 12 items. Those of
# `step` and `late` leave it by one item, or only in the middle of the loop.
LEAVES_VECTOR = {
    "loops-past": "fill(&mut cells, 0, 14, 0);",
    "loops-before": "fill(&mut cells, -1, 14, 0);",
    "loops-wraps": "fill(&mut cells, 1, 14, 9223372036854775807);",
    "loops-short": "fill(&mut cells, 10, 14, 0);",
    "loops-one-past": "set(&mut cells, 0, 13, 0);",
    "loops-one-before": "set(&mut cells, -1, 12, 0);",
    "loops-base-wraps": "set(&mut cells, 0, 12, 9223372036854775807);",
    "loops-down-from-end": "step(&mut cells, 12, 12, -1);",
    "loops-down-past-start": "step(&mut cells, 11, 13, -1);",
    "loops-step-wraps": "step(&mut cells, 0, 9, 2305843009213693952);",
    "loops-step-wraps-down": "step(&mut cells, 0, 9, -2305843009213693952);",
    "loops-late": "late(&mut cells, 12);",
}
# The last loop of `FIELDS_LEFT`, on a vector of 30 items: one reads the item after them, the
# other sets the one before.
LEAVES_FIELDS = {
    "fields-past": "at = 25; vessel mut sum = 0; while at < 40 { sum = sum + cells[at]; if at == 29 { cells[0] = sum; } at = at + 1; } io::println(sum);",
    "fields-before": "at = 3; while at > -5 { cells[at] = at; at = at - 1; }",
}
# How many comparisons without signs, which check an index, the largest loop of a rite has at
# least on each turn, in release mode on ARM64. What is checked at once needs one. The last
# rite of `joined` has two vectors, and only one of them gets a check for all of its indexes.
# The loops of `joined-shorter` can take items away, so that each access keeps its own. So does
# each one to a vector that the loop pushes to, as most turns need its new items, which a
# check from before the loop does not know. Those are all in `joined-grown`, and in
# `joined-table` all but the three of the second rite to the vector that stays as it is. The
# rites of `joined-grown` and `joined-shorter` also read each index from a vector.
CHECKS = {
    "joined": [(0, 1), (1, 1), (2, 1), (3, 2), (4, 3)],
    "joined-grown": [(0, 5), (1, 4)],
    "joined-table": [(0, 3), (1, 5)],
    "joined-shorter": [(1, 4), (2, 4), (3, 4), (4, 4)],
}
# How many such comparisons a rite has in all. The loop has one constant only on some ways, so
# it has no copy, which would have its own.
UNSIGNED = re.compile(r"b\.(hs|lo|hi|ls)\t|cset\t.*(hs|lo|hi|ls)$")
CHECKS_ONCE = {"joined": [(3, 3)]}
# The last lines of `JOINED_EDGES`: how many items the vector has, the one index in the other
# vector, and the rite with the loop. Each ends with a lesion.
LEAVES_JOINED = {
    f"joined-{name}": f"try_{rite}({size}, {at});"
    for name, rite, size, at in [
        ("none", "both", 0, 0), ("none-next", "both", 0, 1), ("one", "both", 1, 0), ("one-next", "both", 1, 1),
        ("two", "both", 2, 0), ("two-next", "both", 2, 1), ("first", "both", 12, 0), ("last", "both", 12, 11),
        ("around-none", "around", 0, 1), ("around-one", "around", 1, 1), ("around-two", "around", 2, 1),
        ("around-first", "around", 12, 0), ("around-last", "around", 12, 11), ("around-before", "around", 12, -1),
        ("around-past", "around", 12, 12), ("around-least", "around", 12, f"0 - {HIGHEST} - 1"),
        ("around-greatest", "around", 12, HIGHEST), ("wide-first", "wide", 12, 6), ("wide-last", "wide", 12, 8),
        ("wide-short", "wide", 3, 7),
    ]
}
# The last call of `JOINED_SHORTER`: the operation takes away what the last access needs.
LEAVES_SHORTER = {f"joined-shorter-{name}": f"io::println(by_{name}(&mut items, &order, 1));" for name in ("pop", "call", "assigned", "swapped")}
# The most instructions of the shortest loop that adds floats, in release mode.
TIGHT_LOOPS = {"loops-tight": 11}
# How many loops of a program calculate two floats at a time, in release mode.
PAIR_LOOPS = {"loops-pairs": 7, "loops-single": 0}
# A loop that reads what it wrote a few turns before. With two items at a time, the processor
# would wait for most reads. One item ahead, each turn waits for the last one in any case, and
# three ahead takes about 0.2 times as long as that. With two at a time it takes 0.8 times.
AHEAD = """
graft std::io;
graft std::collections::Vec;
rite move_by(cells: &mut Vec[float], from: int, to: int, n: int) {
    for i in 0..n { cells[to + i] = cells[from + i] * 0.5 + 1.0; }
}
rite main() {
    vessel mut cells = Vec::new();
    for i in 0..520 { cells.push(1.0); }
    for _ in 0..100000 { move_by(&mut cells, 0, FAR, 500); }
    io::println(cells[7]);
}
"""
# Lines of rites that are far larger than others, and how many seconds a release build of each
# may take. The first two take well below one, and took over 20 when each test with a known
# answer had the whole rite looked at again, or each calculation was compared to all before it.
# The loops took over 20 when the search for each looked at all blocks of the rite.
LARGE_RITES = {
    "tests": "if a > b {\n" + "if a > b { h = h + 1; }\n" * 2000 + "}",
    "statements": "\n".join(f"h = h * 3 + a - {number};" for number in range(30000)),
    "loops": "vessel mut items = Vec::new();\nfor _ in 0..3 { items.push(a); }\n"
             + "for i in 0..3 { items[i] = items[i] + h; }\n" * 2000 + "h = items[0];",
    # Each value has two indexes around it in the one loop.
    "indexes": "vessel mut items = Vec::new();\nfor _ in 0..9 { items.push(a - 5); }\nvessel mut at = 0;\nwhile at < 2 {\n"
               + "\n".join(f"vessel c{number} = items[at + {number % 5}]; h = h + items[c{number}] + items[c{number} + 1];" for number in range(1500))
               + "\nat = at + 1;\n}",
}
LARGE_LIMIT = {"tests": 10, "statements": 10, "loops": 2, "indexes": 2}
# Programs whose loops cannot check their bounds before they start, so none is there twice.
SAME_LOOPS = ["loops-kept"]
NUMBER = "rite n(value: int) -> int { return value; }\n"

# Tests with several parts. Each part prints its name, so that the order shows. The results of
# rites 5, 6 and 8 are read after the test, passed on, or read again in the next turn.
BRANCHES = """graft std::io;
rite said(name: str, value: bool) -> bool { io::println(name); return value; }
rite ands(a: bool, b: bool, c: bool) {
    if said("a", a) && said("b", b) && said("c", c) { io::println("all"); } else { io::println("not all"); }
}
rite ors(a: bool, b: bool, c: bool) {
    if said("a", a) || said("b", b) || said("c", c) { io::println("one"); } else { io::println("none"); }
}
rite mixed(a: bool, b: bool, c: bool) {
    if (said("a", a) && !said("b", b)) || !(said("c", c) || said("d", a) && said("e", b)) && (said("f", b) || !said("g", c)) { io::println("yes"); } else { io::println("no"); }
}
rite turns(from: int, limit: int, c: bool) {
    vessel mut at = from;
    while at < limit && (at != 7 || !c) && !(at > 9 && c) { io::println(at); at = at + 2; }
}
rite kept(a: bool, b: bool, c: bool) {
    vessel ok = said("a", a) && said("b", b) || said("c", c);
    if ok { io::println("then"); } else { io::println("else"); }
    io::println(ok);
}
rite passed(a: bool, b: bool, c: bool) {
    io::println(said("x", said("a", a) && !said("b", b) && said("c", c)));
}
rite numbers(first: int, second: int) {
    if first > 3 && second < first || !(second != 7) && first != 5 { io::println("near"); } else { io::println("far"); }
    if first != second { if first == 5 || second == 5 { io::println("five"); } }
}
rite again(from: int, a: bool, b: bool) -> bool {
    vessel mut at = from;
    vessel mut goes = a && b;
    vessel mut last = b;
    while goes || at < 5 {
        last = goes;
        goes = at < 9 && !last || at == 11;
        io::println(at);
        at = at + 3;
    }
    return last;
}
rite inside(a: bool, b: bool, c: bool) {
    if (if a { said("b", b) } else { !said("c", c) }) && said("d", c) { io::println("in"); }
    vessel wall = a && b;
    vessel edge = b || c;
    if wall || edge { io::println("wall"); } else { io::println("free"); }
}
rite main() {
    for bits in 0..8 {
        vessel a = bits & 1 == 1;
        vessel b = bits & 2 == 2;
        vessel c = bits & 4 == 4;
        ands(a, b, c);
        ors(a, b, c);
        mixed(a, b, c);
        turns(bits, 14, a);
        turns(bits + 5, 9, b);
        kept(a, b, c);
        passed(a, b, c);
        numbers(bits, 7 - bits);
        numbers(bits, 7);
        io::println(again(bits, a, b));
        io::println(again(bits, b, c));
        inside(a, b, c);
    }
}
"""
# `benchmarks/maze.nc` on a small maze. The benchmark itself is here, as the search has too few
# registers for its values only beside all that the rite does before.
MAZE_TURN = (ROOT / "benchmarks/maze.nc").read_text().replace("side = 2000", "side = 20")


# Places that are shared although their local changes: only one side of an `if` changes it, or a
# last call swaps the parameters. A read after the change must still find the old value.
SHARED_PLACES = """rite say(n: int) -> int {
    io::println(n);
    return n;
}
rite side(a: int, changes: bool) -> int {
    vessel mut x = a;
    vessel result = x * 10 + (if changes { x = x + 5; say(x) } else { 1 });
    return result + x;
}
rite swapped(a: int, b: int, n: int) -> int {
    if n == 0 { return a * 1000 + b; }
    return swapped(b, if n % 2 == 0 { say(a) } else { a + 1 }, n - 1);
}
rite sum(a: int, b: int, n: int) -> int {
    if n == 0 { return a - b; }
    return a + sum(b, if n % 3 == 0 { say(a) } else { a + 1 }, n - 1);
}
rite turns(a: int, b: int) -> int {
    vessel mut x = a;
    vessel mut y = b;
    for i in 0..9 {
        vessel t = x + (if i % 2 == 0 { x = y; y + 1 } else { y = say(x); 3 });
        y = t - (if t > 20 { y = y - 7; x } else { x = x + 1; i });
    }
    return x * 1000 + y;
}
rite main() {
    io::println(side(3, true));
    io::println(side(4, false));
    io::println(swapped(1, 2, 7));
    io::println(swapped(5, 9, 8));
    io::println(sum(1, 2, 7));
    io::println(turns(3, 8));
}
"""


# Bit operators on parameters, on a number on each side, and as indexes of a vector. Most of
# the masks are tested before the loop, and some must keep their check.
BITS = """graft std::collections::Vec;
rite all(a: int, b: int) {
    io::println(a & b);
    io::println(a | b);
    io::println(a ^ b);
    io::println(a << b);
    io::println(a >> b);
}
rite left(a: int) {
    io::println(a & 12); io::println(a | 12); io::println(a ^ -1); io::println(a & -9223372036854775808);
    io::println(a << 0); io::println(a << 1); io::println(a << 63); io::println(a << 64); io::println(a << 70); io::println(a << -1);
    io::println(a >> 0); io::println(a >> 1); io::println(a >> 63); io::println(a >> 64); io::println(a >> 70); io::println(a >> -1);
    io::println(a >> -9223372036854775808); io::println(a << 9223372036854775807);
}
rite right(a: int) {
    io::println(12 & a); io::println(0 | a); io::println(-1 ^ a); io::println(1 << a); io::println(-5 >> a); io::println(0 << a); io::println(0 >> a);
}
rite same(a: int) {
    io::println(a & a); io::println(a | a); io::println(a ^ a); io::println(a << a); io::println(a >> a);
}
rite tested(a: int, b: int) {
    if a & b == 0 { io::println("none"); } else { io::println("some"); }
    if a ^ b < 0 { io::println("signs"); }
    if a & 1 == 1 && b >> 1 != a | 2 { io::println("odd"); }
    while a << b > 100 { io::println("large"); return; }
}
// The result takes the place of the first operand, then of the second.
rite mixed(first: int, second: int) -> int {
    vessel mut a = first;
    vessel mut b = second;
    for i in 0..20 {
        a = a << b;
        b = a >> b;
        a = b & a ^ i;
        b = a | b;
        b = i << b;
        a = b ^ a;
        b = i - b;
        a = a + (b >> i);
    }
    return a ^ b;
}
// More numbers live at once than there are registers.
rite crowded(a: int, b: int) -> int {
    vessel c = a << b; vessel d = b >> a; vessel e = a & b; vessel f = a | b; vessel g = a ^ b;
    vessel h = c >> d; vessel i = d << e; vessel j = e | f; vessel k = f ^ g; vessel l = g & c;
    vessel m = h << i; vessel n = i >> j; vessel o = j ^ k; vessel p = k & l; vessel q = l | m;
    vessel r = m >> n; vessel s = n << o; vessel t = o | p; vessel u = p ^ q; vessel v = q & r;
    vessel w = r << s; vessel x = s >> t; vessel y = t ^ u; vessel z = u | v;
    return (a ^ b ^ c ^ d ^ e ^ f ^ g ^ h ^ i ^ j ^ k ^ l ^ m) + (n ^ o ^ p ^ q ^ r ^ s ^ t ^ u ^ v ^ w ^ x ^ y ^ z)
        + (a << z) + (b >> y) + (c << x) + (d >> w) + (e << v) + (f >> u) + (g << t) + (h >> s) + (i << r) + (j >> q);
}
rite numbers(count: int) -> Vec[int] {
    vessel mut found = Vec::new();
    for i in 0..count { found.push(i * i + 1); }
    return found;
}
rite sum(v: &Vec[int], from: int, to: int) -> int {
    vessel mut total = 0;
    for i in from..to { total = total * 3 + v[i & 7] + v[7 & i * 5] + v[(i >> 1) & 3]; }
    return total;
}
rite fill(v: &mut Vec[int], to: int) {
    for i in 0..to { v[i & 7] = v[i + 3 & 7] ^ i; }
}
// The mask is a part of the index, or the index is another part of a mask.
rite parts(v: &Vec[int], to: int) -> int {
    vessel mut total = 0;
    for i in 0..to { total = total + v[(i & 3) + 4] + v[(i & 1) * 7] + v[7 - (i & 7)] + v[(i & 3) + (i & 4)] + v[(i & 15) >> 1]; }
    return total;
}
rite fixed(v: &Vec[int], at: int, to: int) -> int {
    vessel mut total = 0;
    for i in 0..to { total = total + v[at & 7] + i; }
    return total;
}
rite wide(v: &Vec[int], to: int) -> int {
    vessel mut total = 0;
    for i in 0..to { total = total + v[i & 9223372036854775807]; }
    return total;
}
rite negative(v: &Vec[int], from: int, to: int) -> int {
    vessel mut total = 0;
    for i in from..to { total = total + v[i & -1]; }
    return total;
}
rite each(a: &mut Vec[int], b: &Vec[int]) {
    for i in 0..a.len() { a[i] = b[i] & 12 | b[i] << 3 ^ a[i] >> 1; }
}
rite main() {
    vessel mut some = Vec::new();
    some.push(0); some.push(1); some.push(-1); some.push(12); some.push(-13); some.push(63); some.push(64); some.push(65); some.push(-64);
    some.push(4294967296); some.push(6148914691236517205); some.push(9223372036854775807); some.push(-9223372036854775808);
    for i in 0..some.len() {
        left(some[i]);
        right(some[i]);
        same(some[i]);
        for j in 0..some.len() {
            all(some[i], some[j]);
            tested(some[i], some[j]);
            io::println(mixed(some[i], some[j]));
            io::println(crowded(some[i], some[j]));
        }
    }
    vessel mut v = numbers(8);
    io::println(sum(&v, 0, 100));
    io::println(sum(&v, -50, 50));
    fill(&mut v, 50);
    io::println(sum(&v, 3, 5));
    io::println(parts(&v, 40));
    io::println(fixed(&v, -3, 40));
    io::println(wide(&v, 8));
    io::println(negative(&v, 0, 8));
    vessel b = numbers(8);
    each(&mut v, &b);
    io::println(sum(&v, 0, 40));
    io::println(sum(&numbers(7), 0, 7));
}
"""
# The first turns print before the index is outside of the vector.
SHORT = """graft std::collections::Vec;
rite main() {
    vessel mut v = Vec::new();
    for i in 0..COUNT { v.push(i); }
    vessel mut total = 0;
    for i in FROM..40 { total = total + v[INDEX]; if i & 3 == 0 { io::println(total); } }
}
"""

# Indexes that have a mask only at first, or only on one way. The first call stays in the
# vector, and the second one leaves it after some turns, where only the check stops it.
UNMASKED = {
    "changed": """graft std::collections::Vec;
rite sum(v: &Vec[int], more: int) -> int {
    vessel mut total = 0;
    for i in 0..40 {
        vessel mut at = i & 7;
        at = at + more;
        total = total + v[at] + v[i & 7];
        if i & 3 == 0 { io::println(total); }
    }
    return total;
}
""",
    "one-way": """graft std::collections::Vec;
rite place(i: int, last: int) -> int {
    if i > last { return i; }
    return i & 7;
}
rite sum(v: &Vec[int], last: int) -> int {
    vessel mut total = 0;
    for i in 0..40 {
        vessel at = place(i, last);
        total = total + v[at] + v[i & 7];
        if i & 3 == 0 { io::println(total); }
    }
    return total;
}
""",
}
UNMASKED_MAIN = """rite main() {
    vessel mut v = Vec::new();
    for i in 0..8 { v.push(i * i + 1); }
    io::println(sum(&v, INSIDE));
    io::println(sum(&v, OUTSIDE));
}
"""


# Options and records of numbers that stay in one rite. Some outlive a turn of a loop, where
# a copy must keep its own fields.
PLACED = """graft std::io;
tissue Spot { x: int, y: float, mark: char, seen: bool, }
rite n(value: int) -> int { return value; }
rite main() {
    vessel mut previous = Spot { x: 0, y: -0.0, mark: 'a', seen: false };
    vessel mut best: Option[int] = None;
    vessel mut low: Option[float] = None;
    vessel zero = 0.0;
    for i in 0..n(6) {
        vessel current = Spot { x: i * 7 % 5, y: zero / zero, mark: 'é', seen: i % 2 == 0 };
        vessel old = best;
        if current.x > previous.x { best = Some(current.x); }
        if current.seen { low = Some(previous.y); } else { low = None; }
        match old { Some(value) => io::println(value), None => io::println("none"), }
        match best { Some(value) => io::println(value), None => io::println("none"), }
        match low { Some(value) => io::println(1.0 / value), None => io::println("low"), }
        io::println(previous.x); io::println(previous.y); io::println(previous.mark); io::println(previous.seen);
        previous = current;
    }
    vessel mut spot: Option[Spot] = None;
    for i in 0..n(4) {
        match spot { Some(found) => { io::println(found.x); io::println(found.y); }, None => io::println("no spot"), }
        if i == 2 { spot = None; continue; }
        spot = Some(Spot { x: i, y: 0.5, mark: 'z', seen: true });
    }
}
"""

# Calculations that are there twice. Some are equal, and between others a value changes, or not
# every way gets to the first one. Each rite takes a vector, so that none becomes a part of
# another. `DIVISIONS` counts what is left of the divisions, which are by a parameter in most.
REPEATED = """
graft std::io;
graft std::collections::Vec;
rite constant(all: &Vec[int]) -> int {
    vessel a = all[0];
    vessel twice = a / 7 + a / 7 + a % 7;
    if a > 10 { return twice + a / 7; } else { return twice - a % 7; }
}
rite variable(all: &Vec[int], n: int) -> int {
    vessel a = all[0];
    vessel twice = a / n + a / n;
    if a > 10 { return twice + a / n; } else { return twice - a / n * 3; }
}
rite stored(all: &Vec[int], n: int) -> int {
    vessel mut a = all[0];
    vessel before = a / n + a / n;
    a = all[1];
    return before * 1000 + a / n + a / n;
}
rite branch_only(all: &Vec[int], n: int) -> int {
    vessel a = all[0];
    vessel mut sum = a / 9 * 0;
    if a > 10 { sum = a / n; }
    return sum + a / n;
}
rite known(all: &Vec[int], n: int) -> int {
    vessel five = 5;
    vessel mut four = 4;
    if all[0] > 10 { four = 6; }
    vessel mut sum = all[0] / five + all[0] % five;
    sum = sum * 100 + all[0] * four;
    return sum + all[1] / four;
}
rite change(value: &mut int, turns: int) { if turns > 0 { change(&mut *value, turns - 1); } *value = *value + 1; }
rite borrowed(all: &Vec[int], n: int) -> int {
    vessel a = all[0];
    vessel mut by = 3;
    vessel first = a / by;
    change(&mut by, n);
    vessel second = a / by;
    change(&mut by, n);
    return first * 10000 + second * 100 + a / by;
}
rite tested(all: &Vec[int], n: int) -> int {
    vessel a = all[0];
    vessel mut sum = 0;
    if a > n {
        sum = sum + 1;
        if a > n { sum = sum + 10; } else { sum = sum + 100 / n; }
    } else {
        if a > n { sum = sum + 1000; } else { sum = sum + 10000; }
        if !(a > n) { sum = sum + 5; }
    }
    return sum;
}
rite tested_after(all: &Vec[int], n: int) -> int {
    vessel mut a = all[0];
    vessel mut sum = 0;
    if a > n {
        a = all[1];
        if a > n { sum = sum + 10 / n; } else { sum = sum + 100 / n; }
    }
    if a > n { sum = sum + 1000; }
    return sum;
}
rite turns(all: &Vec[int], n: int) -> int {
    vessel mut sum = 0;
    vessel mut a = all[0];
    vessel mut last = 0;
    while a > 0 {
        sum = sum + a / n + last;
        last = a / n;
        a = a - 5;
        sum = sum * 3 + a / n;
    }
    return sum + last;
}
rite late(all: &Vec[int], n: int) -> int {
    vessel mut sum = 0;
    for i in 0..all.len() {
        vessel a = all[i];
        if a == 4 { continue; }
        if a == 77 { sum = sum + a / n; break; }
        sum = sum + a % n;
        if a > 50 { return sum + a % n; }
    }
    return sum;
}
rite nested(all: &Vec[int], n: int) -> int {
    vessel a = all[0];
    vessel mut sum = 0;
    for i in 0..3 {
        for j in 0..2 {
            if i == j { sum = sum + a / n; } else if a > j { sum = sum + (a + i) / n; }
            sum = sum * 2 + (a + i) / n;
        }
    }
    return sum;
}
rite quit(all: &Vec[int], n: int) -> int {
    if n == 0 { return -1; }
    vessel a = all[0];
    vessel first = a / n;
    if first == 0 { return a / n - 2; }
    if first > 3 { if a / n > 5 { return a / n; } }
    return first + a / n;
}
rite reals(all: &Vec[int], n: int) -> int {
    vessel zero = 0.0;
    vessel low = -0.0;
    vessel none = zero / zero;
    vessel mut sum = all[0] / n;
    if none == none { sum = sum + 1000; }
    if none != none { sum = sum + 2000; if none != none { sum = sum + 1; } }
    if zero == low { sum = sum + 4000; }
    if 1.0 / zero == 1.0 / low { sum = sum + 8000; }
    return sum;
}
rite order(all: &Vec[int], n: int) -> int {
    vessel a = all[0];
    vessel b = all[1];
    return a / (b + n) - (b + n) / (a + n) + (a - b) * 3 - (b - a) * 5;
}
rite chosen(all: &Vec[int], n: int) -> int {
    vessel a = all[0];
    vessel is_low = a / n < 5 && a > 0;
    vessel is_high = a / n > 2 || a == 0;
    if is_low && is_high { return 3; }
    if is_low { if is_high { return 4; } return 5; }
    if is_high { return 6; }
    return 7;
}
rite met(all: &Vec[int], n: int) -> int {
    vessel mut a = all[0];
    vessel mut sum = a / n;
    if sum > 1 { if sum > 2 { a = a + n; } }
    sum = sum * 10 + a / n;
    if sum > 30 { sum = sum + 1; }
    return sum * 10 + a / n;
}
rite main() {
    vessel mut all = Vec::new();
    all.push(0); all.push(0); all.push(8); all.push(4); all.push(33);
    vessel mut starts = Vec::new();
    for i in 0..13 { starts.push(i * i); }
    starts.push(77); starts.push(-1); starts.push(-7); starts.push(-8); starts.push(-100);
    for i in 0..starts.len() {
        all[0] = starts[i];
        all[1] = starts[(i + 5) % starts.len()];
        io::println(constant(&all));
        io::println(known(&all, 0));
        for n in 2..6 {
            io::println(variable(&all, n)); io::println(stored(&all, n)); io::println(branch_only(&all, n));
            io::println(borrowed(&all, n)); io::println(tested(&all, n)); io::println(tested_after(&all, n));
            io::println(turns(&all, n)); io::println(late(&all, n)); io::println(nested(&all, n));
            io::println(quit(&all, n - 2)); io::println(reals(&all, n));
            io::println(order(&all, n * 1000)); io::println(chosen(&all, n));
            io::println(met(&all, n));
        }
    }
}
"""

# A record with the most fields, options that never have a value, and fields that change places.
PLACED_WIDE = """graft std::io;
tissue Eight { a: int, b: float, c: char, d: bool, e: int, f: float, g: int, h: int, }

rite main() {
    vessel gone: Option[int] = None;
    io::println(match gone { Some(value) => 10 / value + 10 % value, None => 5, });
    vessel point: Option[float] = None;
    io::println(match point { Some(value) => 1.0 / value, None => 0.5, });
    vessel mut letter: Option[char] = None;
    for i in 0..3 { match letter { Some(value) => io::println(value), None => io::println("no letter"), } letter = Some('é'); }
    vessel mut one = Eight { a: 1, b: -0.0, c: 'x', d: true, e: 5, f: 1.5, g: 7, h: -8 };
    vessel mut two = Eight { a: 0, b: 0.0, c: 'y', d: false, e: 0, f: 0.0, g: 0, h: 0 };
    for i in 0..20 {
        two = Eight { a: one.a, b: one.b, c: one.c, d: one.d, e: one.e, f: one.f, g: one.g, h: one.h };
        one = Eight { a: two.h, b: two.f, c: two.c, d: !two.d, e: two.a, f: two.b, g: two.e, h: two.g + i };
    }
    io::println(one.a); io::println(one.b); io::println(one.c); io::println(one.d); io::println(one.e); io::println(one.f); io::println(one.g); io::println(one.h);
    io::println(two.a); io::println(two.b); io::println(two.c); io::println(two.d); io::println(two.e); io::println(two.f); io::println(two.g); io::println(two.h);
    vessel maybe = Some(one);
    match maybe { Some(found) => { io::println(found.f); io::println(found.h); }, None => {}, }
}
"""

# Small rites with options and records, called from a loop that goes on early.
INLINED = """graft std::io;
tissue Point { x: int, y: int, }
rite n(value: int) -> int { return value; }
rite make(i: int) -> Option[Point] { if i % 3 == 0 { return None; } return Some(Point { x: i, y: i + 1 }); }
rite half(i: int) -> Option[int] { if i % 2 != 0 { return None; } return Some(i / 2); }
rite last(limit: int) -> Option[int] { vessel mut found: Option[int] = None; for i in 0..limit { if i * i > limit { break; } found = Some(i); } return found; }
rite main() {
    for i in 0..n(9) {
        match make(i) { Some(point) => io::println(point.x * 100 + point.y), None => io::println("none"), }
        match last(i) { Some(value) => io::println(value), None => io::println("no last"), }
        match half(i) { Some(value) => io::println(value), None => { continue; }, }
        io::println(i);
    }
}
"""

# Small rites that take and give texts and vectors. The last one ends the program.
INLINED_COUNTED = """graft std::io;
graft std::collections::Vec;
rite n(value: int) -> int { return value; }
rite longer(a: str, b: str) -> str { if a.len() > b.len() { return a; } return b; }
rite twice(a: str) -> str { vessel both = a ++ a; return both; }
rite divide(a: int, b: int) -> int { return a / b; }
rite at(values: Vec[int], i: int) -> int { return values[i]; }
rite steps(i: int) -> int { if i == 0 { return 0; } return 1 + steps(i - 1); }
rite half(i: int) -> Option[int] { if i % 2 != 0 { return None; } return Some(i / 2); }
rite quarter(i: int) -> Option[int] { vessel first = half(i)?; return half(first); }
rite main() {
    vessel mut text = "a" ++ "b";
    for i in 0..n(4) {
        text = longer(twice(text), "seven" ++ "!!") ++ longer(text, "");
        io::println(text ++ twice("x" ++ text));
        io::println(steps(i));
        match quarter(i * 2) { Some(value) => io::println(value), None => io::println("none"), }
        if i == 2 { continue; }
        io::println(longer(text, twice(text)).len());
    }
    vessel mut values = Vec::new();
    values.push(5);
    io::println(at(values, 0));
    io::println(divide(7, n(2)));
    io::println(divide(7, n(0)));
}
"""

# Small rites that leave a reference in their callers, which only some calls get to. The
# others must not pay for it, and neither must the depth of a rite that calls itself.
SELDOM = """graft std::io;
graft std::fmt;
graft std::collections::Vec;
tissue Point { x: int, y: int, }
rite n(value: int) -> int { return value; }
rite label(a: str, w: int) -> str { if w % 2 == 0 { return a ++ "e"; } return a ++ "o"; }
rite make(i: int) -> Option[Point] { if i % 3 == 0 { return None; } return Some(Point { x: i, y: i + 1 }); }
rite twice(i: int) -> int { return i * 2; }
rite texts(i: int, s: str) -> int { if i >= 0 { return i % 7; } io::println(label(s, i) ++ label(s, i + 1) ++ label(s, i + 2)); return 0; }
rite between(i: int) -> int { if i >= 0 { return i % 7; } io::println(fmt::format("{}", i) ++ fmt::format("{}", twice(i))); return 0; }
rite objects(i: int) -> int { if i >= 0 { return i % 7; } vessel mut all = Vec::new(); all.push(make(i)); return all.len(); }
rite deep(i: int, log: int) -> int {
    if i == 0 { return 0; }
    vessel inner = deep(i - 1, log);
    if i == log { io::println(label("a", i) ++ fmt::format("{}", i) ++ label("b", i)); }
    return inner + 1;
}
rite main() {
    for i in -4..n(4) { io::println(texts(i, "s") + between(i) + objects(i)); }
    io::println(deep(n(100), 50));
}
"""

LIMIT = """graft std::io;
tissue Point { x: int, y: int, }
rite n(v: int) -> int { return v; }
rite add(a: int, b: int) -> int { return a + b; }
rite make(i: int, k: int) -> Option[Point] { if k % 2 == 0 { return None; } return Some(Point { x: i, y: k }); }
rite has(p: Option[Point]) -> bool { return match p { Some(_) => true, None => false, }; }
rite unwrap(p: Option[Point]) -> Point { return match p { Some(v) => v, None => Point { x: 0 - 1, y: 5 }, }; }
rite sum(p: Point) -> int { return p.x * 3 + p.y; }
"""

# Numbers that come from collections, or that they do not have.
FOUND = """graft std::io;
graft std::collections::Map;
graft std::collections::Queue;
graft std::collections::Vec;
rite n(value: int) -> int { return value; }
rite sum(values: &mut Vec[int], places: &Map[int, int], line: &mut Queue[int]) -> int {
    vessel mut total = 0;
    for i in -1..n(5) {
        match values.get(i) { Some(value) => { total = total * 3 + *value; }, None => { total = total - 1; }, }
        match places.get(i) { Some(value) => { total = total * 5 + *value; }, None => { total = total - 2; }, }
        match line.peek() { Some(value) => { total = total * 7 + *value; }, None => { total = total - 3; }, }
        match line.pop() { Some(value) => { total = total + value; }, None => { total = total - 4; }, }
        match values.pop() { Some(value) => { total = total + value; }, None => { total = total - 5; }, }
    }
    return total;
}
rite main() {
    vessel mut values = Vec::new();
    vessel mut places = Map::new();
    vessel mut line = Queue::new();
    vessel mut parts = Vec::new();
    vessel mut marks = Vec::new();
    vessel mut flags = Vec::new();
    vessel zero = 0.0;
    for i in 0..n(3) {
        values.push(i + 4); places.insert(i * 2, -i); line.push(9223372036854775807 - i);
    }
    parts.push(-0.0); parts.push(zero / zero); parts.push(2.5);
    marks.push('a'); marks.push('🦠'); flags.push(true); flags.push(false);
    io::println(sum(&mut values, &places, &mut line));
    for i in 0..n(4) {
        match parts.get(i) { Some(value) => { io::println(*value); io::println(1.0 / *value); }, None => io::println("no part"), }
        match marks.pop() { Some(value) => io::println(value), None => io::println("no mark"), }
        match flags.get(i) { Some(value) => io::println(*value), None => io::println("no flag"), }
    }
    vessel mut own: ~Vec[int] = ~values;
    vessel mut kept: ~Map[int, int] = ~places;
    vessel mut wait: ~Queue[int] = ~line;
    own.push(8); wait.push(6); kept.insert(9, 10);
    match own.get(0) { Some(value) => io::println(*value), None => io::println("no own"), }
    match own.pop() { Some(value) => io::println(value), None => io::println("no own"), }
    match kept.get(9) { Some(value) => io::println(*value), None => io::println("no kept"), }
    match wait.peek() { Some(value) => io::println(*value), None => io::println("no wait"), }
    match wait.pop() { Some(value) => io::println(value), None => io::println("no wait"), }
    match wait.pop() { Some(value) => io::println(value), None => io::println("no wait"), }
}
"""

# Options and records that must stay objects.
KEPT = """graft std::io;
graft std::fmt;
graft std::collections::Vec;
tissue Named { name: str, size: int, }
tissue Spot { x: int, y: int, }
rite n(value: int) -> int { return value; }
rite given(spot: Option[Spot], size: Option[int]) -> int {
    vessel first = match spot { Some(found) => found.x * 10 + found.y, None => 1, };
    return first + match size { Some(value) => value, None => 2, };
}
rite pick(i: int) -> Option[int] {
    vessel mut found: Option[int] = None;
    if i > 1 { found = Some(i); }
    return found;
}
rite next(i: int) -> Option[int] { vessel value = pick(i)?; return Some(value + 1); }
rite main() {
    vessel mut all = Vec::new();
    for i in 0..n(4) {
        vessel named = Some(Named { name: fmt::format("n{}", i), size: i });
        match named { Some(found) => { io::println(found.name); io::println(found.size); }, None => {}, }
        vessel mut inner: Option[int] = None;
        if i == 1 { inner = Some(i); }
        vessel outer: Option[Option[int]] = Some(inner);
        match outer { Some(Some(value)) => io::println(value), Some(None) => io::println("inner"), None => io::println("outer"), }
        vessel spot = Spot { x: i, y: i * i };
        io::println(given(Some(spot), inner));
        all.push(Spot { x: i, y: i + 7 });
        io::println(given(None, Some(i)));
        match next(i) { Some(value) => io::println(value), None => io::println("next"), }
    }
    for spot in &all { io::println(spot.y); }
}
"""

# Queues and vectors that take what is not counted, also when they are full, and queues that
# go on at the start of their memory.
PUSHES = """graft std::io;
graft std::collections::Vec;
graft std::collections::Queue;
rite n(value: int) -> int { return value; }
rite fill(queue: &mut Queue[int], items: &mut Vec[int], from: int, count: int) {
    for i in 0..count { queue.push(from + i); items.push(from - i); }
}
rite many(a: int, b: int, c: int, d: int, e: int, f: int, g: int, h: int) -> int {
    vessel mut items = Vec::new();
    for i in 0..n(70) { items.push(a * i + b); items.push(c - d * i); items.push(e + f + g - h); }
    vessel mut total = 0;
    for i in 0..items.len() { total = total * 3 % 10007 + items[i]; }
    return total + a + b * 2 + c * 3 + d * 4 + e * 5 + f * 6 + g * 7 + h * 8;
}
rite drained(queue: &mut Queue[int]) -> int {
    vessel mut total = 0;
    while queue.len() > 0 { match queue.pop() { Some(value) => { total = total * 31 % 1000003 + value; }, None => { total = -1; }, } }
    return total;
}
rite main() {
    vessel mut queue = Queue::new();
    vessel mut items = Vec::new();
    // Every place of the first item, with every length, also when the queue grows.
    for skip in 0..n(20) {
        for count in 0..n(20) {
            fill(&mut queue, &mut items, skip, skip);
            for _ in 0..skip { match queue.pop() { Some(value) => { items.push(value); }, None => io::println("empty"), } }
            fill(&mut queue, &mut items, 100 * skip, count);
            io::println(drained(&mut queue));
        }
    }
    match queue.pop() { Some(value) => io::println(value), None => io::println("none"), }
    queue.push(-1); queue.push(-9223372036854775807 - 1);
    match queue.pop() { Some(value) => io::println(value), None => io::println("none"), }
    match queue.pop() { Some(value) => io::println(value), None => io::println("none"), }
    match queue.pop() { Some(value) => io::println(value), None => io::println("none"), }
    vessel mut total = 0;
    for i in 0..items.len() { total = (total * 7 + items[i]) % 1000003; }
    io::println(items.len()); io::println(total);
    io::println(many(n(1), 2, 3, 4, 5, 6, 7, 8));
    vessel mut halves = Vec::new();
    vessel mut waiting = Queue::new();
    for i in 0..n(9) { halves.push(0.5 * 3.0); waiting.push(-0.0); }
    match waiting.pop() { Some(value) => io::println(value), None => io::println("none"), }
    io::println(halves[8]); io::println(waiting.len());
}
"""

# Vectors and texts in registers, whose places on the stack the releases use. A vessel gets a
# new one while the old one is in use, and rites end early.
HOMES = """graft std::io;
graft std::collections::Vec;
rite n(value: int) -> int { return value; }
rite made(size: int, first: int) -> Vec[int] { vessel mut all = Vec::new(); for i in 0..size { all.push(first + i); } return all; }
rite add(all: &mut Vec[int], value: int) { all.push(value); }
rite sum(all: Vec[int]) -> int { vessel mut total = 0; for i in 0..all.len() { total = total * 3 % 10007 + all[i]; } return total; }
rite again(turns: int) -> int {
    vessel mut kept = made(3, 1);
    vessel mut total = 0;
    for i in 0..turns {
        if i % 3 == 0 { kept = made(i + 1, i); }
        if i % 5 == 4 { continue; }
        kept.push(i);
        vessel before = kept;
        kept = made(2, total % 7);
        total = total + before.len() * 10 + before[0] + kept[1];
        if total > 5000 { return total + sum(kept); }
    }
    return total + sum(kept);
}
rite borrowed(turns: int) -> int {
    vessel mut all = made(2, 5);
    for i in 0..turns { add(&mut all, i); all.push(all[i] + 1); }
    return sum(all);
}
rite early(way: int) -> str {
    vessel mut text = "a" ++ "b";
    if way == 0 { return text; }
    vessel old = text;
    text = old ++ "c";
    if way == 1 { return old ++ text; }
    text = text;
    return text ++ old;
}
rite main() {
    for i in 0..n(60) { io::println(again(i)); }
    io::println(borrowed(n(40)));
    for i in 0..n(3) { io::println(early(i)); }
    vessel mut words = Vec::new();
    for i in 0..n(9) { words.push("w" ++ "x"); }
    io::println(words[8]);
    vessel last = made(n(4), 0);
    io::println(last[n(4)]);
}
"""

# The last use of a queue is a `pop` where so many values are in use that its answer gets the
# register of the queue.
LAST_TAKE = """graft std::io;
graft std::collections::Queue;
rite n(value: int) -> int { return value; }
rite last(x: int) -> int {
    vessel mut queue = Queue::new();
    queue.push(x + 7); queue.push(x); queue.push(x);
    vessel a = x * 3; vessel b = x * 5; vessel c = x * 7; vessel d = x * 9;
    vessel e = x * 11; vessel f = x * 13; vessel g = x * 15; vessel h = x * 17;
    vessel found = match queue.pop() { Some(value) => value, None => -1, };
    return found + a * 2 + b * 3 + c * 4 + d * 5 + e * 6 + f * 7 + g * 8 + h * 9 + x;
}
rite main() { for i in 0..n(3) { io::println(last(i)); } }
"""
# The vector that an index in branches waits for has a slot of its own. Each turn puts a new
# vector in that slot, which ends the old one, and nothing else calls the runtime before the
# item is read. So a register for the slot has to keep its value over the end of the old
# vector. `next` is borrowed, since otherwise the slot only lends it.
REPLACED = """graft std::io;
graft std::collections::Vec;
rite made(size: int) -> Vec[int] { vessel mut all = Vec::new(); for i in 0..size { all.push(i * 3); } return all; }
rite more(all: &mut Vec[int]) { all.push(9); }
rite turns(most: int) -> int {
    vessel mut sum = 0;
    vessel mut next = made(9);
    more(&mut next);
    for i in 0..most { sum = sum + next[if i % 2 == 0 { i } else { 8 - i }]; next = made(9); }
    return sum;
}
rite main() { for i in 0..9 { io::println(turns(i)); } }
"""

# Where an instruction starts in a listing of objdump. A relocation and a name of a rite do
# not match this and a mnemonic.
AT = r"^[^\t\n]*\t"


def between(*kept):
    """An instruction that neither jumps nor calls. Unless it is a store, its first operand
    is none of the registers whose numbers these groups of the pattern hold."""
    others = "".join(rf"(?!(?!st)[a-z]+\t[xw]\{group}\b)" for group in kept)
    return AT + r"(?!(?:b|bl|br|blr|ret|cbn?z|tbn?z)\b)" + others + r"[a-z].*\n"


def takes_into_queue(listed):
    """Whether the register through which a take reaches its queue soon gets a 1 that was
    made in another one, which is the answer of the take."""
    access = AT + r"(?:ldr|str)\t.*\[x(\d+)[\],].*\n"
    one = AT + r"mov\t[xw](\d+), #0x1\b.*\n"
    pattern = f"{access}(?:{between(1)}){{0,4}}?{one}(?:{between(1, 2)}){{0,3}}?{AT}" + r"mov\t[xw]\1, [xw]\2$"
    return re.search(pattern, listed, re.M) is not None


def reads_stored(listed):
    """Whether a value gets a reference of its own, is stored on the stack from the register
    that it was loaded in, and is read at its start, where a vector has its length, on every way
    from the release right after that, with no other call before. A copy in another register
    does not count, as the slot of one may count as in use over another call in any case."""
    lines = re.findall(r"^\s*([0-9a-f]+):.*?\t(.*)$", listed, re.M)
    lines = [(at, text) for at, text in lines if "RELOC" not in text]
    places = {int(at, 16): place for place, (at, _) in enumerate(lines)}
    pattern = (rf"_necrosis_rt_retain\n{AT}ldr\t(x\d+), \[sp.*\n{AT}ldr\tx1, \[sp.*\n{AT}str\t\1, \[sp.*\n"
               rf"{AT}mov\tx0, x1\n\s*([0-9a-f]+):.*\tbl\t.*\n.*_necrosis_rt_release$")
    return any(is_read_first(lines, places, places[int(found[2], 16)] + 1, found[1])
               for found in re.finditer(pattern, listed, re.M))


def is_read_first(lines, places, start, register):
    """Whether each way from here loads from the start of what a register points at, before it
    calls, returns or changes the register."""
    pending, seen = [start], set()
    while pending:
        place = pending.pop()
        if place in seen:
            continue
        seen.add(place)
        text = lines[place][1]
        if re.match(rf"ldr\tx\d+, \[{register}\]$", text):
            continue
        if re.match(rf"(?:bl|blr|br|ret|brk)\b|(?!st|cmp|cb|tb)[a-z]+\t{register}\b", text):
            return False
        jump = re.match(r"(b|b\.\w+|cbn?z|tbn?z)\t.*?0x([0-9a-f]+) <", text)
        if jump:
            pending.append(places[int(jump[2], 16)])
        if not jump or jump[1] != "b":
            pending.append(place + 1)
    return True


# What the release code for ARM64 of a program must do, or it no longer shows its fault.
SHOWS_FAULT = {"last-take": takes_into_queue, "replaced": reads_stored}

# Vectors that are read and written where many registers are in use. A text that was read
# must outlive its place in the vector.
ITEMS = """graft std::collections::Vec;
rite n(value: int) -> int { return value; }
rite mix(values: &Vec[int], a: int, b: int, c: int, d: int) -> int {
    vessel last = values.len() - 1;
    vessel first = values[0];
    vessel end = values[last];
    vessel both = values[first - first] * a + values[last] * b;
    return both + first * c + end * d + a * 3 + b * 5 + c * 7 + d * 11 + last * 13 + values.len();
}
rite same(values: &Vec[int], start: int) -> int {
    vessel mut at = start;
    for _ in 0..5 { at = values[at]; }
    return at;
}
rite change(values: &mut Vec[int], a: int, b: int) -> int {
    vessel last = values.len() - 1;
    values[0] = a * b;
    values[last] = a - b;
    values[last - 1] = 0;
    values[1] = values[last];
    values[a] = a;
    return a * 100 + b * 10 + last;
}
rite sum(values: &Vec[float], factor: float) -> float {
    vessel mut total = 0.0;
    for i in 0..values.len() { total = total + values[i] * factor; }
    return total;
}
rite scale(values: &mut Vec[float]) {
    for i in 0..values.len() { values[i] = values[i] * 0.5; }
}
rite second(values: &Vec[str]) -> str { return values[1]; }
rite texts(values: &mut Vec[str]) {
    vessel kept = values[0];
    values[0] = values[1] ++ "!";
    values[1] = kept;
    io::println(kept);
    io::println(values[0] ++ values[1] ++ kept);
    io::println(values[0] == values[1]);
    vessel mut longest = values[0];
    for i in 0..values.len() { if values[i].len() > longest.len() { longest = values[i]; } }
    values[0] = "";
    io::println(longest);
}
rite busy(a: float, b: float, c: int) -> float {
    vessel x = a * b;
    vessel y = a + b;
    vessel z = x / y - a;
    vessel mut w = -z;
    if x < y && !(z >= w) || a != b { w = w + x * y * z; }
    w = w - w * a;
    if c > 0 { return busy(w, a, c - 1) + x - y / z; }
    return x + y * z - w;
}
rite main() {
    vessel mut values = Vec::new();
    for i in 0..7 { values.push((i * 3 + 1) % 7); }
    io::println(mix(&values, 2, 3, 5, 7));
    io::println(same(&values, 0));
    io::println(change(&mut values, 3, 4));
    for i in 0..values.len() { io::println(values[i]); }
    vessel mut one = Vec::new();
    one.push(9);
    io::println(mix(&one, 1, 2, 3, 4));
    vessel mut floats = Vec::new();
    for i in 0..5 { floats.push(1.0); floats.push(-0.0); }
    floats[3] = 2.5;
    scale(&mut floats);
    for i in 0..floats.len() { io::println(floats[i]); }
    io::println(sum(&floats, 3.0));
    vessel mut words = Vec::new();
    words.push("ab" ++ "c");
    words.push("d" ++ "e");
    words.push("fgh" ++ "ijk");
    io::println(second(&words));
    texts(&mut words);
    vessel mut flags = Vec::new();
    flags.push(true);
    flags.push(false);
    flags[1] = flags[0];
    flags[0] = !flags[1];
    if flags[1] { io::println(flags[0]); }
    io::println(busy(1.5, 0.25, 4));
}"""


def digits(number):
    """A number as the language writes it, without an exponent."""
    return format(decimal.Decimal(repr(number)), "f")


def float_pairs():
    """Every operation on every pair of some special numbers and a hundred random ones."""
    drawn = random.Random(8)
    numbers = []
    while len(numbers) < 100:
        # Half of them have any exponent, and the others are close enough for their sums to matter.
        exponent = drawn.randrange(2047) if len(numbers) % 2 else 1023 + drawn.randrange(-30, 30)
        bits = drawn.getrandbits(1) << 63 | exponent << 52 | drawn.getrandbits(52)
        numbers.append(digits(struct.unpack("<d", struct.pack("<Q", bits))[0]))
    special = ["0.0", "-0.0", "1.0", "-1.5", digits(sys.float_info.min), digits(sys.float_info.max)]
    pushes = "".join(f"values.push({number if '.' in number else number + '.0'});\n" for number in special + numbers)
    operations = "".join(f"io::println(a {operator} b);\n" for operator in ("+", "-", "*", "/"))
    compared = "".join(
        f"if a {operator} b {{ found = found + {1 << place}; }}\nis = a {operator} b;\nif is {{ found = found + {64 << place}; }}\n"
        for place, operator in enumerate(("==", "!=", "<", "<=", ">", ">="))
    )
    return f"""graft std::collections::Vec;
rite main() {{
    vessel mut values = Vec::new();
    {pushes}
    vessel large = values[5] * 10.0;
    values.push(large);
    values.push(-large);
    values.push(large - large);
    for i in 0..values.len() {{
        io::println(-values[i]);
        for j in 0..values.len() {{
            vessel a = values[i];
            vessel b = values[j];
            {operations}
            vessel mut found = 0;
            vessel mut is = false;
            {compared}
            io::println(found);
        }}
    }}
}}"""


# Rites that return at once, or else call themselves. The first one is `fib`.
EARLY = """rite fib(n: int) -> int {
    if n < 2 { return n; }
    return fib(n - 1) + fib(n - 2);
}
rite last(a: int, b: int, c: int, d: int, e: int, f: int, g: int, h: int) -> int {
    if a == b { return h; }
    return last(a + 1, b, c * 3 + h, d + c, e - d, f + e, g + f, h + g) + c;
}
rite passed(a: int, b: int, c: int, d: int, e: int, f: int, g: int, h: int, i: int, j: int) -> int {
    if j <= a { return i; }
    return passed(a + 1, c, b, e, d, g, f, i, h + 1, j) + b - i;
}
rite large(n: int, other: int, third: int) -> int {
    if n > 4611686018427387904 { return other; }
    return large(n + 1152921504606846976, other + 1, third + other) + third;
}
rite turned(n: int, other: int) -> int {
    if -5000 >= n { return -7000000000; }
    return turned(n - 1000, other + n) + other;
}
rite fixed(n: int, other: int) -> int {
    if n != 0 { return fixed(n - 1, other * 2) + other; }
    return 77;
}
rite nothing(n: int, values: &mut Vec[int]) {
    if n == 0 { return; }
    values.push(n);
    nothing(n - 1, &mut *values);
}
rite holds(n: int, is_odd: bool) -> bool {
    if n <= 0 { return is_odd; }
    return holds(n - 1, !is_odd);
}
rite part(n: int, first: float, second: float) -> float {
    if n < 1 { return second; }
    return part(n - 1, second / 2.0, first + second);
}
rite chosen(is_done: bool, n: int) -> int {
    if is_done { return n; }
    return chosen(n > 5, n + 1) * 2;
}
rite close(first: float, second: float) -> int {
    if first >= second { return 1; }
    return close(first * 2.0, second) + 1;
}
rite counted(n: int, text: str) -> str {
    if n == 0 { return text; }
    return counted(n - 1, text ++ "+");
}
rite same(text: str, n: int) -> int {
    if text == "aaaa" { return n; }
    return same(text ++ "a", n + 1);
}
rite beside(n: int, text: str) -> int {
    if n < 1 { return 5; }
    return beside(n - 1, text ++ "b") + text.len();
}
rite owned(n: int, values: Vec[int]) -> int {
    if n == 0 { return 3; }
    vessel mut others = Vec::new();
    others.push(values.len() + n);
    return owned(n - 1, others) + values.len();
}
rite again(n: int) -> int {
    vessel mut left = n;
    while true {
        if left < 3 { return left; }
        left = left - 3;
    }
    return 0;
}
rite main() {
    for i in -2..12 { io::println(fib(i)); }
    io::println(last(0, 0, 1, 2, 3, 4, 5, 6));
    io::println(last(-4, 3, 1, 2, 3, 4, 5, 6));
    io::println(passed(9, 1, 2, 3, 4, 5, 6, 7, 8, 9));
    io::println(passed(2, 1, 2, 3, 4, 5, 6, 7, 8, 9));
    io::println(large(9223372036854775807, 3, 4));
    io::println(large(0, 3, 4));
    io::println(turned(-5000, 1));
    io::println(turned(2500, 1));
    io::println(fixed(0, 9));
    io::println(fixed(6, 9));
    vessel mut values = Vec::new();
    nothing(0, &mut values);
    nothing(5, &mut values);
    io::println(values.len() * 10 + values[4]);
    io::println(holds(0, true));
    io::println(holds(7, true));
    io::println(part(0, 1.5, -0.0));
    io::println(part(9, 1.5, 2.5));
    io::println(chosen(true, 4));
    io::println(chosen(false, 4));
    io::println(close(2.0, 1.0));
    io::println(close(1.0, 100.0));
    io::println(counted(0, "none"));
    io::println(counted(3, "some"));
    io::println(same("aaaa", 1));
    io::println(same("a", 1));
    io::println(beside(0, "text"));
    io::println(beside(4, "text"));
    vessel mut first = Vec::new();
    first.push(1);
    io::println(owned(0, first));
    vessel mut second = Vec::new();
    second.push(1);
    io::println(owned(4, second));
    io::println(again(2) * 100 + again(11));
}"""


# Texts around the steps of eight bytes in which they are copied, compared and searched.
SHORT_TEXTS = r"""graft std::collections::Vec;
rite cut(text: str, start: int, end: int) -> str {
    return match text.slice(start, end) { Some(part) => part, None => "none", };
}
rite split(text: str, by: str) {
    vessel mut line = "[";
    vessel mut between = "";
    for part in text.split(by) {
        line = line ++ between ++ "\"" ++ part ++ "\"";
        between = ", ";
    }
    io::println(line ++ "]");
}
rite main() {
    vessel base = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!$%&()*+-./:;<=>?";
    vessel long = "__" ++ base;
    vessel mut grown = "";
    for length in 0..71 {
        vessel part = cut(long, 2, 2 + length);
        io::println(part == grown);
        if length > 0 {
            io::println(part == "#" ++ cut(grown, 1, length));
            io::println(part == cut(grown, 0, length - 1) ++ "#");
            io::println(part == cut(grown, 0, length / 2) ++ "#" ++ cut(grown, length / 2 + 1, length));
        }
        grown = grown ++ cut(base, length, length + 1);
    }
    for length in 0..71 {
        vessel text = cut(base, 0, length) ++ "," ++ cut(base, 3, 3 + length) ++ "," ++ cut(base, 6, 6 + length);
        vessel parts = text.split(",");
        io::println("<" ++ parts[1] ++ ">");
    }
    split("", ",");
    split(",", ",");
    split(",a", ",");
    split("a,", ",");
    split("a,,b", ",");
    split("ab", "abc");
    split("aabaab", "ab");
    split("0123456,89abcdef,0123456789abcdef,", ",");
    split("abcédefghijklméèmnopqrstuvwxyzABCDEFéGHIJKLMNOPQR", "é");
    split("ab,-cdefghij,-", ",");
}
"""


# An ordinary file, with a zero byte and every other, an empty one, and one that is not there.
READS_BYTES = """graft std::collections::Vec;
graft std::io;
rite read(path: str, bytes: &mut Vec[int]) {
    vessel before = bytes.len();
    match io::read_bytes(path, &mut *bytes) { Ok(_) => io::println("read"), Err(text) => io::println(text), }
    vessel mut sum = 0;
    for i in 0..bytes.len() { sum = (sum * 31 + bytes[i]) % 1000003; }
    io::println(bytes.len() - before);
    io::println(sum);
}
rite main() {
    vessel mut bytes = Vec::new();
    bytes.push(7);
    read("empty", &mut bytes);
    read("missing", &mut bytes);
    read("bytes", &mut bytes);
    for i in 0..258 { io::println(bytes[i]); }
    read("missing", &mut bytes);
    read("empty", &mut bytes);
}"""

# Rites that call themselves last, or nearly.
LAST_CALLS = """rite sum(n: int) -> int {
    if n == 0 { return 0; }
    return n + sum(n - 1);
}
rite sum_after(n: int) -> int {
    if n == 0 { return 3; }
    return sum_after(n - 1) + n;
}
rite swap(a: int, b: int, n: int) -> int {
    if n == 0 { return a * 10 + b; }
    return swap(b, a, n - 1);
}
rite greatest(a: int, b: int) -> int {
    if b == 0 { return a; }
    return greatest(b, a % b);
}
rite two_ways(n: int) -> int {
    if n < 1 { return n; }
    if n % 2 == 0 { return 1 + two_ways(n / 2); }
    return n + two_ways(n - 1);
}
rite less(n: int) -> int {
    if n == 0 { return 0; }
    return n - less(n - 1);
}
rite say(n: int) -> int {
    io::println(n);
    return n * 2;
}
rite loud(n: int) -> int {
    if n == 0 { return 0; }
    return loud(n - 1) + say(n);
}
rite loud_first(n: int) -> int {
    if n == 0 { return 0; }
    return say(n) + loud_first(n - 1);
}
rite parts(n: int) -> float {
    if n == 0 { return 0.7; }
    return 0.1 + parts(n - 1);
}
rite held(text: str, n: int) -> int {
    if n == 0 { return 0; }
    return text.len() + held(text ++ "a", n - 1);
}
rite borrowed(before: &mut int, n: int) -> int {
    *before = *before + n;
    if n == 0 { return 7; }
    vessel mut own = n * 3;
    return borrowed(&mut own, n - 1);
}
rite main() {
    for n in 0..9 {
        io::println(sum(n));
        io::println(sum_after(n));
        io::println(swap(1, 2, n));
        io::println(greatest(n * 6, 9));
        io::println(two_ways(n * 5));
        io::println(less(n));
        io::println(loud(n));
        io::println(loud_first(n));
        io::println(parts(n));
        io::println(held("b", n));
        vessel mut first = n;
        io::println(borrowed(&mut first, n) + first);
    }
    io::println(sum(5000));
    io::println(sum_after(5000));
    io::println(swap(1, 2, 5001));
    io::println(greatest(7540113804746346429, 4660046610375530309));
    io::println(two_ways(5000));
    io::println(less(5000));
    io::println(loud(5000));
    io::println(loud_first(5000));
    io::println(parts(5000));
    io::println(held("", 5000));
    vessel mut last = 1;
    io::println(borrowed(&mut last, 5000) + last);
}"""

# The rites that need more care: several ways to return, calls in arguments, numbers that only
# some turns set, and values with references around a call. No caller gets a copy of `tell`, as it
# has a call itself. In `keep` and the next ones, a later block uses what the first one has loaded.
LAST_CALLS_MORE = """graft std::fmt;
rite say(n: int) -> int {
    io::println(n);
    return n;
}
rite several(n: int, other: int) -> int {
    if n == 0 { return other; }
    if n % 7 == 3 { return several(n - 1, other + 1); }
    if n % 11 == 5 && other > 20 { return 100; }
    if n % 13 == 6 && other > 10 { return other - n; }
    return n + several(n - 1, other);
}
rite plain_only(n: int, other: int) -> int {
    if n < 1 { return other; }
    if n % 5 == 1 { return 2 * plain_only(n - 1, 1); }
    if n % 5 == 2 { return 1 + plain_only(n - 1, 2); }
    return plain_only(n - 1, n + other);
}
rite ninety_one(n: int) -> int {
    if n > 100 { return n - 10; }
    return ninety_one(ninety_one(n + 11));
}
rite nested(n: int) -> int {
    if n < 1 { return n; }
    return 1 + nested(nested(n - 2) - 1);
}
rite halves(n: int) -> int {
    vessel half = n / 2;
    if half == 0 { return n; }
    return half + halves(half);
}
rite count_down(n: int) {
    if n == 0 { return; }
    say(n);
    count_down(n - 1);
}
rite sometimes(n: int) -> int {
    if n == 0 { return 0; }
    vessel mut found = 1;
    if n % 3 == 0 { found = n; }
    vessel mut i = 0;
    while i < n {
        if i * i == n + 5 { return i; }
        found = found + i % 2;
        i = i + 1;
    }
    return found + sometimes(n - 1);
}
rite power(n: int) -> int {
    if n == 0 { return 1; }
    return power(n - 1) * 2;
}
rite in_order(a: int, b: int, n: int) -> int {
    if n <= b { return a; }
    return say(a) + in_order(say(a + 1), say(b + 1), n - 1);
}
rite is_even(n: int) -> bool {
    if n == 0 { return true; }
    return !is_even(n - 1);
}
rite both_twice(n: int, other: int) -> int {
    if other > n { return n; }
    return both_twice(n - 1, other) - both_twice(n - 3, other + 1);
}
rite fib(n: int) -> int {
    if n < 2 { return n; }
    return fib(n - 1) + fib(n - 2);
}
rite texts(n: int) -> str {
    return fmt::format("{} {} {} {}", fmt::format("<{}>", n), fib(n), fmt::format("[{}]", fib(n + 3)), fib(1));
}
rite in_loop(n: int) -> int {
    while n > 0 {
        if n % 2 == 0 { return n + in_loop(n - 1); }
        if n % 2 == 1 { return 3 + in_loop(n - 1); }
    }
    return 4;
}
rite while_more(n: int, other: int) -> int {
    if n > 0 {
        if n % 2 == 0 { return n + while_more(n - 1, other + 1); }
        if n % 5 == 0 { return while_more(n - 2, other); }
        if n % 11 != 1 { return 3 + while_more(n - 1, other); }
    }
    return other;
}
rite tell(n: int) -> int {
    if n < 0 { return tell(-n); }
    io::println(n);
    return n * 2;
}
rite told_after(n: int) -> int {
    if n == 0 { return 0; }
    return told_after(n - 1) + tell(n);
}
rite told_before(n: int) -> int {
    if n == 0 { return 0; }
    return tell(n) + told_before(tell(-n) / 2 - 1);
}
rite keep(a: int, n: int) -> int {
    return keep(a + if n == 0 { return a; } else { 1 }, n - 1);
}
rite keep_sum(a: int, n: int) -> int {
    return a * if n == 0 { return a; } else { n } + keep_sum(a + 1, n - 1);
}
rite add(a: int, b: int) -> int { return a * 10 + b; }
rite early_arg(a: int, n: int) -> int {
    return early_arg(add(a, if n == 0 { return a; } else { n % 3 }), n - 1);
}
rite turned(a: int, b: int, n: int) -> int {
    if n == 0 { return a * 10 + b; }
    return turned(b, a, if n % 2 == 0 { n - 1 } else { n / 2 * 2 });
}
rite changed(n: int) -> int {
    vessel mut x = n;
    return x * 100 + fib(x - 3) + if n % 2 == 0 { x = 7; fib(x) } else { x = 1; x } + fib(x) * x;
}
rite main() {
    for n in 0..14 {
        io::println(several(n * 3, n));
        io::println(plain_only(n, 1));
        io::println(ninety_one(n * 9));
        io::println(nested(n));
        io::println(halves(n * 11));
        count_down(n);
        io::println(sometimes(n));
        io::println(power(n));
        io::println(in_order(n, 0, 5));
        io::println(is_even(n));
        io::println(both_twice(n, 1));
        io::println(texts(n));
        io::println(both_twice(say(n), say(n - 3)));
        io::println(in_loop(n));
        io::println(told_after(n));
        io::println(told_before(n));
        io::println(keep(10, n));
        io::println(keep_sum(3, n));
        io::println(early_arg(2, n));
        io::println(turned(1, 2, n));
        io::println(changed(n));
        io::println(while_more(n * 3, n));
    }
    io::println(several(5000, 1));
    io::println(plain_only(4, 5));
    io::println(halves(9223372036854775807));
    count_down(5000);
    io::println(sometimes(300));
    io::println(is_even(5001));
}"""


# Loops over collections whose fields stay in registers. Each loop ends by its condition, by
# `break` and by `return`. The one of `walk` is as in `benchmarks/maze.nc`.
FIELDS = """graft std::io;
graft std::collections::Queue;
graft std::collections::Vec;

rite change(cells: &mut Vec[int], end: int, stop: int, last: int) -> int {
    vessel mut at = 0;
    while at < end {
        if cells[at] == stop { break; }
        if cells[at] == last { return at; }
        cells[at] = cells[at] * 3 + cells[end - 1 - at];
        at = at + 2;
    }
    return -at;
}
rite fill(cells: &mut Vec[int], stop: int, last: int) -> int {
    vessel mut turns = 0;
    while cells.len() < 100 {
        turns = turns + 1;
        cells.push(turns * 7);
        if turns == stop { break; }
        if turns == last { return turns; }
    }
    return -turns;
}
rite walk(cells: &mut Queue[int], distance: &mut Vec[int], stop: int, last: int) -> int {
    vessel side = 12;
    vessel mut visited = 0;
    while cells.len() > 0 {
        match cells.pop() {
            Some(cell) => {
                visited = visited + 1;
                if visited == stop { break; }
                if visited == last { return visited; }
                vessel next = distance[cell] + 1;
                if distance[cell - 1] < 0 { distance[cell - 1] = next; cells.push(cell - 1); }
                if distance[cell + 1] < 0 { distance[cell + 1] = next; cells.push(cell + 1); }
                if distance[cell - side] < 0 { distance[cell - side] = next; cells.push(cell - side); }
                if distance[cell + side] < 0 { distance[cell + side] = next; cells.push(cell + side); }
            },
            None => {},
        }
    }
    return -visited;
}
rite show(cells: &Vec[int]) {
    io::println(cells.len());
    for at in 0..cells.len() { io::println(cells[at]); }
}
rite main() {
    for way in 0..3 {
        vessel stop = if way == 1 { 30 } else { -1 };
        vessel last = if way == 2 { 31 } else { -1 };
        vessel mut cells: Vec[int] = Vec::new();
        io::println(fill(&mut cells, stop, last));
        show(&cells);
        vessel end = cells.len();
        io::println(change(&mut cells, end, stop * 7 + 7, last * 7));
        show(&cells);
        vessel mut distance: Vec[int] = Vec::new();
        for cell in 0..144 {
            vessel edge = cell < 12 || cell >= 132 || cell % 12 == 0 || cell % 12 == 11;
            if edge || cell % 5 == 0 { distance.push(0); } else { distance.push(-1); }
        }
        vessel mut waiting: Queue[int] = Queue::new();
        distance[13] = 1;
        waiting.push(13);
        io::println(walk(&mut waiting, &mut distance, stop, last));
        show(&distance);
        while waiting.len() > 0 {
            match waiting.pop() { Some(cell) => io::println(cell), None => {}, }
        }
    }
}
"""

# Collections that start empty and grow in a loop. A queue does so too while its first item is
# in the middle of its memory.
FIELDS_GROWN = """graft std::io;
graft std::collections::Queue;
graft std::collections::Vec;
rite show(cells: &Vec[int]) {
    io::println(cells.len());
    for at in 0..cells.len() { io::println(cells[at]); }
}
rite drain(cells: &mut Queue[int]) {
    while cells.len() > 0 {
        match cells.pop() { Some(cell) => io::println(cell), None => {}, }
    }
}
rite from_nothing(cells: &mut Vec[int], waiting: &mut Queue[int], n: int) -> int {
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < n {
        cells.push(at * 3);
        waiting.push(cells[at] + 1);
        sum = sum + cells[cells.len() - 1] * cells.len() + waiting.len();
        at = at + 1;
    }
    return sum;
}
// Each turn takes one and pushes one or two, so that the start goes around the end, and the
// queue often grows with its first item in the middle.
rite around(cells: &mut Queue[int], turns: int, often: int) -> int {
    vessel mut sum = 0;
    vessel mut turn = 0;
    while turn < turns {
        match cells.pop() {
            Some(cell) => { sum = (sum * 31 + cell) % 1000003; cells.push(turn); },
            None => { sum = sum - 1; },
        }
        if turn % often == 0 { cells.push(-turn); }
        turn = turn + 1;
    }
    return sum;
}
rite empty(cells: &mut Queue[int], turns: int) -> int {
    vessel mut sum = 0;
    vessel mut turn = 0;
    while turn < turns {
        match cells.pop() {
            Some(cell) => { sum = sum * 3 + cell; },
            None => { sum = sum + 1000; cells.push(turn); cells.push(turn * 2); cells.push(turn * 3); },
        }
        turn = turn + 1;
    }
    return sum;
}
rite main() {
    vessel mut cells: Vec[int] = Vec::new();
    vessel mut waiting: Queue[int] = Queue::new();
    io::println(from_nothing(&mut cells, &mut waiting, 0));
    show(&cells);
    io::println(from_nothing(&mut cells, &mut waiting, 1));
    show(&cells);
    vessel mut more: Vec[int] = Vec::new();
    io::println(from_nothing(&mut more, &mut waiting, 70));
    show(&more);
    drain(&mut waiting);
    for i in 0..5 { waiting.push(i); }
    io::println(around(&mut waiting, 100, 1000));
    io::println(around(&mut waiting, 300, 7));
    drain(&mut waiting);
    io::println(empty(&mut waiting, 23));
    drain(&mut waiting);
    io::println(empty(&mut waiting, 12));
    drain(&mut waiting);
}
"""

# Loops that change one collection and read another, which are the same one or not, and loops
# in which a collection gets a new value or is given to a rite that pushes to it.
FIELDS_ALIAS = """graft std::io;
graft std::collections::Queue;
graft std::collections::Vec;
rite push_all(one: &mut Vec[int], other: &mut Vec[int], turns: int) -> int {
    vessel mut sum = 0;
    vessel mut turn = 0;
    while turn < turns {
        vessel before = other.len();
        one.push(turn * 5);
        vessel after = other.len();
        sum = sum * 7 + before * 100 + after * 10 + other[after - 1];
        one[turn % one.len()] = turn;
        sum = (sum + other[turn % after]) % 1000003;
        turn = turn + 1;
    }
    return sum;
}
rite pass_on(one: &mut Queue[int], other: &mut Queue[int], turns: int) -> int {
    vessel mut sum = 0;
    vessel mut turn = 0;
    while turn < turns {
        one.push(turn);
        one.push(turn + 1);
        match other.pop() { Some(cell) => { sum = sum * 3 + cell; }, None => { sum = sum + 77; }, }
        sum = (sum * 5 + one.len() * 10 + other.len()) % 1000003;
        turn = turn + 1;
    }
    return sum;
}
rite replaced(turns: int) -> int {
    vessel mut cells: Vec[int] = Vec::new();
    cells.push(1);
    vessel mut sum = 0;
    vessel mut turn = 0;
    while turn < turns {
        cells.push(turn);
        sum = sum * 3 + cells.len() + cells[cells.len() - 1];
        if turn % 5 == 4 { cells = Vec::new(); cells.push(sum % 100); }
        turn = turn + 1;
    }
    return sum;
}
rite push_two(cells: &mut Vec[int], value: int) { cells.push(value); cells.push(-value); }
rite add(cells: &mut Vec[int], value: int) -> int {
    cells.push(value);
    if value % 3 == 0 { return add(&mut *cells, value + 1) + 1; }
    return cells.len();
}
rite by_call(cells: &mut Vec[int], turns: int) -> int {
    vessel mut sum = 0;
    vessel mut turn = 0;
    while turn < turns {
        vessel before = cells.len();
        vessel given = add(&mut *cells, turn);
        sum = (sum * 3 + before + given * cells.len() + cells[cells.len() - 1]) % 1000003;
        push_two(&mut *cells, sum);
        sum = sum * 3 + cells.len() + cells[cells.len() - 1];
        turn = turn + 1;
    }
    return sum;
}
rite pick(cells: &mut Vec[int]) -> &mut Vec[int] { return cells; }
// Each of these has two names for one vector, one after the other.
rite borrowed(cells: &mut Vec[int], turns: int) -> int {
    vessel mut sum = 0;
    vessel mut turn = 0;
    while turn < turns {
        if turn % 2 == 0 { vessel view = &mut *cells; view.push(turn); }
        if turn % 3 == 0 { vessel view = pick(&mut *cells); view.push(-turn); view[0] = view.len(); }
        sum = (sum * 3 + cells.len() * 10 + cells[cells.len() - 1] + cells[0]) % 1000003;
        turn = turn + 1;
    }
    return sum;
}
// The second name is a borrow of the first, and no call stands between them.
rite viewed(cells: &mut Vec[int], turns: int) -> int {
    vessel mut sum = 0;
    vessel mut turn = 0;
    while turn < turns {
        if turn % 2 == 0 { vessel view = &mut *cells; view.push(turn); view[0] = view.len(); }
        sum = (sum * 3 + cells.len() * 10 + cells[cells.len() - 1] + cells[0]) % 1000003;
        turn = turn + 1;
    }
    return sum;
}
rite turned(turns: int) -> int {
    vessel mut one: Vec[int] = Vec::new();
    vessel mut other: Vec[int] = Vec::new();
    other.push(1000);
    vessel mut sum = 0;
    if true {
        vessel mut view = &mut one;
        vessel mut turn = 0;
        while turn < turns {
            view.push(turn);
            sum = (sum * 3 + view.len() + view[0]) % 1000003;
            if turn == turns / 2 { view = &mut other; }
            turn = turn + 1;
        }
    }
    return sum * 100 + one.len() * 10 + other.len();
}
rite show(cells: &Vec[int]) {
    io::println(cells.len());
    for at in 0..cells.len() { io::println(cells[at]); }
}
rite main() {
    vessel mut one: Vec[int] = Vec::new();
    vessel mut other: Vec[int] = Vec::new();
    one.push(1);
    other.push(2);
    io::println(push_all(&mut one, &mut other, 40));
    io::println(push_all(&mut other, &mut one, 40));
    vessel mut first: Queue[int] = Queue::new();
    vessel mut last: Queue[int] = Queue::new();
    io::println(pass_on(&mut first, &mut last, 50));
    io::println(pass_on(&mut last, &mut first, 50));
    io::println(replaced(23));
    io::println(by_call(&mut one, 20));
    io::println(borrowed(&mut one, 20));
    io::println(viewed(&mut one, 20));
    io::println(turned(9));
    show(&one);
    show(&other);
}
"""

# Items that are no `int`, lengths before and after a push in one calculation, and loops
# inside of loops.
FIELDS_ORDER = """graft std::io;
graft std::collections::Queue;
graft std::collections::Vec;
rite same(value: int) -> int { return value; }
rite turns(marks: &mut Vec[bool], signs: &mut Vec[char], halves: &mut Vec[float], n: int) -> float {
    vessel mut at = 0;
    vessel mut total = -0.0;
    while at < n {
        marks[at] = !marks[at];
        if marks[at] { signs[at] = signs[n - 1 - at]; }
        halves[at] = halves[at] * 0.5 + halves[n - 1 - at];
        total = total + halves[at];
        at = at + 1;
        if at % 3 == 0 { halves.push(total); marks.push(at % 2 == 0); signs.push('é'); }
    }
    return total;
}
// An index and a length are what they were before the push that comes after them.
rite before(cells: &mut Vec[int], n: int) -> int {
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < n {
        sum = (sum * 3 + cells[cells.len() - 1] * cells.len() + if at % 2 == 0 { cells.push(at); cells.len() } else { cells.len() * 5 }) % 1000003;
        cells.push(cells[at] + cells.len());
        cells[at] = cells.len() + cells[cells.len() - 1];
        at = at + 1;
    }
    return sum;
}
rite nested(cells: &mut Vec[int], waiting: &mut Queue[int], n: int) -> int {
    vessel mut sum = 0;
    vessel mut row = 0;
    while row < n {
        vessel mut at = row;
        while at < cells.len() {
            if cells[at] % 7 == 3 { waiting.push(at); }
            if cells[at] % 11 == 5 { break; }
            cells[at] = cells[at] + row;
            at = at + 1;
        }
        while waiting.len() > 3 {
            match waiting.pop() { Some(cell) => { cells.push(cell); sum = sum + cell; }, None => {}, }
            if sum % 13 == 1 { return sum; }
        }
        vessel mut never = 0;
        while never > 0 { never = never + cells[-1]; cells.push(1); }
        sum = sum + cells.len();
        row = row + 1;
    }
    return -sum;
}
// The vector is empty in the first turn, and gets its last item in another loop.
rite apart(n: int) -> int {
    vessel mut sum = 0;
    for turn in 0..n {
        vessel mut cells: Vec[int] = Vec::new();
        vessel mut at = 0;
        while at < turn { cells.push(at * turn); at = at + 1; }
        while at > 0 { at = at - 1; sum = sum * 3 % 1000003 + cells[at]; }
    }
    return sum;
}
rite forever(cells: &mut Vec[int]) -> int {
    vessel mut at = 0;
    while true {
        if at >= cells.len() { cells.push(at * at); }
        if cells[at] > 500 { return at; }
        cells[at] = cells[at] + at;
        at = at + 1;
    }
    return -1;
}
rite main() {
    vessel mut marks: Vec[bool] = Vec::new();
    vessel mut signs: Vec[char] = Vec::new();
    vessel mut halves: Vec[float] = Vec::new();
    for i in 0..20 { marks.push(i % 3 == 0); signs.push(if i % 2 == 0 { 'a' } else { '🦠' }); halves.push(0.25); }
    io::println(1.0 / turns(&mut marks, &mut signs, &mut halves, 0));
    io::println(turns(&mut marks, &mut signs, &mut halves, 20));
    for i in 0..halves.len() { io::println(marks[i]); io::println(signs[i]); io::println(halves[i]); }
    vessel mut cells: Vec[int] = Vec::new();
    cells.push(same(4));
    io::println(before(&mut cells, 30));
    vessel mut waiting: Queue[int] = Queue::new();
    io::println(nested(&mut cells, &mut waiting, 12));
    io::println(nested(&mut cells, &mut waiting, 3));
    io::println(apart(9));
    io::println(forever(&mut cells));
    vessel mut none: Vec[int] = Vec::new();
    io::println(forever(&mut none));
    for i in 0..cells.len() { io::println(cells[i]); }
    for i in 0..none.len() { io::println(none[i]); }
}
"""

# A loop that pushes and reads, and at last one with an index that leaves the vector.
FIELDS_LEFT = """graft std::io;
graft std::collections::Vec;
rite walk(cells: &mut Vec[int], from: int, by: int, n: int) -> int {
    vessel mut at = from;
    vessel mut sum = 0;
    while n > at {
        cells.push(at);
        sum = sum + cells[at];
        cells[at] = sum;
        at = at + by;
    }
    return sum;
}
rite main() {
    vessel mut cells: Vec[int] = Vec::new();
    cells.push(10);
    io::println(walk(&mut cells, 0, 1, 20));
    vessel mut at = 0;
    while cells.len() < 30 { cells.push(cells[at] * 2); at = at + 1; }
    while at >= 0 { io::println(cells[at]); at = at - 1; }
    LAST
    io::println(999);
}
"""

# Loops with several indexes around one value. The first is the search of `benchmarks/maze.nc`.
# In the next two, the value comes from another vector. The last ones have two constants, of
# which one is only on some ways, or two vectors.
JOINED = """graft std::io;
graft std::collections::Queue;
graft std::collections::Vec;
rite search() -> int {
    vessel side = 12;
    vessel mut distance: Vec[int] = Vec::new();
    for cell in 0..side * side {
        vessel wall = cell / side % 4 == 2 && cell % side != cell / side * 7919 % (side - 2) + 1;
        vessel edge = cell < side || cell >= side * (side - 1) || cell % side == 0 || cell % side == side - 1;
        if wall || edge { distance.push(0); } else { distance.push(-1); }
    }
    vessel mut cells: Queue[int] = Queue::new();
    distance[side + 1] = 1;
    cells.push(side + 1);
    vessel mut visited = 0;
    vessel mut farthest = 0;
    while cells.len() > 0 {
        match cells.pop() {
            Some(cell) => {
                visited = visited + 1;
                vessel next = distance[cell] + 1;
                farthest = next;
                if distance[cell - 1] < 0 { distance[cell - 1] = next; cells.push(cell - 1); }
                if distance[cell + 1] < 0 { distance[cell + 1] = next; cells.push(cell + 1); }
                if distance[cell - side] < 0 { distance[cell - side] = next; cells.push(cell - side); }
                if distance[cell + side] < 0 { distance[cell + side] = next; cells.push(cell + side); }
            },
            None => {},
        }
    }
    return visited * 1000 + farthest;
}
rite around(items: &mut Vec[int], order: Queue[int]) -> int {
    vessel mut left = order;
    vessel mut sum = 0;
    while left.len() > 0 {
        match left.pop() {
            Some(i) => {
                sum = sum * 3 + items[i - 1] + items[i] * 5 + items[i + 1] * 7;
                items[i] = sum % 1000;
            },
            None => {},
        }
    }
    return sum;
}
rite twice(items: &Vec[int], order: Queue[int]) -> int {
    vessel mut left = order;
    vessel mut sum = 0;
    while left.len() > 0 {
        match left.pop() { Some(i) => { sum = sum * 3 + items[i + 2] - items[i - 2]; }, None => {}, }
    }
    return sum;
}
rite seldom(items: &Vec[int], order: Queue[int]) -> int {
    vessel mut left = order;
    vessel mut sum = 0;
    while left.len() > 0 {
        match left.pop() {
            Some(i) => {
                sum = sum + items[i];
                if sum % 2 == 0 { sum = sum * 3 + items[i + 1]; }
                sum = sum + items[sum & 7];
            },
            None => {},
        }
    }
    return sum;
}
rite pairs(items: &Vec[int], others: &Vec[int], order: Queue[int]) -> int {
    vessel mut left = order;
    vessel mut sum = 0;
    while left.len() > 0 {
        match left.pop() { Some(i) => { sum = sum * 3 + items[i + 1] - items[i - 1] + others[i - 1] * others[i + 1]; }, None => {}, }
    }
    return sum;
}
rite order(n: int) -> Queue[int] {
    vessel mut found = Queue::new();
    for i in 0..n { found.push(2 + i * 7 % n); }
    return found;
}
rite main() {
    io::println(search());
    vessel mut items = Vec::new();
    vessel mut others = Vec::new();
    for i in 0..14 { items.push(i * i % 11); others.push(i * 3 % 7); }
    io::println(around(&mut items, order(10)));
    io::println(twice(&items, order(10)));
    io::println(seldom(&items, order(10)));
    io::println(pairs(&items, &others, order(10)));
    for i in 0..items.len() { io::println(items[i]); }
}
"""

# Values at both ends of the vectors. What does not fit is behind a test in `guarded`, so that
# the program goes on. A lesion follows in each program of `LEAVES_JOINED`.
JOINED_EDGES = """graft std::io;
graft std::collections::Vec;
rite around(items: &Vec[int], order: &Vec[int]) -> int {
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < order.len() {
        vessel i = order[at];
        sum = sum * 3 + items[i - 1] + items[i] * 5 + items[i + 1] * 7;
        at = at + 1;
    }
    return sum;
}
rite both(items: &Vec[int], order: &Vec[int]) -> int {
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < order.len() {
        vessel i = order[at];
        sum = sum * 3 + items[i - 1] + items[i + 1] * 7;
        at = at + 1;
    }
    return sum;
}
rite wide(items: &Vec[int], order: &Vec[int]) -> int {
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < order.len() {
        vessel i = order[at];
        sum = sum * 3 + items[i] + items[i - 7] + items[i + 4];
        at = at + 1;
    }
    return sum;
}
rite guarded(items: &mut Vec[int], order: &Vec[int]) -> int {
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < order.len() {
        vessel i = order[at];
        sum = sum * 3;
        if i > 0 && i <= items.len() { sum = sum + items[i - 1]; }
        if i >= 0 && i < items.len() { sum = sum + items[i] * 5; items[i] = sum % 100; }
        if i > -2 && i < items.len() - 1 { sum = sum + items[i + 1] * 7; }
        at = at + 1;
    }
    return sum;
}
rite filled(size: int) -> Vec[int] {
    vessel mut items = Vec::new();
    for i in 0..size { items.push(i * i % 11 + 1); }
    return items;
}
rite one(at: int) -> Vec[int] {
    vessel mut order = Vec::new();
    order.push(at);
    return order;
}
rite try_around(size: int, at: int) { io::println(at); io::println(around(&filled(size), &one(at))); }
rite try_both(size: int, at: int) { io::println(at); io::println(both(&filled(size), &one(at))); }
rite try_wide(size: int, at: int) { io::println(at); io::println(wide(&filled(size), &one(at))); }
rite main() {
    for size in 0..5 {
        vessel mut items = filled(size);
        vessel mut order = Vec::new();
        for i in -1..size + 1 { order.push(i); }
        order.push(LEAST);
        order.push(GREATEST);
        for i in -1..size + 1 { order.push(i); }
        io::println(guarded(&mut items, &order));
        for i in 0..size { io::println(items[i]); }
    }
    for size in 3..6 {
        for at in 1..size - 1 { try_around(size, at); try_both(size, at); }
    }
    for at in 7..10 { try_wide(14, at); }
    LAST
    io::println(999);
}
""".replace("LEAST", f"0 - {HIGHEST} - 1").replace("GREATEST", str(HIGHEST))

# A push to the same vector, or to one that may be the same, between the accesses. The last
# access is of the new item on some turns.
JOINED_GROWN = """graft std::io;
graft std::collections::Vec;
rite grow(items: &mut Vec[int], order: &Vec[int]) -> int {
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < order.len() {
        vessel i = order[at];
        sum = (sum * 3 + items[i - 1] + items[i] * 5) % 1009;
        items.push(sum);
        sum = sum + items[i + 1] * 7;
        items[i] = sum;
        at = at + 1;
    }
    return sum;
}
rite grow_other(items: &mut Vec[int], others: &mut Vec[int], order: &Vec[int]) -> int {
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < order.len() {
        vessel i = order[at];
        sum = (sum * 3 + items[i - 1] + items[i + 1]) % 1009;
        others.push(sum);
        if sum % 2 == 0 { items.push(at); }
        sum = sum + items[i + 2] * 7;
        at = at + 1;
    }
    return sum;
}
rite main() {
    vessel mut items = Vec::new();
    for i in 0..2 { items.push(i + 4); }
    vessel mut order = Vec::new();
    for i in 1..40 { order.push(i); order.push(1); }
    io::println(grow(&mut items, &order));
    vessel mut others = Vec::new();
    io::println(grow_other(&mut items, &mut others, &order));
    for i in 0..items.len() { io::println(items[i]); }
    io::println(others.len());
    order.push(items.len() + 1);
    io::println(grow(&mut items, &order));
}
"""

# Tables whose next item comes from the ones before it. The second one also reads a vector that
# stays as it is, but which could be the same one for all that the rite knows.
JOINED_TABLE = """graft std::io;
graft std::collections::Vec;
rite table(n: int) -> int {
    vessel mut items = Vec::new();
    items.push(1); items.push(1); items.push(2);
    vessel mut i = 3;
    while i < n {
        vessel k = i;
        items.push((items[k - 1] + items[k - 2] * 3 + items[k - 3]) & 1023);
        i = i + 1;
    }
    return items[n - 1];
}
rite smooth(from: &Vec[int], to: &mut Vec[int], n: int) -> int {
    vessel mut i = 4;
    vessel mut sum = 0;
    while i < n {
        vessel k = i;
        sum = sum + from[k - 1] + from[k] * 3 + from[k + 1];
        sum = (sum + to[k - 1] * 2 + to[k - 2] * 3 + to[k - 3] + to[k - 4]) & 1023;
        to.push(sum);
        i = i + 1;
    }
    return sum;
}
rite main() {
    for n in 3..12 { io::println(table(n * n)); }
    vessel mut from = Vec::new();
    for i in 0..51 { from.push(i * i % 11); }
    vessel mut to = Vec::new();
    for i in 0..4 { to.push(i); }
    io::println(smooth(&from, &mut to, 50));
    for i in 0..to.len() { io::println(to[i]); }
    io::println(smooth(&from, &mut to, 52));
}
"""

# Loops that take items away between the accesses. Each way to do so is one after which a
# check that was made before is no longer right.
JOINED_SHORTER = """graft std::io;
graft std::collections::Vec;
rite cut(items: &mut Vec[int], to: int) {
    while items.len() > to { match items.pop() { Some(value) => { if value == 77 { io::println(value); } }, None => {}, } }
}
rite by_pop(items: &mut Vec[int], order: &Vec[int], most: int) -> int {
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < order.len() {
        vessel i = order[at];
        sum = sum * 3 + items[i - 1] + items[i];
        if items.len() > most { match items.pop() { Some(value) => { sum = sum + value; }, None => {}, } }
        sum = sum + items[i + 1];
        at = at + 1;
    }
    return sum;
}
rite by_call(items: &mut Vec[int], order: &Vec[int], most: int) -> int {
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < order.len() {
        vessel i = order[at];
        sum = sum * 3 + items[i - 1] + items[i];
        cut(&mut *items, most);
        sum = sum + items[i + 1];
        at = at + 1;
    }
    return sum;
}
rite by_assigned(items: &mut Vec[int], order: &Vec[int], most: int) -> int {
    vessel mut own = Vec::new();
    for i in 0..items.len() { own.push(items[i]); }
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < order.len() {
        vessel i = order[at];
        sum = sum * 3 + own[i - 1] + own[i];
        own = Vec::new();
        for k in 0..most { own.push(k); }
        sum = sum + own[i + 1];
        at = at + 1;
    }
    return sum;
}
rite by_swapped(items: &mut Vec[int], order: &Vec[int], most: int) -> int {
    vessel mut own = Vec::new();
    for i in 0..items.len() { own.push(items[i]); }
    vessel mut other = Vec::new();
    for k in 0..most { other.push(k * 2); }
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < order.len() {
        vessel i = order[at];
        sum = sum * 3 + own[i - 1] + own[i];
        vessel kept = own;
        own = other;
        other = kept;
        sum = sum + own[i + 1];
        at = at + 1;
    }
    return sum;
}
rite main() {
    vessel mut items = Vec::new();
    for i in 0..20 { items.push(i * i % 11); }
    vessel mut order = Vec::new();
    for i in 1..9 { order.push(i); }
    io::println(by_pop(&mut items, &order, 12));
    io::println(by_call(&mut items, &order, 11));
    io::println(by_assigned(&mut items, &order, 10));
    io::println(by_swapped(&mut items, &order, 10));
    LAST
    io::println(999);
}
"""

# Loops with `continue`, and the same ones without. Both keep the fields in registers.
CONTINUES = """graft std::io;
graft std::collections::Queue;
graft std::collections::Vec;
rite skipping(cells: &mut Vec[int], waiting: &mut Queue[int], n: int) -> int {
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < n {
        at = at + 1;
        if cells[at] % 3 == 0 { continue; }
        cells[at] = cells[at] + sum;
        if cells[at] % 5 == 1 { sum = sum + 1; continue; }
        waiting.push(at);
        sum = sum + cells[at - 1];
    }
    return sum;
}
rite testing(cells: &mut Vec[int], waiting: &mut Queue[int], n: int) -> int {
    vessel mut sum = 0;
    vessel mut at = 0;
    while at < n {
        at = at + 1;
        if cells[at] % 3 != 0 {
            cells[at] = cells[at] + sum;
            if cells[at] % 5 == 1 {
                sum = sum + 1;
            } else {
                waiting.push(at);
                sum = sum + cells[at - 1];
            }
        }
    }
    return sum;
}
rite main() {
    for way in 0..2 {
        vessel mut cells: Vec[int] = Vec::new();
        vessel mut waiting: Queue[int] = Queue::new();
        for at in 0..60 { cells.push(at * 7 % 23); }
        if way == 0 {
            io::println(skipping(&mut cells, &mut waiting, 50));
        } else {
            io::println(testing(&mut cells, &mut waiting, 50));
        }
        for at in 0..cells.len() { io::println(cells[at]); }
        while waiting.len() > 0 {
            match waiting.pop() { Some(cell) => io::println(cell), None => {}, }
        }
    }
}
"""

# Shapes of loops that `find_ways` and the search for blocks of a loop have to tell apart:
# several ways back, pairs inside of pairs, loops beside each other in one, and ways out of more
# than one. If the search for a loop leaves a mark behind when it finds none, the compiler ends
# with a lesion. If the search for the ways back leaves one, the output stays, and only the
# loads in `FIELD_LOADS` show it.
LOOP_SHAPES = """graft std::io;
graft std::collections::Queue;
graft std::collections::Vec;
rite pairs(cells: &mut Vec[int], n: int) -> int {
    vessel mut sum = 0;
    vessel mut a = 0;
    while a < n {
        a = a + 1;
        vessel mut b = 0;
        while b < a {
            b = b + 1;
            if (a + b) % 4 == 0 { continue; }
            vessel mut c = 0;
            while c < b {
                c = c + 1;
                if c % 3 == 1 { continue; }
                if cells[c] > 900 { return sum; }
                sum = (sum * 3 + cells[c] + b) % 10007;
                if sum % 11 == 0 { break; }
            }
            if sum % 7 == 0 { break; }
            cells[b] = sum % 100;
        }
        if sum % 5 == 0 { continue; }
        vessel mut d = 0;
        while d < cells.len() {
            if cells[d] % 9 == 8 { break; }
            d = d + 1;
        }
        sum = sum + d;
    }
    return sum;
}
rite beside(cells: &mut Vec[int], waiting: &mut Queue[int], n: int) -> int {
    vessel mut row = 0;
    while true {
        row = row + 1;
        if row > n { break; }
        vessel mut at = 0;
        while at < row {
            at = at + 1;
            if at % 2 == 0 { continue; }
            if at % 5 == 0 { cells.push(at); continue; }
            waiting.push(at + row);
        }
        while waiting.len() > row / 2 {
            match waiting.pop() {
                Some(cell) => {
                    if cell % 3 == 0 { continue; }
                    if cell == 47 { return cells.len(); }
                    cells.push(cell);
                    if cell % 7 == 0 { break; }
                },
                None => { return -1; },
            }
        }
        if row % 3 == 0 { continue; }
        for at in 0..cells.len() {
            if cells[at] == row { cells[at] = -row; break; }
        }
    }
    return -cells.len();
}
// Both loops can end on their first turn, and the inner one goes on with the outer one from
// three places.
rite search(cells: &Vec[int], n: int) -> int {
    vessel mut found = 0;
    for i in 0..n {
        vessel mut at = i;
        while at < cells.len() {
            vessel cell = cells[at];
            if cell < 0 { break; }
            if cell == i { found = found + 1; break; }
            if cell > 60 { return found * 1000 + i; }
            at = at + cell % 4 + 1;
        }
        if at == i { continue; }
        found = found + at;
    }
    return found;
}
rite main() {
    for n in 0..14 {
        vessel mut cells: Vec[int] = Vec::new();
        vessel mut waiting: Queue[int] = Queue::new();
        for at in 0..30 { cells.push(at * 13 % 31); }
        io::println(pairs(&mut cells, n * 2));
        io::println(beside(&mut cells, &mut waiting, n * 2));
        io::println(search(&cells, n * 2));
        for at in 0..cells.len() { io::println(cells[at]); }
        while waiting.len() > 0 { match waiting.pop() { Some(cell) => io::println(cell), None => {}, } }
    }
}
"""


def divided():
    """A rite for each divisor, which is a constant if a fossil can have it. The fossils have
    numbers too, so that they come after the rites."""
    rites, calls, fossils = [], [], []
    for divisor in [*DIVISORS, *(-size for size in DIVISORS), -(2**63)]:
        name = f"by_{len(rites)}"
        text = LOWEST
        if divisor > -(2**63):
            text = f"BY_{len(rites)}"
            fossils.append(f"fossil {text}: int = {divisor};")
        rites.append(f"rite {name}(all: &Vec[int]) {{ for i in 0..all.len() {{ vessel x = all[i]; io::println(x / {text}); io::println(x % {text}); }} }}")
        near = [0, 1, divisor - 1, divisor, divisor + 1]
        values = {*near, *(-value for value in near), -(2**63), -(2**63) + 1, 2**63 - 1, 2**63 - 2}
        # The least number has no negative.
        values = [value for value in sorted(values) if -(2**63) <= value < 2**63 and (value, divisor) != (-(2**63), -1)]
        pushes = " ".join(f"all.push({value if value > -(2**63) else LOWEST});" for value in values)
        calls.append(f"    all = Vec::new(); {pushes} {name}(&all);")
    lines = ["graft std::io;", "graft std::collections::Vec;", *rites, "rite main() {", "    vessel mut all: Vec[int] = Vec::new();", *calls, "}", *fossils]
    return "\n".join(lines) + "\n"


def written():
    cases = {
        f"overflow-{name}": f"{NUMBER}rite main() {{ io::println(1); io::println({text}); }}"
        for name, text in OVERFLOWS.items()
    }
    cases["divided"] = divided()
    cases["repeated"] = REPEATED
    cases["bits"] = BITS
    cases["branches"] = BRANCHES
    cases["maze-turn"] = MAZE_TURN
    cases["shared-places"] = SHARED_PLACES
    cases["reads-bytes"] = READS_BYTES
    for name, (count, first, index) in {"mask": (7, 0, "i & 7"), "wide": (20, 0, "i & 9223372036854775807"), "negative": (20, -9, "i & -1")}.items():
        cases[f"bits-lesion-{name}"] = SHORT.replace("COUNT", str(count)).replace("FROM", str(first)).replace("INDEX", index)
    for name, (inside, outside) in {"changed": (0, 3), "one-way": (40, 20)}.items():
        cases[f"bits-lesion-{name}"] = UNMASKED[name] + UNMASKED_MAIN.replace("INSIDE", str(inside)).replace("OUTSIDE", str(outside))
    # The first of two equal divisions ends the program. The second comes too late for that, or
    # is no longer equal, or only one way gets to the first.
    for name, text in {
        "first": "vessel a = x / by;\n    io::println(2);\n    vessel b = x / by;\n    io::println(a + b);",
        "stored": "io::println(x / (by + 1));\n    by = by - 1;\n    io::println(x / (by + 1));",
        "branch": "if x > 9 { io::println(x / by); }\n    io::println(2);\n    io::println(x / by);",
        "remainder": "io::println(x % (by + 1));\n    vessel a = x % by;\n    io::println(3);\n    io::println(x % by + a);",
        "unread": "vessel a = x / by;\n    vessel b = x / by;\n    if x > 9 { io::println(a + b); }",
    }.items():
        cases[f"repeated-lesion-{name}"] = f"{NUMBER}rite main() {{\n    vessel x = n(7);\n    vessel mut by = n(0);\n    {text}\n}}"
    cases["early"] = "graft std::collections::Vec;\n" + EARLY
    cases["last-calls"] = LAST_CALLS
    cases["last-calls-more"] = LAST_CALLS_MORE
    # The product and the powers of two wrap. The first is odd only at its start.
    cases["last-wraps"] = """rite product(n: int) -> int {
    if n == 0 { return 1; }
    return n * product(n - 1);
}
rite mixed(n: int) -> int {
    if n == 0 { return 5; }
    if n % 3 == 0 { return 2 * mixed(n - 1); }
    return 1 + mixed(n - 1);
}
rite main() {
    for n in 0..71 {
        io::println(product(n));
        io::println(mixed(n * 7));
    }
    io::println(mixed(5000));
}"""
    # The operand of a turn has its effect and its lesion before the arguments have theirs.
    for name, last in {
        "operand": "100 / (n - 3) + turn(say(n - 1))",
        "argument": "say(n) + turn(say(n - 1) / (n - 4) * 0 + n - 1)",
        "after": "turn(n - 1) + 100 / (n - 3)",
        "twice": "turn(n - 1) - turn(6 / (n - 2))",
    }.items():
        cases[f"last-lesion-{name}"] = f"""rite say(n: int) -> int {{
    io::println(n);
    return n;
}}
rite turn(n: int) -> int {{
    if n < 1 {{ return n; }}
    return {last};
}}
rite main() {{ io::println(turn(6)); }}"""
    # What is in use after a call in a block that returns, and what is not.
    cases["after-calls"] = "graft std::fmt;\n" + NUMBER + """
rite sum(a: int, b: int, c: int, d: int) -> int { return a * 1000 + b * 100 + c * 10 + d; }
rite ways(way: int, a: int, b: int, c: int) -> int {
    if way == 0 { return n(b); }
    if way == 1 {
        vessel first = n(a);
        vessel second = n(b);
        return sum(second, first, c, a) + n(c) * b + way;
    }
    for i in 0..way {
        if i * a > b {
            vessel found = n(i);
            return sum(n(found), a, b, c) + n(i) + found;
        }
        if i == c { return n(sum(i, a, b, c)); }
    }
    return a + b + c;
}
rite words(way: int, left: str, right: str) -> str {
    if way == 0 { return fmt::format("{}{}", left, right); }
    if way == 1 {
        vessel joined = fmt::format("{}{}", right, left);
        return fmt::format("{}{}{}{}", joined, right, left, joined);
    }
    return right;
}
rite main() {
    for way in 0..9 {
        io::println(ways(way, 3, 7, 5));
        io::println(ways(way, 1, 9, 3));
        io::println(words(way, "a", fmt::format("b{}", way)));
    }
}"""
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
    for count in (6, 7, 8, 9, 10, 17):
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
    cases["short-texts"] = SHORT_TEXTS
    cases["floats"] = "rite f(value: float) -> float { return value; }\nrite main() {\n" + "".join(
        f"io::println(f({left}) {operator} f({right}));\n"
        for left, right in [("1.5", "0.1"), ("-0.0", "0.0"), (LARGE, LARGE), (SMALL, "2.0"), ("0.0", "0.0")]
        for operator in ("+", "-", "*", "/", "%", "==", "!=", "<", "<=", ">", ">=")
    ) + "io::println(-f(0.0)); }"
    cases["float-pairs"] = float_pairs()
    cases["items"] = ITEMS
    for name, index in {"below": "n(-1)", "length": "values.len()", "constant": "-1", "lowest": f"n({LOWEST})"}.items():
        for kind, made in {"int": "7", "str": '"a"'}.items():
            start = f"graft std::collections::Vec;\n{NUMBER}rite main() {{ vessel mut values = Vec::new(); values.push({made}); io::println(values[0]); "
            cases[f"read-{kind}-{name}"] = start + f"io::println(values[{index}]); }}"
            cases[f"write-{kind}-{name}"] = start + f"values[{index}] = {made}; io::println(2); }}"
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
    # A sum would be a loop without an end in release mode.
    cases["endless"] = "rite down(n: int) -> int { return 1 - down(n + 1); }\nrite main() { io::println(down(0)); }"
    # The amounts that an instruction has in itself end at 4095.
    amounts = [0, 1, 4095, 4096, -1, -4095, -4096, 65536]
    cases["amounts"] = (
        NUMBER + "rite tell(flag: bool) -> int { if flag { return 1; } return 0; }\nrite main() {\n"
        + "".join(
            f"io::println(n({left}) + {amount}); io::println({amount} + n({left})); io::println(n({left}) - {amount}); io::println({amount} - n({left}));\n"
            + "".join(f"io::println(n({left}) {operator} {amount}); if n({left}) {operator} {amount} {{ io::println({amount}); }}\n" for operator in ("==", "!=", "<", "<=", ">", ">="))
            for amount in amounts for left in (0, 4095, -4096, amount)
        )
        + "io::println(tell(!(n(1) == 1))); io::println(!(n(0) > 0)); }"
    )
    cases["divisions"] = NUMBER + "rite main() {\n" + "".join(
        f"io::println(n({left}) {operator} n({right})); io::println(n({left}) {operator} {right});\n"
        for left in (0, 1, -1, 7, -7, HIGHEST, LOWEST) for right in (1, -1, 2, -2, 3, 10, HIGHEST, LOWEST)
        for operator in ("/", "%") if (left, right, operator) != (LOWEST, -1, "/")
    ) + "}"
    # More values than registers, in use at once and across calls.
    for count in (7, 10, 18, 40):
        names = [f"v{index}" for index in range(count)]
        cases[f"busy-{count}"] = (
            NUMBER + "rite main() {\n"
            + "".join(f"vessel mut {name} = n({index});\n" for index, name in enumerate(names))
            + "for i in 0..5 {\n"
            + "".join(f"{name} = {name} * 3 + {names[index - 1]} - i;\n" for index, name in enumerate(names))
            + f"if n(i) == 2 {{ continue; }}\nvessel kept = {names[0]}; {names[0]} = {names[-1]}; {names[-1]} = kept;\n"
            + f"io::println({' + '.join(names)});\n}}\n" + "".join(f"io::println({name});\n" for name in names) + "}"
        )
    cases["swaps"] = (
        "rite main() { vessel mut a = 1; vessel mut b = 2; vessel mut c = 3; vessel mut s = \"a\" ++ \"1\"; vessel mut t = \"b\" ++ \"2\";\n"
        "for i in 0..7 { vessel x = a; a = b; b = c; c = x; vessel y = s; s = t; t = y ++ \"+\"; if i % 2 == 0 { a = a; s = s; vessel z = b; b = a; a = z; } }\n"
        "io::println(a); io::println(b); io::println(c); io::println(s); io::println(t); }"
    )
    cases["lent"] = (
        "tissue Pair { left: str, right: Option[str], }\nrite same(a: str) -> str { return a; }\n"
        "rite inside(p: Pair) -> str { return p.left; }\nrite whole(p: Pair) -> Pair { return p; }\n"
        "rite part(p: Pair, n: int) -> str { return match p.right { Some(text) => { if n > 0 { return text; } text ++ p.left }, None => p.left, }; }\n"
        "rite keep(a: str, b: str, n: int) -> str { vessel mut kept = a; for i in 0..n { kept = b; if i == 1 { kept = a ++ kept; } } return kept; }\n"
        "rite made() -> Pair { return Pair { left: \"le\" ++ \"ft\", right: Some(\"ri\" ++ \"ght\") }; }\n"
        "rite main() { io::println(same(inside(made()))); io::println(part(made(), 1)); io::println(part(made(), 0));\n"
        "vessel mut p = made(); vessel old = p.left; p = Pair { left: old ++ \"!\", right: None }; io::println(old); io::println(part(p, 1)); io::println(part(whole(made()), 1));\n"
        "for i in 0..4 { io::println(keep(old, \"x\" ++ \"y\", i)); } }"
    )
    # A jump with a condition does not reach the end of this rite.
    cases["far"] = (
        NUMBER + "rite far(n: int) -> int {\nvessel mut found = 0;\nfor i in 0..n {\nif i == 1 { continue; }\n"
        + "".join(f"if i * {index} > n {{ found = found + {index}; }} else {{ found = found - i; }}\n" for index in range(3000))
        + "}\nreturn found;\n}\nrite main() { io::println(far(n(5))); }"
    )
    cases["text-rites"] = text_rites()
    cases["upper-case"] = upper_case()
    cases["counted"] = COUNTED
    cases["owners"] = OWNERS
    for name, result in (("ok", "Ok(9)"), ("ok-made", "made(true)"), ("err", 'Err("no " ++ "luck")'), ("err-made", "made(false)")):
        cases[f"main-{name}"] = (
            'rite made(good: bool) -> Result[int, str] { if good { return Ok(300); } return Err("a" ++ "b"); }\n'
            f"rite main() -> Result[int, str] {{ io::println(made(true)?); return {result}; }}"
        )
    cases["main-void"] = 'rite main() -> Result[void, str] { vessel text = "a" ++ "b"; io::println(text); return Ok(()); }'
    cases["libc"] = 'extern "C" rite labs(n: int) -> int;\nrite main() { io::println(labs(-3)); io::println(labs(4)); }'
    # The slots that hold references are too far for one instruction.
    cases["many-texts"] = (
        "graft std::fmt;\nrite deep(n: int) -> str {\n"
        + "".join(f'vessel mut v{index} = fmt::format("{{}}-{index}", n);\nif n > {index} {{ v{index} = v{index} ++ "+"; }}\n' for index in range(600))
        + "if n > 0 { return deep(n - 1) ++ v599; }\nreturn v0 ++ v598;\n}\nrite main() { io::println(deep(3)); }"
    )
    # An owner whose collections grow, with memory that its region gives.
    cases["owned-maps"] = """
graft std::fmt;
graft std::collections::Map;
graft std::collections::Set;
rite main() {
    vessel mut words = Map::new();
    vessel mut names = Set::new();
    for i in 0..3 {
        words.insert(fmt::format("k{}", i), fmt::format("v{}", i));
        names.insert(fmt::format("k{}", i));
    }
    vessel mut map: ~Map[str, str] = ~words;
    vessel mut seen: ~Set[str] = ~names;
    for i in 3..103 {
        map.insert(fmt::format("k{}", i), fmt::format("v{}", i));
        seen.insert(fmt::format("k{}", i));
    }
    map.insert("k1", "another");
    seen.insert("k1");
    for i in 0..104 {
        match map.get(fmt::format("k{}", i)) {
            Some(text) => io::println(*text),
            None => io::println("none"),
        }
        io::println(seen.contains(fmt::format("k{}", i)));
    }
    io::println(map.len());
    io::println(seen.len());
}
"""
    # Owned maps and sets with number keys, also some that change their hash. The keys that
    # crowd are multiples of 0xf1de83e19937733d, made without an overflow.
    cases["owned-number-maps"] = f"""
graft std::collections::Map;
graft std::collections::Set;
rite following(key: int) -> int {{
    vessel less = {(1 << 64) - 0xf1de83e19937733d};
    if key < {LOWEST} + less {{ return (({HIGHEST} - less) + key) + {HIGHEST} + 2; }}
    return key - less;
}}
// Adds the keys that crowd, and reads them back where the owner has them.
rite filled(map: &mut ~Map[int, int], set: &mut ~Set[int]) {{
    vessel mut key = 0;
    for i in 0..1000 {{
        map.insert(key, i);
        set.insert(key);
        key = following(key);
    }}
    key = 0;
    vessel mut found = 0;
    vessel mut sum = 0;
    for i in 0..1000 {{
        match map.get(key) {{ Some(value) => {{ found = found + 1; sum = sum + *value; }}, None => {{}}, }}
        if set.contains(key) {{ found = found + 1; }}
        key = following(key);
    }}
    io::println(found);
    io::println(sum);
    io::println(map.len());
    io::println(set.len());
}}
// How many of the crowding keys and of the small ones are there, and their values.
rite show(map: &Map[int, int], set: &Set[int]) {{
    vessel mut key = 0;
    vessel mut found = 0;
    vessel mut sum = 0;
    for i in 0..1000 {{
        match map.get(key) {{ Some(value) => {{ found = found + 1; sum = sum + *value; }}, None => {{}}, }}
        match map.get(i) {{ Some(value) => {{ found = found + 1; sum = sum + *value; }}, None => {{}}, }}
        if set.contains(key) {{ found = found + 1; }}
        if set.contains(i) {{ found = found + 1; }}
        key = following(key);
    }}
    io::println(found);
    io::println(sum);
    io::println(map.len());
    io::println(set.len());
}}
rite main() {{
    vessel mut grown: ~Map[int, int] = ~Map::new();
    vessel mut grown_set: ~Set[int] = ~Set::new();
    for i in 0..1000 {{
        grown.insert(i, i * 2);
        grown_set.insert(i);
        if i % 100 == 0 {{ show(&*grown, &*grown_set); }}
    }}
    filled(&mut grown, &mut grown_set);
    show(&*grown, &*grown_set);

    vessel mut crowded: ~Map[int, int] = ~Map::new();
    vessel mut crowded_set: ~Set[int] = ~Set::new();
    filled(&mut crowded, &mut crowded_set);
    show(&*crowded, &*crowded_set);

    // Copies out of the owners, which grow and then go into new owners.
    vessel mut map: Map[int, int] = *crowded;
    vessel mut set: Set[int] = *crowded_set;
    for i in 0..1000 {{ map.insert(i, i); set.insert(i); }}
    show(&map, &set);
    vessel mut moved: ~Map[int, int] = ~map;
    vessel mut moved_set: ~Set[int] = ~set;
    for i in 1000..3000 {{ moved.insert(i, i); moved_set.insert(i); }}
    show(&*moved, &*moved_set);
}}
"""
    cases["owned-queues"] = """
graft std::fmt;
graft std::collections::Queue;
rite main() {
    vessel mut words = Queue::new();
    for i in 0..4 {
        words.push(fmt::format("q{}", i));
    }
    vessel mut queue: ~Queue[str] = ~words;
    for i in 0..3 {
        match queue.pop() {
            Some(text) => io::println(text),
            None => io::println("none"),
        }
    }
    for i in 0..50 {
        queue.push(fmt::format("r{}", i));
    }
    io::println(queue.len());
    for i in 0..52 {
        match queue.pop() {
            Some(text) => io::println(text),
            None => io::println("none"),
        }
    }
}
"""
    cases["placed"] = PLACED
    cases["placed-wide"] = PLACED_WIDE
    cases["found"] = FOUND
    cases["pushes"] = PUSHES
    cases["homes"] = HOMES
    cases["last-take"] = LAST_TAKE
    cases["replaced"] = REPLACED
    cases["kept"] = KEPT
    cases["inlined"] = INLINED
    cases["inlined-counted"] = INLINED_COUNTED
    cases["seldom"] = SELDOM
    # A rite that reaches the most instructions between two calls that share an option.
    cases["limit"] = LIMIT + "rite all(k: int) -> int {\n    vessel mut total = 0;\n" + "".join(f"""    if has(make({i}, k)) {{ total = total + 1; }}
    vessel p{i} = make({i}, k + 1);
    total = total + add(add(k, {i}), sum(unwrap(p{i})));
""" for i in range(40)) + "    return total;\n}\nrite main() { io::println(all(n(1))); io::println(all(n(2))); }\n"
    cases["loops"] = """
graft std::fmt;
graft std::io;
graft std::collections::Vec;
rite show(cells: &Vec[int]) {
    vessel mut line = "";
    for i in 0..cells.len() { line = line ++ fmt::format("{} ", cells[i]); }
    io::println(line);
}
rite add(cells: &mut Vec[int], start: int, end: int, base: int, step: int) {
    for i in start..end { cells[base + i * step] = cells[base + i * step] * 2 + i; }
    show(&*cells);
}
rite reverse(cells: &mut Vec[int], n: int) {
    for i in 0..n / 2 {
        vessel left = cells[i];
        cells[i] = cells[n - 1 - i];
        cells[n - 1 - i] = left;
    }
    show(&*cells);
}
rite carry(cells: &mut Vec[int], n: int) {
    for i in 1..n { cells[i] = cells[i - 1] + cells[i] % 5; }
    show(&*cells);
}
rite first_over(cells: &Vec[int], limit: int) -> int {
    vessel mut i = 0;
    while i < cells.len() {
        if cells[i] > limit { return i; }
        i = i + 1;
    }
    return -1;
}
rite main() {
    vessel mut cells: Vec[int] = Vec::new();
    for i in 0..30 { cells.push(i); }
    add(&mut cells, 0, 0, 100, 1);
    add(&mut cells, 3, -3, 0, 1);
    add(&mut cells, 0, 30, 0, 1);
    add(&mut cells, 0, 7, 0, 1);
    add(&mut cells, 0, 8, 22, 1);
    add(&mut cells, 0, 12, 3, 0);
    add(&mut cells, 0, 30, 29, -1);
    add(&mut cells, 0, 10, 0, 3);
    add(&mut cells, -9, 1, 27, 3);
    add(&mut cells, 1099511627776, 1099511627788, -1099511627776, 1);
    reverse(&mut cells, 30);
    carry(&mut cells, 30);
    io::println(first_over(&cells, 100));
    io::println(first_over(&cells, 9000000000000000000));
    vessel mut halves: Vec[float] = Vec::new();
    vessel mut marks: Vec[bool] = Vec::new();
    for i in 0..20 { halves.push(0.5); marks.push(false); }
    for i in 0..20 {
        halves[19 - i] = halves[i] + 1.0;
        marks[i] = halves[i] > 2.0;
    }
    for i in 0..20 { io::println(halves[i]); io::println(marks[i]); }
}
"""
    past = """
graft std::io;
graft std::collections::Vec;
rite fill(cells: &mut Vec[int], start: int, end: int, base: int) {
    for i in start..end {
        io::println(i);
        cells[base + i] = i + 10;
        io::println(cells[base + i]);
    }
}
rite set(cells: &mut Vec[int], start: int, end: int, base: int) {
    for i in start..end { cells[base + i] = i + 10; }
}
rite step(cells: &mut Vec[int], base: int, turns: int, by: int) {
    for i in 0..turns { cells[base + i * by] = i + 10; }
}
rite late(cells: &mut Vec[int], end: int) {
    vessel mut i = 0;
    while i < end { i = i + 1; cells[i] = i; }
}
rite main() {
    vessel mut cells: Vec[int] = Vec::new();
    for _ in 0..12 { cells.push(0); }
    set(&mut cells, 0, 12, 0);
    fill(&mut cells, 0, 12, 0);
    set(&mut cells, 0, 9, 3);
    step(&mut cells, 11, 12, -1);
    late(&mut cells, 11);
    io::println(cells[11]);
    LAST
    io::println(999);
}
"""
    for name, last in LEAVES_VECTOR.items():
        cases[name] = past.replace("LAST", last)
    cases["fields"] = FIELDS
    cases["fields-grown"] = FIELDS_GROWN
    cases["fields-alias"] = FIELDS_ALIAS
    cases["fields-order"] = FIELDS_ORDER
    for name, last in LEAVES_FIELDS.items():
        cases[name] = FIELDS_LEFT.replace("LAST", last)
    cases["joined"] = JOINED
    cases["joined-edges"] = JOINED_EDGES.replace("LAST", "")
    for name, last in LEAVES_JOINED.items():
        cases[name] = JOINED_EDGES.replace("LAST", last)
    cases["joined-grown"] = JOINED_GROWN
    cases["joined-table"] = JOINED_TABLE
    cases["joined-shorter"] = JOINED_SHORTER.replace("LAST", "")
    for name, last in LEAVES_SHORTER.items():
        cases[name] = JOINED_SHORTER.replace("LAST", last)
    cases["continues"] = CONTINUES
    cases["loops-shapes"] = LOOP_SHAPES
    cases["loops-kept"] = """
graft std::io;
graft std::collections::Vec;
rite main() {
    vessel mut cells: Vec[int] = Vec::new();
    cells.push(1);
    for i in 0..20 { cells.push(cells[i] + 1); }
    for i in 0..10 {
        match cells.pop() { Some(value) => { cells[i] = value; }, None => {}, }
    }
    vessel mut total = 0;
    for i in 0..10 {
        total = total + cells[i];
        if i == 4 { cells = Vec::new(); for _ in 0..12 { cells.push(7); } }
    }
    vessel mut at = 0;
    while at < 10 { total = total + cells[at]; at = at + 2; }
    vessel mut names: Vec[str] = Vec::new();
    for _ in 0..10 { names.push("a" ++ "b"); }
    for i in 0..10 { names[i] = names[i] ++ "c"; }
    io::println(total);
    io::println(names[9]);
}
"""
    cases["loops-tight"] = """
graft std::io;
graft std::collections::Vec;
rite main() {
    vessel mut from: Vec[float] = Vec::new();
    vessel mut to: Vec[float] = Vec::new();
    vessel n = 40;
    for i in 0..n * n { from.push(0.5); to.push(0.0); }
    vessel mut scale = 1.25;
    for i in 0..n {
        for j in 0..n { to[i * n + j] = to[i * n + j] + scale * from[i * n + j]; }
        scale = scale - 0.125;
    }
    io::println(to[0]); io::println(to[n * n - 1]);
}
"""
    cases["floats-many"] = """
graft std::io;
graft std::collections::Vec;
rite half(value: float) -> float {
    if value > 1000.0 { io::println("large"); return half(value / 4.0); }
    return value * 0.5;
}
rite mix(a: float, b: float, c: float, d: float, e: float, f: float, g: float, h: float, i: float, j: float) -> float {
    vessel mut p = a; vessel mut q = b; vessel mut r = c; vessel mut s = d; vessel mut t = e;
    vessel mut u = f; vessel mut v = g; vessel mut w = h; vessel mut x = i; vessel mut y = j;
    vessel mut z = 0.0; vessel mut k = 1.0; vessel mut l = -0.0; vessel mut m = 3.0;
    for turn in 0..9 {
        p = p + q * r; q = q - s; r = r / t; s = u - s; t = t + 1.0; u = v * 0.5; v = w - x; w = x + y;
        x = y - p; y = z + k; z = k - l; k = m * 0.25; l = -l; m = m + p;
        if turn == 5 { z = half(z); }
    }
    io::println(p); io::println(q); io::println(r); io::println(s); io::println(t); io::println(u); io::println(v);
    io::println(w); io::println(x); io::println(y); io::println(z); io::println(k); io::println(l);
    return half(m) + p;
}
rite main() {
    io::println(mix(1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0));
    vessel zero = 0.0;
    io::println(mix(zero / zero, -0.0, 1.0 / zero, 4.0, -1.0, 6.0, 7.0, 8.0, 9.0, 10.0));
    vessel mut cells: Vec[float] = Vec::new();
    for _ in 0..10 { cells.push(-0.0); }
    cells[3] = zero / zero;
    vessel mut most = -1.0 / zero;
    vessel mut other = 1.0;
    for i in 0..10 {
        if cells[i] >= most { most = cells[i]; }
        if cells[i] != cells[i] { other = 2.0 - other; } else { vessel kept = most; most = other - 1.0; other = kept + 1.0; }
        cells[i] = -cells[i];
    }
    io::println(1.0 / most); io::println(other); io::println(1.0 / cells[0]); io::println(cells[3] == cells[3]);
}
"""
    cases["loops-pairs"] = """
graft std::io;
graft std::collections::Vec;
rite made(n: int, start: float) -> Vec[float] {
    vessel mut cells = Vec::new();
    vessel mut value = start;
    for _ in 0..n {
        cells.push(value);
        value = value * 1.5 - 0.75;
        if value > 50.0 { value = value - 49.0; }
    }
    return cells;
}
rite show(cells: &Vec[float]) {
    vessel mut total = 0.0;
    for i in 0..cells.len() { total = total * 0.5 + cells[i]; }
    io::println(total);
    io::println(cells[0]);
    io::println(cells[cells.len() - 1]);
}
rite add(to: &mut Vec[float], from: &Vec[float], start: int, end: int, scale: float) {
    for i in start..end { to[i] = to[i] + scale * from[i]; }
}
rite mix(to: &mut Vec[float], one: &Vec[float], other: &Vec[float], n: int) {
    for i in 0..n { to[i] = (one[i] - other[i]) / (one[i] + 2.5) - to[i] * 0.125; }
}
rite move_by(cells: &mut Vec[float], from: int, to: int, start: int, end: int) {
    for i in start..end { cells[to + i] = cells[from + i] * 0.5 + 1.0; }
}
rite fill(cells: &mut Vec[float], value: float, n: int) {
    for i in 0..n { cells[i] = value; }
}
rite last(to: &mut Vec[float], from: &Vec[float], n: int) -> float {
    vessel mut kept = -1.0;
    for i in 0..n {
        kept = from[i] * 3.0;
        to[i] = kept + kept / 7.0;
    }
    return kept;
}
rite both(one: &mut Vec[float], other: &mut Vec[float], n: int) {
    for i in 0..n {
        vessel old = one[i];
        one[i] = other[i] - old;
        other[i] = old * other[i];
    }
}
rite after(to: &mut Vec[float], from: &mut Vec[float], far: int, n: int) {
    for i in 0..n {
        to[i] = from[i] * 0.5;
        from[i] = to[far + i] + 1.0;
    }
}
rite main() {
    for n in 7..27 {
        vessel mut to = made(n, 0.5);
        vessel from = made(n, 2.25);
        add(&mut to, &from, 0, n, 1.25);
        add(&mut to, &from, n % 5, n, -0.5);
        show(&to);
        vessel other = made(n, -1.0);
        mix(&mut to, &from, &other, n);
        show(&to);
        io::println(last(&mut to, &from, n));
        show(&to);
        vessel mut second = made(n, 3.5);
        both(&mut to, &mut second, n);
        show(&to);
        show(&second);
        for far in 0..3 {
            after(&mut to, &mut second, far, n - 2);
            show(&to);
            show(&second);
        }
        fill(&mut to, -0.0, n - 1);
        show(&to);
    }
    for far in 0..5 {
        vessel mut cells = made(40, 0.25);
        move_by(&mut cells, 0, far, 0, 36);
        show(&cells);
        move_by(&mut cells, far, 0, 0, 36);
        show(&cells);
        move_by(&mut cells, 2, 2 + far, -2, 33);
        show(&cells);
        move_by(&mut cells, 0, far + 6, 0, 30);
        show(&cells);
    }
    vessel zero = 0.0;
    vessel mut odd = made(20, 1.0);
    odd[3] = zero / zero; odd[4] = 1.0 / zero; odd[9] = -1.0 / zero; odd[10] = -0.0; odd[17] = -zero;
    vessel mut result = made(20, -0.0);
    add(&mut result, &odd, 0, 20, -0.0);
    for i in 0..20 { io::println(result[i]); io::println(1.0 / result[i]); }
    mix(&mut result, &odd, &odd, 20);
    for i in 0..20 { io::println(result[i]); }
}
"""
    cases["loops-single"] = """
graft std::io;
graft std::collections::Vec;
rite show(cells: &Vec[float]) { for i in 0..cells.len() { io::println(cells[i]); } }
rite carry(cells: &mut Vec[float], n: int) -> float {
    vessel mut sum = 0.0;
    for i in 0..n { sum = sum + cells[i]; cells[i] = sum; }
    return sum;
}
rite old(cells: &mut Vec[float], n: int) -> float {
    vessel mut before = 0.5;
    for i in 0..n { cells[i] = cells[i] - before; before = cells[i] * 0.5; }
    return before;
}
rite remains(cells: &mut Vec[float], n: int) { for i in 0..n { cells[i] = cells[i] % 1.5; } }
rite back(cells: &mut Vec[float], n: int) { for i in 0..n { cells[n - 1 - i] = cells[i] * 0.5; } }
rite one(cells: &mut Vec[float], n: int) { for i in 0..n { cells[i] = cells[0] + 1.0; } }
rite some(cells: &mut Vec[float], n: int) { for i in 0..n { if cells[i] > 1.0 { cells[i] = cells[i] - 1.0; } } }
rite numbers(cells: &mut Vec[int], n: int) { for i in 0..n { cells[i] = cells[i] * 3 + i; } }
rite many(c: &mut Vec[float], n: int) {
    for i in 0..n {
        c[i] = (c[i] + 1.0) * ((c[i] + 2.0) * ((c[i] + 3.0) * ((c[i] + 4.0) * ((c[i] + 5.0) * ((c[i] + 6.0) * ((c[i] + 7.0) * ((c[i] + 8.0) * (c[i] + 9.0))))))));
    }
}
rite noted(cells: &mut Vec[float], n: int) {
    vessel mut i = 0;
    while i < { io::println(i); n } { cells[i] = cells[i] * 0.5; i = i + 1; }
}
rite asked(cells: &mut Vec[float], n: int) -> int {
    vessel mut i = 0;
    vessel mut times = 0;
    while i < { times = times + 1; n } { cells[i] = cells[i] * 0.5; i = i + 1; }
    return times;
}
rite raised(cells: &mut Vec[float], n: int) {
    vessel mut i = 0;
    while i < { cells[0] = cells[0] + 1.0; n } { cells[i] = cells[i] * 0.5; i = i + 1; }
}
rite count(cells: &mut Vec[float], n: int) -> int {
    vessel mut steps = 1;
    for i in 0..n { cells[i] = cells[i] * 0.5; steps = steps + 3; }
    return steps;
}
rite main() {
    vessel mut cells = Vec::new();
    vessel mut whole = Vec::new();
    for i in 0..19 { cells.push(0.75); whole.push(i); }
    io::println(carry(&mut cells, 19));
    io::println(old(&mut cells, 19));
    remains(&mut cells, 18); show(&cells);
    back(&mut cells, 19); show(&cells);
    one(&mut cells, 17); show(&cells);
    some(&mut cells, 19); show(&cells);
    many(&mut cells, 19); show(&cells);
    numbers(&mut whole, 19); io::println(whole[18]);
    io::println(count(&mut cells, 19)); show(&cells);
    noted(&mut cells, 19); io::println(asked(&mut cells, 19));
    raised(&mut cells, 19); show(&cells);
}
"""
    # Each rite calls itself or is long, so that none becomes a part of another. The tissues
    # have numbers too, so that they come after the rites.
    cases["objects"] = """
graft std::io;
graft std::collections::Vec;
rite grow(depth: int) -> Tree {
    if depth == 0 { return Tree { left: None, right: None }; }
    return Tree { left: Some(grow(depth - 1)), right: Some(grow(depth - 1)) };
}
rite count(tree: Tree) -> int {
    vessel left = match tree.left { Some(node) => count(node), None => 0, };
    vessel right = match tree.right { Some(node) => count(node), None => 0, };
    return left + right + 1;
}
rite whole(turns: int, text: str) -> Whole {
    if turns > 0 { return whole(turns - 1, text ++ "+"); }
    return Whole { number: -5, part: -0.0, is_set: false, text: text, maybe: Some(0), word: Some(text ++ "!"), inner: Inner { name: text, size: 3 } };
}
rite show(value: Whole) {
    io::println(value.number);
    io::println(1.0 / value.part);
    io::println(value.is_set);
    io::println(value.text);
    match value.maybe { Some(number) => io::println(number), None => io::println("no number"), }
    match value.word { Some(word) => io::println(word), None => io::println("no word"), }
    vessel inner = value.inner;
    io::println(inner.name);
    io::println(inner.size);
}
rite nested(which: int, turns: int) -> Option[Option[int]] {
    if turns > 0 { return nested(which, turns - 1); }
    if which == 0 { return None; }
    if which == 1 { return Some(None); }
    return Some(Some(which - 2));
}
rite nested_text(which: int, turns: int) -> Option[Option[str]] {
    if turns > 0 { return nested_text(which, turns - 1); }
    if which == 0 { return None; }
    if which == 1 { return Some(None); }
    if which == 2 { return Some(Some("")); }
    return Some(Some("text"));
}
rite tell(value: Option[Option[int]], text: Option[Option[str]]) {
    match value {
        Some(inner) => match inner { Some(number) => io::println(number), None => io::println("some none"), },
        None => io::println("none"),
    }
    match text {
        Some(inner) => match inner { Some(found) => io::println("[" ++ found ++ "]"), None => io::println("some none"), },
        None => io::println("none"),
    }
}
rite number(value: int, turns: int) -> Option[int] {
    if turns > 0 { return number(value, turns - 1); }
    return Some(value);
}
rite part(value: float, turns: int) -> Option[float] {
    if turns > 0 { return part(value, turns - 1); }
    return Some(value);
}
rite truth(value: bool, turns: int) -> Option[bool] {
    if turns > 0 { return truth(value, turns - 1); }
    return Some(value);
}
rite plant(depth: int, turns: int) -> Result[Tree, str] {
    if turns > 0 { return plant(depth, turns - 1); }
    if depth < 0 { return Err("too low"); }
    return Ok(grow(depth));
}
rite main() {
    io::println(count(grow(6)));
    vessel made = whole(2, "a");
    show(made);
    vessel mut items = Vec::new();
    items.push(7);
    vessel view = View { items: &mut items, first: 1 };
    view.items.push(-8);
    io::println(view.items[view.first]);
    for which in 0..4 { tell(nested(which, 1), nested_text(which, 1)); }
    for value in -1..1 { match number(value, 1) { Some(found) => io::println(found), None => io::println("no number"), } }
    match part(-0.0, 1) { Some(found) => io::println(1.0 / found), None => io::println("no part"), }
    match truth(false, 1) { Some(found) => io::println(found), None => io::println("no truth"), }
    for depth in -1..2 { match plant(depth, 1) { Ok(tree) => io::println(count(tree)), Err(text) => io::println(text), } }
}
tissue Tree { left: Option[Tree], right: Option[Tree], }
tissue Inner { name: str, size: int, }
tissue Whole { number: int, part: float, is_set: bool, text: str, maybe: Option[int], word: Option[str], inner: Inner, }
tissue View { items: &mut Vec[int], first: int, }
"""
    # Parts of values that are printed in another block than the one that reads them, after
    # their owner has changed, or together with the owner. The new texts between take the
    # memory of what was let go too early.
    cases["lent-long"] = """
graft std::io;
graft std::collections::Vec;
rite text(start: str, turns: int) -> str {
    if turns > 0 { return text(start ++ "+", turns - 1); }
    return start ++ ".";
}
rite leaf(name: str) -> Leaf { return Leaf { name: text(name, 2), size: 1 }; }
rite branch(name: str) -> Branch { return Branch { title: text(name, 3), leaf: leaf(name), word: Some(text(name, 1)), other: Some(leaf(name ++ "o")) }; }
rite fill() { for i in 0..4 { io::println(text("f", i)); } }
rite replaced(turns: int) {
    vessel mut owner = leaf("replaced");
    vessel name = owner.name;
    if turns > 0 { owner = leaf("new"); fill(); }
    io::println(name);
    io::println(owner.name);
}
rite replaced_option(turns: int) {
    vessel mut owner = Some(leaf("option"));
    match owner {
        Some(found) => { if turns > 0 { owner = None; fill(); } io::println(found.name); },
        None => io::println("none"),
    }
    owner = Some(leaf("another"));
    match owner { Some(found) => { fill(); io::println(found.name); }, None => io::println("none"), }
}
rite replaced_always(turns: int) {
    vessel mut owner = leaf("always");
    vessel name = owner.name;
    owner = leaf("new");
    if turns > 0 { fill(); }
    io::println(name);
    io::println(owner.name);
}
rite looped(turns: int) {
    vessel mut owner = leaf("looped");
    for i in 0..turns {
        vessel name = owner.name;
        vessel size = owner.size;
        if i % 2 == 0 { owner = Leaf { name: text("round", i), size: size + 1 }; fill(); }
        io::println(name);
        io::println(size);
    }
}
rite carried(turns: int) {
    vessel mut owner = leaf("carried");
    vessel mut last = owner.name;
    for i in 0..turns {
        io::println(last);
        last = owner.name;
        owner = leaf(text("turn", i));
        fill();
    }
    io::println(last);
}
rite late(turns: int) {
    vessel mut owner = leaf("late");
    vessel name = owner.name;
    for i in 0..turns {
        io::println(name);
        owner = leaf(text("turn", i));
        fill();
    }
    io::println(owner.name);
}
rite scoped(turns: int) {
    vessel mut kept = "";
    for i in 0..turns {
        vessel owner = branch(text("scoped", i));
        vessel leaf = owner.leaf;
        if i != 1 { kept = leaf.name; }
        match owner.word { Some(word) => { if i == 2 { kept = word; } }, None => {}, }
    }
    fill();
    io::println(kept);
}
rite pushed(names: &mut Vec[str], leaves: &mut Vec[Leaf], owner: Branch, turns: int) {
    vessel leaf = owner.leaf;
    vessel name = leaf.name;
    if turns > 0 { names.push(name); leaves.push(leaf); }
    match owner.word { Some(word) => { io::println(word); names.push(word); }, None => {}, }
    io::println(name);
}
rite pick(owner: Branch, turns: int) -> str {
    match owner.other { Some(found) => { fill(); if turns > 0 { return found.name; } }, None => {}, }
    vessel leaf = owner.leaf;
    if turns < 0 { fill(); }
    return leaf.name;
}
rite pick_own(turns: int) -> Leaf {
    vessel owner = branch("own");
    vessel leaf = owner.leaf;
    if turns > 0 { fill(); return leaf; }
    match owner.other { Some(found) => { io::println(found.name); return found; }, None => { return leaf; }, }
}
rite wrapped(owner: Branch, turns: int) -> Branch {
    vessel leaf = owner.leaf;
    vessel name = leaf.name;
    if turns > 0 { fill(); }
    vessel made = Branch { title: name, leaf: leaf, word: Some(name), other: owner.other };
    io::println(name);
    return made;
}
rite given_up(given: Branch, turns: int) {
    vessel mut owner = given;
    vessel leaf = owner.leaf;
    if turns > 0 { owner = branch("other"); fill(); vessel now = owner.leaf; io::println(now.name); }
    io::println(leaf.name);
}
rite give(turns: int) {
    vessel mut owner = branch("give");
    vessel title = owner.title;
    given_up(owner, turns);
    if turns > 1 { owner = branch("given"); fill(); io::println(owner.title); }
    fill();
    io::println(title);
}
rite outer(turns: int) {
    vessel mut owner = branch("outer");
    vessel leaf = owner.leaf;
    vessel name = leaf.name;
    if turns > 0 { owner = branch("inner"); fill(); vessel next = owner.leaf; io::println(next.name); }
    io::println(name);
    io::println(leaf.size);
}
rite middle(turns: int) {
    vessel first = branch("first");
    vessel second = branch("second");
    vessel mut leaf = first.leaf;
    vessel name = leaf.name;
    if turns > 0 { leaf = second.leaf; fill(); }
    io::println(name);
    io::println(leaf.name);
}
rite change(owner: &mut Leaf, turns: int) { if turns > 0 { change(&mut *owner, turns - 1); } *owner = leaf("changed"); }
rite borrowed(turns: int) {
    vessel mut owner = leaf("borrowed");
    vessel name = owner.name;
    change(&mut owner, turns);
    if turns > 0 { fill(); }
    io::println(name);
    io::println(owner.name);
}
rite twice(turns: int) {
    vessel word = text("twice", turns);
    vessel pair = Pair { first: word, second: word };
    if turns > 0 { fill(); }
    io::println(word);
    io::println(pair.first);
    io::println(pair.second);
    vessel again = Pair { first: pair.second, second: pair.second };
    if turns > 0 { fill(); }
    io::println(again.first ++ again.second ++ pair.first);
}
rite one_of(owner: Branch, turns: int) {
    vessel spare = branch("spare");
    vessel mut name = "";
    if turns > 0 { vessel leaf = owner.leaf; name = leaf.name; } else { vessel leaf = spare.leaf; name = leaf.name; }
    fill();
    io::println(name);
}
rite main() {
    vessel mut names = Vec::new();
    vessel mut leaves = Vec::new();
    for turns in 0..3 {
        replaced(turns); replaced_option(turns); replaced_always(turns); looped(turns + 2); carried(turns); late(turns);
        scoped(turns + 1); give(turns); outer(turns); middle(turns); borrowed(turns); twice(turns);
        pushed(&mut names, &mut leaves, branch("pushed"), turns);
        io::println(pick(branch("pick"), turns));
        vessel own = pick_own(turns);
        fill();
        io::println(own.name);
        vessel made = wrapped(branch("wrapped"), turns);
        fill();
        vessel leaf = made.leaf;
        io::println(leaf.name);
        match made.word { Some(word) => io::println(word), None => {}, }
        match made.other { Some(found) => io::println(found.name), None => {}, }
        one_of(branch("one"), turns);
    }
    for i in 0..names.len() { io::println(names[i]); }
    while leaves.len() > 0 { match leaves.pop() { Some(found) => io::println(found.name), None => {}, } }
}
tissue Leaf { name: str, size: int, }
tissue Branch { title: str, leaf: Leaf, word: Option[str], other: Option[Leaf], }
tissue Pair { first: str, second: str, }
"""
    return cases


def quoted(text):
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t").replace("\r", "\\r") + '"'


def text_rites():
    """Every rite on texts, at the limits of what it takes."""
    spaces = "\t\n\v\f\r \x85\xa0\u1680\u2000\u200a\u2028\u2029\u202f\u205f\u3000"
    trimmed = ["", " ", spaces, f"{spaces}a{spaces}", "a", " a", "a ", f"é{spaces}é ", "\u200b", "\x1f \x1c", "\u2007🦠\u3000"]
    # Equal and different in every place around the ends of words of eight bytes.
    compared = ["", "a", "b", "é", "🦠", "\uffff"]
    for length in (7, 8, 9, 15, 16, 17):
        text = "abcdefghijklmnopq"[:length]
        compared += [text, text[:-1] + "~", "~" + text[1:], text[:length // 2] + "é"]
    parsed = [
        "", "-", "+", "0", "-0", "+0", "007", "+-1", "--1", "1 ", " 1", "1a", "/", ":", "٣", "9223372036854775807",
        "9223372036854775808", "+9223372036854775807", "-9223372036854775808", "-9223372036854775809",
        "9223372036854775810", "92233720368547758070", "-92233720368547758080", "18446744073709551616", "0" * 40 + "12",
    ]
    split = [
        ("", ""), ("", ","), ("aé🦠", ""), (",", ","), (",,a,", ","), ("abc", "abc"), ("ab", "abc"), ("aaaa", "aa"),
        ("aabaabaaab", "aab"), ("雪é雪é", "é"), ("雪é雪é", "雪"), ("a--b-c--", "--"), ("xay", "a"), ("x" * 40 + "ab", "ab"),
    ]
    numbers = [0, 1, -1, 9, -9, 10, -10, int(HIGHEST), *(sign * (10**power + more) for power in range(2, 19) for more in (-1, 0) for sign in (1, -1))]
    return (
        "graft std::fmt;\n"
        "rite same(a: str, b: str) { io::println(a == b); io::println(a < b); io::println(a <= b); io::println(a > b); }\n"
        "rite trim(text: str) { vessel part = text.trim(); io::println(part.len()); io::println(\"[\" ++ part ++ \"]\"); }\n"
        'rite parse(text: str) { match text.parse() { Some(n) => io::println(n), None => io::println("none"), } }\n'
        "rite split(text: str, by: str) { vessel parts = text.split(by); io::println(parts.len()); for part in parts { io::println(part ++ \"|\"); } }\n"
        "rite parts(text: str) {\nfor i in -1..text.len() + 2 {\n"
        'match text.byte_at(i) { Some(n) => io::println(n), None => io::println("none"), }\n'
        "for j in -1..text.len() + 2 { match text.slice(i, j) { Some(part) => io::println(part), None => io::println(\"none\"), } }\n}\n}\n"
        "rite show(n: int) { io::println(n); io::println(fmt::format(\"{}{}{}\", n, \"\", -n)); }\n"
        "rite flag(b: bool) { io::println(fmt::format(\"{}\", b)); }\n"
        "rite letter(c: char) { io::println(c); }\n"
        "rite main() {\n"
        + "".join(f"trim({quoted(text)});\n" for text in trimmed)
        + "".join(f"same({quoted(a)}, {quoted(b)});\n" for a in compared for b in compared if abs(len(a) - len(b)) < 2)
        + "".join(f"parse({quoted(text)});\n" for text in parsed)
        + "".join(f"split({quoted(text)}, {quoted(by)});\n" for text, by in split)
        + 'parts(""); parts("aé雪🦠z"); flag(true); flag(false);\n'
        + "".join(f"show({number});\n" for number in numbers) + f"io::println({LOWEST});\n"
        + "".join(f"letter('{letter}');\n" for letter in "a\x7f\x80\u07ff\u0800\uffff\U00010000\U0010ffff")
        + 'io::println(fmt::format("plain")); io::println(fmt::format("{}", "")); }'
    )


def upper_case():
    """Texts with every character that has an upper case, and those next to them."""
    letters = [chr(code) for code in range(0x20, 0x20000) if not 0xD800 <= code < 0xE000 and chr(code).isprintable()]
    near = [letter for letter in letters if letter not in '"\\{}' and any(chr(ord(letter) + by).upper() != chr(ord(letter) + by) for by in (-1, 0, 1))]
    lines = ["".join(near[start:start + 60]) for start in range(0, len(near), 60)]
    return "rite main() {\n" + "".join(f"io::println({quoted(line)}.uppercase());\n" for line in ["", *lines]) + "}"


# Every way that a reference moves between slots, records, collections and rites.
COUNTED = """graft std::fmt;
graft std::collections::Map;
graft std::collections::Queue;
graft std::collections::Set;
graft std::collections::Vec;
tissue Name { first: str, last: str, }
tissue Shape { Dot, Line(str), Pair(str, int), }
fossil FIXED: str = "fixed";
rite same(text: str) -> str { return text; }
rite longer(text: str) -> str { return text ++ "!"; }
rite last(a: str, b: str, c: str, d: str, e: str, f: str, g: str, h: str, i: str, j: str) -> str { return a ++ j ++ i; }
rite pick(flag: bool, text: str) -> Option[str] { if flag { return Some(text); } return None; }
rite check(flag: bool, text: str) -> Result[str, str] { if flag { return Ok(text ++ "."); } return Err("not " ++ text); }
rite both(a: bool, b: bool) -> Result[str, str] { vessel x = check(a, "x")?; vessel y = check(b, "y")?; return Ok(x ++ y); }
rite show(result: Result[str, str]) { match result { Ok(text) => io::println(text), Err(text) => io::println("err " ++ text), } }
rite named(n: int) -> Name { return Name { first: fmt::format("f{}", n), last: "l" ++ "ast" }; }
rite shape(n: int) -> Shape { if n == 0 { return Shape::Dot; } if n == 1 { return Shape::Line("li" ++ "ne"); } return Shape::Pair("pa" ++ "ir", n); }
rite tell(value: Shape) -> str { return match value { Shape::Dot => "dot", Shape::Line(text) => text, Shape::Pair(text, n) => fmt::format("{}{}", text, n), }; }
rite set(target: &mut str, value: str) { *target = value; *target = *target ++ "&"; }
rite main() {
    vessel mut text = "a" ++ "b";
    for i in 0..4 { text = text ++ "c"; if i == 2 { continue; } text = same(text); text = longer(text); }
    io::println(text);
    text = "literal"; text = same(text); io::println(text); io::println(same(FIXED));
    set(&mut text, "se" ++ "t"); io::println(text); io::println(text == "set&"); io::println("a" ++ "b" < text);
    io::println(last("a" ++ "1", "b", "c", "d", "e", "f", "g", "h", "i" ++ "2", "j" ++ "3"));
    match pick(true, text) { Some(found) => io::println(found), None => io::println("none"), }
    match pick(false, text) { Some(found) => io::println(found), None => io::println("none"), }
    show(both(true, true)); show(both(true, false)); show(both(false, true));
    vessel mut name = named(3); name.first = name.last ++ name.first; io::println(name.first); io::println(name.last);
    for i in 0..3 { io::println(tell(shape(i))); }
    vessel mut list: Vec[str] = Vec::new();
    for i in 0..20 { list.push(fmt::format("{}", i)); }
    list[3] = list[4] ++ list[5]; io::println(list[3]); io::println(list.len());
    match list.pop() { Some(found) => io::println(found), None => {}, }
    match list.get(99) { Some(found) => io::println(*found), None => io::println("outside"), }
    vessel mut names: Vec[Name] = Vec::new(); names.push(named(1)); names.push(named(2)); io::println(names[1].first);
    vessel mut map: Map[str, str] = Map::new();
    for i in 0..30 { map.insert(fmt::format("k{}", i % 10), fmt::format("v{}", i)); }
    match map.get("k" ++ "7") { Some(found) => io::println(*found), None => io::println("none"), }
    io::println(map.len());
    vessel mut seen: Set[str] = Set::new(); io::println(seen.insert("a" ++ "b")); io::println(seen.insert("ab")); io::println(seen.contains("ab"));
    vessel mut queue: Queue[str] = Queue::new(); queue.push("q" ++ "1"); queue.push("q" ++ "2");
    match queue.peek() { Some(found) => io::println(*found), None => {}, }
    match queue.pop() { Some(found) => io::println(found), None => {}, }
    io::println(queue.len());
    for part in "a,b,,c".split(",") { io::println(part.uppercase() ++ "|"); }
    io::println(" x ".trim());
    match "hello".slice(1, 3) { Some(found) => io::println(found), None => {}, }
    match "12".parse() { Some(found) => io::println(found), None => {}, }
}"""

OWNERS = """graft std::fmt;
graft std::collections::Map;
graft std::collections::Vec;
rite give(n: int) -> ~str { vessel made = ~fmt::format("made {}", n); if n > 1 { return made; } return ~"few"; }
rite drop(text: ~str) { io::println("dropped"); }
rite read(text: ~str) -> str { return *text; }
rite number(value: ~int) -> int { return *value + 1; }
rite change(items: ~Vec[str]) -> ~Vec[str] { vessel mut kept = items; kept.push("n" ++ "ew"); (*kept)[0] = "fi" ++ "rst"; return kept; }
rite early(n: int) -> int { vessel held = ~fmt::format("held {}", n); for i in 0..3 { vessel inner = ~"in"; if i == n { return i; } io::println(inner); } io::println(held); return -1; }
rite main() {
    vessel a = give(1); vessel b = give(2); io::println(a); io::println(read(b)); drop(give(3));
    vessel mut c = ~"c"; c = give(4); c = ~(*c ++ "+"); io::println(c); io::println(number(~41));
    vessel mut items: ~Vec[str] = ~Vec::new(); items.push("o" ++ "ld"); items.push("two");
    vessel changed = change(items); for i in 0..changed.len() { io::println((*changed)[i]); }
    vessel mut map: ~Map[str, str] = ~Map::new(); map.insert("k" ++ "1", "v" ++ "1"); io::println(map.len());
    match map.get("k1") { Some(found) => io::println(*found), None => io::println("none"), }
    io::println(early(1)); io::println(early(9));
}"""

# Programs with a part in C, and what they print.
WITH_C = {
    "both-ways": (
        """graft std::fmt;
extern "C" rite adjust(n: int) -> int;
extern "C" rite many(a: int, b: int, c: int, d: int, e: int, f: int, g: int, h: int, i: int, j: int) -> int;
extern "C" rite nothing(n: int);
extern "C" rite double_value(n: int) -> int { vessel text = fmt::format("{}", n); io::println(text ++ "!"); return n * 2; }
extern "C" rite tenth(a: int, b: int, c: int, d: int, e: int, f: int, g: int, h: int, i: int, j: int) -> int { return j * 10 + i + a + b + c + d + e + f + g + h; }
extern "C" rite quiet(n: int) { io::println(n); }
rite main() { io::println(adjust(20)); io::println(many(1, 2, 3, 4, 5, 6, 7, 8, 9, 10)); nothing(5); }""",
        """#include <stdint.h>
typedef int64_t n;
extern n double_value(n), tenth(n, n, n, n, n, n, n, n, n, n);
extern void quiet(n);
n adjust(n value) { return double_value(value + 1); }
n many(n a, n b, n c, n d, n e, n f, n g, n h, n i, n j) { return tenth(a, b, c, d, e, f, g, h, i, j) + j; }
void nothing(n value) { quiet(value + 1); }
""",
        "21!\n42\n155\n6\n",
    ),
}

# What a program calls at its end, to find what is left. One that can leave nothing does not.
LEAK_CHECKS = ["check_owners", "check_live"]
CANNOT_LEAK = {
    "greets": 'rite main() { io::println("Hello, World!"); }',
    "counts": """rite half(n: int, by: int) -> int { return n / by % 7; }
rite main() -> int { io::println(half(90, 2)); io::println(1.5); io::println(true); io::eprintln("x"); assert_eq(half(8, 2), 4); return half(20, 5); }""",
}
CAN_LEAK = {
    "makes-text": 'rite louder(text: str) -> str { return text ++ "!"; }\nrite main() { io::println(louder("a")); }',
    "makes-vector": "graft std::collections::Vec;\nrite main() { vessel mut items = Vec::new(); items.push(1); io::println(items.len()); }",
    "calls-c": 'extern "C" rite other(n: int) -> int;\nrite main() { io::println(other(1)); }',
    "calls-c-before": 'extern "C" rite print_str(n: int);\nrite main() { print_str(1); }',
    "gives-result": "rite main() -> Result[void, str] { io::println(1); return Ok(()); }",
}
# Has C keep an object of the runtime.
LEAKS = (
    'extern "C" rite keep();\nrite main() { keep(); io::println("kept"); }',
    """#include <stdint.h>
extern int64_t necrosis_rt_object_new(int64_t size, int64_t kind);
void keep(void) { necrosis_rt_object_new(16, 1); }
""",
)

REFUSED = {
    "name-in-c": ('extern "C" rite malloc(n: int) -> int { return n; }\nrite main() { io::println(malloc(1)); }', "`malloc` as the name"),
    "name-of-runtime": ('extern "C" rite necrosis_x() { }\nrite main() { necrosis_x(); }', "`necrosis_x` as the name"),
    "no-main": ("rite other() { }", "there is no rite `main`"),
    "lesion": ("rite main() { io::println(missing); }", "with lesions"),
    "type": ('rite main() { vessel n: int = "a"; }', "with lesions"),
}


# Rites that take texts through every kind of value, for random programs.
HELPERS = """graft std::fmt;
graft std::collections::Map;
graft std::collections::Queue;
graft std::collections::Vec;
tissue Pair { left: str, right: str, }
tissue Spot { x: int, y: float, }
rite pick(flag: bool, text: str) -> Option[str] { if flag { return Some(text); } return None; }
rite check(flag: bool, text: str) -> Result[str, str] { if flag { return Ok(text); } return Err("no " ++ text); }
rite tried(a: bool, b: bool, text: str) -> Result[str, str] { vessel first = check(a, text)?; vessel second = check(b, first ++ "1")?; return Ok(second ++ first); }
rite left(pair: Pair) -> str { return pair.left; }
rite change(value: &mut int, by: int) { *value = (*value + by) % 1009; }
rite told(value: &mut int, limit: int) -> bool { *value = (*value + 1) % 1009; return *value < limit; }
rite near(a: int, b: int) -> int { if a < b { return b - a; } return a - b; }
rite short(text: str) -> str { return match text.slice(0, 5) { Some(start) => start, None => text, }; }
rite listed(a: str, b: str, n: int) -> str {
    vessel mut items: Vec[str] = Vec::new(); items.push(a); items.push(b); items.push(a ++ b); items[0] = items[1];
    if n > 0 { match items.pop() { Some(text) => { return text; }, None => {}, } }
    return items[0] ++ items[2];
}
rite mapped(a: str, b: str) -> str {
    vessel mut map: Map[str, str] = Map::new(); map.insert(a, b); map.insert(b, a);
    return match map.get(a) { Some(text) => *text, None => "none", };
}
rite owned(text: ~str, flag: bool) -> ~str { if flag { return ~(*text ++ "~"); } return text; }
rite held(text: str, flag: bool) -> str { vessel kept = owned(~text, flag); return *kept; }
"""


# What the random programs with a state of collections begin with.
STATE = """graft std::collections::Map;
graft std::collections::Queue;
graft std::collections::Set;
graft std::collections::Vec;
graft std::io;
tissue Note { title: str, lines: Vec[int], }
tissue State { all: Vec[Note], grid: Vec[Vec[int]], marks: Map[str, Vec[int]], waiting: Queue[Vec[int]], seen: Set[int], count: int, }
rite empty() -> State {
    return State { all: Vec::new(), grid: Vec::new(), marks: Map::new(), waiting: Queue::new(), seen: Set::new(), count: 0, };
}
rite list(first: int, count: int) -> Vec[int] {
    vessel mut made: Vec[int] = Vec::new();
    for i in 0..count { made.push(first + i); }
    return made;
}
rite sum(rows: &Vec[Vec[int]]) -> int {
    vessel mut found = 0;
    for row in rows { for i in 0..row.len() { found = found + row[i]; } }
    return found;
}
rite show(s: &State) {
    for note in &s.all {
        io::println(note.title);
        for i in 0..note.lines.len() { io::println(note.lines[i]); }
    }
    for row in &s.grid {
        io::println(row.len());
        for i in 0..row.len() { io::println(row[i]); }
    }
    vessel keys = ["a", "b", "c"];
    for key in keys {
        match s.marks.get(key) {
            Some(row) => {
                vessel mut found = 0;
                for i in 0..row.len() { found = found + row[i]; }
                io::println(found);
            },
            None => io::println("none"),
        }
    }
    io::println(s.waiting.len());
    io::println(s.seen.len());
    io::println(s.count);
}"""


class Writer:
    """Random programs with every scalar operation, and texts made at run time."""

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
            operators = ["+", "-", "*", "+", "-", "*", "/", "%"]
            if ty == "int":
                operators += ["&", "|", "^", "<<", ">>"]
            operator = self.random.choice(operators)
            # Most divisors are not zero, so that programs go on.
            right = "3" if ty == "int" and operator in "/%" and self.random.random() < 0.8 else value(ty)
            return f"({value(ty)} {operator} {right})"
        if ty == "str" and self.random.random() < 0.75:
            return self.random.choice([
                lambda: f"({value('str')} ++ {value('str')})",
                lambda: f"fmt::format(\"{{}}:{{}}\", {value('int')}, {value('str')})",
                lambda: f"{value('str')}.uppercase()",
                lambda: f"(match pick({value('bool')}, {value('str')}) {{ Some(t) => t, None => {value('str')}, }})",
                lambda: f"(match tried({value('bool')}, {value('bool')}, {value('str')}) {{ Ok(t) => t, Err(t) => t ++ \"?\", }})",
                lambda: f"left(Pair {{ left: {value('str')}, right: {value('str')} }})",
                lambda: f"listed({value('str')}, {value('str')}, {value('int')})",
                lambda: f"mapped({value('str')}, {value('str')})",
                lambda: f"held({value('str')}, {value('bool')})",
            ])()
        return f"(if {value('bool')} {{ {value(ty)} }} else {{ {value(ty)} }})"

    def condition(self, numbers, depth):
        """A test with several parts, some of which change a number when it is their turn."""
        choose = self.random.choice
        shape = self.random.random()
        if depth and shape < 0.7:
            return f"({self.condition(numbers, depth - 1)} {choose(['&&', '||'])} {self.condition(numbers, depth - 1)})"
        if depth and shape < 0.85:
            return f"!{self.condition(numbers, depth - 1)}" if self.random.random() < 0.5 else f"!({self.condition(numbers, 0)})"
        if depth and shape < 0.9:
            return f"told(&mut {choose(numbers)}, {self.random.randrange(-5, 300)})"
        return f"({choose(numbers)} {choose(['==', '!=', '<', '<=', '>', '>='])} {choose([choose(numbers), str(self.random.randrange(-5, 300))])})"

    def statements(self, numbers, texts, depth):
        """Changes of many values that are in use at once, in loops and branches."""
        choose = self.random.choice
        lines = []
        for _ in range(self.random.randrange(2, 7)):
            shape = self.random.random()
            condition = self.condition(numbers, choose([0, 0, 1, 2, 3]))
            number, text = choose(numbers), choose(texts)
            if depth and shape < 0.15:
                index = f"i{depth}"
                lines += [f"for {index} in 0..{self.random.randrange(5)} {{", f"{number} = {number} + {index};"]
                lines += self.statements(numbers, texts, depth - 1)
                if self.random.random() < 0.4:
                    lines.append(f"if {condition} {{ {choose(['continue', 'break'])}; }}")
                lines += [f"{choose(texts)} = {choose(texts)};", "}"]
            elif depth and shape < 0.2:
                # The result is needed after the test as well.
                lines += [f"if true {{ vessel mut truth = {condition};", f"if truth {{ truth = {self.condition(numbers, 1)}; {number} = {number} + 1; }}"]
                lines += self.statements(numbers, texts, depth - 1)
                lines += [f"if truth || {self.condition(numbers, 1)} {{ {number} = {number} + 2; }}", f"if !truth {{ {number} = {number} - 5; }}", "}"]
            elif depth and shape < 0.35:
                lines += [f"if {condition} {{", *self.statements(numbers, texts, depth - 1)]
                if self.random.random() < 0.5:
                    lines += ["} else {", *self.statements(numbers, texts, depth - 1)]
                lines.append("}")
            elif shape < 0.4:
                lines += self.counted(choose(["items", "parts"]), number, condition) if self.random.random() < 0.5 else self.gathered(number, condition)
            elif shape < 0.53:
                lines.append(choose([
                    f"items.push({number});",
                    f"match items.pop() {{ Some(value) => {{ {number} = value; }}, None => {{ {number} = 3; }}, }}",
                    f"spot = Spot {{ x: {number}, y: 0.5 }};",
                    "other = spot; spot = Spot { x: other.x + 1, y: other.y };",
                    choose([f"maybe = Some({number});", "maybe = None;"]),
                    f"match maybe {{ Some(value) => {{ {number} = value; }}, None => {{ {number} = 7; }}, }}",
                    f"waiting.push({number});",
                    f"match waiting.pop() {{ Some(value) => {{ {number} = value; }}, None => {{ {number} = 4; }}, }}",
                    f"{number} = waiting.len();",
                    f"if true {{ vessel kept = items; items = Vec::new(); items.push({number}); {number} = (kept.len() * 7 + (if kept.len() > 0 {{ kept[kept.len() - 1] }} else {{ 0 }})) % 1009; }}",
                ]))
            elif shape < 0.65:
                operator = choose(["+", "-", "*", "/", "%"])
                right = str(choose([1, 2, 3, 7, -1, 4096])) if operator in "/%" else choose(numbers)
                lines.append(f"{number} = ({choose(numbers)} {operator} {right}) % 1009;")
            elif shape < 0.7:
                other = choose(numbers)
                lines.append(f"if true {{ vessel kept = {number}; {number} = {other}; {other} = kept; }}")
            elif shape < 0.75:
                # A value cannot be read while the same call borrows it.
                other = choose([other for other in numbers if other != number])
                lines.append(f"change(&mut {number}, {other});")
            elif shape < 0.8:
                lines.append(f"{number} = {choose(texts)}.len() + near({choose(numbers)}, {choose(numbers)});")
            elif shape < 0.87:
                lines.append(f"{text} = {choose(texts + ['given'])};")
            elif shape < 0.9:
                other = choose(texts)
                lines.append(f"if true {{ vessel kept = {text}; {text} = {other}; {other} = kept; }}")
            elif shape < 0.96:
                lines.append(f"{text} = short({choose(texts)} ++ {choose(texts + ['given'])});")
            else:
                lines.append(f"io::println({choose([number, text])});")
        return lines

    def base(self, number, value):
        """A number that is known before a loop. One with a sign of its own is not."""
        text = str(value) if value >= 0 else f"0 - {-value}"
        return f"{number} - {number} + ({text})" if self.random.random() < 0.5 else text

    def counted(self, vector, number, condition):
        """A loop whose indexes all fit a vector of at least 12 items."""
        if vector == "parts" and self.random.random() < 0.5:
            return self.overlapping(number)
        turns = self.random.randrange(8, 13)
        start = self.random.randrange(-5, 20)

        def index():
            lowest = self.random.randrange(13 - turns)
            up = self.random.random() < 0.6
            base = self.base(number, lowest - start if up else lowest + turns - 1 + start)
            return f"{base} + at" if up else f"{base} - at"

        item, changed = ("1", "% 1009") if vector == "items" else ("0.5", "* 0.5 + 1.25")
        return [
            f"while {vector}.len() < 12 {{ {vector}.push({item}); }}",
            f"for at in {start}..{start + turns} {{",
            f"{vector}[{index()}] = ({vector}[{index()}] - {vector}[{index()}]) {changed};",
            *([f"if {condition} {{ {vector}[{index()}] = {item}; }}"] if self.random.random() < 0.5 else []),
            "}",
        ]

    def overlapping(self, number):
        """A loop that can calculate two floats at a time, often with accesses one item apart."""
        turns = self.random.randrange(16, 41)
        start = self.random.randrange(-5, 20)

        def item():
            return f"parts[{self.base(number, self.random.choice([0, 1, 2, 3, 9, 10, 11, 12]) - start)} + at]"

        return [
            # Items that differ show when a turn has the wrong one.
            "while parts.len() < 56 { vessel next = parts[parts.len() - 1] * -0.75 + 1.0; parts.push(next); }",
            f"for at in {start}..{start + turns} {{",
            *(f"{item()} = ({item()} - {item()}) * 0.5 + 1.25;" for _ in range(self.random.choice([1, 1, 2]))),
            "}",
        ]

    def near(self, number, condition):
        """Several indexes around one value. They fit, or each has a test of its own."""
        constants = [self.random.randrange(-3, 4) for _ in range(self.random.randrange(2, 6))]
        does_fit = self.random.random() < 0.6
        size, least = (6, 3) if does_fit else (22, -4)
        made = f"(at * 5 + {number} % {size} + {size}) % {size} + {least}"
        if self.random.random() < 0.5:
            lines = [f"vessel near = {made};"]
        else:
            lines = [f"waiting.push({made});", "match waiting.pop() { Some(value) => {",
                     f"vessel near = (value % {size} + {size}) % {size} + {least};"]
        for constant in constants:
            index = f"near + {constant}" if constant >= 0 else f"near - {-constant}"
            use = self.random.choice([
                f"{number} = ({number} * 3 + items[{index}]) % 1009;",
                f"items[{index}] = {number};",
                f"if items[{index}] % 2 == 0 {{ items[{index}] = {number} + 1; waiting.push({index}); }}",
                f"{number} = {number} + items[{index}]; items.push({number} % 100);",
                f"if {condition} {{ {number} = items[{index}]; }}",
            ])
            lines.append(use if does_fit else f"if {index} >= 0 && {index} < items.len() {{ {use} }}")
        if lines[0].startswith("waiting"):
            lines.append("}, None => {}, }")
        return "if true { " + " ".join(lines) + " }"

    def gathered(self, number, condition):
        """A loop that changes a vector and a queue, with an index that fits the vector."""
        choose = self.random.choice
        steps = [
            f"items.push({number} + at);",
            f"if {condition} {{ items.push(at); items.push({number}); }}",
            "waiting.push(at * 3);",
            f"if at % {self.random.randrange(1, 4)} == 0 {{ waiting.push({number}); waiting.push(items[at]); }}",
            f"match waiting.pop() {{ Some(value) => {{ {number} = ({number} + value) % 1009; waiting.push(at); }}, None => {{ {number} = 5; }}, }}",
            f"match waiting.pop() {{ Some(value) => {{ {number} = value; }}, None => {{ waiting.push({number}); }}, }}",
            f"{number} = ({number} * 3 + items[at] + items[items.len() - 1 - at]) % 1009;",
            f"items[at] = {number}; {number} = {number} + items[items.len() - 1];",
            f"{number} = (items[at] + items.len() * 5 + waiting.len()) % 1009;",
            f"if {condition} {{ {choose(['break;', f'items[at] = {number};'])} }}",
            *(self.near(number, condition) for _ in range(4)),
        ]
        turns = self.random.randrange(13)
        return [
            "while items.len() < 12 { items.push(items.len()); }",
            f"if true {{ vessel mut at = 0; while at < {turns} {{",
            *(choose(steps) for _ in range(self.random.randrange(2, 6))),
            "at = at + 1;",
            "} }",
        ]

    def busy(self, name):
        numbers = [f"x{index}" for index in range(self.random.choice([3, 8, 14, 22, 35]))]
        texts = [f"s{index}" for index in range(self.random.choice([1, 3, 6]))]
        lines = [f"rite {name}(first: int, given: str, last: int) -> str {{"]
        lines += [f"vessel mut {number} = {self.random.choice(['first', 'last', str(index)])};" for index, number in enumerate(numbers)]
        lines += [f"vessel mut {text} = {self.random.choice(['given', chr(34) * 2, 'short(given)'])};" for text in texts]
        lines += ["vessel mut spot = Spot { x: 1, y: -0.0 };", "vessel mut other = Spot { x: 2, y: 1.5 };", "vessel mut maybe: Option[int] = None;", "vessel mut items = Vec::new();", "items.push(5);", "vessel mut parts = Vec::new();", "parts.push(0.25);", "vessel mut waiting = Queue::new();", "waiting.push(6);"]
        lines += self.statements(numbers, texts, 3) + self.statements(numbers, texts, 2)
        lines += ["io::println(spot.x); io::println(spot.y); io::println(other.x); io::println(other.y);"]
        lines += ['match maybe { Some(value) => io::println(value), None => io::println("none"), }']
        lines += [f"io::println({value});" for value in numbers + texts]
        lines += ["for at in 0..items.len() { io::println(items[at]); }"]
        lines += ['while waiting.len() > 0 { match waiting.pop() { Some(value) => io::println(value), None => io::println("none"), } }']
        lines += ["vessel mut total = 0.0; for at in 0..parts.len() { total = total + parts[at]; } io::println(total);"]
        return "\n".join([*lines, f"return {self.random.choice([*texts, 'given'])};", "}"])

    def program(self):
        lines = [HELPERS, self.busy("busy0"), self.busy("busy1")]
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
        # An answer that does not fit ends the program, so the ones that cannot are first.
        for name in ("busy0", "busy1"):
            lines.append(f'    io::println({name}(5, "gi" ++ "ven", -300)); io::println({name}(0, "", 77));')
        for name, parameters, _ in self.rites:
            for _ in range(3):
                lines.append(f"    io::println({name}({', '.join(self.literal(kind) for kind in parameters)}));")
        lines.append("}")
        return "\n".join(lines)

    def known(self, ty, names, depth):
        """An expression with conversions, and its value. No whole number in it overflows."""
        choose = self.random.choice
        if depth == 0 or self.random.random() < 0.1:
            return choose([(name, value) for name, kind, value in names if kind == ty])
        if self.random.random() < 0.4:
            other = "float" if ty == "int" else "int"
            text, value = self.known(other, names, depth - 1)
            return (f"{text}.to_int()", to_int(value)) if ty == "int" else (f"{text}.to_float()", float(value))
        (left, a), (right, b) = self.known(ty, names, depth - 1), self.known(ty, names, depth - 1)
        results = {"+": a + b, "-": a - b, "*": a * b}
        if ty == "int":
            results = {sign: value for sign, value in results.items() if -2**63 <= value < 2**63}
            results |= {"&": a & b, "|": a | b, "^": a ^ b}
        elif b:
            results["/"] = a / b
        operator = choose(list(results))
        return f"({left} {operator} {right})", results[operator]

    def conversions(self):
        """A program that converts numbers, and what Python says that it prints."""
        rites, calls, printed = [], [], []
        for index in range(6):
            names = []
            for place in range(self.random.randrange(2, 12)):
                kind = "int" if place == 0 else "float" if place == 1 else self.random.choice(["int", "float"])
                names.append((f"a{place}", kind, self.number(kind)))
            head = ", ".join(f"{name}: {kind}" for name, kind, _ in names)
            calls.append(f"    r{index}({', '.join(spelled(value) for _, _, value in names)});")
            rites.append(f"rite r{index}({head}) {{")
            # All are printed at the end, so that they are in use at the same time.
            for place in range(self.random.randrange(4, 24)):
                kind = self.random.choice(["int", "float"])
                text, value = self.known(kind, names, 3)
                rites.append(f"    vessel v{place} = {text};")
                names.append((f"v{place}", kind, value))
            rites += [f"    io::println({name});" for name, _, _ in names]
            rites.append("}")
            printed += [f"{value:.17g}" if kind == "float" else str(value) for _, kind, value in names]
        return "\n".join([*rites, "rite main() {", *calls, "}"]), "".join(f"{line}\n" for line in printed)

    def collections(self):
        """A program whose state is one record of collections, and what Python says that it prints."""
        state = {"all": [], "grid": [], "marks": {}, "waiting": [], "seen": set(), "count": 0}
        rites, calls, printed = [], [], []
        # The rites change what the reference refers to, and `main` a record of its own.
        for index in range(5):
            rites.append(f"rite r{index}(s: &mut State) {{")
            for _ in range(self.random.randrange(4, 14)):
                rites.append(f"    {self.change(state, printed)}")
            rites.append("}")
            calls.append(f"    r{index}(&mut s);")
            for _ in range(self.random.randrange(4)):
                calls.append(f"    {self.change(state, printed)}")
        calls.append("    show(&s);")
        for note in state["all"]:
            printed += [note[0], *note[1]]
        for row in state["grid"]:
            printed += [len(row), *row]
        for key in "abc":
            printed.append(sum(state["marks"][key]) if key in state["marks"] else "none")
        printed += [len(state["waiting"]), len(state["seen"]), state["count"]]
        return "\n".join([STATE, *rites, "rite main() {", "    vessel mut s = empty();", *calls, "}"]), "".join(f"{line}\n" for line in printed)

    def change(self, state, printed):
        """A statement that changes the state or prints a part of it. It is done to the one in Python too."""
        choose, some = self.random.choice, lambda: self.random.randrange(-9, 100)
        first, count, key, value = some(), self.random.randrange(5), choose("abc"), some()
        made, text = list(range(first, first + count)), f"list(({first}), {count})"
        grid, notes = state["grid"], state["all"]
        kinds = ["row", "row", "note", "note", "mark", "mark", "wait", "see", "count", "pop", "pop", "next", "get", "sum", "clear"]
        kinds += ["put", "add", "replace", "last"] * 2 if grid else []
        kinds += ["line", "line", "title"] if notes else []
        kind = choose(kinds)
        at = self.random.randrange(len(grid)) if grid else 0
        note = self.random.randrange(len(notes)) if notes else 0
        if kind == "row":
            grid.append(made)
            return f"s.grid.push({text});"
        if kind == "note":
            notes.append([key, made])
            return f's.all.push(Note {{ title: "{key}", lines: {text}, }});'
        if kind == "mark":
            state["marks"][key] = made
            return f's.marks.insert("{key}", {text});'
        if kind == "wait":
            state["waiting"].append(made)
            return f"s.waiting.push({text});"
        if kind == "see":
            state["seen"].add(value)
            return f"s.seen.insert({value});"
        if kind == "count":
            state["count"] += value
            return f"s.count = s.count + ({value});"
        if kind == "clear":
            state["grid"] = [made]
            return f"s.grid = Vec::new(); s.grid.push({text});"
        if kind == "add":
            grid[at].append(value)
            return f"s.grid[{at}].push({value});"
        if kind == "put" and grid[at]:
            place = self.random.randrange(len(grid[at]))
            grid[at][place] = value
            return f"s.grid[{at}][{place}] = {value};"
        if kind == "replace":
            grid[at] = made
            return f"s.grid[{at}] = {text};"
        if kind == "last":
            printed.append(len(grid[-1]))
            return "io::println(s.grid[s.grid.len() - 1].len());"
        if kind == "line":
            notes[note][1].append(value)
            return f"s.all[{note}].lines.push({value});"
        if kind == "title":
            printed.append(notes[note][0])
            return f"io::println(s.all[{note}].title);"
        if kind == "pop":
            # The list goes from one collection into another.
            if not grid:
                printed.append("none")
            else:
                state["marks"][key] = grid.pop()
            return f'match s.grid.pop() {{ Some(row) => s.marks.insert("{key}", row), None => io::println("none"), }}'
        if kind == "next":
            if not state["waiting"]:
                printed.append("none")
            else:
                grid.append(state["waiting"].pop(0))
            return 'match s.waiting.pop() { Some(row) => s.grid.push(row), None => io::println("none"), }'
        if kind == "get":
            printed.append(len(state["marks"][key]) if key in state["marks"] else "none")
            return f'match s.marks.get("{key}") {{ Some(row) => io::println(row.len()), None => io::println("none"), }}'
        printed.append(sum(map(sum, grid)))
        return "io::println(sum(&s.grid));"

    def number(self, kind):
        """A number of any size, often one near the limits of what converts without a change."""
        edge = self.random.choice([0, 2**31, 2**52, 2**53, 2**54, 2**62, 2**63, 2**self.random.randrange(64)])
        whole = self.random.choice([1, -1]) * (edge + self.random.randrange(-3, 4))
        if kind == "int":
            return min(max(whole, -2**63), 2**63 - 1)
        return self.random.choice([float(whole), whole / 2, math.nextafter(float(whole), 0), self.random.uniform(-9, 9), -0.0, 1e300])


def to_int(value):
    """What the method `to_int` gives: cut towards zero, and the nearest one if it does not fit."""
    if math.isnan(value):
        return 0
    return 2**63 - 1 if value >= 2**63 else -2**63 if value < -2**63 else int(value)


def spelled(value):
    """A number as Necrosis writes it, which has no exponents."""
    if isinstance(value, int):
        return f"({value})"
    text = format(decimal.Decimal(value), "f")
    return f"({text if '.' in text else text + '.0'})"


class Builds:
    def __init__(self, directory, rust, compiler, sanitize, target, linker):
        self.directory = directory
        self.linker = linker
        # The linker of each program since the last count. Several threads add to it.
        self.linked_by = []
        self.rust = rust.resolve()
        self.compiler = compiler.resolve()
        self.target = target
        self.moves = target == LINUX and platform.system() == "Darwin"
        self.sanitize = sanitize
        # Without the second flag, small blocks stay in the runtime and nothing sees their release.
        self.flags = (["-fsanitize=address", "-DNECROSIS_DEBUG_ALLOC"] if sanitize else []) + (["-arch", "x86_64"] if self.moves else [])
        self.files = directory / "files"
        self.files.mkdir()
        for name, data in FILES.items():
            (self.files / name).write_bytes(data)
        system = RUNTIME_TOMES / f"{SYSTEM_TOMES[target]}.nc"
        self.runtime_tomes = [tome for tome in sorted(RUNTIME_TOMES.glob("*.nc")) if tome.stem not in SYSTEM_TOMES.values()]
        self.runtime_tomes += save(directory / "system", {"system": system.read_text()})
        self.runtime = self.built_runtime()

    def built_runtime(self):
        """What to link into each program."""
        found = self.directory / "runtime.o"
        refused = self.object(self.runtime_tomes, found, ["--runtime"])
        if refused is not None:
            sys.exit(f"the runtime has no object: {refused}")
        return [self.movable(found), *([DEBUG_MEMORY] if self.sanitize else [])]

    def runtime_checks(self):
        """What is wrong with the code of the runtime itself."""
        # Only rites for C have their names in an object, so the ones of the test get them.
        texts = {tome.stem: tome.read_text() for tome in self.runtime_tomes}
        for tome, pins in CALLS_NONE_RUNTIME.items():
            for name in {name for rite, names in pins for name in [rite, *names]}:
                texts[tome] = texts[tome].replace(f"\nrite {name}(", f'\nextern "C" rite {name}(')
        for name in WRITES_FLOATS:
            texts["floats"] = texts["floats"].replace(f"\nrite {name}(", f'\nextern "C" rite {name}(')
        tomes = save(self.directory / "tested", texts | {"written_twice": WRITTEN_TWICE[0]})
        found = self.directory / "tested.o"
        refused = self.object(tomes, found, ["--runtime"])
        if refused is not None:
            return [f"the runtime with rites for a test is refused: {refused.strip()}"]
        problems = []
        places = [re.findall(r"^expose fossil STREAM: int = (\d+);$", tome.read_text(), re.M) for tome in STREAM_TOMES]
        if places[0] != places[1] or len(places[0]) != 1:
            problems.append(f"STREAM is {places[0]} in the compiler and {places[1]} in the runtime")
        if self.target == MAC:
            calls = self.calls_by_name(found)
            for rite, names in (pin for pins in CALLS_NONE_RUNTIME.values() for pin in pins):
                problems += [f"runtime: {rite} still calls {name}" for name in names if f"_{name}" in calls[f"_{rite}"]]
            frames = self.frames(self.directory / "runtime.o")
            problems += [f"runtime: {rite} has a frame" for rite in WITHOUT_FRAME if frames[f"_{rite}"]]
        others = [DEBUG_MEMORY] if self.sanitize else []
        for name, text, expected in (("written-twice", *WRITTEN_TWICE[1:]), ("floats-both-ways", FLOATS_BOTH_WAYS, "0 different, nearly all decided\n")):
            source, program = self.directory / f"{name}.c", self.directory / name
            source.write_text(text)
            subprocess.run(["cc", *self.flags, source, self.movable(found), *others, "-o", program], check=True)
            printed = subprocess.run([program], capture_output=True, text=True, timeout=60).stdout
            if printed != expected:
                problems.append(f"{name}: printed {printed!r}, not {expected!r}")
        return problems

    def runtime_in_c(self):
        """The text of the runtime that the other backends have."""
        writer = self.directory / "writer.c"
        writer.write_text(RUNTIME_WRITER % RUNTIME)
        subprocess.run(["cc", writer, "-o", writer.with_suffix("")], check=True)
        return subprocess.run([writer.with_suffix("")], check=True, stdout=subprocess.PIPE, text=True).stdout

    def object(self, sources, output, mode, compiler=None, limit=None):
        """Why there is no object file, or None. The limit is in seconds."""
        folder = self.directory / f"{output.stem}-tomes"
        folder.mkdir()
        tomes = [("tome", source.stem if len(sources) > 1 else "main", source) for source in sources]
        manifest = compiler_projects.manifest(folder, {"program": [*tomes, *compiler_projects.standard_library()]})
        try:
            built = subprocess.run([compiler or self.compiler, "native", manifest, output, "--target", self.target, *mode], capture_output=True, text=True, timeout=limit)
        except subprocess.TimeoutExpired:
            return f"the compiler takes more than {limit} seconds"
        if built.returncode:
            return (built.stdout + built.stderr) or f"the compiler ended with {built.returncode}"
        return None

    def movable(self, found):
        """An object file as something that the C compiler here can link."""
        if not self.moves:
            return found
        moved = found.with_suffix(".s")
        moved.write_text(elf_for_rosetta.assembly(found.read_bytes()))
        return moved

    def native(self, sources, output, mode, compiler=None, c_sources=()):
        """Why there is no program, or None. Its object file is next to it.

        The C compiler links if there are C sources, or if it was chosen."""
        found = output.with_suffix(".o")
        refused = self.object(sources, found, mode, compiler)
        if refused is not None:
            return refused
        if self.linker == "own" and not c_sources:
            refused = self.link(output, [found, *self.runtime], compiler)
            if refused is not None:
                return refused
            self.linked_by.append("our linker")
        else:
            # As the driver does it.
            dropping = ["-Wl,-dead_strip"] if self.target == MAC else []
            libraries = ["-lm"] if c_sources else []
            subprocess.run(["cc", *self.flags, *dropping, self.movable(found), *c_sources, *self.runtime, *libraries, "-o", output], check=True)
            self.linked_by.append("cc")
        return None

    def link(self, program, objects, compiler=None):
        """Why our linker makes no program of these objects, or None."""
        # Always a new file: macOS ends a program whose file was written again after a start.
        program.unlink(missing_ok=True)
        linked = subprocess.run([compiler or self.compiler, "link", program, *objects], capture_output=True, text=True, timeout=600)
        if linked.returncode:
            return f"our linker ended with {linked.returncode}: {linked.stderr or linked.stdout}"
        program.chmod(0o755)
        return None

    def count_linked(self):
        """How many programs each linker has made since the last call, as text."""
        counts = Counter(self.linked_by)
        self.linked_by.clear()
        return ", ".join(f"{counts[linker]} linked by {linker}" for linker in ("our linker", "cc"))

    def leak_checks(self):
        """What is wrong with the calls that look for leaks at the end of a program."""
        problems = []
        cases = [(path, is_called) for title, programs, is_called in (("cannot-leak", CANNOT_LEAK, False), ("can-leak", CAN_LEAK, True))
                 for path in save(self.directory / title, programs)]
        for path, is_called in cases:
            for mode in MODES:
                found = path.with_suffix(".release.o" if mode else ".debug.o")
                refused = self.object([path], found, mode)
                if refused is not None:
                    problems.append(f"{path.stem} is refused: {refused.strip()}")
                    continue
                code = found.read_bytes()
                for called in LEAK_CHECKS:
                    if (f"necrosis_rt_{called}\0".encode() in code) != is_called:
                        problems.append(f"{path.stem}{found.suffixes[0]}: it {'does not call' if is_called else 'still calls'} {called}")
        [path] = save(self.directory / "leaks", {"leaks": LEAKS[0]})
        path.with_suffix(".c").write_text(LEAKS[1])
        program = self.directory / "leaks-program"
        refused = self.native([path], program, [], c_sources=[path.with_suffix(".c")])
        if refused is not None:
            return [*problems, f"leaks is refused: {refused.strip()}"]
        for environment, code, reason in (({}, 0, ""), ({"NECROSIS_DEBUG_LEAKS": "1"}, 1, "native values survived")):
            clean = {name: value for name, value in os.environ.items() if name != "NECROSIS_DEBUG_LEAKS"}
            done = subprocess.run([program], capture_output=True, text=True, timeout=60, env={**clean, **environment})
            if (done.returncode != 0) != (code != 0) or reason not in done.stderr or done.stdout != "kept\n":
                problems.append(f"leaks ({environment}): ended with {done.returncode}, {done.stdout!r} and {done.stderr!r}")
        return problems

    def rebuild(self, name, folder, c_sources=()):
        """What goes wrong when the compiler from this backend builds a project of ours."""
        sources = sorted((ROOT / folder).glob("*.nc"))
        found = []
        for mode in MODES:
            label = "release" if mode else "debug"
            first, second = (self.directory / f"{name}-{label}-{turn}" for turn in (1, 2))
            refused = self.native(sources, first, mode, c_sources=c_sources)
            if refused is None:
                refused = self.native(sources, second, mode, self.directory / f"compiler-{label}-1", c_sources)
            if refused is not None:
                found.append(f"{name} ({label}) is refused: {refused.strip()}")
            elif first.with_suffix(".o").read_bytes() != second.with_suffix(".o").read_bytes():
                found.append(f"{name} ({label}) is not the same from the compiler that the backend makes")
            elif self.linker == "own" and not c_sources and first.read_bytes() != second.read_bytes():
                found.append(f"{name} ({label}) is not the same program from the linker that the backend makes")
        return found

    def memory(self):
        """Whether the memory of the runtime does what it must. Prints what it finds, and its speed."""
        operations = self.directory / "memory-operations.o"
        tomes = [MEMORY_RITES.with_suffix(".nc"), *(RUNTIME_TOMES / f"{name}.nc" for name in ("memory", "scalars"))]
        refused = self.object(tomes, operations, ["--runtime"])
        if refused is not None:
            print(f"the operations on memory are refused: {refused.strip()}")
            return False
        moved = self.movable(operations)
        # The leaks are counted by the runtime itself, and a block that is too large must give null.
        environment = {**os.environ, "ASAN_OPTIONS": "detect_leaks=0:allocator_may_return_null=1"}
        in_c = self.runtime_in_c()
        # The checks take only one rite of the runtime in C, so all others have names of their own.
        texts = self.directory / "texts.c"
        texts.write_text(re.sub(r"\bnecrosis_rt_", "c_necrosis_rt_", in_c) + TEXT_ACCESS)
        # This one has the runtime in C and no tome of the runtime.
        whole = self.directory / "runtime-in-c.c"
        whole.write_text(in_c + TEXT_ACCESS + C_MEMORY_ACCESS + WHOLE_C_ACCESS)
        matched = True
        for part, runtime in (("check", [texts, *self.runtime]), ("collections", [whole])):
            program = self.directory / f"memory-rites-{part}"
            subprocess.run(["cc", "-std=gnu11", "-O2", *self.flags, MEMORY_RITES, moved, *runtime, "-lm", "-o", program], check=True)
            ended = subprocess.run([program, part], env=environment, timeout=600).returncode
            if ended:
                matched = False
                print(f"the checks of memory ({part}) ended with {ended}", flush=True)
            elif part == "check" and not self.sanitize:
                subprocess.run([program, "speed"], check=True)
        for name, expected in HOLDS_COLLECTIONS.items():
            for difference in self.prints(FIXTURES / f"{name}.nc", expected, SMALL_STACK):
                matched = False
                print(difference)
        print(f"memory: {len(HOLDS_COLLECTIONS)} programs that hold collections, checked for leaks")
        return matched

    def before_return(self, found, rite):
        """How many instructions the rite with this number has up to its first return."""
        code = subprocess.run(["objdump", "-d", found], check=True, capture_output=True, text=True).stdout
        lines = code.split(f"<_necrosis_rite_{rite}>:\n")[1].splitlines()
        return next(place for place, line in enumerate(lines, 1) if line.endswith("\tret"))

    def always_calls(self, found, name):
        """Whether a call of this rite of the runtime has no jump around it right before, or
        there is none."""
        code = subprocess.run(["objdump", "-dr", found], check=True, capture_output=True, text=True).stdout
        texts = [line.split("\t", 1)[-1] for line in code.splitlines() if "\t" in line]
        # The relocation of a call comes after it.
        calls = [place - 1 for place, text in enumerate(texts) if text.endswith(f"_necrosis_rt_{name}")]
        return not calls or any(not any(text.startswith(("b.ne", "b\t")) for text in texts[call - 3 : call]) for call in calls)

    def code_of(self, found, rite):
        """The instructions of the rite with this number."""
        code = subprocess.run(["objdump", "-d", found], check=True, capture_output=True, text=True).stdout
        return code.split(f"<_necrosis_rite_{rite}>:\n")[1].split(">:\n")[0]

    def called(self, found, rite):
        """What the rite with this number calls. A rite of the runtime is without its prefix."""
        code = subprocess.run(["objdump", "-dr", found], check=True, capture_output=True, text=True).stdout
        code = code.split(f"<_necrosis_rite_{rite}>:\n")[1].split(">:\n")[0]
        inside = re.findall(r"\tbl\t0x[0-9a-f]+ <(_necrosis_rite_\d+)>", code)
        return inside + [name.removeprefix("_necrosis_rt_") for name in re.findall(r"ARM64_RELOC_BRANCH26\t(\w+)", code)]

    def calls_by_name(self, found):
        """The symbols that each symbol calls or goes on to. A rite for C can have two symbols at
        one address, and `objdump` shows only one of them, so both stand for the rite here."""
        symbols = subprocess.run(["nm", found], check=True, capture_output=True, text=True).stdout
        names = {}
        for address, name in re.findall(r"^(\w+) [Tt] (\w+)$", symbols, re.M):
            names.setdefault(int(address, 16), []).append(name)
        same = {name: together for together in names.values() for name in together}
        code = subprocess.run(["objdump", "-dr", found], check=True, capture_output=True, text=True).stdout
        calls = {}
        for rite, text in re.findall(r"^\w+ <(\w+)>:\n(.*?)(?=^\w+ <|\Z)", code, re.M | re.S):
            to = re.findall(r"\tbl?\t0x[0-9a-f]+ <(\w+)>$", text, re.M) + re.findall(r"ARM64_RELOC_BRANCH26\t(\w+)", text)
            for name in same[rite]:
                calls[name] = {other for symbol in to for other in same.get(symbol, [symbol])}
        return calls

    def slow_entries(self, found):
        """The rites whose code for C calls something or uses the stack before it goes on to the
        rite, although the streams are shared already."""
        code = subprocess.run(["objdump", "-d", found], check=True, capture_output=True, text=True).stdout
        slow = []
        for name, text in re.findall(r"^\S+ <_(?!necrosis_|main>)(\w+)>:\n(.*?)(?=^\S+ <|\Z)", code, re.M | re.S):
            before, jump, _ = text.partition("\tb\t")
            if not jump or re.search(r"\tbl\t|\bsp\b", before):
                slow.append(name)
        return slow

    def frames(self, found):
        """How many bytes each rite takes of the stack."""
        code = subprocess.run(["objdump", "-d", found], check=True, capture_output=True, text=True).stdout
        sizes = {}
        for line in code.splitlines():
            if line.endswith(">:"):
                rite = line.split("<")[1][:-2]
                sizes[rite] = 0
            elif taken := re.search(r"\tsub\tsp, sp, #(\w+)(, lsl #12)?|\[sp, #-(\w+)\]!", line):
                sizes[rite] += int(taken[1] or taken[3], 0) << (12 if taken[2] else 0)
        return sizes

    def placed_loops(self, found, rite=None):
        """The instructions of a program, and where each loop starts and ends in them: from
        where a jump goes back to up to behind the jump. With a number, only those of this rite."""
        code = subprocess.run(["objdump", "-d", found], check=True, capture_output=True, text=True).stdout
        if rite is not None:
            code = code.split(f"<_necrosis_rite_{rite}>:\n")[1].split(">:\n")[0]
        lines = re.findall(r"^\s*([0-9a-f]+):.*?\t(.*)$", code, re.M)
        places = {int(at, 16): place for place, (at, _) in enumerate(lines)}
        loops = []
        for place, (_, text) in enumerate(lines):
            jump = re.match(r"(?:b|b\.\w+|cbn?z|tbn?z)\t.*?0x([0-9a-f]+) <", text)
            if jump and places.get(int(jump[1], 16), place + 1) <= place:
                loops.append((places[int(jump[1], 16)], place + 1))
        return [text for _, text in lines], loops

    def loops(self, found, rite=None):
        """The instructions of each loop."""
        lines, loops = self.placed_loops(found, rite)
        return [lines[start:end] for start, end in loops]

    def least_checks(self, found, rite):
        """How many comparisons without signs the largest loop of this rite has on that way
        through a turn that has the fewest."""
        code = subprocess.run(["objdump", "-d", found], check=True, capture_output=True, text=True).stdout
        code = code.split(f"<_necrosis_rite_{rite}>:\n")[1].split(">:\n")[0]
        lines = re.findall(r"^\s*([0-9a-f]+):.*?\t(.*)$", code, re.M)
        places = {int(at, 16): place for place, (at, _) in enumerate(lines)}
        _, loops = self.placed_loops(found, rite)
        header = max(loops, key=lambda loop: loop[1] - loop[0])[0]
        costs = {}
        waiting = [(0, header)]
        while waiting:
            cost, place = heapq.heappop(waiting)
            if place in costs:
                if place == header:
                    return cost
                continue
            # The header has no cost of its own until a turn comes back to it.
            costs[place] = cost
            text = lines[place][1]
            cost += UNSIGNED.match(text) is not None
            jump = re.match(r"(b|b\.\w+|cbn?z|tbn?z)\t.*?0x([0-9a-f]+) <", text)
            if jump and int(jump[2], 16) in places:
                heapq.heappush(waiting, (cost, places[int(jump[2], 16)]))
            if not (jump and jump[1] == "b") and not text.startswith(("ret", "brk")) and place + 1 < len(lines):
                heapq.heappush(waiting, (cost, place + 1))
        return None

    def field_loads(self, found, rite):
        """How many loads with a fixed offset the loops of this rite have, each counted once."""
        lines, loops = self.placed_loops(found, rite)
        inside = {place for start, end in loops for place in range(start, end)}
        return sum(re.match(r"ldr\tx\d+, \[x\d+(, #\S+)?\]$", lines[place]) is not None for place in inside)

    def tests_turns(self):
        """Whether the release code of `AHEAD` compares a distance to the 64 bytes of eight
        turns, as it must before it takes two items at a time."""
        source = self.directory / "ahead.nc"
        source.write_text(AHEAD.replace("FAR", "3"))
        found = source.with_suffix(".o")
        refused = self.object([source], found, ["--release"])
        if refused is not None:
            raise RuntimeError(refused)
        code = subprocess.run(["objdump", "-d", found], check=True, capture_output=True, text=True).stdout
        return re.search(r"\bcmp\t.*#0x40$", code, re.M) is not None

    def refused_large(self):
        """Which of `LARGE_RITES` have no release build in time, with the reasons."""
        rites = {name: f"graft std::collections::Vec;\nrite large(a: int, b: int) -> int {{\nvessel mut h = 0;\n{lines}\nreturn h;\n}}\nrite main() {{ io::println(large(7, 3)); }}"
                 for name, lines in LARGE_RITES.items()}
        reasons = [(path.stem, self.object([path], path.with_suffix(".o"), ["--release"], limit=LARGE_LIMIT[path.stem]))
                   for path in save(self.directory / "large", rites)]
        return [f"large-{name} is refused: {reason.strip()}" for name, reason in reasons if reason is not None]

    def reference(self, source, mode):
        environment = {**os.environ, "NECROSIS_CACHE_DIR": str(self.directory / "cache")}
        built = subprocess.run([self.rust, "build", source, *mode], cwd=source.parent, env=environment, capture_output=True, text=True)
        if built.returncode:
            raise RuntimeError(f"{source.name}: {built.stdout}{built.stderr}")
        return source.parent / "target" / ("release" if mode else "debug") / source.stem

    def compare(self, source, modes=MODES):
        """The reason of a refusal, and the differences."""
        differences = []
        for mode in modes:
            label = "release" if mode else "debug"
            program = self.directory / f"{source.stem}-{label}"
            refused = self.native([source], program, mode)
            if refused is not None:
                return refused, []
            code = program.with_suffix(".o").read_bytes()
            for called in IN_PLACE.get(source.stem, []) + (WITHOUT_OBJECTS.get(source.stem, []) if mode else []):
                if f"necrosis_rt_{called}\0".encode() in code:
                    differences.append(f"{source.stem} ({label}): it still calls {called}")
            for called in SKIPPED_CALLS.get(source.stem, []) if self.target == MAC else []:
                if self.always_calls(program.with_suffix(".o"), called):
                    differences.append(f"{source.stem} ({label}): it calls {called} for every push")
            for rite, most in RETURNS_SOON.get(source.stem, []) if self.target == MAC else []:
                count = self.before_return(program.with_suffix(".o"), rite)
                if count > most:
                    differences.append(f"{source.stem} ({label}): the first return of rite {rite} is instruction {count}, not one of the first {most}")
            if self.target == MAC and mode and source.stem in SMALL_FRAMES:
                debug, release = (self.frames(self.directory / f"{source.stem}-{name}.o") for name in ("debug", "release"))
                for rite, size in release.items():
                    if size > debug[rite]:
                        differences.append(f"{source.stem}: the frame of {rite} has {size} bytes, and {debug[rite]} in debug mode")
            for rite in HELD_IN_REGISTERS.get(source.stem, []) if self.target == MAC and mode else []:
                loops = self.loops(program.with_suffix(".o"), rite)
                if not loops or any(text.startswith("ldr") and "[sp" in text for loop in loops for text in loop):
                    differences.append(f"{source.stem} ({label}): rite {rite} has no loop, or one that loads from the stack")
            for rite, expected_loads in FIELD_LOADS.get(source.stem, []) if self.target == MAC and mode else []:
                count = self.field_loads(program.with_suffix(".o"), rite)
                if count != expected_loads:
                    differences.append(f"{source.stem} ({label}): the loops of rite {rite} load {count} fields, not {expected_loads}")
            for rite, expected_checks in CHECKS.get(source.stem, []) if self.target == MAC and mode else []:
                count = self.least_checks(program.with_suffix(".o"), rite)
                if count != expected_checks:
                    differences.append(f"{source.stem} ({label}): the largest loop of rite {rite} checks at least {count} indexes on each turn, not {expected_checks}")
            for rite, expected_checks in CHECKS_ONCE.get(source.stem, []) if self.target == MAC and mode else []:
                lines, _ = self.placed_loops(program.with_suffix(".o"), rite)
                count = sum(UNSIGNED.match(line) is not None for line in lines)
                if count != expected_checks:
                    differences.append(f"{source.stem} ({label}): rite {rite} has {count} comparisons for indexes, not {expected_checks}")
            for rite, names in CALLS_NONE.get(source.stem, []) if self.target == MAC and mode else []:
                calls = self.called(program.with_suffix(".o"), rite)
                if found := [name for name in names if name in calls]:
                    differences.append(f"{source.stem} ({label}): rite {rite} still calls {', '.join(found)}")
            for rite, expected_calls in CALLS_ITSELF.get(source.stem, []) if self.target == MAC and mode else []:
                count = self.called(program.with_suffix(".o"), rite).count(f"_necrosis_rite_{rite}")
                if count != expected_calls:
                    differences.append(f"{source.stem} ({label}): rite {rite} calls itself {count} times, not {expected_calls}")
            for pins, step, what in (
                (DIVISIONS, r"\tsdiv\t", "divides"),
                (QUOTIENTS, r"\tsmulh\t", "takes the upper half of a product"),
                (TESTS_ONCE, r"\tldu?rb\t.*#-0xc\]", "loads the kind of an object"),
                (DIRECT, r"\tcset\t|\tmov\t[wx]\d+, #0x[01]\b(?!x)", "writes a truth value"),
            ):
                for rite, expected_steps in pins.get(source.stem, []) if self.target == MAC and mode else []:
                    count = len(re.findall(step, self.code_of(program.with_suffix(".o"), rite)))
                    if count != expected_steps:
                        differences.append(f"{source.stem} ({label}): rite {rite} {what} {count} times, not {expected_steps}")
            for rite, most_moves, most_stack in MOVES.get(source.stem, []) if self.target == MAC and mode else []:
                loop = max(self.loops(program.with_suffix(".o"), rite), key=len)
                moves = sum(re.match(r"f?mov\t[xd]\d+, [xd]\d+$", text) is not None for text in loop)
                stack = sum("[sp" in text for text in loop)
                if moves > most_moves or stack > most_stack:
                    differences.append(f"{source.stem} ({label}): the loop of rite {rite} has {moves} moves and {stack} accesses of the stack, not {most_moves} and {most_stack}")
            if self.target == MAC and mode and source.stem in TIGHT_LOOPS:
                tightest = min(len(loop) for loop in self.loops(program.with_suffix(".o")) if any(text.startswith("fadd") for text in loop))
                if tightest > TIGHT_LOOPS[source.stem]:
                    differences.append(f"{source.stem} ({label}): its shortest loop with floats has {tightest} instructions, not at most {TIGHT_LOOPS[source.stem]}")
            if self.target == MAC and mode and source.stem in PAIR_LOOPS:
                count = sum(any(re.search(r"\bq\d+\b", text) for text in loop) for loop in self.loops(program.with_suffix(".o")))
                if count != PAIR_LOOPS[source.stem]:
                    differences.append(f"{source.stem} ({label}): {count} of its loops calculate two floats at a time, not {PAIR_LOOPS[source.stem]}")
            if self.target == MAC and mode and source.stem in SHOWS_FAULT:
                listed = subprocess.run(["objdump", "-dr", program.with_suffix(".o")], check=True, capture_output=True, text=True).stdout
                if not SHOWS_FAULT[source.stem](listed):
                    differences.append(f"{source.stem} no longer shows its fault")
            if self.target == MAC and mode and source.stem in SAME_LOOPS:
                debug, release = (len(self.loops(self.directory / f"{source.stem}-{name}.o")) for name in ("debug", "release"))
                if release != debug:
                    differences.append(f"{source.stem}: it has {release} loops, and {debug} in debug mode")
            expected, actual = (
                subprocess.run([path, "one"], capture_output=True, timeout=60, stdin=subprocess.DEVNULL, cwd=self.files,
                               env={**os.environ, "NECROSIS_DEBUG_LEAKS": "1", "ASAN_OPTIONS": "handle_segv=0:handle_sigbus=0"})
                for path in (self.reference(source, mode), program)
            )
            for part in ("returncode", "stdout", "stderr"):
                if getattr(expected, part) != getattr(actual, part):
                    differences.append(
                        f"{source.stem} ({label}): {part} is {getattr(actual, part)!r}, not {getattr(expected, part)!r}"
                    )
        return None, differences

    def prints(self, source, expected, start=()):
        """The differences to a known output, also if it leaks. Other backends refuse such a program."""
        differences = []
        for mode in MODES:
            label = "release" if mode else "debug"
            program = self.directory / f"{source.stem}-{label}"
            refused = self.native([source], program, mode)
            if refused is not None:
                return [f"{source.stem} is refused: {refused.strip()}"]
            ran = subprocess.run([*start, program], capture_output=True, text=True, timeout=60, env={**os.environ, "NECROSIS_DEBUG_LEAKS": "1"})
            lines = zip_longest(ran.stdout.splitlines(), expected.splitlines())
            wrong = next(((at, *pair) for at, pair in enumerate(lines, 1) if pair[0] != pair[1]), None)
            if wrong:
                differences.append(f"{source.stem} ({label}): line {wrong[0]} is {wrong[1]!r}, not {wrong[2]!r}")
            if ran.returncode or ran.stderr:
                differences.append(f"{source.stem} ({label}): it ended with {ran.returncode} and {ran.stderr!r}")
        return differences


def modes_of(source):
    return [mode for mode in MODES if mode or source.stem not in ONLY_RELEASE]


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


def choose(target=None, linker=None, sanitize=False):
    """The target and the linker of the programs. What the caller left open has its default."""
    targets = TARGETS.get((platform.system(), platform.machine()), ())
    target = target or (targets[0] if targets else None)
    if target not in targets:
        sys.exit("this system cannot run programs from the native backend" + (f" for {target}" if target else ""))
    can_link = target == MAC and not sanitize
    if linker == "own" and not can_link:
        sys.exit(f"--linker own is only for {MAC}, and without --sanitize")
    return target, linker or ("own" if can_link else "cc")


def runtime_cases():
    """The script of the cases, whose name has a hyphen."""
    spec = importlib.util.spec_from_file_location("runtime_cases", ROOT / "scripts/runtime-cases.py")
    module = importlib.util.module_from_spec(spec)
    # Its dataclass looks for the module by name.
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust", type=Path, default=ROOT / "target/debug/necrosis")
    parser.add_argument("--compiler", type=Path, default=ROOT / "compiler/target/release/necrosis")
    parser.add_argument("--build", nargs=2, type=Path, metavar=("SOURCE", "OUTPUT"),
                        help="build one program with the native backend instead")
    parser.add_argument("--release", action="store_true", help="with --build, let arithmetic wrap")
    parser.add_argument("--sanitize", action="store_true",
                        help="link AddressSanitizer, and have the runtime take each block with malloc. It sees wrong and double "
                             "releases, and calls such as memcpy with released memory, but not what our own code loads and stores")
    parser.add_argument("--target", choices=(MAC, LINUX), help="the processor and system of the programs")
    parser.add_argument("--linker", choices=("own", "cc"),
                        help="what links the programs without C sources: our own linker, the default for macOS without "
                             "--sanitize, or the C compiler, which always links those with C sources")
    parser.add_argument("--part", choices=("golden", "written", "random", "others", "memory", "cases"), help="run only this part")
    parser.add_argument("--first-seed", type=int, default=0, help="the seed of the first random program")
    parser.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 2) // 2))
    arguments = parser.parse_args()
    target, linker = choose(arguments.target, arguments.linker, arguments.sanitize)

    with tempfile.TemporaryDirectory(prefix="necrosis-native-") as name:
        directory = Path(name)
        builds = Builds(directory, arguments.rust, arguments.compiler, arguments.sanitize, target, linker)
        if arguments.build:
            source, output = (path.resolve() for path in arguments.build)
            sources = sorted(source.glob("*.nc")) if source.is_dir() else [source]
            return builds.native(sources, output, ["--release"] if arguments.release else [])

        matched = arguments.part not in (None, "memory") or builds.memory()
        if arguments.part == "memory":
            return not matched
        if arguments.part in (None, "cases"):
            for problem in runtime_cases().run(builds):
                matched = False
                print(problem)
        if arguments.part == "cases":
            return not matched
        goldens = directory / "golden"
        goldens.mkdir()
        seeds = range(arguments.first_seed, arguments.first_seed + RANDOM_PROGRAMS)
        groups = {
            "golden": lambda: golden_programs(goldens),
            "written": lambda: save(directory / "written", written()),
            "random": lambda: save(directory / "random", {f"random-{seed}": Writer(seed).program() for seed in seeds}),
        }
        groups = {group: make() for group, make in groups.items() if arguments.part in (None, group)}
        with ThreadPoolExecutor(arguments.jobs) as pool:
            for group, paths in groups.items():
                compared = 0
                for path, (refused, differences) in zip(paths, pool.map(builds.compare, paths, map(modes_of, paths))):
                    if refused is None:
                        compared += 1
                    else:
                        differences = [f"{path.stem} is refused: {refused.strip()}"]
                    for difference in differences:
                        matched = False
                        print(difference)
                print(f"{group}: {compared} of {len(paths)} programs compared in debug and release mode, {builds.count_linked()}")
            if arguments.part in (None, "random"):
                written_here = {
                    "conversions": {f"converts-{seed}": Writer(seed).conversions() for seed in seeds},
                    "collections in a record": {f"holds-{seed}": Writer(seed).collections() for seed in seeds},
                }
                for title, programs in written_here.items():
                    paths = save(directory / title.split()[0], {name: text for name, (text, _) in programs.items()})
                    expected = [output for _, output in programs.values()]
                    for differences in pool.map(builds.prints, paths, expected):
                        for difference in differences:
                            matched = False
                            print(difference)
                    print(f"random: {len(paths)} programs with {title}, compared with Python")
        if target == MAC and arguments.part in (None, "written") and not builds.tests_turns():
            matched = False
            print("a loop that writes a few items ahead may take two at a time")
        if arguments.part in (None, "written"):
            for problem in builds.refused_large():
                matched = False
                print(problem)
        if arguments.part not in (None, "others"):
            return not matched
        for path, (_, c_text, expected) in zip(save(directory / "with-c", {name: text for name, (text, *_) in WITH_C.items()}), WITH_C.values()):
            path.with_suffix(".c").write_text(c_text)
            program = directory / f"with-c-{path.stem}"
            refused = builds.native([path], program, [], c_sources=[path.with_suffix(".c")])
            printed = refused or subprocess.run([program], capture_output=True, text=True, timeout=60).stdout
            if printed != expected:
                matched = False
                print(f"{path.stem}: printed {printed!r}, not {expected!r}")
            elif target == MAC and (slow := builds.slow_entries(program.with_suffix(".o"))):
                matched = False
                print(f"{path.stem}: C calls {', '.join(slow)} the long way each time")
        print(f"with C: {len(WITH_C)} programs, {builds.count_linked()}")
        for problem in builds.runtime_checks():
            matched = False
            print(problem)
        print("checks of the runtime: what its rites call, written-twice, and floats-both-ways")
        for problem in builds.leak_checks():
            matched = False
            print(problem)
        print(f"checks for leaks: {len(CANNOT_LEAK) + len(CAN_LEAK) + 1} programs, {builds.count_linked()}")
        problems = builds.rebuild("compiler", "compiler/src")
        if not problems:
            problems = builds.rebuild("reader", "bootstrap/src", ["-I", ROOT / "bootstrap/src", ROOT / "bootstrap/src/stream.c"])
        for problem in problems:
            matched = False
            print(problem)
        print(f"rebuilt: the compiler and the MIR reader, {builds.count_linked()}")
        sources = save(directory / "refused", {name: text for name, (text, _) in REFUSED.items()})
        for path, (_, reason) in zip(sources, REFUSED.values()):
            refused = builds.native([path], directory / f"refused-{path.stem}", [])
            if refused is None or reason not in refused:
                matched = False
                print(f"{path.stem}: expected a refusal with {reason!r}, not {refused!r}")
        print(f"refused: {len(sources)} programs")
        return not matched


if __name__ == "__main__":
    sys.exit(main())
