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
graft std::io::read_all; graft std::io::read_to_string; graft std::io::write; graft std::io::write_bytes; graft std::io::read_bytes; graft std::env::args;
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


# What the checker reports, and what it leaves to a later version.
TYPES = """
== endless types: E201
-- tome main
rite a() {
    vessel mut x = None;
    x = Some(x);
}

== C signatures: E214 E214 E214 E214
-- tome main
extern "C" rite a(x: str) { }
extern "C" rite b() -> bool { return true; }
extern "C" rite c[T](x: int) { }
extern "C" rite main() { }
extern "C" rite d(x: int, y: int) -> int { return x + y; }
extern "C" rite e(x: int);

== unpacking: E201 E201 E201 E201
-- tome main
rite a() {
    vessel (a, b) = (1, 2, 3);
    vessel (c, (d, _)) = (1, 2);
    vessel (e, e) = (1, 2);
    vessel mut (f, (g, h)): (int, (str, bool)) = (1, ("", true));
    f = 2;
    g = 3;
    vessel (i, _) = b;
}

== templates: E201 E201 E201 E201 E201 E201 E201 E201 E201 E201
-- tome main
graft std::fmt;
rite a(x: int) -> str {
    vessel f = fmt::format;
    fmt::format(x);
    fmt::format();
    fmt::format("{x}");
    fmt::format("}", x);
    fmt::format("{} {}", x);
    fmt::format("{}", x, x);
    fmt::format("\\{\\} {{}} {}", x);
    fmt::format("{}", 1.5);
    if x == 1 { panic("{} {}", x, ""); }
    vessel y: int = fmt::format("{}", panic("never"));
    return fmt::format("{{{}}}", true);
}

== aliases: E201 E201 E201 E201
-- tome main
tissue P[A, B] = (A, B);
tissue Q = P[int];
tissue R = R;
tissue S = T;
tissue T = S;
tissue O[X] = Option;
tissue D[X] = (X, X, X, X, X, X, X, X);
tissue E[X] = D[D[D[X]]];
tissue F = E[E[int]];
rite a(x: P[int, str], y: O[int], z: F) -> P[str, int] { return (x, y); }

== long aliases: E201
-- tome main
ALIASES

== fields: E201 E201 E206 E205 E205 E201 E206 E201 E201 E201 E206 E201
-- tome main
tissue A[T] { x: T, y: int, }
tissue B { z: int, z: str, }
tissue C { One, }
rite a(p: A[str], b: B) {
    (1, 2).x;
    p.w;
    A { };
    A { x: 1, x: 2, y: 3 };
    A { x: 1, y: 2, q: 4 };
    C { };
    A { x: 1, y: "" };
    b.z;
    B { z: 1 };
    match p {
        A { x: k, x: l, r: m } => 1,
        _ => 2,
    };
    match 1 { C { } => 1, _ => 2, };
    match p { B { z: _ } => 1, _ => 2, };
}

== payloads: E201 E201 E201 E201 E201 E201
-- tome main
tissue A { None, One(int), Two(int, str), }
rite a(x: A, y: Option[int]) -> int {
    match x { A::None(n) => 1, _ => 2, };
    match x { A::One => 1, _ => 2, };
    match x { A::Two(p) => 1, _ => 2, };
    match y { Some(p, p) => 1, None => 2, };
    return match x { A::Two(p, p) => p, A::One(p) => p, A::None => 0, };
}

== propagation: E201 E201 E201 E201
-- tome main
vessel g = Some(1)?;
rite a(x: Option[int], y: Result[int, str]) -> Option[str] {
    vessel z = x? + 1;
    y?;
    z?;
    vessel w = rite() { x? };
    return None;
}

== bounds: E213 E213 E213 E213 E201 E213 E213
-- tome main
graft Show { rite show(&self) -> str; }
graft Pair[A] { rite pair(&self) -> A; }
graft Items { tissue Item; rite next(&mut self) -> Option[Item]; }
rite a[T: int](x: T) { }
rite b[T: Pair](x: T) { }
rite c[T: Show](x: T) -> str { x.hide(); return x.show(); }
rite d[T: Items](mut_x: &mut T) -> T::Item { return mut_x.next(); }
rite e[T: Items](x: &mut T) -> Option[T::Item] { return x.next(); }
rite f[T: Items](x: T) -> T::Other { return x; }
rite g[T: Ord, U: Eq](x: T, y: T, z: U) -> bool { return x < y && x == y && z == z; }
rite h() { c(1); g(1, 2, true); g(true, true, 1); }

== copies: E202 E202 E202 E202 E202 E202 E202 E213
-- tome main
graft other::O;
graft std::collections::Vec;
derive Copy for A;
derive Copy for A;
derive Copy for B;
derive Copy for C;
derive Copy for D[int];
derive Copy for O;
derive Copy for int;
derive Copy for E;
derive Copy for G;
tissue A[T] { x: T, y: (int, [bool; 2]), }
tissue B { z: Vec[int], a: ~int, }
tissue C { One(B), Two, }
tissue D[T] { x: T, }
tissue E { x: A[int], y: Option[&str], }
tissue G { x: Option[~G], }
rite a[T: Copy](x: T) { }
rite b() { a(E { x: A { x: 1, y: (1, [true, true]) }, y: None }); a(B { z: Vec::new(), a: ~1 }); }
-- tome other
expose tissue O { x: int, }

== associated tissues: E212 E212 E212 E201
-- tome main
graft one;
graft two;
graft items::Iterator;
graft items::S;
rite a[T: Iterator](x: T) -> Option[T::Item] { return None; }
rite b(s: S) {
    a(s);
    for i in s { }
    s.next();
}
-- tome items
expose graft Iterator { tissue Item; rite next(&mut self) -> Option[Item]; }
expose tissue S { x: int, }
-- tome one
graft items::Iterator;
graft items::S;
impl Iterator for S { tissue Item = int; rite next(&mut self) -> Option[int] { return Some(self.x); } }
-- tome two
graft items::Iterator;
graft items::S;
impl Iterator for S { tissue Item = str; rite next(&mut self) -> Option[str] { return Some(self.x); } }
rite c(s: S) { for i in s { vessel j: str = i; } }

== places: E201 E201 E201 E201 E201 E201 E201 E201 E201 E201 E201 E201 E201 E201
-- tome main
tissue T { x: int, y: [int; 3], }
vessel g = 1;
expose vessel mut h = 1;
rite f() -> T { return T { x: 1, y: [1, 2, 3] }; }
rite a(t: T, s: &T, m: &mut T, v: &mut [int], o: ~T) {
    1 = 2;
    g = 2;
    h = 2;
    t.x = 1;
    s.x = 1;
    m.x = 1;
    m.y[0] = 1;
    m.y[0..2] = v;
    *s = f();
    *m = f();
    f().x = 1;
    o.x = 1;
    vessel mut p = ~f();
    p.x = 1;
    p.y["a"] = 1;
    p.x[0] = 1;
    &mut 1;
    &mut t;
    &mut m.x;
    *1;
    *1 = 1;
    vessel q: &mut T = m;
}

== operators: E201 E201 E201 E201 E201 E201 E201 E201 E201 E201 E201 E201 E201 E201 E201 E201
-- tome main
graft std::collections::Vec;
tissue T { x: int, }
rite a(t: T, v: Vec[int], c: char) {
    t == t;
    v == v;
    true < false;
    c < 'a';
    #fff == #fff;
    #fff < #000;
    "a" + "b";
    1 ++ 2;
    v ++ v;
    -"a";
    -1.5;
    !1;
    1 + 1.5;
    1 && true;
    1..2.5;
    v[true];
    1[0];
    if 1 { }
    while "" { }
    vessel e = [];
    vessel n = None;
    n == n;
}

== graft declarations: E211 E211 E201
-- tome main
graft A { rite a(&self); rite a(&self); }
graft B { rite b(self: int); }
graft C { rite c(x: int); }
graft D { rite d(&self) -> Option; }
graft E { tissue Item; rite e(&self) -> Option; }
graft F[T: Missing] { rite f(&self, x: T); }
graft Missing { }
impl E for int { tissue Item = str; rite e(&self) -> Option[str] { return None; } }
impl A for int { }
rite a() { vessel x = 1; vessel y: Option[int] = x.e(); }

== implementations: E211 E211 E210 E211 E211 E211 E211 E210 E211 E211 E211 E211 E211
-- tome main
graft A[T] { tissue U; tissue V; rite a(&self, x: T) -> U; rite b(self); }
tissue S[T] { x: T, }
impl S for int { }
impl A for int { }
impl A[int] for str { tissue U = int; tissue V = int; rite a(&self, x: int) -> int { return x; } rite b(self) { } }
impl A[str] for str { tissue U = int; tissue V = int; }
impl A[int] for bool { tissue U = int; tissue W = int; }
impl[T] A[T] for S[T] {
    tissue U = T;
    tissue U = T;
    tissue V = T;
}
impl A[int] for char {
    tissue U = int;
    tissue V = S[int];
    rite c(&self) { }
    rite b(self) { }
    rite b(self) { }
}
impl A[int] for float {
    tissue U = int;
    tissue V = int;
    rite a(&self, x: str) -> int { return 1; }
    rite b[T](self) { }
}
impl A[int] for S[bool] {
    tissue U = int;
    tissue V = int;
    rite a(x: int) -> int { return 1; }
}

== implementations for receivers without their arguments: E210 E210 E210 E210
-- tome main
graft A { rite a(self); }
graft B { rite b(self); }
graft C { rite c(self); }
graft D { rite d(self); }
impl A for Option { rite a(self) { } }
impl A for Result { rite a(self) { } }
impl A for Option { rite a(self) { } }
impl B for Option { rite b(self) { } }
impl B for Option[int] { rite b(self) { } }
impl C for Result[int, str] { rite c(self) { } }
impl C for Result { rite c(self) { } }
impl C for Option[Option] { rite c(self) { } }
impl[T] D for Option[Option[T]] { rite d(self) { } }
impl D for Option[Option] { rite d(self) { } }

== inherent methods: E210 E201 E201 E201 E201 E201
-- tome main
tissue S[T] { x: T, }
impl S[int] { rite a(&self) -> int { return self.x; } }
impl S[str] { rite a(&self) -> str { return self.x; } }
impl[T] S[T] { rite a(&self) { } rite b(&mut self, x: T) { self.x = x; } rite c(self: int) { } rite d[U](self, u: U) -> (T, U) { return (self.x, u); } rite e(x: int) { } }
impl int { rite f(&self) { } }
rite a(s: S[int], t: S[str]) {
    vessel x: str = s.a();
    vessel y: str = t.a();
    s.b(1);
    vessel mut u = s;
    u.b(1);
    u.b("");
    vessel z: (int, bool) = u.d(true);
    vessel w: (int, bool) = t.d(true);
    t.missing();
}

== generic methods: E201 E213
-- tome main
graft Show { rite show(&self) -> str; }
impl Show for int { rite show(&self) -> str { return "int"; } }
impl[T: Show] Show for Option[T] { rite show(&self) -> str { return match *self { Some(x) => "some", None => "none", }; } }
impl Show for bool { rite show(&self) -> str { return "bool"; } }
tissue S { x: int, }
impl S { rite put[T: Show, U: Eq](&self, x: T, y: U) -> T { return x; } }
rite a(s: S) -> str {
    s.put(1, true);
    s.put("", 1);
    s.put(true, #fff);
    Some(1).show();
    Some("").show();
    vessel x: str = s.put(Some(Some(2)), 'a');
    return 1.show() ++ true.show();
}

== design tokens: E201 E201 E201 E201 E201 E201 E201 E201 E201
-- tome main
expose token a: color = #fff { dark = #000; dark = 1; };
token b: int = 1;
token c: length = 1px + 2px;
token d: text_style = { size: 1px, weight: 400, leading: 1, font: "a" } { dark = { size: 1, size: 2, other: 3, leading: 1.5 }; };
token e: text_style = #fff;
token f: duration = "a";

== missing patterns: E401 E401 E401 E401 E401 E401 E401 E401 E401 E401 E401 E401 E401
-- tome main
graft std::collections::Vec;
tissue P { a: Option[int], b: bool, }
tissue E[T] { One(T), Two(T, P), Three, }
rite a(i: int, f: float, s: str, c: char, k: color, p: P, e: E[Vec[int]], t: (bool, Option[E[int]])) {
    match i { 0 => 1, 1 => 1, -1 => 1, };
    match f { 0.0 => 1, 1.0 => 1, -2.5 => 1, };
    match s { "" => 1, "0" => 1, "x\\n\\"" => 1, };
    match c { 'a' => 1, 'b' => 1, '\\n' => 1, 'é' => 1, };
    match k { #000 => 1, };
    match p { P { a: None } => 1, P { a: Some(1), b: true } => 1, P { a: Some(_), b: false } => 1, };
    match e { E::One(_) => 1, E::Three => 1, };
    match e { E::Two(_, P { b: true }) => 1, E::One(_) => 1, E::Three => 1, };
    match t { (true, _) => 1, (false, Some(E::One(1))) => 1, (_, None) => 1, };
    match (i, true) { (1, true) => 1, (_, false) => 1, };
    match (s, ("a", 'b')) { ("a\\t\\\\", ("", _)) => 1, };
    match (i,) { (3,) => 1, };
    match () { };
}

== covered patterns: W402 W402 W402 W402
-- tome main
tissue E { One, Two(bool), }
rite a(e: E, i: int, u: (), r: Result[int, str]) -> int {
    match e { E::One => 1, E::Two(true) => 2, E::Two(false) => 3, _ => 4, };
    match i { 1 => 1, 1 => 2, n => 3, _ => 4, };
    match u { () => 1, };
    match r { Ok(1) => 1, Err(_) => 2, Ok(n) => n, };
    return match (e, i) { (E::One, _) => 1, (E::Two(x), 1) => 2, (E::Two(_), _) => 3, (E::One, 5) => 4, };
}

== endless tissues: E401 E401
-- tome main
tissue L { Next(~L), }
tissue M { Next(M), }
tissue N { End, Next(N), }
rite a(l: L, m: Option[M], n: N) {
    match l { };
    match m { None => 1, };
    match n { N::Next(N::Next(_)) => 1, N::End => 1, };
}

== results of blocks: E201 E201 E201 E201 E201 E201 E201 E201
-- tome main
rite a(x: bool) -> int { if x { return 1; } }
rite b(x: bool) -> int { if x { return 1; } else { return 2; } }
rite c(x: bool) -> int { if x { 1 } else { "" } }
rite d(x: bool) -> int { if x { 1 } else { panic("") } }
rite e() -> int { }
rite f() -> int { while true { return 1; } }
rite g(x: Option[int]) -> int { match x { Some(y) => return y, None => panic(""), } }
rite h(x: bool) -> str { return if x { "" } else if x { "a" } else { 1 }; }
rite i() -> int { vessel x = rite(y: int) { y + 1 }; return x(1); }
rite j() { return 1; }
culture k { return 1; }

== bit operators: E201 E201
-- tome main
rite a(x: int) -> int {
    vessel f = rite(b: int, c: int) { b & c << 1 };
    x & 1.5;
    "" >> x;
    return x & 1 | x ^ 2 & f(x, 3) << 1 + x >> 1;
}

== generalized values: E201 E201
-- tome main
rite id[T](x: T) -> T { return x; }
rite a() {
    vessel f = id;
    f(1);
    f("");
    vessel n = None;
    vessel x: Option[int] = n;
    vessel y: Option[str] = n;
    vessel p = (n, [n]);
    vessel mut m = None;
    m = Some(1);
    m = Some("");
    vessel g = Some;
    g(1);
    g("");
    n = 1;
}

== pulses: E407 E201 E407 E201
-- tome main
graft std::ui;
rite a(p: pulse[int]) {
    vessel q = pulse(1);
    p + q;
    -p;
    p = 1;
    ui::spawn(rite() { p = 2 });
    ui::spawn(rite() { p = ""; });
    ui::spawn(rite() { vessel r = rite() { p = 3 }; });
    if p { }
}

== deferred:
-- tome main
graft std::collections::Map;
graft std::collections::Set;
graft std::collections::Vec;
rite a(x: [int; 2], m: Map[int, str], z: Set) {
    vessel u;
    vessel v = m.values();
    for i in m { }
    for i in &x { }
    vessel w: Vec = 1;
}
rite b[T](x: T) { x.y; }
impl int { rite f(&self) { } }

== collections: E201 E201 E201 E201
-- tome main
graft std::collections::Map;
graft std::collections::Queue;
graft std::collections::Set;
graft std::collections::Vec;
rite a(shared: &Vec[int]) {
    vessel mut v = Vec::new();
    v.push(1);
    v.push("");
    shared.push(1);
    shared.get(0);
    vessel mut m = Map::new();
    m.insert("a", v.pop());
    m.get(1);
    vessel mut s = Set::new();
    s.insert(1);
    s.contains(1) && s.is_empty();
    vessel mut q = Queue::new();
    q.push(1.5);
    vessel x: Option[&int] = q.peek();
    vessel t = " a ".trim().uppercase().split(",");
    vessel b: Option[int] = "a".byte_at(0);
    vessel n: Option[str] = "a".slice(0, t.len());
    vessel p: Option[int] = "1".parse();
}

== conversions: E201 E201 E201
-- tome main
rite a(n: int, x: float, r: &int, o: ~float, m: &mut float) {
    vessel b: float = n.to_float() + r.to_float() + 2.to_float();
    vessel c: int = x.to_int() + o.to_int() + m.to_int() + (1.5).to_int();
    vessel d: int = n.to_float();
    x.to_float();
    n.to_int();
    "1".to_int();
    n.to_float(1);
    vessel e: float = x.to_int();
}

== own-conversions: E212 E201 E212
-- tome other
expose graft Convert { rite to_float(&self) -> str; }
impl Convert for int { rite to_float(&self) -> str { return ""; } }
-- tome main
graft other::Convert;
graft First { rite to_int(&self) -> str; }
graft Second { rite to_int(&self) -> str; }
impl First for float { rite to_int(&self) -> str { return ""; } }
rite a(n: int, r: &int, o: ~int, x: float) {
    vessel b: str = n.to_float() ++ r.to_float() ++ o.to_float() ++ x.to_int();
    vessel c: float = n.to_float();
    vessel d: int = x.to_int();
}
impl Second for float { rite to_int(&self) -> str { return ""; } }
"""
# A name can be an alias of the next, up to a limit.
TYPES = TYPES.replace("ALIASES", "\n".join(f"tissue A{index} = A{index + 1};" for index in range(65)) + "\ntissue A65 = int;")
# These need the standard library.
STD_TYPES = """
== text-from-bytes: E201 E201 E201 E201
-- tome main
graft std::collections::Vec;
graft std::str::from_bytes;
rite a(bytes: &Vec[int], own: Vec[int], more: Vec[str]) -> Result[str, str] {
    vessel b: str = from_bytes(bytes)?;
    vessel c: Result[str, str] = std::str::from_bytes(&own);
    vessel d: str = from_bytes(bytes);
    from_bytes(own);
    from_bytes(&more);
    from_bytes();
    return from_bytes(bytes);
}

== own-from-bytes:
-- tome str
graft std::collections::Vec;
expose rite from_bytes(bytes: &Vec[int]) -> int { return bytes.len(); }
-- tome main
graft std::collections::Vec;
graft str;
graft Bytes { rite from_bytes(&self) -> int; }
impl Bytes for int { rite from_bytes(&self) -> int { return 2; } }
rite a(bytes: &Vec[int]) -> int { return str::from_bytes(bytes) + (1).from_bytes(); }
"""
# What the check of moves and borrows reports, and which bodies it leaves out.
OWNERSHIP = """
== moves: E301 E301 E301 E301 E301 E301 E301 E301 E302 E303 E301 E301 E301
-- tome main
graft std::collections::Vec;
tissue P { a: Vec[int], b: Vec[int], c: int, }
rite take(x: Vec[int]) { }
rite make() -> P { return P { a: Vec::new(), b: Vec::new(), c: 1 }; }
rite a(x: Vec[int]) { take(x); take(x); }
rite b(x: Vec[int], y: bool) { if y { take(x); } else { x.len(); } take(x); }
rite c(x: Vec[int]) { while true { take(x); } }
rite d(x: Vec[int]) { for i in 0..3 { if i == 1 { break; } take(x); } }
rite e() { vessel p = make(); take(p.a); take(p.b); p.c; take(p.a); vessel q = p; q; }
rite f() { vessel mut p = make(); take(p.a); p.a = Vec::new(); take(p.a); vessel q = p; q; }
rite g() { vessel mut p = make(); vessel q = p; p.a = Vec::new(); q; }
rite h(y: bool) { vessel x: int; if y { x; } vessel mut z: Vec[int]; z = Vec::new(); z; }
rite i(x: Vec[int]) { vessel mut y = x; y = x; }
rite j(x: Vec[int], y: Option[int]) { match y { Some(_) => take(x), None => { }, }; take(x); }
rite k(x: Vec[int]) -> Vec[int] { if x.len() == 1 { return x; } take(x); return x; }

== unread vessels: E303 E303 E303 E303 E303
-- tome main
rite a(p: int) {
    vessel x = 1;
    vessel _y = 2;
    vessel mut z = 3;
    z = 4;
    fossil N: int = 5;
    vessel (q, _r, s) = (1, 2, 3);
    s;
    for i in 0..2 { vessel x = i; }
    vessel w = 1;
    return;
}

== loans: E304 E305 E305 E305 E304 E304 E305 E304 E304 E304 E305 E305 E303 E304
-- tome main
graft std::collections::Vec;
tissue P { a: int, b: Vec[int], }
rite see(x: &int) { }
rite set(x: &mut int, y: int) { }
rite two(x: &mut int, y: &int) { }
rite take(x: Vec[int]) { }
rite a() { vessel mut x = 1; vessel r = &x; x = 2; see(r); }
rite b() { vessel mut x = 1; vessel r = &mut x; x; set(r, 1); x; }
rite c() { vessel mut x = 1; two(&mut x, &x); set(&mut x, x); }
rite d() { vessel mut v = Vec::new(); v.push(v.len()); vessel r = v.get(0); v.push(1); r; }
rite e() { vessel mut p = P { a: 1, b: Vec::new() }; vessel r = &p.a; p.a = 2; p.b.push(1); see(r); }
rite f() { vessel mut p = P { a: 1, b: Vec::new() }; vessel r = &mut p; r.a = 1; p.a; r.b.push(2); p; }
rite g(v: Vec[int]) { vessel r = &v; take(v); r.len(); }
rite h() { vessel mut x = 1; vessel mut y = 2; vessel mut r = &x; if x == y { r = &y; } y = 3; see(r); x = 4; }
rite i() { vessel mut x = 1; while x < 3 { vessel r = &mut x; set(r, 2); } x = 4; }
rite j() { vessel mut a = [1, 2]; vessel r = &a[0]; a[1] = 3; see(r); }
rite k() { vessel mut a = 1; vessel mut b = 2; vessel l = [&mut a, &mut b]; a = 3; set(l[0], 1); b = 4; set(l[1], 1); }
rite l() { vessel mut a = 1; vessel mut b = 2; vessel t = (&a, &b); vessel (p, q) = t; a = 3; see(p); b = 3; }

== borrows that outlive: E306 E306 E306 E306 E306 E306 E306 E306 E306
-- tome main
graft std::collections::Vec;
tissue P { a: &int, b: &int, }
rite pick(x: &int, y: &int) -> P { return P { a: x, b: y }; }
rite a() -> &int { vessel x = 1; return &x; }
rite b(x: int) -> &int { return &x; }
rite c(x: &int) -> &int { return x; }
rite d() { vessel r = &1; { vessel x = 1; vessel mut q = r; q = &x; q; }; r; }
rite e() -> &int { vessel x = 1; vessel mut r = &x; { vessel y = 2; r = &y; }; return r; }
rite f(x: &'a int, y: &'b int) -> &'a int { if *x == 1 { return y; } return x; }
rite g(x: &'a int, y: &'b int, z: &'static int) -> &'a int { if *x == 1 { return y; } else if *x == 2 { return z; } return x; }
rite h() -> P { vessel x = 1; vessel y = 2; return pick(&x, &y); }
rite i(x: &int) -> P { vessel y = 2; vessel p = P { a: x, b: &y }; return p; }
rite j() -> &str { return &("a" ++ "b"); }
rite k(x: &int) -> &int { return match *x { 1 => x, _ => &*x, }; }

== results of calls: E304 E304 E306 E301 E304
-- tome main
rite one(x: &int) -> &int { return x; }
rite both(x: &'a int, y: &'a int, z: &int) -> &'a int { return x; }
rite set(x: &mut int) { }
rite a() { vessel mut x = 1; vessel r = one(&x); x = 2; *r; }
rite b() { vessel mut x = 1; vessel mut y = 2; vessel mut z = 3; vessel r = both(&x, &y, &z); z = 1; y = 1; *r; }
rite c() { vessel r = one(&(1 + 2)); *r; }
rite d() -> &int { vessel x = 1; return one(one(&x)); }
rite e(x: &mut int) { vessel y = &mut *x; set(y); set(x); set(y); }
rite f() { vessel mut x = 1; set(&mut x); vessel r = one(&x); set(&mut x); *r; }

== methods and loans: E301 E301 E305 E306
-- tome main
graft std::collections::Vec;
tissue S { x: int, v: Vec[int], }
impl S {
    rite get(&self) -> &int { return &self.x; }
    rite put(&mut self, y: int) { self.x = y; }
    rite eat(self) -> Vec[int] { return self.v; }
}
rite make() -> S { return S { x: 1, v: Vec::new() }; }
rite a() { vessel mut s = make(); vessel r = s.get(); s.put(1); *r; s.put(s.x); s.put(*s.get()); }
rite b() { vessel s = make(); s.eat(); s.get(); s.eat(); }
rite c() { vessel mut s = make(); (&mut s).put(1); vessel r = &mut s; r.put(2); s.get(); r.put(3); }
rite d(s: &S) -> &int { return s.get(); }
rite e() -> &int { vessel s = make(); return s.get(); }

== bodies left out: E303
-- tome main
graft std::collections::Vec;
vessel g = 1;
rite a(x: &Vec[int]) { vessel y = Some(x); y; }
rite b(x: &Vec[int]) -> Option[&int] { vessel y = x.get(0)?; return Some(y); }
rite c() { vessel f = rite() { 1 }; f(); }
rite d(x: &~int) { *x; }
rite e(v: Vec[Vec[int]]) { vessel w = v[0]; w; }
rite f(x: &mut Vec[&int]) { vessel y = 1; x.push(&y); }
rite h() { vessel x = None; }
rite i() { vessel mut x = 1; vessel r = if x == 1 { &x } else { &x }; x = 2; r; }
culture k { vessel x = 1; vessel y = x; }

== paths: E301 E301 E301 E305
-- tome main
graft std::collections::Vec;
tissue A { x: Vec[int], y: B, }
tissue B { z: Vec[int], w: (Vec[int], int), }
rite take(x: Vec[int]) { }
rite see(x: &Vec[int]) { }
rite a(p: A) { take(p.y.z); see(&p.x); see(&p.y.z); p.y; }
rite b(p: A) { match p { A { x, y: B { z: k, w: (l, m) } } => { take(l); }, }; p.x; }
rite c(p: A) -> int { return match p { A { x, y: B { z, w: (_, m) } } => m + x.len() + z.len(), }; }
rite d(p: A) { vessel mut q = p; vessel r = &mut q.y.z; q.x.push(1); q.y.z.push(2); r.push(3); q.y = B { z: Vec::new(), w: (Vec::new(), 1) }; }

== collections in records and lists: E301 E301 E301 E301
-- tome main
graft std::collections::Vec;
graft std::collections::Map;
tissue P { a: Vec[int], b: Vec[int], c: Map[str, Vec[int]], }
tissue T { inner: Vec[T], }
rite take(x: Vec[int]) { x; }
rite a(p: P) { take(p.a); take(p.b); take(p.a); }
rite b(p: P) { take(p.a); vessel q = p; q; }
rite c(p: P) { vessel mut all: Vec[P] = Vec::new(); all.push(p); take(p.a); all; }
rite d(x: Vec[int]) { vessel mut rows: Vec[Vec[int]] = Vec::new(); rows.push(x); rows.push(x); rows; }
rite e(p: &mut P) { p.a.push(1); p.a = Vec::new(); p.a[0] = 2; p.c.insert("a", Vec::new()); }
rite f(p: &mut P) { take(p.a); }
rite g(p: &P) { vessel x = p.a; x; }
rite h(v: Vec[Vec[int]]) { take(v[0]); }
rite i(v: &mut Vec[P]) { v[0].a.push(1); take(v[0].a); }
rite j(t: T) { vessel mut u = t; vessel v = u.inner.pop(); v; u; }

== decided branches: E301 E301 E301 E301 E301
-- tome main
graft std::collections::Vec;
rite take(x: Vec[int]) -> bool { return true; }
rite a(x: Vec[int]) { if true { take(x); } else { } x.len(); }
rite b(x: Vec[int]) { if false { take(x); } x.len(); }
rite c(x: Vec[int]) { false && take(x); true || take(x); true && take(x); x.len(); }
rite d(x: Vec[int], y: bool) { y && take(x); x.len(); }
rite e(x: Vec[int]) { while false { take(x); } x.len(); while true { continue; } x.len(); }
rite f(x: Vec[int]) { take(x) || x.is_empty(); take(x); }
"""

