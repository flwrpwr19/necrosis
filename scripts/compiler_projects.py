"""Projects of several tomes for comparing name resolution.

A case starts with `== NAME: CODES`, the lesions the Rust compiler must report
in order. Each `-- KIND MODULE` starts a tome, with the kinds of a manifest for
`necrosis dump symbols`. The harness checks the codes, so a case cannot stop
testing what it was written for.
"""

from pathlib import Path
import random
import re

ROOT = Path(__file__).resolve().parent.parent
STDLIB = ROOT / "crates/necrosis_driver/stdlib"
# Only projects that import it load it.
ANATOMY = "anatomy"

# No imports, types or bodies, so nothing here refers to a name.
DECLARATIONS = """
== every kind:
-- tome main
rite a() { }
expose rite b() { }
extern "C" rite c();
culture d { }
tissue e { }
expose tissue f { One, Two, }
graft g { }
vessel h = 1;
expose vessel mut i = 2;
-- tome other
rite a() { }
expose expose rite b() { }

== duplicate declarations: E105 E105 E105
-- tome main
rite a() { }
tissue a { }
rite a() { }
-- tome other
rite a() { }
expose rite b() { }
vessel b = 1;

== duplicate variants: E105 E105 E105
-- tome main
tissue A { Ready, Set, Ready, Ready, }
-- tome other
tissue B { Set, Ready, Set, }

== variants of a duplicate tissue: E105
-- tome main
tissue A { One, }
tissue A { Two, Two, }

== duplicate tome paths: E105 E105
-- tome a::b
rite x() { }
-- tome a
rite x() { }
-- tome a::b
rite x() { }
-- tome a::b
rite x() { }

== lesions sorted by place: E105 E003 E105 E001 E003
-- tome a
rite x() { }
-- tome a
rite x() { }
rite ( ) { }
rite x() { }
vessel s = "

== syntax errors keep declarations: E003 E003
-- tome main
expose rite good() { }
rite broken( { }
expose rite after() { }
-- tome other
rite }

== empty tomes:
-- tome a
-- tome a::b::c

== names from other scripts: E105
-- tome main
rite é() { }
rite 变量() { }
rite é() { }
"""

