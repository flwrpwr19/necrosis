//! Lifetimes of counted native values. Each program must also release every
//! object before a normal exit.
#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]

mod emitted_c;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const GRAFTS: &str = "graft std::io;
graft std::fmt;
graft std::collections::Map;
graft std::collections::Queue;
graft std::collections::Set;
graft std::collections::Vec;
";

fn command(root: &Path, args: &[&str], release: bool) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_necrosis"));
    command
        .current_dir(root)
        .env("NECROSIS_DEBUG_LEAKS", "1")
        .args(args)
        .arg("--no-color");
    if release {
        command.arg("--release");
        if std::env::var_os("NECROSIS_TEST_LLVM").is_some() {
            command.args(["--backend", "llvm"]);
        }
    }
    command
}

fn run(root: &Path, args: &[&str], release: bool) -> Output {
    command(root, args, release).output().unwrap()
}

fn released(source: &str, expected: &str, release: bool) {
    let dir = tempfile::tempdir().unwrap();
    let source = format!("{GRAFTS}{source}");
    fs::write(dir.path().join("main.nc"), &source).unwrap();
    let output = match emitted_c::reader().filter(|_| release) {
        Some(reader) => emitted_c::build(&reader, dir.path(), &[]).output().unwrap(),
        None => run(dir.path(), &["run", "main.nc"], release),
    };
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{source}");
    assert!(output.status.success(), "{}: {source}", output.status);
    assert_eq!(output.stdout, expected.as_bytes(), "{source}");
}

macro_rules! programs {
    ($($name:ident($source:literal) => $expected:literal;)*) => {
        $(
            mod $name {
                #[test]
                fn debug() {
                    super::released($source, $expected, false);
                }
                #[test]
                fn release() {
                    super::released($source, $expected, true);
                }
            }
        )*
    }
}