# What each program below opens with. Every line is one program.
LOWERING_IMPORTS = """\
graft std::collections::Vec;
graft std::collections::Map;
graft std::collections::Set;
graft std::collections::Queue;
graft std::io;
graft std::fmt;
"""

# Programs with a MIR.
LOWERED = r"""
rite a[T](x: T) -> T { return x; } rite b[T](x: T) -> T { return x; } rite main() { io::println(b(a(b(1.5)))); io::println(b(a(1))); }
rite main() { vessel a = 0.30000000000000004; vessel b = 1.7976931348623157; vessel c = 2.2250738585072014; vessel d = 123456789012.34567; a; b; c; d; }
rite main() { vessel mut v: Vec[(int, int)] = Vec::new(); v.push((1, 2)); v[0] = (3, 4); }
rite f(v: &mut Vec[(int, int)]) { v[0] = (3, 4); } rite main() { vessel mut v: Vec[(int, int)] = Vec::new(); v.push((1, 2)); f(&mut v); }
rite main() { vessel mut v: Vec[Option[int]] = Vec::new(); v.push(None); v[0] = Some(1); }
rite f[T](x: T) -> ~T { return ~x; } rite main() { f(1); f("a"); f((1, 2)); }
rite f(g: fn(int) -> int) -> int { return g(1); } rite h(g: fn(int) -> int) -> int { return f(g); } rite a(x: int) -> int { return x; } rite main() { h(a); }
rite a(g: fn(int) -> int) -> fn(int) -> int { return g; } rite main() { }
rite main() { vessel m: Map[bool, int] = Map::new(); m; }
rite main() { vessel m: Set[bool] = Set::new(); m; }
rite main() { vessel m: Queue[bool] = Queue::new(); m; }
rite f(m: ~Map[bool, int]) { } rite main() { }
rite f(x: &mut ~Vec[int]) { } rite main() { }
rite f(x: &~str) { } rite main() { }
rite main() { vessel x = 'a' == 'b'; vessel y = 1.5 != 2.5; x; y; }
rite main() { io::println([1]); }
fossil A: int = -(1); rite main() { io::println(A); }
fossil A: int = -9223372036854775808; rite main() { io::println(A); }
fossil A: float = -1.5; rite main() { io::println(A); }
rite main() { vessel x = ~1; io::println(*x); }
rite f(x: &~int) { io::println(**x); } rite main() { }
rite f(x: ~int) -> int { return *x; } rite main() { }
rite f(x: ~Vec[int]) -> Vec[int] { return *x; } rite main() { }
rite f(x: &mut Vec[int]) { *x = Vec::new(); } rite main() { }
tissue E { A(int), B, C(int, bool), D((int, int)), } rite main() { vessel e = E::C(1, true); e; }
tissue E { A(int), B, C(int, bool), D((int, int)), } rite main() { vessel e = E::A(1); e; }
tissue E { A(int), B, C(int, bool), D((int, int)), } rite main() { vessel e = E::D((1, 2)); e; }
tissue E { A(int), B, C(int, bool), D((int, int)), } rite main() { vessel e = E::A(1); vessel y = match e { E::A(1) => 1, _ => 2, }; y; }
tissue E { A(int), B, C(int, bool), D((int, int)), } rite main() { vessel e = Some(E::B); vessel y = match e { Some(E::B) => 1, _ => 2, }; y; }
rite f(x: Option[int]) -> int { return match x { Some => 1, None => 2, }; } rite main() { }
rite f(x: Option[int]) -> int { return match x { Some(1) => 1, _ => 2, }; } rite main() { }
rite f(x: Option[(int, int)]) -> int { return match x { Some((1, a)) => a, _ => 2, }; } rite main() { }
rite f(x: Result[int, str]) -> int { return match x { Ok(a) => a, Err(_) => 2, }; } rite main() { }
rite f() -> int { return match f() { 1 => 1, x => x, }; } rite main() { }
rite f(x: bool) -> int { return match x { true => 1, false => 2, }; } rite main() { }
rite f(x: int) -> int { return match x { -1 => 1, 1 => 2, _ => 3, }; } rite main() { }
rite f(x: ()) -> int { return match x { () => 1, }; } rite main() { }
graft A { rite a(self) -> int; } impl A for int { rite a(self) -> int { return 1; } } impl A for str { rite a(self) -> int { return 1; } } rite f[T: A](x: T) -> int { return x.a(); } rite main() { f(1); f(""); }
graft A { rite a(self) -> int; } impl A for Vec[int] { rite a(self) -> int { return 1; } } rite f(x: Vec[int]) -> int { return x.a(); } rite main() { }
graft A[T] { rite a(self) -> T; } impl A[int] for int { rite a(self) -> int { return 1; } } rite f[T: A[int]](x: T) -> int { return x.a(); } rite main() { f(1); }
rite f(x: ~[int; 2]) { } rite main() { }
rite f(x: ~(int, int)) { } rite main() { }
rite f(x: ~Option[int]) { } rite main() { }
rite f(x: &mut float) { *x = 1.5; } rite main() { }
rite f() -> int { while true { if true { return 1; } } return 2; } rite main() { }
rite main() { io::read_all(); io::read_line(); io::eprintln("a"); io::print("b"); }
rite f(x: Vec[bool]) { } rite main() { }
rite f(x: Vec[()]) { } rite main() { }
tissue P { a: Map[int, int], } rite f(x: P) { x; } rite main() { }
tissue P { a: &int, } rite f(x: P) { x; } rite main() { }
tissue P { a: &mut int, } rite f(x: P) { *x.a = 1; } rite main() { }
tissue P[T] { a: T, } rite f(x: P[int]) { x.a; } rite main() { }
tissue P { a: P, } rite f(x: P) { x.a; } rite main() { }
rite main() { vessel x = (); x; }
rite f() -> () { return (); } rite main() { f(); }
rite main() { vessel mut p = 1; vessel mut q = 2; vessel mut a = [&mut p]; a[0] = &mut q; *a[0] = 1; }
rite f(a: [&mut int; 2], b: &mut int) { vessel mut c = a; c[1] = b; *c[0] = 1; } rite main() { }
rite f(a: Vec[int], i: int) { vessel mut c = a; c[i] = 1; c; } rite main() { }
rite f(a: &mut Vec[int], i: int) { a[i] = 1; } rite main() { }
rite f(a: ~Vec[int], i: int) { vessel mut c = a; c[i] = 1; c; } rite main() { }
rite f(a: ~Vec[int]) { vessel mut c = a; c.push(1); c.pop(); c.get(0); c.len(); c[0]; c.is_empty(); } rite main() { }
rite f(a: ~Vec[int]) { a.is_empty(); } rite main() { }
rite f(a: Vec[int]) { a.is_empty(); } rite main() { }
rite f(a: Map[int, int]) { a.is_empty(); } rite main() { }
rite f(a: Queue[int]) { a.is_empty(); } rite main() { }
rite f(a: str) { a.is_empty(); } rite main() { }
rite f(a: ~str) { a.len(); a.trim(); } rite main() { }
rite f(a: &~str, b: &~str) -> bool { return **a == **b; } rite main() { }
rite f(a: &int, b: &int) -> bool { return *a == *b; } rite main() { }
rite f() -> int { return if true { panic("a") } else { 1 }; } rite main() { }
rite f() -> int { return if true { 2 } else { panic("a") }; } rite main() { }
rite f() -> int { panic("a"); } rite main() { }
rite f(x: Option[int]) -> int { return match x { Some(a) => a, None => return 3, }; } rite main() { }
rite f(x: Option[int]) -> int { return match x { Some(a) => a, None => panic("b"), }; } rite main() { }
rite f(x: Result[int, str]) -> Result[str, str] { vessel y = x?; y; return Ok(""); } rite main() { }
rite f(x: Result[int, str]) -> Result[void, str] { x?; return Ok(()); } rite main() { }
rite f(x: Result[(int, int), str]) -> int { return match x { Ok((a, _)) => a, Err(e) => e.len(), }; } rite main() { }
rite f(x: Option[(int, int)]) -> Option[int] { vessel (a, b) = x?; b; return Some(a); } rite main() { }
rite f(x: Result[int, int]) -> Result[int, int] { return Ok(x?); } rite main() { }
rite f(x: (int, (str, bool))) { vessel (a, (b, _)) = x; a; b; } rite main() { }
rite f(x: &mut int) { vessel y = &mut *x; *y = *y + 1; } rite main() { }
rite f(x: &mut int) { vessel y = &*x; *y; } rite main() { }
rite f(x: &mut ~Vec[int]) { x.push(1); *x = ~Vec::new(); } rite main() { }
rite g[T](x: &mut T) { } rite f(x: &mut ~Vec[int]) { g(x); } rite main() { }
tissue P { a: int, } rite f(x: &mut P) { x.a = 1; } rite g(x: P) { vessel mut y = x; y.a = 2; f(&mut y); y; } rite main() { }
tissue Q { b: P, } tissue P { a: int, } rite f(x: &mut Q) { x.b.a = 1; } rite main() { }
tissue Q { b: P, } tissue P { a: int, } rite f(x: Q) { vessel mut y = x; y.b.a = 1; y; } rite main() { }
tissue P { a: int, } rite f(x: &mut P) { *x = P { a: 1 }; } rite main() { }
tissue P { a: int, } rite f(x: ~P) -> int { return x.a; } rite main() { }
tissue P { a: int, } rite f(x: ~P) { vessel mut y = x; y.a = 1; y; } rite main() { }
tissue P { a: (int, str), } rite f(x: P) { x.a; } rite main() { }
tissue P { a: fn(int) -> int, } rite f(x: P) { x; } rite main() { }
tissue P { a: [int; 2], } rite f(x: P) { x; } rite main() { }
tissue P { a: int, } rite f(x: Vec[P]) -> int { return x[0].a; } rite main() { }
tissue P { a: int, } rite f(x: P) -> int { return match x { P { a: 1 } => 2, P { a } => a, }; } rite main() { }
graft A { rite a(self) -> int; } impl A for (int, int) { rite a(self) -> int { return 1; } } rite f(x: (int, int)) -> int { return x.a(); } rite main() { }
graft A { rite a(self) -> int; } rite f[T: A](x: T) -> int { return x.a(); } rite g[T: A](x: T) -> int { return f(x); } impl A for int { rite a(self) -> int { return 1; } } rite main() { g(1); }
rite f[T](x: T) -> T { return x; } rite main() { f(1); f(""); f(1.5); f('a'); f(true); f((1, 2)); f(Some(1)); f([1]); }
rite f[T](x: T) -> T { return f(x); } rite main() { f(1); }
rite f(x: Vec[str]) { for y in x { y.len(); } } rite main() { }
rite main() { vessel mut x = 1; x = -x; vessel y = !true; vessel z = -1.5 % 2.0; x; y; z; }
rite main() { vessel x = 6; vessel y = -9; x & y; x | y; x ^ y; x << y; x >> y; x | y ^ x & y << x + y >> 1 == x && x & 1 == 0; f(&x, x & 3); } rite f(x: &int, y: int) { }
rite main() { fmt::format("{{{}}} {} {}", 1, true, ""); fmt::format(""); fmt::format("{{}}"); fmt::format("{}", fmt::format("{}", 2)); }
rite main() { assert_eq(1.5, 1.5); }
rite main() { vessel x = {1}; x; }
rite main() { vessel x = { vessel y = ~1; *y }; x; }
rite f(x: bool) { vessel a = ~1; if x { a; } else { return; } vessel b = ~""; while x { vessel c = ~2; if x { break; } c; } b; } rite main() { }
rite f(a: ~int, b: bool) -> ~int { vessel mut c = a; if b { c = ~2; } return c; } rite main() { }
rite main() { io::write("a", "b"); io::read_to_string("a"); }
rite f(x: &Vec[int]) -> Result[void, str] { io::write_bytes("a", x)?; return io::write_bytes("a", x); } rite main() { vessel mut x = Vec::new(); x.push(1); io::write_bytes("a", &x); f(&x); }
rite f(x: &mut Vec[int]) -> Result[void, str] { io::read_bytes("a", &mut *x)?; return io::read_bytes("a", x); } rite main() { vessel mut x = Vec::new(); io::read_bytes("a", &mut x); f(&mut x); for i in 0..4 { io::read_bytes("a", &mut x); x[i] = i; } }
rite f(x: &Vec[int]) -> Result[str, str] { vessel a = std::str::from_bytes(x)?; return Ok(a ++ "b"); } rite main() { vessel mut x = Vec::new(); x.push(1); match std::str::from_bytes(&x) { Ok(a) => io::println(a), Err(e) => io::println(e), } f(&x); }
rite f(x: Option[Option[int]]) { x; } rite main() { }
rite f(x: Option[Result[int, str]]) { x; } rite main() { }
rite f(x: Result[Vec[int], str]) { x; } rite main() { }
rite f(x: ()) { x; } rite g() { f(()); } rite main() { vessel x = (()); f(x); }
extern "C" rite abs(x: int) -> int; rite f(g: fn(int) -> int) -> int { return g(1); } rite main() { abs(1); f(abs); }
tissue P { a: int, } impl std::iter::Iterator for P { tissue Item = int; rite next(&mut self) -> Option[int] { self.a = self.a + 1; return Some(self.a); } } rite p() -> P { return P { a: 1 }; } rite main() { for x in p() { if x == 3 { break; } if x == 1 { continue; } io::println(x); } }
tissue P { a: int, } impl std::iter::Iterator for P { tissue Item = (int, str); rite next(&mut self) -> Option[(int, str)] { return None; } } rite p() -> P { return P { a: 1 }; } rite main() { for x in p() { x; } }
tissue P[T] { a: T, } impl std::iter::Iterator for P[int] { tissue Item = int; rite next(&mut self) -> Option[int] { return None; } } rite p() -> P[int] { return P { a: 1 }; } rite main() { for x in p() { x; } }
tissue P[T] { a: T, } impl[T] P[T] { rite g(&self) -> int { return 1; } } rite f(x: P[int]) { x.g(); } rite main() { }
rite main() { 9223372036854775807; -9223372036854775808; 0.1; 0.3; 100000000000000000000000.0; 9007199254740994.0; 179769313486231560000000000000000000000.0; 0.000000000000000000000000000000000000000000123; -0.0; -1.5; }
rite f(x: Vec[int]) { vessel mut y = x; vessel r = &mut y; r.push(1); } rite main() { }
rite f(x: int) { vessel mut y = x; (y) = 1; y; } rite main() { }
rite f(x: str) -> int { return match x { "a" => 1, "b" => 2, _ => 3, }; } rite main() { }
rite f(x: float) -> int { return match x { -1.5 => 1, _ => 3, }; } rite main() { }
rite f(x: (int, bool)) -> int { return match x { (1, true) => 1, (-2, _) => 2, (_, b) => 3, }; } rite main() { }
rite f(x: str) { x.parse(); } rite main() { }
rite f(x: str) { x.byte_at(0); } rite main() { }
rite f(x: str) { x.slice(0, 1); } rite main() { }
rite f(x: str) { x.split(","); } rite main() { }
rite f(x: str) { x.uppercase(); } rite main() { }
rite f(n: int, x: float) { n.to_float(); x.to_int(); } rite main() { }
rite f(n: &int, x: &float) { n.to_float(); x.to_int(); } rite main() { }
rite f(n: &mut int, x: &mut float) { *n = x.to_int(); *x = n.to_float(); } rite main() { }
rite f(n: ~int, x: ~float) { n.to_float(); x.to_int(); } rite main() { }
rite f(n: &~int, x: &~float) { n.to_float(); x.to_int(); } rite main() { }
rite f(n: ~int) -> float { return (*n).to_float() / 2.0; } rite main() { (f(~3) + 1.to_float()).to_int().to_float(); }
graft C { rite to_float(&self) -> float; } impl C for int { rite to_float(&self) -> float { return 0.5; } } rite g[T: C](x: T) -> float { return x.to_float(); } rite f(n: int, r: &int, m: &mut int) { n.to_float(); r.to_float(); m.to_float(); g(n); (1.5).to_int(); } rite main() { }
tissue P { a: int, b: float, } rite f(p: P, q: &P) { p.a.to_float(); q.b.to_int(); (-p.b).to_int(); } rite main() { }
rite f(a: Map[str, int], b: Set[str], q: Queue[str]) { vessel mut x = a; x.insert("a", 1); x.get("a"); x.len(); vessel mut y = b; y.insert("a"); y.contains("a"); y.len(); vessel mut z = q; z.push("a"); z.pop(); z.peek(); z.len(); } rite main() { }
rite f(a: ~Map[str, int], b: ~Set[int], q: ~Queue[str]) { vessel mut x = a; x.insert("a", 1); x.get("a"); x.len(); vessel mut y = b; y.insert(1); y.contains(1); y.len(); vessel mut z = q; z.push("a"); z.pop(); z.peek(); z.len(); } rite main() { }
rite main() { for x in 0..3 { for y in x..5 { if y == 4 { continue; } break; } } }
rite f(x: ~int) { vessel mut y = x; *y = 3; y; } rite main() { }
rite f(x: &mut ~Map[int, int]) { x.insert(1, 2); } rite main() { }
rite f(x: ~(int, int)) { vessel (a, b) = *x; a; b; } rite main() { }
rite main() { std::env::args(); }
rite main() { vessel v = [1, 2]; v; } rite g(x: int) -> str { return "a"; } tissue P { a: int, } impl std::iter::Iterator for P { tissue Item = int; rite next(&mut self) -> Option[int] { return None; } } rite p() -> P { return P { a: 1 }; } rite h() { std::iter::map(p(), g); std::iter::map(p(), k); } rite k(x: int) -> int { return x; } rite z(x: &int) -> bool { return *x == 1; } rite y() { std::iter::filter(p(), z); }
rite main() { vessel m: Map[int, Vec[int]] = Map::new(); m; }
rite f(x: Option[Vec[int]]) -> int { return match x { Some(a) => a.len(), None => 2, }; } rite main() { }
rite f(x: Vec[Vec[int]]) { } rite main() { }
rite f(x: Vec[Map[int, int]]) { } rite main() { }
tissue P { a: Vec[P], } rite f(x: P) { x.a; } rite main() { }
rite main() { vessel m: Queue[Vec[int]] = Queue::new(); m; }
tissue P { a: Vec[int], } rite f(x: P) -> int { return x.a.len(); } rite main() { }
tissue P { a: Vec[int], } rite f(x: &mut P) { x.a.push(1); } rite main() { }
tissue P { a: Vec[int], } rite f(x: P) { vessel mut y = x; y.a.push(1); y; } rite main() { }
rite f(x: (int, Vec[int])) { x; } rite main() { }
rite f(x: (int, [int; 2])) { x; } rite main() { }
rite f(x: Vec[[int; 2]]) -> int { vessel mut y = x; y[0] = [3, 4]; return y[0][1]; } rite main() { }
tissue P { a: Map[str, Vec[int]], b: Set[int], c: Queue[Vec[str]], } rite f(x: &mut P) { x.a.insert("a", Vec::new()); x.a.get("a"); x.b.insert(1); x.c.push(Vec::new()); x.c.pop(); x.c.peek(); } rite main() { }
tissue P { a: Vec[Map[str, int]], b: Vec[int], } rite f(x: &mut P) { x.a[0].insert("a", 1); x.a[0] = Map::new(); x.b = Vec::new(); x.b[0] = 2; } rite main() { }
tissue P { a: Vec[P], b: int, } rite f(x: &P) -> int { vessel mut n = x.b; for y in &x.a { n = n + f(y); } return n; } rite main() { }
rite f(x: &Vec[Vec[float]]) -> float { vessel mut n = 0.0; for y in x { for z in y { n = n + *z; } } return n; } rite main() { }
rite f(x: ~Vec[Vec[int]]) -> int { vessel mut y = x; y[0].push(1); y[0] = Vec::new(); y.push(Vec::new()); y.pop(); return y[0].len(); } rite main() { }
rite f(x: &mut ~Map[str, Vec[int]], y: ~Queue[Set[int]]) { x.insert("a", Vec::new()); y.len(); } rite main() { }
tissue E { A(Vec[int]), B, } rite f(x: E) -> int { return match x { E::A(y) => y.len(), E::B => 0, }; } rite main() { }
rite f(x: Vec[Vec[int]]) -> Result[Vec[int], str] { vessel mut y = x; vessel z = y.pop(); match z { Some(a) => { return Ok(a); }, None => { return Err("a"); }, } } rite main() { }
rite f(x: Vec[Vec[int]]) -> Option[Vec[int]] { vessel mut y = x; vessel z = y.pop()?; return Some(z); } rite main() { }
rite f[T](x: Vec[T]) -> Vec[Vec[T]] { vessel mut y: Vec[Vec[T]] = Vec::new(); y.push(x); return y; } rite main() { vessel a: Vec[int] = Vec::new(); f(a); vessel b: Vec[str] = Vec::new(); f(b); }
"""