IMPORTS = """
== a path, an alias and a tome:
-- tome main
graft math;
graft math::add;
graft math::add as plus;
graft utils::text as words;
graft utils::text::trim;
-- tome math
expose rite add() { }
-- tome utils::text
expose rite trim() { }

== chains of exposed grafts:
-- tome main
graft a::first;
graft a::second as other;
graft a::c::deep;
-- tome a
expose graft b::first;
expose graft b::renamed as second;
expose graft c;
-- tome b
expose rite first() { }
expose graft c::deep as renamed;
-- tome c
expose rite deep() { }

== the longest tome path wins: E101
-- tome main
graft a::b::c;
graft a::b;
graft a::d;
graft a::b::d;
-- tome a
expose rite b() { }
expose rite d() { }
-- tome a::b
expose rite c() { }

== a path below a tome that does not exist: E101 E101 E101
-- tome main
graft a;
graft a::b;
graft a::b::x;
-- tome a::b::c
expose rite x() { }

== unknown names: E101 E101 E101 E101
-- tome main
graft missing;
graft missing::name;
graft math::missing;
graft math::add::deeper;
-- tome math
expose rite add() { }

== private names: E104 E104 E104 E104
-- tome main
graft math::hidden;
graft math::Hidden::One;
graft math::borrowed;
graft math::hidden::deeper;
-- tome math
rite hidden() { }
tissue Hidden { One, }
graft other::borrowed;
-- tome other
expose rite borrowed() { }

== variants: E101 E101
-- tome main
graft model::State::Ready;
graft model::State::Done as Finished;
graft model::State::Missing;
graft model::State::Ready::deeper;
expose graft model::State;
-- tome model
expose tissue State { Ready, Done, }
-- tome last
graft main::State::Done;

== duplicate names: E105 E105 E105
-- tome main
graft a::x;
graft b::x;
graft b::x as y;
graft b::x as z;
graft a::x as z;
rite y() { }
-- tome a
expose rite x() { }
-- tome b
expose rite x() { }

== a private graft taken first: E104 E105
-- tome main
graft a::x;
-- tome a
graft b::x;
expose graft b::x;
-- tome b
expose rite x() { }

== a tome that imports itself: E102
-- tome main
graft main;
-- tome other

== a cycle of two: E101 E102
-- tome a
graft b::x;
expose rite y() { }
-- tome b
expose graft a::y as x;

== a cycle of three below its entry: E102
-- tome entry
graft a;
-- tome a
graft b;
-- tome b
graft c;
-- tome c
graft a;

== two cycles through one tome: E102 E102
-- tome hub
graft left;
graft right;
-- tome left
graft hub;
-- tome right
graft hub;

== a cycle within a cycle: E102 E102
-- tome a
graft b;
-- tome b
graft c;
-- tome c
graft b;
graft a;

== a diamond:
-- tome root
graft left;
graft right;
-- tome left
expose graft common;
-- tome right
expose graft common::run;
-- tome common
expose rite run() { }

== importers before and after their dependency:
-- tome c
expose rite x() { }
-- tome b
expose graft c::x;
expose graft d::y;
-- tome d
expose graft c::x as y;

== syntax errors keep imports: E003 E003
-- tome main
graft other::x;
rite broken( { }
-- tome other
expose rite x() { }
rite }

== duplicate tome paths take the first: E105 E101
-- tome a
expose rite first() { }
-- tome a
expose rite second() { }
-- tome main
graft a::first;
graft a::second;

== packages: E101 E101 E102 E101 E102
-- tome main
graft lib;
graft lib::top;
graft lib::part::inner;
graft lib::lib::top as again;
graft sibling;
-- tome own
expose rite x() { }
-- package lib
graft part::inner;
graft lib::part;
graft own::x;
expose rite top() { }
-- package lib::part
graft lib::top;
expose rite inner() { }
-- package lib::sibling

== a package reaches another package: E101 E102
-- tome main
graft one::go;
-- package one
expose graft two::go;
graft two::helper::aid;
graft helper;
-- package two
expose graft helper::aid as go;
-- package two::helper
expose rite aid() { }
graft two;

== a package tome hides a package: E101
-- tome main
graft one::here;
-- package one
expose graft two::here;
graft two::there;
-- package one::two
expose rite here() { }
-- package two
expose rite there() { }

== duplicate package paths take the last: E102 E101 E105
-- tome main
graft lib::part::first;
-- package lib
graft part::second;
graft lib::part::second as also;
graft part::first;
-- package lib::part
expose rite first() { }
-- package lib::part
expose rite second() { }

== std without its tomes: E101 E101 E101 E101
-- tome main
graft std;
graft std::io;
graft std::io::println;
graft std::io as output;
graft std::option::Option::Some;
graft std::collections::Vec::new as list;
graft std::ui::Text;
graft std::ui::Missing;
graft std::unknown;
graft std::io::println::deeper;
graft intrinsic::io;

== every std name:
-- tome main
graft std::io::println; graft std::io::eprintln; graft std::io::print; graft std::io::read_line;
graft std::io::read_all; graft std::io::read_to_string; graft std::io::write; graft std::env::args;
graft std::fmt::format; graft std::fmt::display; graft std::option::Option; graft std::result::Result;
graft Std::one;
graft std::collections::Vec; graft std::collections::Map; graft std::collections::Set; graft std::collections::Queue;
graft std::collections::Map::new as map; graft std::collections::Set::new as set; graft std::collections::Queue::new as queue;
graft std::option::Option::None; graft std::result::Result::Ok; graft std::result::Result::Err;
graft std::ui::spawn; graft std::ui::show; graft std::ui::Text; graft std::ui::Button; graft std::ui::Row;
graft std::ui::Column; graft std::ui::Grid; graft std::ui::Scroll; graft std::ui::Overlay; graft std::ui::Spacer;
graft std::ui::Input; graft std::ui::List; graft std::ui::Dialog; graft std::ui::Heading; graft std::ui::Paragraph;
graft std::ui::Link; graft std::math; graft std::mem; graft std::ops; graft std::cmp; graft std::text; graft std::str;
graft std::iter; graft std::collections; graft std::fmt; graft std::option; graft std::result;
-- tome Std
expose rite one() { }

== std tomes reach intrinsics: E104 E101 E101
-- tome main
graft std::io::println;
graft std::io::raw;
graft std::extra::made;
graft std::env::args;
graft intrinsic::io;
-- std io
graft intrinsic::io as raw;
expose graft intrinsic::io::println;
graft intrinsic::nothing;
-- std extra
expose rite made() { }

== a project tome named std: E101 E101 E101
-- tome std
expose rite mine() { }
-- tome main
graft std::mine;
graft std::io;
graft std::extra;
-- std other
graft std::io;

== a tome below std:
-- tome main
graft std::ui::anatomy;
graft std::ui::Text;
-- tome std::ui::anatomy
expose rite f() { }
-- package lib
graft std::ui::anatomy::f;
"""