programs! {
    loops_inside_and_outside_their_range(r#"
        rite show(cells: &mut Vec[int]) {
            for i in 0..cells.len() { io::print(fmt::format("{} ", cells[i])); }
            io::println(cells.len());
        }
        rite add(cells: &mut Vec[int], start: int, end: int, base: int, step: int) {
            for i in start..end {
                cells[base + i * step] = cells[base + i * step] * 2 + i;
            }
            show(cells);
        }
        rite reverse(cells: &mut Vec[int], n: int) {
            for i in 0..n / 2 {
                vessel left = cells[i];
                cells[i] = cells[n - 1 - i];
                cells[n - 1 - i] = left;
            }
            show(cells);
        }
        rite first_over(cells: &mut Vec[int], limit: int) -> int {
            vessel mut i = 0;
            while i < cells.len() {
                if cells[i] > limit { return i; }
                i = i + 1;
            }
            return -1;
        }
        rite main() {
            vessel mut cells: Vec[int] = Vec::new();
            for i in 0..7 { cells.push(i); }
            add(&mut cells, 0, 0, 100, 1);
            add(&mut cells, 3, -3, 0, 1);
            add(&mut cells, 0, 7, 0, 1);
            add(&mut cells, 0, 4, 3, 0);
            add(&mut cells, 0, 7, 6, -1);
            add(&mut cells, 0, 3, 0, 3);
            add(&mut cells, -2, 1, 6, 3);
            add(&mut cells, 1099511627776, 1099511627778, -1099511627776, 1);
            reverse(&mut cells, 7);
            io::println(first_over(&mut cells, 100));
            io::println(first_over(&mut cells, 100000));
            vessel mut halves: Vec[float] = Vec::new();
            vessel mut marks: Vec[bool] = Vec::new();
            for i in 0..3 { halves.push(0.5); marks.push(false); }
            for i in 0..3 {
                halves[2 - i] = halves[i] + 1.0;
                marks[i] = halves[i] > 2.0;
            }
            for i in 0..3 { io::println(halves[i]); io::println(marks[i]); }
        }"#) => "0 1 2 3 4 5 6 7\n\
                0 1 2 3 4 5 6 7\n\
                0 3 6 9 12 15 18 7\n\
                0 3 6 155 12 15 18 7\n\
                6 11 16 313 26 31 36 7\n\
                12 11 16 627 26 31 74 7\n\
                22 11 16 1253 26 31 148 7\n\
                1099511627820 1099511627799 16 1253 26 31 148 7\n\
                148 31 26 1253 16 1099511627799 1099511627820 7\n\
                0\n\
                5\n\
                2.5\n\
                false\n\
                1.5\n\
                false\n\
                1.5\n\
                false\n";
    floats_that_are_not_numbers(r"
        rite compare(left: float, right: float) {
            io::println(left == right);
            io::println(left != right);
            io::println(left < right);
            io::println(left <= right);
            io::println(left > right);
            io::println(left >= right);
        }
        rite main() {
            vessel zero = 0.0;
            vessel nan = zero / zero;
            compare(nan, nan);
            compare(nan, 1.0);
            compare(1.0, nan);
            compare(zero, -0.0);
            io::println(-zero);
            io::println(1.0 / -0.0);
            io::println(5.5 % -2.0);
            io::println(-5.5 % 2.0);
            compare(1.0 % zero, 1.0);
        }") => "false\ntrue\nfalse\nfalse\nfalse\nfalse\n\
                false\ntrue\nfalse\nfalse\nfalse\nfalse\n\
                false\ntrue\nfalse\nfalse\nfalse\nfalse\n\
                true\nfalse\nfalse\ntrue\nfalse\ntrue\n\
                -0\n-inf\n1.5\n-1.5\n\
                false\ntrue\nfalse\nfalse\nfalse\nfalse\n";
    vectors_of_texts_release_what_they_lose(r#"
        rite edit(texts: &mut Vec[str], options: &mut Vec[Option[str]]) {
            for n in 0..texts.len() {
                texts[n] = fmt::format("new {}", n);
                options[n] = Some(fmt::format("some {}", n));
            }
            options[1] = None;
        }
        rite main() {
            vessel mut texts: Vec[str] = Vec::new();
            vessel mut options: Vec[Option[str]] = Vec::new();
            for n in 0..9 {
                texts.push(fmt::format("old {}", n));
                options.push(Some(fmt::format("old {}", n)));
            }
            edit(&mut texts, &mut options);
            for n in 0..9 { texts[n] = texts[n] ++ "!"; options[8 - n] = options[n]; }
            io::println(texts[8]);
            match options[8] { Some(text) => { io::println(text); }, None => { io::println("none"); }, }
            match options[7] { Some(text) => { io::println(text); }, None => { io::println("none"); }, }
        }"#) => "new 8!\nsome 0\nnone\n";
    options_in_options(r#"
        rite show(value: Option[Option[str]]) {
            match value {
                Some(inner) => {
                    match inner {
                        Some(text) => { io::println(text); },
                        None => { io::println("inner"); },
                    }
                },
                None => { io::println("outer"); },
            }
        }
        rite main() {
            vessel nothing: Option[str] = None;
            vessel outer: Option[Option[str]] = None;
            show(Some(nothing));
            show(Some(Some(fmt::format("{}", "a"))));
            show(Some(Some("b")));
            show(outer);
        }"#) => "inner\na\nb\nouter\n";
    options_that_leave_their_owner(r#"
        tissue Point { name: str, x: int, }
        rite text(n: int) -> Option[str] {
            vessel owner: ~Option[str] = ~Some(fmt::format("text {}", n));
            return *owner;
        }
        rite point(n: int) -> Option[Point] {
            vessel owner: ~Option[Point] = ~Some(Point { name: fmt::format("point {}", n), x: n });
            return *owner;
        }
        rite nested(n: int) -> Option[Option[str]] {
            vessel owner: ~Option[Option[str]] = ~Some(text(n));
            return *owner;
        }
        rite nothing() -> Option[str] {
            vessel owner: ~Option[str] = ~None;
            return *owner;
        }
        rite main() {
            for n in 0..2 {
                match text(n) { Some(found) => { io::println(found); }, None => { io::println("none"); }, }
                match point(n) {
                    Some(found) => { io::println(fmt::format("{} {}", found.name, found.x)); },
                    None => { io::println("none"); },
                }
                match nested(n) {
                    Some(inner) => {
                        match inner { Some(found) => { io::println(found); }, None => { io::println("none"); }, }
                    },
                    None => { io::println("none"); },
                }
            }
            match nothing() { Some(found) => { io::println(found); }, None => { io::println("none"); }, }
        }"#) => "text 0\npoint 0 0\ntext 0\ntext 1\npoint 1 1\ntext 1\nnone\n";
    options_in_collections(r#"
        tissue Point { name: str, x: int, }
        rite show(value: Option[str]) {
            match value { Some(text) => { io::println(text); }, None => { io::println("none"); }, }
        }
        rite place(value: Option[Point]) {
            match value { Some(point) => { io::println(point.name); }, None => { io::println("none"); }, }
        }
        rite main() {
            vessel mut texts: Vec[Option[str]] = Vec::new();
            texts.push(Some(fmt::format("old {}", 1)));
            texts.push(None);
            vessel first = texts[0];
            vessel again: Option[Option[str]] = match texts.get(0) { Some(inner) => Some(*inner), None => None, };
            texts[0] = Some("new");
            show(first);
            match again { Some(inner) => { show(inner); }, None => { io::println("outside"); }, }
            show(texts[0]);
            show(texts[1]);
            match texts.pop() { Some(inner) => { show(inner); }, None => { io::println("outside"); }, }
            vessel mut queue: Queue[Point] = Queue::new();
            queue.push(Point { name: fmt::format("point {}", 1), x: 1 });
            vessel seen: Option[str] = match queue.peek() { Some(point) => Some(point.name), None => None, };
            vessel taken = queue.pop();
            queue.push(Point { name: "other", x: 2 });
            show(seen);
            place(taken);
            vessel mut names: Map[str, str] = Map::new();
            vessel mut points: Map[int, Point] = Map::new();
            names.insert("key", fmt::format("value {}", 1));
            points.insert(7, Point { name: fmt::format("point {}", 7), x: 7 });
            vessel name: Option[str] = match names.get("key") { Some(text) => Some(*text), None => None, };
            vessel point: Option[str] = match points.get(7) { Some(point) => Some(point.name), None => None, };
            names.insert("key", "changed");
            points.insert(7, Point { name: "changed", x: 0 });
            show(name);
            show(point);
            match names.get("key") { Some(text) => { io::println(*text); }, None => { io::println("none"); }, }
            match names.get("missing") { Some(text) => { io::println(*text); }, None => { io::println("none"); }, }
            match points.get(8) { Some(point) => { io::println(point.name); }, None => { io::println("none"); }, }
        }"#) => "old 1\nold 1\nnew\nnone\nnone\npoint 1\npoint 1\nvalue 1\npoint 7\nchanged\nnone\nnone\n";
    options_of_literals(r#"
        rite pick(n: int) -> Option[str] {
            if n % 2 == 0 { return Some("literal"); }
            return None;
        }
        rite main() {
            vessel mut total = 0;
            for n in 0..1000000 {
                match pick(n) { Some(text) => { total = total + text.len(); }, None => { }, }
            }
            io::println(total);
        }"#) => "3500000\n";
    options_of_numbers(r#"
        rite say(name: str, value: Option[int]) {
            match value { Some(n) => { io::println(fmt::format("{} {}", name, n)); }, None => { io::println(fmt::format("{} none", name)); }, }
        }
        rite choose(step: int, given: Option[int]) -> int {
            vessel mut kept: Option[int] = None;
            vessel mut mixed: Option[int] = None;
            if step % 2 == 0 { kept = Some(step); mixed = given; }
            vessel a: int = match kept { Some(n) => n, None => -1, };
            vessel b: int = match mixed { Some(n) => n, None => -2, };
            return a * 100 + b;
        }
        rite last(values: &mut Vec[int], given: ~Queue[int]) -> int {
            vessel mut queue: ~Queue[int] = given;
            vessel mut found: Option[int] = None;
            for turn in 0..3 {
                vessel next = values.pop();
                found = next;
                match queue.pop() { Some(n) => { io::println(n + turn); }, None => { io::println("empty"); }, }
            }
            return match found { Some(n) => n, None => -3, };
        }
        rite main() {
            for step in 0..3 { io::println(choose(step, Some(7))); }
            vessel mut values: Vec[int] = Vec::new();
            values.push(0);
            values.push(5);
            vessel mut queue: ~Queue[int] = ~Queue::new();
            queue.push(0);
            queue.push(9);
            io::println(last(&mut values, queue));
            vessel mut counts: Map[int, int] = Map::new();
            counts.insert(0, 0);
            match counts.get(0) { Some(n) => { io::println(*n); }, None => { io::println("none"); }, }
            match counts.get(1) { Some(n) => { io::println(*n); }, None => { io::println("none"); }, }
            vessel mut names: Map[str, bool] = Map::new();
            names.insert(fmt::format("key {}", 1), false);
            match names.get(fmt::format("key {}", 1)) { Some(n) => { io::println(*n); }, None => { io::println("none"); }, }
            match names.get(fmt::format("key {}", 2)) { Some(n) => { io::println(*n); }, None => { io::println("none"); }, }
            vessel mut floats: Vec[float] = Vec::new();
            floats.push(-0.0);
            for index in -1..2 {
                match floats.get(index) { Some(n) => { io::println(1.0 / *n); }, None => { io::println("none"); }, }
            }
            vessel mut letters: Queue[char] = Queue::new();
            letters.push('x');
            match letters.peek() { Some(n) => { io::println(*n); }, None => { io::println("none"); }, }
            vessel mut turn: Option[int] = Some(0);
            vessel mut total: int = 0;
            for step in 0..5 {
                vessel now: int = match turn { Some(n) => n, None => 10, };
                total = total + now;
                if step == 2 { turn = None; } else { turn = Some(step); }
            }
            io::println(total);
            say("turn", turn);
        }"#) => "7\n-102\n207\n0\n10\nempty\n-3\n0\nnone\nfalse\nnone\nnone\n-inf\nnone\nx\n14\nturn 4\n";
    a_borrowed_vector_is_filled_and_edited_by_other_rites(r#"
        rite push(items: &mut Vec[str], n: int) { items.push(fmt::format("item {}", n)); }
        rite fill(items: &mut Vec[str], count: int) {
            for n in 0..count { push(&mut *items, n); }
            push(items, count);
        }
        rite swap(items: &mut Vec[str], left: int, right: int) {
            vessel kept = items[left];
            items[left] = items[right];
            items[right] = kept;
        }
        rite main() {
            vessel mut items: Vec[str] = Vec::new();
            fill(&mut items, 50);
            swap(&mut items, 0, 50);
            items[1] = items[1] ++ "!";
            items[2] = items[2];
            io::println(items[0]);
            io::println(items[50]);
            io::println(items[1]);
            io::println(items[2]);
            io::println(items.len());
        }"#) => "item 50\nitem 0\nitem 1!\nitem 2\n51\n";
    a_borrowed_call_result_is_released(r#"
        rite texts(count: int) -> Vec[str] {
            vessel mut items = Vec::new();
            for n in 0..count { items.push(fmt::format("item {}", n)); }
            return items;
        }
        rite size(text: &str) -> int { return text.len(); }
        rite longest(items: &Vec[str]) -> int {
            vessel mut best = 0;
            for n in 0..items.len() {
                if size(&items[n]) > best { best = size(&items[n]); }
            }
            return best;
        }
        rite early(n: int) -> int {
            vessel items = &texts(n);
            if n == 3 { return longest(items); }
            return longest(items) + size(&fmt::format("{}", n));
        }
        rite main() {
            vessel mut sum = 0;
            for n in 0..6 {
                sum = sum + early(n);
                if n == 4 { continue; }
                sum = sum + longest(&texts(n));
            }
            vessel mut left = 3;
            while size(&fmt::format("{}", left)) == 1 && left > 0 { left = left - 1; }
            io::println(sum);
        }"#) => "59\n";
    a_value_read_through_a_borrow_outlives_its_slot(r#"
        rite first(items: &mut Vec[str]) -> str {
            vessel kept = items[0];
            items[0] = fmt::format("new {}", 1);
            for n in 0..50 { items.push(fmt::format("noise {}", n)); }
            return kept;
        }
        rite taken(items: &mut Vec[str]) -> int {
            vessel mut total = 0;
            while items.len() > 0 {
                match items.pop() { Some(text) => { total = total + text.len(); }, None => {}, }
            }
            return total;
        }
        rite joined(items: &mut Vec[str], left: str) -> str {
            items[0] = left ++ items[0];
            return items[0] ++ left;
        }
        rite main() {
            vessel mut items: Vec[str] = Vec::new();
            items.push(fmt::format("old {}", 0));
            io::println(first(&mut items));
            vessel head = items[0];
            io::println(joined(&mut items, head));
            io::println(taken(&mut items));
        }"#) => "old 0\nnew 1new 1new 1\n400\n";
    every_collection_can_be_borrowed_mutably(r#"
        rite tally(counts: &mut Map[str, int], name: str) {
            vessel seen = match counts.get(name) { Some(count) => *count, None => 0, };
            counts.insert(name, seen + 1);
        }
        rite mark(seen: &mut Set[str], name: str) -> bool { return seen.insert(name); }
        rite rotate(line: &mut Queue[str]) {
            match line.pop() { Some(name) => line.push(name ++ "'"), None => {}, }
        }
        rite relabel(labels: &mut ~Map[int, str]) { labels.insert(1, fmt::format("label {}", 2)); }
        rite extend(names: &mut ~Vec[str]) { names.push(fmt::format("name {}", 7)); names[0] = names[1]; }
        rite note(seen: &mut ~Set[str]) { seen.insert(fmt::format("seen {}", 1)); }
        rite serve(line: &mut ~Queue[str]) { line.pop(); line.push(fmt::format("turn {}", 3)); }
        rite main() {
            vessel mut counts: Map[str, int] = Map::new();
            vessel mut seen: Set[str] = Set::new();
            vessel mut line: Queue[str] = Queue::new();
            for n in 0..6 {
                vessel name = fmt::format("cell {}", n % 2);
                tally(&mut counts, name);
                io::println(mark(&mut seen, name));
                line.push(name);
                rotate(&mut line);
            }
            match counts.get("cell 1") { Some(count) => io::println(*count), None => {}, }
            io::println(line.len());
            vessel mut labels: ~Map[int, str] = ~Map::new();
            labels.insert(1, fmt::format("label {}", 1));
            relabel(&mut labels);
            match labels.get(1) { Some(label) => io::println(*label), None => {}, }
            vessel mut names: ~Vec[str] = ~Vec::new();
            names.push(fmt::format("name {}", 6));
            extend(&mut names);
            io::println(names[0]);
            vessel mut marks: ~Set[str] = ~Set::new();
            note(&mut marks);
            io::println(marks.contains("seen 1"));
            vessel mut turns: ~Queue[str] = ~Queue::new();
            turns.push(fmt::format("turn {}", 1));
            serve(&mut turns);
            io::println(turns.len());
        }"#) => "true\ntrue\nfalse\nfalse\nfalse\nfalse\n3\n6\nlabel 2\nname 7\ntrue\n1\n";
    a_borrowed_collection_can_be_replaced(r#"
        rite made(tag: str) -> Vec[str] {
            vessel mut items: Vec[str] = Vec::new();
            for n in 0..20 { items.push(fmt::format("{} {}", tag, n)); }
            return items;
        }
        rite renew(items: &mut Vec[str]) { *items = made(items[3]); *items = made(items[4]); }
        rite renew_owner(items: &mut ~Vec[str]) {
            vessel mut fresh: ~Vec[str] = ~Vec::new();
            fresh.push(items[0] ++ "+");
            *items = fresh;
        }
        rite main() {
            vessel mut items = made("a");
            renew(&mut items);
            io::println(items[5]);
            vessel mut owned: ~Vec[str] = ~Vec::new();
            owned.push(items[6]);
            for _i in 0..3 { renew_owner(&mut owned); }
            io::println(owned[0]);
            io::println(owned.len());
        }"#) => "a 3 4 5\na 3 4 6+++\n1\n";
    a_stored_element_replaces_the_old_one(r#"
        tissue Cell { name: str, size: int, }
        rite main() {
            vessel mut cells: Vec[Cell] = Vec::new();
            vessel mut maybe: Vec[Option[str]] = Vec::new();
            for n in 0..4 {
                cells.push(Cell { name: fmt::format("cell {}", n), size: n });
                maybe.push(Some(fmt::format("maybe {}", n)));
            }
            for n in 0..4 {
                cells[n] = Cell { name: cells[3 - n].name ++ "*", size: n * n };
                maybe[n] = None;
            }
            maybe[2] = Some(fmt::format("back {}", 2));
            io::println(cells[0].name);
            io::println(cells[3].name);
            io::println(cells[3].size);
            for slot in maybe { match slot { Some(text) => io::println(text), None => io::println("none"), } }
        }"#) => "cell 3*\ncell 3**\n9\nnone\nnone\nback 2\nnone\n";
    a_tuple_vessel_keeps_only_the_parts_it_names(r#"
        rite pair(n: int) -> (str, (int, str)) {
            return (fmt::format("left {}", n), (n, fmt::format("right {}", n)));
        }
        rite main() {
            for n in 0..3 {
                vessel (left, (number, right)) = pair(n);
                vessel (_, rest) = pair(n + 10);
                vessel (_, word) = rest;
                io::println(fmt::format("{} {} {} {}", left, number, right, word));
            }
            vessel mut (a, b): (str, str) = (fmt::format("a{}", 1), fmt::format("b{}", 1));
            a = a ++ b;
            b = a ++ b;
            vessel (a, c) = (b, a);
            io::println(a ++ c);
        }"#) => "left 0 0 right 0 right 10\nleft 1 1 right 1 right 11\nleft 2 2 right 2 right 12\na1b1b1a1b1\n";
    owned_collections_keep_strings_after_their_makers_return(r#"
        rite fill() -> ~Vec[str] {
            vessel mut names: ~Vec[str] = ~Vec::new();
            for i in 0..100 { names.push(fmt::format("name {}", i)); }
            return names;
        }
        rite main() {
            vessel names = fill();
            for i in 0..100 { vessel _noise = fmt::format("other {}", i); }
            io::println(names[0]);
            io::println(names[99]);
            vessel mut labels: ~Map[int, str] = ~Map::new();
            vessel mut line: ~Queue[str] = ~Queue::new();
            for i in 0..100 {
                labels.insert(i, fmt::format("label {}", i));
                line.push(fmt::format("line {}", i));
            }
            match labels.get(57) { Some(value) => io::println(*value), None => io::println("missing"), }
            match line.pop() { Some(value) => io::println(value), None => io::println("empty"), }
        }"#) => "name 0\nname 99\nlabel 57\nline 0\n";
    map_overwrite_releases_the_old_value_and_the_duplicate_key(r#"
        rite main() {
            vessel mut cells: Map[str, str] = Map::new();
            for i in 0..200 { cells.insert(fmt::format("key {}", i % 3), fmt::format("value {}", i)); }
            io::println(cells.len());
            match cells.get("key 1") { Some(value) => io::println(*value), None => io::println("missing"), }
        }"#) => "3\nvalue 199\n";
    set_insert_releases_a_duplicate_key(r#"
        rite main() {
            vessel mut seen: Set[str] = Set::new();
            for i in 0..50 { vessel _new = seen.insert(fmt::format("cell {}", i % 5)); }
            io::println(seen.len());
            io::println(seen.contains("cell 4"));
        }"#) => "5\ntrue\n";
    popped_values_outlive_their_collection(r#"
        rite last() -> str {
            vessel mut names: Vec[str] = Vec::new();
            for i in 0..20 { names.push(fmt::format("name {}", i)); }
            return match names.pop() { Some(name) => name, None => "none", };
        }
        rite first() -> str {
            vessel mut names: ~Queue[str] = ~Queue::new();
            for i in 0..20 { names.push(fmt::format("name {}", i)); }
            return match names.pop() { Some(name) => name, None => "none", };
        }
        rite main() { io::println(last()); io::println(first()); }"#) => "name 19\nname 0\n";
    queue_growth_after_wrapping_keeps_each_string(r#"
        rite main() {
            vessel mut line: Queue[str] = Queue::new();
            for i in 0..100 {
                line.push(fmt::format("a{}", i));
                line.push(fmt::format("b{}", i));
                vessel _dropped = line.pop();
            }
            io::println(line.len());
            match line.pop() { Some(value) => io::println(value), None => io::println("empty"), }
        }"#) => "100\na50\n";
    queue_that_wraps(r"
        rite main() {
            vessel mut line: Queue[int] = Queue::new();
            for i in 1..4 { line.push(i); }
            vessel mut sum = 0;
            vessel mut next = 1;
            for _i in 0..2 {
                match line.pop() { Some(value) => { assert_eq(value, next); sum = sum + value; next = next + 1; }, None => {}, }
            }
            for i in 4..41 { line.push(i); }
            while line.len() > 0 {
                match line.pop() { Some(value) => { assert_eq(value, next); sum = sum + value; next = next + 1; }, None => {}, }
            }
            io::println(sum);
        }") => "820\n";
    vectors_that_grow(r"
        rite main() {
            vessel mut plain: Vec[int] = Vec::new();
            vessel mut owned: ~Vec[int] = ~Vec::new();
            for i in 0..100000 { plain.push(i); owned.push(i * 2); }
            vessel mut sum = 0;
            vessel mut twice = 0;
            for i in 0..100000 { sum = sum + plain[i]; twice = twice + owned[i]; }
            io::println(sum);
            io::println(twice);
            vessel mut a: Vec[int] = Vec::new();
            vessel mut b: Vec[int] = Vec::new();
            vessel mut c: Vec[int] = Vec::new();
            for i in 0..100000 {
                if i % 3 == 0 { a.push(i); } else if i % 3 == 1 { b.push(i); } else { c.push(i); }
            }
            vessel mut all = 0;
            for i in 0..a.len() { all = all + a[i]; }
            for i in 0..b.len() { all = all + b[i]; }
            for i in 0..c.len() { all = all + c[i]; }
            io::println(all);
        }") => "4999950000\n9999900000\n4999950000\n";
    texts_with_one_hash_mark(r#"
        rite part(text: str, start: int, end: int) -> str {
            return match text.slice(start, end) { Some(found) => found, None => "?", };
        }
        rite key(fill: str, letter: str, length: int, at: int) -> str {
            return fmt::format("{}{}{}", part(fill, 0, at), letter, part(fill, at + 1, length));
        }
        rite main() {
            vessel letters = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ!#$%&()*+/:;<=>?@";
            vessel mut found: Map[str, int] = Map::new();
            found.insert(fmt::format("{}", ""), -1);
            vessel mut count = 0;
            for round in 0..2 {
                vessel mut number = 0;
                for length in 1..25 {
                    for place in 0..3 {
                        vessel at = place * (length - 1) / 2;
                        if place == 0 || at != (place - 1) * (length - 1) / 2 {
                            for l in 0..letters.len() {
                                vessel letter = part(letters, l, l + 1);
                                vessel text = key("........................", letter, length, at);
                                if round == 0 {
                                    found.insert(text, number);
                                } else {
                                    match found.get(text) { Some(value) => { assert_eq(*value, number); count = count + 1; }, None => {}, }
                                    if length > 1 {
                                        match found.get(key("------------------------", letter, length, at)) { Some(_value) => { count = -1000000; }, None => {}, }
                                    }
                                }
                                number = number + 1;
                            }
                        }
                    }
                }
                assert_eq(found.len(), number + 1);
            }
            io::println(count == found.len() - 1);
            io::println(count > 5000);
            match found.get("") { Some(value) => io::println(*value), None => {}, }
        }"#) => "true\ntrue\n-1\n";
    numbers_as_text(r#"
        rite main() {
            vessel least = -9223372036854775807 - 1;
            io::println(fmt::format("{} {} {} {} {} {}", 0, -1, 9, 10, least, 9223372036854775807));
        }"#) => "0 -1 9 10 -9223372036854775808 9223372036854775807\n";
    trim_may_return_its_input(r#"
        rite main() {
            vessel mut text = fmt::format("cell {}", 1);
            for _i in 0..10 { text = text.trim(); }
            io::println(text);
            io::println(fmt::format("  {}  ", text).trim());
        }"#) => "cell 1\ncell 1\n";
    exclusive_references_release_replaced_strings(r#"
        rite grow(text: &mut str) { *text = fmt::format("{}x", *text); }
        rite main() {
            vessel mut text = "";
            for _i in 0..100 { grow(&mut text); }
            io::println(text.len());
        }"#) => "100\n";
    untaken_paths_leave_empty_slots(r#"
        rite pick(n: int) -> str {
            if n == 0 { return "zero"; }
            vessel text = fmt::format("n{}", n);
            if n == 1 { return text; }
            if n == 2 { vessel longer = fmt::format("{}!", text); return longer; }
            return "many";
        }
        rite main() { for n in 0..4 { io::println(pick(n)); } }"#) => "zero\nn1\nn2!\nmany\n";
    results_and_records_share_nested_strings(r#"
        tissue Cell { name: str, size: int, }
        rite cell(n: int) -> Result[Cell, str] {
            if n < 0 { return Err(fmt::format("bad size {}", n)); }
            return Ok(Cell { name: fmt::format("cell {}", n), size: n });
        }
        rite main() {
            for n in -1..2 {
                match cell(n) { Ok(made) => io::println(made.name), Err(cause) => io::println(cause), }
            }
        }"#) => "bad size -1\ncell 0\ncell 1\n";
    a_long_chain_is_released_without_recursion(r#"
        tissue Node { value: int, name: str, next: Option[Node], }
        rite main() {
            vessel mut head: Option[Node] = None;
            for i in 0..300000 { head = Some(Node { value: i, name: fmt::format("n{}", i), next: head }); }
            io::println(match head { Some(node) => node.value, None => 0, });
        }"#) => "299999\n";
    parameters_can_be_returned_stored_and_replaced(r#"
        tissue Cell { name: str, size: int, }
        rite same(text: str) -> str { return text; }
        rite name(cell: Cell) -> str { return cell.name; }
        rite wrap(text: str) -> Cell { return Cell { name: text, size: text.len() }; }
        rite longest(text: str) -> str {
            vessel mut best = text;
            for i in 0..3 { best = fmt::format("{}{}", best, i); }
            return best;
        }
        rite main() {
            for i in 0..3 {
                vessel text = fmt::format("n{}", i);
                io::println(same(same(text)));
                io::println(name(wrap(text)));
                io::println(longest(text));
                io::println(text);
            }
        }"#) => "n0\nn0\nn0012\nn0\nn1\nn1\nn1012\nn1\nn2\nn2\nn2012\nn2\n";
    one_string_can_fill_several_places(r#"
        tissue Pair { left: str, right: str, }
        rite pair(text: str) -> Pair { return Pair { left: text, right: text }; }
        rite join(left: str, right: str) -> str { return fmt::format("{}-{}", left, right); }
        rite main() {
            vessel mut names: Vec[str] = Vec::new();
            for i in 0..3 {
                vessel text = fmt::format("s{}", i);
                names.push(text);
                names.push(text);
                vessel both = pair(text);
                names.push(join(both.left, both.right));
            }
            for i in 0..9 { io::println(names[i]); }
        }"#) => "s0\ns0\ns0-s0\ns1\ns1\ns1-s1\ns2\ns2\ns2-s2\n";
    discarded_results_are_released(r#"
        tissue Cell { name: str, size: int, }
        rite make(n: int) -> Cell { return Cell { name: fmt::format("c{}", n), size: n }; }
        rite text(n: int) -> str { return fmt::format("t{}", n); }
        rite main() {
            for i in 0..3 { make(i); text(i); fmt::format("{}", i); }
            vessel last = make(4);
            io::println(last.name);
        }"#) => "c4\n";
    replacing_a_local_keeps_values_read_from_it_before(r#"
        tissue Cell { name: str, next: Option[str], }
        rite main() {
            vessel mut cell = Cell { name: fmt::format("a{}", 0), next: None };
            for i in 0..3 {
                vessel old = cell.name;
                vessel next = cell.next;
                cell = Cell { name: fmt::format("b{}", i), next: Some(old) };
                match next { Some(text) => io::println(text), None => io::println("none"), }
                io::println(old);
                cell = Cell { name: cell.name, next: cell.next };
            }
            io::println(cell.name);
        }"#) => "none\na0\na0\nb0\nb0\nb1\nb2\n";
    a_lent_argument_survives_replacement_through_a_reference(r#"
        rite replace(target: &mut str, text: str) -> int {
            *target = fmt::format("{}{}", text, text);
            vessel _noise = fmt::format("noise {}", 1);
            return text.len();
        }
        rite main() {
            vessel mut text = fmt::format("x{}", 1);
            for _i in 0..4 {
                vessel before = text;
                io::println(replace(&mut text, before));
            }
            io::println(text.len());
        }"#) => "2\n4\n8\n16\n32\n";
}

#[test]
fn debug_native_exit_reports_a_surviving_value() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    for (name, text) in [
        (
            "main.nc",
            "extern \"C\" rite leak_value();\nrite main() { leak_value(); }",
        ),
        (
            "bridge.c",
            "#include <stdint.h>\n\
            extern void *necrosis_rt_display_int(int64_t);\n\
            void leak_value(void) { necrosis_rt_display_int(1); }\n",
        ),
        ("Necrosis.toml", "[native]\nsources = [\"bridge.c\"]\n"),
    ] {
        fs::write(root.join(name), text).unwrap();
    }
    let output = run(root, &["run"], false);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "lesion: native values survived program exit\n"
    );
}

/// Runs a program that can ask for its peak memory through a C function.
fn peak_program(source: &str, release: bool) -> String {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source = format!("{GRAFTS}extern \"C\" rite peak_kib() -> int;\n{source}");
    for (name, text) in [
        ("main.nc", source.as_str()),
        (
            "bridge.c",
            "#include <stdint.h>\n\
            #include <sys/resource.h>\n\
            int64_t peak_kib(void) {\n\
                struct rusage usage;\n\
                getrusage(RUSAGE_SELF, &usage);\n\
            #ifdef __APPLE__\n\
                return usage.ru_maxrss / 1024;\n\
            #else\n\
                return usage.ru_maxrss;\n\
            #endif\n\
            }\n",
        ),
        ("Necrosis.toml", "[native]\nsources = [\"bridge.c\"]\n"),
    ] {
        fs::write(root.join(name), text).unwrap();
    }
    let mut command = match emitted_c::reader().filter(|_| release) {
        Some(reader) => emitted_c::build(&reader, root, &["bridge.c"]),
        None => command(root, &["run"], release),
    };
    let output = command
        // A sanitizer build must hand freed memory out again here too.
        .env("ASAN_OPTIONS", "detect_leaks=0:quarantine_size_mb=1")
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_value_is_released_when_its_scope_ends() {
    // Each scope ends another way. The second set of names must fit in the
    // memory the first one gave up.
    let scopes = [
        "if tag > 0 { vessel names = names(tag); total = names.len(); }",
        "match tag { 0 => { total = 1; }, _ => { vessel names = names(tag); total = names.len(); }, }",
        "while true { vessel names = names(tag); total = names.len(); break; }",
        "for i in 0..2 { if i == 1 { continue; } vessel names = names(tag); total = names.len(); \
         if total > 0 { continue; } }",
        "for name in names(tag) { total = total + 1; }",
        "vessel text = { vessel names = names(tag); total = names.len(); names[0] }; \
         total = total + text.len() - 21;",
    ];
    for release in [false, true] {
        for scope in scopes {
            let output = peak_program(
                &format!(
                    "rite names(tag: int) -> Vec[str] {{
                        vessel mut names: Vec[str] = Vec::new();
                        for i in 0..200000 {{ names.push(fmt::format(\"a cell number {{}}\", tag * 1000000 + i)); }}
                        return names;
                    }}
                    rite work(tag: int) -> int {{
                        vessel mut total = 0;
                        {scope}
                        vessel once = peak_kib();
                        vessel more = names(2);
                        io::println(total + more.len());
                        return peak_kib() - once;
                    }}
                    rite main() {{ io::println(work(1)); }}"
                ),
                release,
            );
            let (count, growth) = output.trim_end().split_once('\n').unwrap();
            assert_eq!(count, "400000", "{scope}");
            assert!(
                growth.parse::<i64>().unwrap() < 4096,
                "{growth} KiB more for {scope}"
            );
        }
    }
}

/// Splits the compiler's own source with a scanner written in Necrosis.
#[test]
fn a_tokenizer_fills_borrowed_tables_in_flat_memory() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bootstrap/src/main.nc");
    let text = fs::read_to_string(&path).unwrap();
    let lexed = necrosis_syntax::lex(necrosis_diags::FileId(0), &text);
    assert!(lexed.lesions.is_empty());
    let mut expected = [0; 3];
    for token in lexed.tokens {
        match text.as_bytes().get(token.span.start as usize) {
            Some(b'a'..=b'z' | b'A'..=b'Z' | b'_') => expected[0] += 1,
            // The compiler reads `&mut` as one token, the scanner as a mark and a word.
            Some(b'&') if token.kind == necrosis_syntax::TokenKind::AmpMut => expected[0] += 1,
            Some(b'0'..=b'9') => expected[1] += 1,
            Some(b'"') => expected[2] += 1,
            _ => {}
        }
    }
    let scanner = include_str!("fixtures/tokenizer.nc");
    // A sanitizer holds freed memory back and needs many scans to settle: after
    // only one, 40 more took up to 1072 KiB without a leak. After 40 they take
    // at most about 700, and at least 1200 if each scan loses one text.
    for release in [false, true] {
        let output = peak_program(
            &format!(
                "{scanner}
                rite main() {{
                    for _i in 0..40 {{ scan_file({path:?}); }}
                    vessel settled = peak_kib();
                    for _i in 0..40 {{ scan_file({path:?}); }}
                    io::println(peak_kib() - settled);
                }}"
            ),
            release,
        );
        let lines: Vec<_> = output.lines().collect();
        assert_eq!(lines.len(), 81);
        let [words, numbers, texts] = expected;
        for line in &lines[..80] {
            assert_eq!(*line, format!("{words} {numbers} {texts}"));
        }
        assert!(
            lines[80].parse::<i64>().unwrap() < 1024,
            "{} KiB",
            lines[80]
        );
    }
}

#[test]
fn a_rite_that_holds_strings_can_recurse_deeply() {
    for release in [false, true] {
        released(
            "rite depth(n: int, label: str) -> int {
                if n == 0 { return label.len(); }
                vessel next = fmt::format(\"{}\", n);
                return depth(n - 1, next) + next.len() - next.len() + 1;
            }
            rite main() { io::println(depth(60000, \"root\")); }",
            "60001\n",
            release,
        );
    }
}

#[test]
fn records_that_outlive_a_turn() {
    for release in [false, true] {
        released(
            "tissue Point { x: int, y: int, }
            rite main() {
                vessel mut previous = Point { x: -1, y: 0 };
                vessel mut current = Point { x: 0, y: 0 };
                for i in 1..11 {
                    previous = current;
                    current = Point { x: i, y: i * 2 };
                    io::println(fmt::format(\"{} {}\", previous.x, current.x));
                }
            }",
            &(1..11)
                .map(|i| format!("{} {i}\n", i - 1))
                .collect::<Vec<_>>()
                .concat(),
            release,
        );
    }
}

#[test]
fn records_of_each_tissue_through_an_option() {
    for release in [false, true] {
        released(
            "tissue Part { x: int, y: float, b: bool, }
            rite pick(n: int) -> Option[Part] {
                if n % 3 == 0 { return None; }
                return Some(Part { x: n, y: -0.0, b: n > 3 });
            }
            rite main() {
                vessel mut last = Part { x: -1, y: 1.5, b: true };
                for i in 0..6 {
                    match pick(i) {
                        Some(part) => {
                            io::println(fmt::format(\"{} {} {}\", i, last.x, last.b));
                            io::println(last.y);
                            last = part;
                        },
                        None => { io::println(\"none\"); },
                    }
                }
                io::println(last.x);
            }",
            "none\n1 -1 true\n1.5\n2 1 false\n-0\nnone\n4 2 false\n-0\n5 4 true\n-0\n5\n",
            release,
        );
    }
}

#[test]
fn inlined_rites_release_on_time() {
    // Doubling 16 characters 16 times gives a text of 1 MB.
    for release in [false, true] {
        let output = peak_program(
            "rite large(text: str) -> int {
                vessel all = fmt::format(\"{}{}\", text, text);
                if all.len() == 0 { return 0; }
                return all.len();
            }
            rite main() {
                vessel mut seed = \"0123456789abcdef\";
                for _i in 0..15 { seed = fmt::format(\"{}{}\", seed, seed); }
                vessel mut sum = 0;
                for _i in 0..10000 { sum = sum + large(seed); }
                io::println(sum);
                io::println(peak_kib());
            }",
            release,
        );
        let (sum, peak) = output.trim_end().split_once('\n').unwrap();
        assert_eq!(sum, "10485760000");
        assert!(peak.parse::<i64>().unwrap() < 100 * 1024, "{peak} KiB");
    }
}