# Programs that pass every check and that the lowering refuses.
REFUSED = r"""rite main() { vessel mut x = Vec::new(); x.push(1); vessel mut a: ~Vec[int] = ~x; io::read_bytes("a", &mut a); a; }
rite f(x: ~~int) { x; } rite main() { f(~~1); }
rite main() { vessel x: ~~int = ~~1; x; }
rite id[T](x: T) -> T { return x; } rite f(g: fn(int) -> int) -> int { return g(1); } rite main() { f(id); }
rite a(x: int) -> int { return x; } rite f(g: fn(int) -> int) -> int { return g(1); } rite main() { vessel k = a; f(k); }
rite a(x: int) -> int { return x; } rite main() { vessel k = a; k(1); }
rite f(m: Map[int, &int]) { } rite main() { }
rite f(x: &mut ~int) { } rite main() { }
rite f(x: & &mut int) { } rite main() { }
rite f(x: &[&mut int; 2]) { } rite main() { }
rite f() { } rite main() { io::println(f()); }
rite f(a: Vec[int], b: Vec[int]) { vessel c = a ++ b; c; } rite main() { }
fossil A: int = 1 + 1; rite main() { io::println(A); }
fossil A: bool = !true; rite main() { io::println(A); }
fossil B: int = 1; fossil A: int = B; rite main() { io::println(A); }
fossil B: int = 1; fossil A: int = -B; rite main() { io::println(A); }
rite f(x: &mut int) { } rite g(x: &mut Vec[int]) { f(&mut x[0]); } rite main() { }
rite main() { vessel mut a: Vec[int] = Vec::new(); for x in &mut a { *x = 1; } }
rite main() { vessel mut a = [1, 2]; a[1] = 3; a; }
tissue E { A(int), B, C(int, bool), D((int, int)), } rite main() { vessel e = E::A; e; }
rite main() { vessel e = Some; e; }
rite f(x: Result[int, int]) -> int { return match x { Ok(a) => a, Err(_) => 2, }; } rite main() { }
rite f(x: Vec[int]) -> int { return match x { _ => 2, }; } rite main() { }
rite f(x: Vec[int]) -> int { return match x { a => a.len(), }; } rite main() { }
rite f(x: ~int) -> int { return match x { a => 1, }; } rite main() { }
rite f(x: &mut Option[int]) { } rite main() { }
rite f() { vessel mut x: int; x = 1; x; } rite main() { }
rite f(x: Vec[~int]) { } rite main() { }
rite f(x: Vec[&int]) { } rite main() { }
rite f(x: Vec[Vec[~int]]) { } rite main() { }
tissue P { a: Vec[~int], } rite f(x: P) { x.a; } rite main() { }
tissue P { a: Vec[&int], } rite f(x: P) { x.a; } rite main() { }
tissue P { a: ~Vec[int], } rite f(x: P) { x.a; } rite main() { }
rite main() { vessel m: Map[Vec[int], int] = Map::new(); m; }
rite main() { vessel m: Map[str, ~int] = Map::new(); m; }
rite f(x: Option[Vec[~int]]) { x; } rite main() { }
rite main() { vessel x = panic("a"); x; }
rite main() { vessel m: Set[(int, int)] = Set::new(); m; }
rite main() { vessel m: Set[Vec[int]] = Set::new(); m; }
rite main() { vessel m: Queue[~int] = Queue::new(); m; }
rite main() { vessel m: Set[float] = Set::new(); m; }
rite main() { vessel m: Map[(int, int), int] = Map::new(); m; }
rite main() { vessel mut p = 1; vessel mut q = 2; vessel mut a = [&mut p]; a[5] = &mut q; *a[0] = 1; }
rite f(a: [&mut int; 1], b: &mut int) { vessel mut c = a; c[5] = b; *c[0] = 1; } rite main() { }
rite f(a: [&mut int; 5000], b: &mut int) { vessel mut c = a; c[0] = b; *c[0] = 1; } rite main() { }
rite g(x: &mut Vec[int]) { } rite f(x: &mut ~Vec[int]) { g(&mut **x); } rite main() { }
rite g(x: &mut Vec[int]) { } rite f(x: &mut ~Vec[int]) { g(x); } rite main() { }
rite f(x: &mut [int]) { x[0] = 1; } rite main() { }
rite f(x: pulse[int]) { } rite main() { }
rite main() { vessel x = pulse(1); x; }
rite f(x: Option[&mut int]) { x; } rite main() { }
rite f(x: (int, ~int)) { x; } rite main() { }
tissue P { a: [int; 2], } rite f(x: P) { x.a; } rite main() { }
tissue P { a: int, } impl std::iter::Iterator for P { tissue Item = ~int; rite next(&mut self) -> Option[~int] { return None; } } rite p() -> P { return P { a: 1 }; } rite main() { for x in p() { x; } }
rite f(x: Option[int]) { vessel mut y = x; vessel r = &mut y; r; } rite main() { }
rite f(x: Result[int, str]) { vessel mut y = x; vessel r = &mut y; r; } rite main() { }
rite f(x: ~int) { vessel mut y = x; vessel r = &mut y; r; } rite main() { }
rite main() { for x in 0..=3 { x; } }
rite main() { vessel x = 0..3; x; }
rite f(i: int) { vessel mut a = [1, 2]; a[i] = 3; a; } rite main() { }
rite f() { return; } rite main() { f(); f; }
rite f[T](x: T) { f((x, 1)); } rite main() { f(1); }
rite f[T: Copy](x: T) { f((x, x)); } rite main() { f(1); }
rite f[T, U](x: T, y: U) { f((x, 1), y); } rite main() { f(1, (true, "a")); }
rite f[T](x: T) { g(x); } rite g[T](x: T) { f(Some(x)); } rite main() { f(1); }
rite f[T: Copy](x: T) { f((x, 1)); f((x, true)); } rite main() { f(1); }
fossil A: int = 1 + 1; rite f[T](x: T, y: int) { f((x, 1), A); } rite main() { f(1, 2); }
fossil A: int = 1 + 1; rite id[T](x: T) -> T { return x; } rite f(x: int, g: fn(int) -> int) -> int { return g(x); } rite main() { f(A, id); }
rite f[T](x: T, y: Vec[~int]) -> int { return f((x, 1), Vec::new()); } rite main() { }  rite g(y: Vec[~int]) { f(1, y); }
tissue S[T] { x: T, } impl[T: Copy] S[T] { rite a(&self) { vessel s = S { x: (self.x, 1) }; s.a(); } } rite main() { vessel s = S { x: 1 }; s.a(); }
"""