SCOPES = """
== types of declarations: E101 E101 E101 E101
-- tome main
tissue A[T, U: Order] { one: T, two: &U, three: [Missing], four: (int, fn(A, T) -> ()), }
tissue B[T] { One(T), Two(A, Missing), }
tissue C[T] = A[T, Missing];
fossil N: int = 2;
vessel x: [[int; N]; Missing] = N;
derive Copy for A;
graft Order { }

== signatures: E101 E101 E101
-- tome main
rite f[T: Order](a: T, b: a) -> b { a; b; T; }
extern "C" rite g(x: int) -> Missing;
graft Order { }
culture h { f; g; h; }

== grafts and implementations: E101 E101 E101
-- tome main
graft Walk[T] { tissue Item; rite next(&mut self, x: T) -> Item; rite other(self) -> Self; }
tissue A[T] { value: T, }
impl[T] Walk[T] for A[T] {
    tissue Item = T;
    rite next(&mut self, x: T) -> Item { self.value; x; next; }
    rite other(self) -> Self { return self; }
}
impl Missing { rite f(&self) { self; } rite g() { self; } }

== projections of generics: E101 E101 E101 E101
-- tome main
graft Walk { tissue Item; }
rite f[T: Walk](x: T) -> T::Item { vessel y: T::Item = x; vessel z: T::Item::Item = x; }
rite g[T: Walk](T: int) { vessel y: T::Item = 1; vessel z: T = 1; }
rite h(T: int) { vessel y: T::Item = 1; }
rite i[T: Walk]() { vessel T = 1; vessel y: T::Item = T; }
rite j[T: Walk]() { rite(x: T::Item) { vessel y: T::Any = x; }; }
rite k() { vessel y: int::Item = 1; }

== shadowing: E101
-- tome main
rite x() { }
rite f(x: int) {
    vessel x = x;
    { x; vessel x = x; x; { vessel x = x; x; }; x; };
    vessel x = x;
    if x { vessel y = x; y; } else if x { vessel x = 2; x; } else { x; }
    x; y;
}
rite g() { x; }

== a name in its own value: E103 E103 E103
-- tome main
rite f() { vessel x = x; x; }
rite g() { vessel x = 1; { vessel x = x; }; vessel x = x; }
rite h() { fossil y: int = y; vessel (a, b) = (b, 1); a; b; }

== use before a declaration: E103 E103 E103 E101 E103
-- tome main
rite f() {
    x;
    { x; { x; }; vessel x = 1; x; };
    { y; };
    vessel x = 2;
    vessel x = 3;
    x;
    fossil z: int = 1;
    z;
}
rite g() { other; vessel other = 1; }

== a declaration of the tome before a pending one: E103
-- tome main
rite x() { }
rite f() { x; vessel x = 1; int; vessel int = 2; int; }

== order of initializers: E103 E103 E103 E103 E103
-- tome main
vessel a = b;
vessel b = a;
fossil c: [int; d] = c;
expose fossil d: int = later();
vessel e = rite() { g; };
rite later() { g; d; }
vessel g = { vessel g = 1; g };
vessel h: int = other::late;
vessel i = i;
graft other;
-- tome other
expose vessel late = 1;

== unpacking and patterns: E101 E101 E101
-- tome main
graft model::State;
graft model::State::Ready;
graft model::State::Ready as Set;
graft model::plain;
tissue P { x: int, y: int, }
rite f(v: State, Late: int) {
    vessel (a, (_, b)) = v;
    vessel w = match v {
        Ready => Ready,
        Set => Set,
        State::Done(c, (d, _)) => c + d,
        State::Missing => 1,
        P { x, y: (e, f) } => x + e + f,
        plain => plain,
        Late => Late,
        None => None,
        Some(None) => 2,
        1 => a, "s" => b, -2.5 => c,
        other => other,
        _ => other,
    };
}
rite g(Ready: int) { match Ready { Ready => Ready, } }
-- tome model
expose tissue State { Ready, Done(int, int), }
expose rite plain() { }

== loops: E101 E101
-- tome main
rite f(x: [int]) {
    for x in x { x; vessel x = x; x; }
    for i in 0..i { i; }
    while x { vessel j = 1; j; break j; continue; }
    j;
    return x;
}

== closures: E101 E101
-- tome main
rite f(x: int) {
    vessel g = rite(y: int, z: x) { x + y + z };
    vessel h = rite(x: Missing) { x };
    y;
}

== every expression: E101 E101 E101 E101
-- tome main
graft other;
tissue T { a: int, b: int, }
rite f(a: int, b: T) -> int {
    a + b * a; a..b; a..=b; !a; -a; ~a; &a; *b; b.a; b.missing; b.f(a, b)[a](b)?; [a, b]; (a, b);
    T { a: a, b: missing };
    other::g(a).b; other::missing; other::g::a; missing::g;
    a = b; b.a = a; other::g; return a;
    1; 1.5; "a"; 'a'; true; #fff; 12px; 3ms;
    match a { _ => return b, }; if a { b } else { a };
    { a };
}
-- tome other
expose rite g(x: int) { }

== private and early names from a body: E104 E104 E103
-- tome main
graft other;
rite f() { other::hidden(); other::T::One; vessel x = late; vessel late = x; }
-- tome other
rite hidden() { }
tissue T { One, }

== builtins and the prelude: E101 E101
-- tome main
rite f(a: int, b: float, c: bool, d: char, e: str, g: void, h: never, i: Self, j: color, k: length, l: duration, m: text_style) {
    Ord; Eq; Copy; assert_eq(a, b); panic("no"); pulse(1); Ok(1); Err(2); Some(3); None; std; token;
    Result::Ok(1); Result::Err(1); Option::Some(1); Option::None; std::fmt::format("{}", a);
    std::collections::Vec::new(); io::println(a); io::missing; Vec::new();
}

== io can be shadowed: E101
-- tome main
rite f(io: int) { io; io::println(1); }
rite g() { io::println(1); }

== ambient outside a surface: E101 E101
-- tome main
rite f() { ambient(anything, at::all); }
-- tome other
rite f() { ambient(anything); }

== tokens: E101
-- tome main
expose token space.sm: length = 8px { dark = 9px; wide = base; };
token paper: Missing = #fff;
fossil base: length = 1px;

== a broken tome is not walked: E003 E101
-- tome main
graft other;
rite f() { missing; other::x(); }
rite broken( { }
-- tome other
expose rite x() { missing; }

== lesions of every kind in order: E003 E105 E101 E103 E104 E105
-- tome broken
rite x( { missing; }
rite y() { }
rite y() { }
-- tome main
graft other;
rite f() { missing; late; other::hidden; vessel late = 1; }
rite f() { }
-- tome other
rite hidden() { }

== names of the library that a tome declares: E101
-- tome main
rite io() { }
rite panic() { }
rite f() { io(); io::println("a"); panic(); }
rite g(io: int, Option: int) { io; Option; }
-- tome other
rite f() { io::println("a"); panic("b"); }

== the parts of a function tissue:
-- tome main
tissue A { }
tissue B { }
tissue C { }
rite f(run: fn(A, B) -> C) -> fn(C) -> fn(B) -> A { run; }

== several lesions at one place: E101 E101 E103 E104
-- tome main
graft other;
rite f() { g(first, second, third, other::hidden); vessel third = 1; }
rite g() { }
-- tome other
rite hidden() { }

== packages:
-- tome main
graft lib::part;
rite f() { part::go(); lib(); }
rite lib() { }
-- package lib
graft part;
expose rite top() { part::go(); }
-- package lib::part
expose rite go() { go(); }

== surfaces: E404 E101 E101
-- tome main
expose surface Card(title: str) { padding: token.space.unknown; Text("{title} {missing}") }
surface View(mode: int) {
    derived twice: int = mode + mode;
    vessel mut count = twice;
    ambient theme: int = mode { Text(ambient(theme)) }
    when width < 600px { Card(title: "a") style card.big { } }
    Missing(count)
}
token card.big: length = 1px;

== design tokens outside a surface:
-- tome main
token gap: length = 2px;
rite f() { token.gap; }
"""


