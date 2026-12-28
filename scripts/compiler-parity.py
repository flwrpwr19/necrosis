#!/usr/bin/env python3
"""Compare each stage of the compiler in compiler/ with the Rust compiler.

Prints how many corpus programs match, per stage, and fails if any differs.
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import random
import re
import subprocess
import sys
import tempfile

import compiler_projects

ROOT = Path(__file__).resolve().parent.parent
STAGES = ["tokens", "tree", "symbols", "types", "ownership", "mir"]
PROJECT_STAGES = STAGES[2:]
PARTS = max(1, (os.cpu_count() or 2) - 3)
SOURCES = ["bootstrap/src", "compiler/src", "crates", "demo", "showcase/src"]
DOCUMENTS = ["necrosis-spec-v0.3.md", "docs/usage.md"]
# Joined at random, these reach the lexer's error paths and its longest matches.
PIECES = """
rite vessel when token as in mutant _x é 变量 x̂ ' " \\ \\" \\' 'a' '\\n' 'ab "text" "é🦠" #fff #ffffff #ff #
# / // /// /* */ /** & && &mut &mutx &mu &'a &'a' & 'a | || + ++ - -> = == => ! != < <= > >= . .. ..= ...
: :: ; , ? ~ % * ( ) [ ] { } 0 12 1_000 1.5 1. 1..2 12px 12pxx 1.5ms 3ms_ 3msé @ $ ` ^ 🦠 £ \u00b7 \u200b \ufeff \0
""".split() + [" ", "\n", "\r\n", "\r", "\t", "\u00a0", "\u2028", "\u3000", "\x0b", "\x85", "/// doc\r\n", "///  two\n"]
# Pieces of syntax, for programs that are wrong in the parser rather than the lexer.
SYNTAX = """
rite culture extern "C" tissue graft impl expose fossil vessel mut token surface derive Copy for in as fn self return
break continue while if else match derived ambient when style true false x y T _ 'a 1 2.50 12px 3ms #fff "s" 'c'
'ab' "\\q" 9223372036854775808 9223372036854775809 & &mut * ~ ! - + ++ / % = == != < <= > >= && || | ^ << >> . .. ..= -> => ?
:: : ; , ( ) [ ] { } ( ) { } ; ,
""".split()
# Every construct once, including the ones no real program here uses.
SAMPLER = """
graft a::b as c;
extern "C" rite put(x: int) -> int;
extern "C" rite own() { }
derive Copy for T;
expose fossil N: [int; 3] = [1, 2, 3];
vessel mut g: ~T;
tissue T[A, B: G] { a: &'a T, b: &'a mut T, c: fn(int, str) -> (), d: (int, a::B[C]), e: &mut T, f: [&T], }
tissue U = Vec[int];
tissue E { One, Two(int, str), }
graft G[T] { tissue Item; rite next(&mut self) -> int; }
impl[T] G for E { tissue Item = int; rite a(self) { } rite b(&self, x: int) { } rite c(&mut self) { } }
impl T { rite d(self: T) { } }
token a.b: Color = #fff { dark = #001122; big = { x: 1, y: 2.50 }; };
token c: Length = 12px;
surface S(x: int) {
    derived d: int = x + 1;
    vessel mut v = 1;
    ambient theme: T = t { gap: 1.50ms, a.b: 2; Text("s", size: 1) style c.d { } }
    when x > 1 { Row { gap: 1 } }
}
culture c {
    fossil K: int = -9223372036854775808;
    vessel mut (a, (_, b)): (int, T) = f(1)?;
    vessel (p, q) = (1, 2,);
    for i in 0..=9 { if i == 1 { continue; } else if i { break i; } else { break; } }
    while !x { a::b.c = a::b.d(&x, &mut y, *z, ~w)[0]; }
    vessel k = if x { 1 } else { 2 };
    vessel l = match x { -1 => 'a', -2.5 => "\\t", (a, _) => return 1, a::B(c) => { 1 }, T { a, b: 1 } => _, (a) => (b), n => true, };
    vessel m = rite(x: int) { x };
    vessel e = T { x: 0.0, };
    vessel b = a & b | c ^ d << e >> f + g & &h == i | j || k && l << m * n ^ -o;
    return;
}
"""
# The lesions that damage seldom causes.
MISTAKES = [
    "extern rite f();", "extern \"D\" rite f();", "derive Clone for T;", "rite f(&x: int) { }", "rite f(&mut x) { }",
    "rite f(x: int, &self) { }", "rite f() { vessel (a) = x; }", "rite f() { vessel () = x; }", "rite f() { match x { -a => 1, } }",
    "rite f() { x = - 9223372036854775808; y = 9223372036854775808; }", "rite f() { x = -9223372036854775809; }",
    "rite f() { match x { 12px => 1, #fff => 2, -9223372036854775809 => 3, } }", "surface S { 1 }",
]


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


def damaged_programs(directory, programs):
    """Real programs with a few pieces removed, repeated, replaced or cut off."""
    generator = random.Random(9)
    paths = []
    for index in range(1200):
        pieces = re.findall(r"\s+|\w+|.", generator.choice(programs).read_text(), re.S)
        start = generator.randrange(max(1, len(pieces) - 1500))
        pieces = pieces[start:start + 1500] if index % 4 == 0 else pieces[:1500]
        for _ in range(generator.randint(1, 4)):
            at = generator.randrange(len(pieces))
            kept = generator.choice([[], [pieces[at]] * 2, [f" {generator.choice(SYNTAX)} "]])
            pieces[at:at + 1] = kept or [" "]
        paths.append(save(directory, f"damaged-{index}", "".join(pieces)))
    return paths


def random_syntax(directory):
    generator = random.Random(10)
    openings = ["", "rite f() { ", "rite f() { vessel x = ", "rite f() { match x { ", "surface S { ", "tissue T { ",
                "graft G { ", "impl T { ", "rite f(", "rite f() -> ", "token a.b: T = ", "rite f() { match x { y => "]
    return [
        save(directory, f"syntax-{index}",
             generator.choice(openings) + " ".join(generator.choices(SYNTAX, k=generator.randint(1, 40))))
        for index in range(2000)
    ]


def syntax_limits(directory):
    """Both sides of the nesting and chain limits, for every construct that has one."""
    nested = {
        "parentheses": ("rite f() { x = ", "(", "1", ")", "; }"),
        "minus": ("rite f() { x = ", "-", "1", "", "; }"),
        "assignment": ("rite f() { ", "x = ", "1", "", "; }"),
        "array": ("rite f() { x = ", "[", "1", "]", "; }"),
        "call": ("rite f() { x = ", "f(", "1", ")", "; }"),
        "block": ("rite f() { ", "{", "", "}", "; }"),
        "if": ("rite f() { ", "if a { ", "b;", " }", " }"),
        "else": ("rite f() { ", "if a { } else ", "{ }", "", " }"),
        "match": ("rite f() { x = ", "match x { y => ", "1", ", }", "; }"),
        "closure": ("rite f() { x = ", "rite() { ", "1", " }", "; }"),
        "pattern": ("rite f() { match x { ", "A(", "b", ")", " => 1, } }"),
        "unpack": ("rite f() { vessel ", "(a, ", "b", ")", " = x; }"),
        "reference": ("rite f(x: ", "&", "int", "", ") { }"),
        "slice": ("rite f(x: ", "[", "int", "]", ") { }"),
        "arguments": ("rite f(x: ", "Vec[", "int", "]", ") { }"),
        "expose": ("", "expose ", "rite f() { }", "", ""),
        "surface": ("surface S ", "{ when a ", "{ }", " }", ""),
        "element": ("surface S { ", "Column { ", "", " }", " }"),
    }
    repeated = {
        "sum": ("rite f() { x = 1", " + 1", "; }"),
        "calls": ("rite f() { x = f", "()", "; }"),
        "fields": ("rite f() { x = a", ".b", "; }"),
        "tries": ("rite f() { x = a", "?", "; }"),
        "indexes": ("rite f() { x = a", "[0]", "; }"),
    }
    # A second item shows that parsing goes on after the limit.
    after = "\nrite after() { return 1; }\n"
    paths = []
    for name, (start, opening, middle, closing, end) in nested.items():
        for depth in [*range(8, 14), *range(17, 34), *range(43, 50), *range(90, 99), 200]:
            text = start + opening * depth + middle + closing * depth + end + after
            paths.append(save(directory, f"nested-{name}-{depth}", text))
    for name, (start, link, end) in repeated.items():
        for length in (127, 128, 129, 200):
            paths.append(save(directory, f"chain-{name}-{length}", start + link * length + end + after))
    return paths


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

    sources = sorted(
        path for source in SOURCES for path in (ROOT / source).rglob("*.nc")
        if "target" not in path.relative_to(ROOT).parts
    )
    goldens = golden_programs(folder("goldens"))
    documented = documented_programs(folder("documentation"))
    samples = folder("samples")
    sampler = [save(samples, "sampler", SAMPLER), *(
        save(samples, f"mistake-{index}", text) for index, text in enumerate(MISTAKES)
    )]
    return {
        "source files": sources,
        "native goldens": goldens,
        "documentation": documented,
        "every construct": sampler,
        "malformed text": malformed_text(folder("malformed")),
        "damaged programs": damaged_programs(folder("damaged"), sources + goldens + documented),
        "damaged constructs": damaged_programs(folder("damaged-sampler"), sampler[:1]),
        "random syntax": random_syntax(folder("syntax")),
        "syntax limits": syntax_limits(folder("limits")),
        "Unicode edges": unicode_edges(folder("unicode")),
    }


def dump(command, paths, header=b"file"):
    output = subprocess.run([*command, *paths], check=True, stdout=subprocess.PIPE, timeout=60).stdout
    # A source line cannot start a line of the dump, so this only finds headers.
    sections = re.split(rb"^" + header + rb" (.*)\n", output, flags=re.M)[1:]
    return dict(zip((os.fsdecode(name) for name in sections[::2]), sections[1::2]))


def first_difference(expected, actual):
    left, right = expected.split(b"\n"), actual.split(b"\n")
    for line, (wanted, found) in enumerate(zip(left, right), 1):
        if wanted != found:
            return line, wanted, found
    return min(len(left), len(right)), b"<%d lines>" % len(left), b"<%d lines>" % len(right)


def unreached(dumps):
    """Node kinds and lesions of the parser that no program in the corpus produced."""
    def strings(tome, start, end):
        source = (ROOT / "compiler/src" / tome).read_text()
        body = source[source.index(start):]
        return re.findall(r'\d+ => "((?:[^"\\]|\\.)+)",', body[:body.index(end)])

    kinds = strings("tree.nc", "rite name(", "\n}")
    titles = [title.replace('\\"', '"') for title in strings("lesion.nc", "rite title(", "\n}")]
    seen = set(re.findall(rb"^ *([A-Z]\w+)(?: |$)", dumps, re.M))
    return [kind for kind in kinds if kind.split()[0].encode() not in seen] + [
        title for title in titles if title.encode() not in dumps
    ]


def compare(label, names, expected, actual):
    """Print how many of the named dumps match, and whether all do."""
    different = [name for name in names if expected[name] != actual.get(name)]
    print(f"{label}: {len(names) - len(different)} of {len(names)} match")
    for name in different[:3]:
        line, wanted, found = first_difference(expected[name], actual.get(name, b""))
        print(f"  {name}, dump line {line}\n    Rust:     {wanted!r}\n    Necrosis: {found!r}")
    return not different


def compare_files(stage, groups, rust, compiler):
    matched = True
    dumps = []
    for group, paths in groups.items():
        if not paths:
            sys.exit(f"no programs in the corpus group: {group}")
        names = [str(path) for path in paths]
        expected = dump([rust, "dump", stage], names)
        actual = dump([compiler, stage], names)
        if set(expected) != set(names):
            sys.exit(f"{stage}: the Rust dump does not list every program")
        dumps.extend(expected.values())
        matched &= compare(f"{stage}: {group}", names, expected, actual)
    if stage == "tree" and (missing := unreached(b"".join(dumps))):
        print(f"{stage}: the corpus never reaches: {', '.join(missing)}")
        matched = False
    return matched


def sorted_names(section):
    """The Rust maps have no order to compare, so both dumps list theirs sorted."""
    lines = section.splitlines(keepends=True)
    named = [line for line in lines if line.startswith((b"binding ", b"export "))]
    return b"".join([line for line in lines if line not in named] + sorted(named))


def refused_rightly(section, entries):
    """Whether the compiler refused a project for a surface or a design token in it."""
    refusal = re.fullmatch(rb"refused (\d+) (\d+) (\d+)\n", section)
    if not refusal or int(refusal[1]) >= len(entries):
        return False
    source = entries[int(refusal[1])][2]
    text = source.encode() if isinstance(source, str) else source.read_bytes()
    return re.search(rb"\b(surface|token)\b", text[int(refusal[2]):int(refusal[3])]) is not None


def unreached_names(sections):
    """What name resolution can produce that no compared project did."""
    wanted = {
        "E101": rb"^E101 .* unresolved name ",
        "E102": rb"^E102 .* circular tome import",
        "a cycle of three": rb"^E102 .*\n(?:  (?!reckoning).*\n)*(?:  reckoning .*\n){2}",
        "E103": rb"^E103 .* is used before its declaration",
        "E104": rb"^E104 .* is private",
        "E105 for a declaration": rb"^E105 .* duplicate declaration of ",
        "E105 for a variant": rb"^E105 .* duplicate variant ",
        "E105 for a tome": rb"^E105 .* duplicate tome path ",
    }
    for kind in ["Rite", "Culture", "Tissue", "Enum", "TypeAlias", "Graft", "Fossil", "Vessel", "Token", "Local"]:
        wanted[f"symbol {kind}"] = rb"^symbol \d+ %s " % kind.encode()
    for line in ["import", "use"]:
        for target in ["symbol", "variant", "tome", "builtin"]:
            wanted[f"{line} of a {target}"] = rb"^%s .* \d+ \d+ \d+ %s " % (line.encode(), target.encode())
    text = b"".join(section for section, _ in sections)
    missing = [name for name, pattern in wanted.items() if not re.search(pattern, text, re.M)]
    for section, entries in sections:
        packages = [b"%d" % index for index, entry in enumerate(entries) if entry[0] == "package"]
        if packages and re.search(rb"^use \S+ (?:%s) " % b"|".join(packages), section, re.M):
            return missing
    return missing + ["a use inside a package"]


def unreached_faults(sections, codes):
    """What a check can report that no compared project did."""
    source = (ROOT / "compiler/src/faults.nc").read_text()
    text = b"".join(section for section, _ in sections).decode()
    wanted = {f"deferred": r"^deferred "}
    for code, title in re.findall(r'lesion::message\("([EW]\d+)", place, (?:fmt::format\()?"((?:[^"\\]|\\.)*)"', source):
        if not re.fullmatch(codes, code):
            continue
        words = ".+".join(re.escape(part) for part in title.split("{}"))
        wanted[f"{code} {title}"] = rf"^{code} \d+ \d+ \d+ {words}$"
    return [name for name, pattern in wanted.items() if not re.search(pattern, text, re.M)]


# Refusals that no program known to pass the checks gets.
UNKNOWN_REFUSALS = {
    "rite signature has no inferred type",
    "declaration is outside scalar MIR",
    "parameter has no inferred type",
    "callback must be a known rite",
    "MIR block has no terminator",
    "local has no inferred type",
    "value `{}` is outside scalar MIR",
    "read requires a native owner",
    "owned tissue requires an owner",
    "native equality requires int, float, char, bool, or str operands",
    "expression has no inferred type",
    "indirect calls are outside scalar MIR",
    "callee is outside scalar MIR",
    "format argument has no native value",
    "enum variant does not belong to the matched tissue",
    "enum variant has no native payload layout",
    "enum pattern has the wrong payload count",
    "field access requires a named record",
    "tuple pattern requires a tuple",
    "tuple pattern has the wrong element count",
    "record field has no native storage",
    "an owner cannot be moved out of a mutable reference",
    "native assignment requires a local or mutable reference",
    "logical operand has no value",
    "break requires an enclosing loop",
    "continue requires an enclosing loop",
    "statement is outside scalar MIR",
    "while condition has no value",
    "branch is missing its scalar value",
    "iterator method needs a native witness",
    "native graft method needs a concrete witness",
    "operation requires a native array, slice, or vector",
    "method is outside native owned vector MIR",
    "method is outside native collection MIR",
    "native variant has at most one payload",
    "native variant has no payload",
    "variant requires one payload",
    "native propagation requires Result or Option",
    "native switch requires an integer or Boolean pattern",
    "pattern is outside native scalar match",
    "scalar match needs a fallback",
    "native pattern requires an int, bool, or str literal",
}

# Operations that MIR has a name for and the lowering never writes.
UNWRITTEN = {"call option_int", "call result_int", "call result_ok_str", "call result_str"}


def unreached_lowering(sections):
    """What the lowering can write or refuse that no compared project did, and what was wrongly thought out of reach."""
    text = b"".join(section for section, _ in sections).decode()
    source = (ROOT / "compiler/src/unsupported.nc").read_text()
    refusals = re.findall(r'=> (?:fmt::format\()?"((?:[^"\\]|\\.)*)"', source)
    reached = {
        title for title in refusals
        if re.search(rf"^E904 \d+ \d+ \d+ {'.+'.join(re.escape(part) for part in title.split('{}'))}$", text, re.M)
    }
    source = (ROOT / "compiler/src/mir.nc").read_text()
    names = {
        kind: re.findall(r'=> "(\w+)"', re.search(rf"^(?:expose )?rite {kind}_name\(.*?^\}}", source, re.M | re.S)[0])
        for kind in ("operator", "intrinsic", "vector")
    }
    # The name follows the instruction's results and, in the owned ones, its owner.
    operations = set(re.findall(r'"  (?!at)([a-z]+)[ "]', source)) | set(re.findall(r'format\("([a-z_]+) ', source)) | set(names["operator"])
    operations |= {f"call {name}" for name in names["intrinsic"]} | {f"owned_vec {name}" for name in names["vector"]}
    written = set(re.findall(r"^(?:  (?:at \S+ )?)?([a-z_]+)", text, re.M))
    written |= {f"call {name}" for name in re.findall(r"^  at \S+ (?:call \S+|owned_collection \S+ \S+) ([a-z_]+)", text, re.M)}
    written |= {f"owned_vec {name}" for name in re.findall(r"^  at \S+ owned_vec \S+ \S+ ([a-z_]+)", text, re.M)}
    return sorted((set(refusals) - reached) ^ UNKNOWN_REFUSALS) + sorted((operations - written) ^ UNWRITTEN)


UNREACHED = {"symbols": unreached_names, "types": lambda sections: unreached_faults(sections, "E2..|E4..|W..."),
             "ownership": lambda sections: unreached_faults(sections, "E3.."),
             "mir": unreached_lowering}


def dump_projects(directory, commands, entries):
    """The dump of each command for every project, from several manifests at once."""
    names = list(entries)
    # Small parts keep one large project from holding up the rest.
    size = max(1, min(60, len(names) // PARTS + 1))
    parts = []
    for start in range(0, len(names), size):
        folder = directory / f"part-{start}"
        folder.mkdir(parents=True)
        parts.append(compiler_projects.manifest(folder, {name: entries[name] for name in names[start:start + size]}))
    with ThreadPoolExecutor(PARTS) as pool:
        results = [[pool.submit(dump, command, [part], b"project") for part in parts] for command in commands]
        return [{name: section for part in parts for name, section in part.result().items()} for parts in results]


def compare_projects(stage, directory, projects, rust, compiler):
    """Compare every group of projects in one stage."""
    matched = True
    compared = []
    for index, (group, projects) in enumerate(projects.items()):
        entries = {name: entries for name, (_, entries) in projects.items()}
        names = list(projects)
        expected, actual = dump_projects(
            directory / f"{stage}-{index}", [[rust, "dump", stage], [compiler, stage]], entries)
        if list(expected) != names:
            sys.exit(f"{stage}: the Rust dump does not list every project")
        for name, (codes, _) in projects.items():
            found = [code.decode() for code in re.findall(rb"^(?:[EW]\d{3}|mir)", expected[name], re.M)]
            # A case expects lesions of one stage.
            if codes is not None and stage == compiler_projects.CODED.get(group, "symbols") and found != codes:
                print(f"{stage}: {group}: {name}: Rust reports {found}, the case expects {codes}")
                matched = False
        refused = {name for name in names if refused_rightly(actual.get(name, b""), entries[name])}
        if refused:
            print(f"{stage}: {group}: {len(refused)} refused for surfaces or design tokens")
        names = [name for name in names if name not in refused]
        compared.extend((expected[name], entries[name]) for name in names)
        matched &= compare(
            f"{stage}: {group}", names,
            {name: sorted_names(section) for name, section in expected.items()},
            {name: sorted_names(section) for name, section in actual.items()},
        )
    if missing := UNREACHED[stage](compared):
        print(f"{stage}: no compared project reaches: {', '.join(missing)}")
        matched = False
    return matched


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust", type=Path, default=ROOT / "target/debug/necrosis")
    parser.add_argument("--compiler", type=Path, default=ROOT / "compiler/target/release/necrosis")
    parser.add_argument("--stage", action="append", choices=STAGES,
                        help="compare only this stage; may be repeated")
    arguments = parser.parse_args()
    stages = arguments.stage or STAGES

    matched = True
    with tempfile.TemporaryDirectory() as name:
        directory = Path(name)
        groups = corpus(directory)
        projects = compiler_projects.groups(groups)
        for stage in stages:
            if stage in PROJECT_STAGES:
                matched &= compare_projects(stage, directory, projects, arguments.rust, arguments.compiler)
            else:
                matched &= compare_files(stage, groups, arguments.rust, arguments.compiler)
    return not matched


if __name__ == "__main__":
    sys.exit(main())