# The groups whose codes are not those of name resolution, and their stage.
CODED = {"types": "types", "types with std": "types", "ownership": "ownership", "lowered": "mir", "refused by the lowering": "mir"}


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


def programs(text, code):
    """The projects of one-line programs, as cases() gives them, each with the standard library."""
    library = standard_library()
    return {
        f"program {number}": ([code], [("tome", "main", f"{LOWERING_IMPORTS}{line}\n")] + library)
        for number, line in enumerate(text.strip().splitlines(), 1)
    }


def whole_project(name):
    source = ROOT / name / "src"
    return [("tome", "::".join(path.relative_to(source).with_suffix("").parts), path)
            for path in sorted(source.rglob("*.nc"))]


# Any of a row can stand for another without breaking the syntax.
SWAPS = [
    ["int", "str", "bool", "float", "char", "void", "never", "Self", "Option[int]", "Vec[str]", "(int, str)", "[int; 2]", "&int", "&mut str", "~int"],
    ["1", "0", "true", "1.5", "\"\"", "'a'", "None", "Some(1)", "(1, true)", "[1, 2]", "{ 1 }", "-1", "#fff", "()"],
    [" + ", " ++ ", " == ", " < ", " && ", " = ", " - ", "..", " != ", " || ", " & ", " | ", " ^ ", " << ", " >> "],
    ["Some(", "Ok(", "Err(", "(", "*(", "&(", "~("],
    [": Ord", ": Eq", ": Copy", ""],
    ["&mut ", "&", "", "*", "~", "mut "],
    [";", "?;", ".len();", "[0];", ".0;"],
]
TESTS = ["necrosis_infer/tests/*.rs", "necrosis_check/tests/*.rs", "necrosis_borrow/tests/*.rs", "necrosis_ir/tests/*.rs"]
ESCAPES = {"n": "\n", "t": "\t", "r": "\r", "0": "\0"}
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