def cases(text):
    """The projects of one group, as {name: (codes, [(kind, module, text)])}."""
    projects = {}
    for case in re.split(r"^== ", text, flags=re.M)[1:]:
        heading, *tomes = re.split(r"^-- ", case, flags=re.M)
        name, codes = heading.strip().split(":")
        if name in projects:
            raise ValueError(f"two cases are named {name}")
        entries = []
        for tome in tomes:
            entry, _, source = tome.partition("\n")
            kind, module = entry.split(" ")
            entries.append((kind, module, source))
        projects[name] = (codes.split(), entries)
    return projects


def standard_library(anatomy=False):
    """The bundled tomes in the order the driver adds them."""
    entries = [("std", path.stem, path) for path in sorted(STDLIB.glob("*.nc")) if path.stem != ANATOMY]
    if anatomy:
        entries.append(("tome", "std::ui::anatomy", STDLIB / f"{ANATOMY}.nc"))
    return entries


def whole_project(name):
    source = ROOT / name / "src"
    return [("tome", "::".join(path.relative_to(source).with_suffix("").parts), path)
            for path in sorted(source.rglob("*.nc"))]


KEYWORDS = set("""
rite culture extern tissue graft impl expose fossil vessel mut token surface derive for in as fn self return break
continue while if else match derived ambient when style true false
""".split())
ITEM = re.compile(r"^(?=(?:expose|rite|culture|extern|tissue|graft|impl|fossil|vessel|token|surface|derive)\b)", re.M)
IMPORT = re.compile(r"^((?:expose )*graft )([\w:]+)((?: as \w+)?;\n)", re.M)