def damage_types(entries, generator):
    """Change one tome so that its names mostly still resolve and its types may not fit."""
    entries = [(kind, module, source if isinstance(source, str) else source.read_text())
               for kind, module, source in entries]
    at = generator.randrange(len(entries))
    kind, module, text = entries[at]
    change = generator.choice(["swap", "swap", "swap", "drop", "repeat", "exchange", "name"])
    if change == "swap":
        row = generator.choice(SWAPS)
        found = [match for piece in row if piece for match in re.finditer(
            (r"\b" if piece[0].isalnum() else "") + re.escape(piece) + (r"\b" if piece[-1].isalnum() else ""), text)]
        if found:
            text = splice(text, generator.choice(found), generator.choice(row))
    elif change == "name":
        # Names on nearby lines are often in the same scope.
        found = words(text)
        if len(found) > 1:
            index = generator.randrange(len(found))
            other = found[max(0, min(len(found) - 1, index + generator.randint(-12, 12)))]
            text = splice(text, found[index], other[0])
    else:
        lines = text.split("\n")
        index = generator.randrange(len(lines))
        if change == "drop":
            if lines[index].count("{") == lines[index].count("}"):
                del lines[index]
        elif change == "repeat":
            if lines[index].count("{") == lines[index].count("}"):
                lines.insert(index, lines[index])
        elif index + 1 < len(lines):
            lines[index], lines[index + 1] = lines[index + 1], lines[index]
        text = "\n".join(lines)
    entries[at] = (kind, module, text)
    return entries


def damaged_types(bases, count=2000, seed=12):
    generator = random.Random(seed)
    projects = {}
    while len(projects) < count:
        entries = generator.choice(bases)
        for _ in range(generator.randint(1, 3)):
            entries = damage_types(entries, generator)
        projects[f"damaged {len(projects)}"] = (None, entries)
    return projects


def typed_bases(corpus):
    """Programs whose types are worth damaging, some of them several times as likely."""
    typed = [entries for text in (TYPES, OWNERSHIP) for _, entries in cases(text).values()]
    tested = [entries for _, entries in tested_programs().values()]
    files = [[("tome", "main", path)] for group in ("native goldens", "documentation") for path in corpus[group]]
    return typed * 8 + tested + files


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


def tested_programs():
    """The programs in the strings of the checker tests, most of which are wrong on purpose."""
    programs = {}
    for pattern in TESTS:
        for path in sorted((ROOT / "crates").glob(pattern)):
            strings = re.findall(r'r(#*)"(.*?)"\1|"((?:[^"\\]|\\.)*)"', path.read_text(), re.S)
            for index, (_, raw, plain) in enumerate(strings):
                text = raw or re.sub(r"\\(\n\s*|.)", lambda found: ESCAPES.get(found[1], found[1].strip()), plain, flags=re.S)
                if re.search(r"\b(rite|culture|tissue|vessel|fossil|graft)\b.*[;}]", text, re.S):
                    text = text.replace("{{", "{").replace("}}", "}") if "{{" in text and "format" not in text else text
                    programs[f"{path.parent.parent.name} {path.stem} {index}"] = (None, [("tome", "main", text)])
    return programs


def groups(corpus):
    """Each group as {name: (codes, entries)}. The codes are None where no one wrote them down."""
    declarations, imports, scopes = cases(DECLARATIONS), cases(IMPORTS), cases(SCOPES)
    written = [entries for group in (declarations, imports, scopes, scopes) for _, entries in group.values()]
    library = standard_library()
    tested = tested_programs()
    return {
        "declarations": declarations,
        "imports": imports,
        "scopes": scopes,
        "scopes with std": {name: (codes, entries + library) for name, (codes, entries) in scopes.items()},
        "types": cases(TYPES),
        "types with std": {name: (codes, entries + library) for name, (codes, entries) in cases(STD_TYPES).items()},
        "ownership": cases(OWNERSHIP),
        "lowered": programs(LOWERED, "mir"),
        "refused by the lowering": programs(REFUSED, "E904"),
        "standard library": {"std": ([], standard_library(anatomy=True))},
        "whole programs": {name: (None, whole_project(name) + library) for name in ("compiler", "bootstrap", "showcase")},
        "damaged projects": damaged_projects(written),
        "damaged types": damaged_types(typed_bases(corpus)),
        "checker tests": tested,
        "checker tests with std": {name: (codes, entries + library) for name, (codes, entries) in tested.items()},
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