def words(text):
    return [word for word in re.finditer(r"\b[^\W\d]\w*", text) if word[0] not in KEYWORDS]


def splice(text, match, replacement):
    return text[:match.start()] + replacement + text[match.end():]


def damage(entries, generator):
    """Change the names of a project once, and keep its syntax. It may find nothing to change."""
    entries = [(kind, module, source if isinstance(source, str) else source.read_text())
               for kind, module, source in entries]
    at = generator.randrange(len(entries))
    kind, module, text = entries[at]
    change = generator.choice(["rename", "rename", "rename", "hide", "copy", "retarget", "swap", "repeat"])
    if change == "swap":
        other = generator.randrange(len(entries))
        entries[at] = (kind, entries[other][1], text)
        if other != at:
            entries[other] = (entries[other][0], module, entries[other][2])
        return entries
    if change == "rename":
        names = sorted({word[0] for _, _, source in entries for word in words(source)})
        found = words(text)
        if found:
            text = splice(text, generator.choice(found), generator.choice(names))
    elif change == "hide":
        found = list(re.finditer(r"\bexpose ", text))
        if found:
            text = splice(text, generator.choice(found), "")
    elif change == "repeat":
        items = ITEM.split(text)[1:]
        if items:
            text += "\n" + generator.choice(items)
    else:
        found = [match for _, _, source in entries for match in IMPORT.finditer(source)]
        own = list(IMPORT.finditer(text))
        if change == "copy" and found:
            text = generator.choice(found)[0] + text
        elif change == "retarget" and own:
            graft = generator.choice(own)
            path = generator.choice([generator.choice(entries)[1], generator.choice(found)[2]])
            text = splice(text, graft, graft[1] + path + graft[3])
    entries[at] = (kind, module, text)
    return entries


def damaged_projects(bases, count=2000):
    generator = random.Random(11)
    whole = [whole_project("bootstrap"), whole_project("compiler")]
    projects = {}
    while len(projects) < count:
        # A whole program is large, so few of them are enough.
        entries = generator.choice(whole if len(projects) % 50 == 0 else bases)
        for _ in range(generator.randint(1, 3)):
            entries = damage(entries, generator)
        projects[f"damaged {len(projects)}"] = (None, entries)
    return projects


def groups(corpus):
    """Each group as {name: (codes, entries)}. The codes are None where no one wrote them down."""
    declarations, imports, scopes = cases(DECLARATIONS), cases(IMPORTS), cases(SCOPES)
    written = [entries for group in (declarations, imports, scopes, scopes) for _, entries in group.values()]
    library = standard_library()
    return {
        "declarations": declarations,
        "imports": imports,
        "scopes": scopes,
        "scopes with std": {name: (codes, entries + library) for name, (codes, entries) in scopes.items()},
        "standard library": {"std": ([], standard_library(anatomy=True))},
        "whole programs": {name: (None, whole_project(name) + library) for name in ("compiler", "bootstrap", "showcase")},
        "damaged projects": damaged_projects(written),
    } | {
        f"{group} with std": {f"file {path}": (None, [("tome", "main", path)] + library) for path in paths}
        for group, paths in corpus.items()
    }


def manifest(directory, projects):
    """Write a manifest for {name: [(kind, module, text or path)]}."""
    lines = []
    for index, (name, entries) in enumerate(projects.items()):
        lines.append(f"project {name}\n")
        for tome, (kind, module, source) in enumerate(entries):
            if isinstance(source, str):
                path = directory / f"{index}-{tome}.nc"
                path.write_bytes(source.encode())
                source = path
            lines.append(f"{kind} {module} {source}\n")
    path = directory / "manifest"
    path.write_text("".join(lines))
    return path
