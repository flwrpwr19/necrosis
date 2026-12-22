//! Lifetimes of counted native values. Each program must also release every
//! object before a normal exit.
#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]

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

fn run(root: &Path, args: &[&str], release: bool) -> Output {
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
    command.output().unwrap()
}

fn released(source: &str, expected: &str, release: bool) {
    let dir = tempfile::tempdir().unwrap();
    let source = format!("{GRAFTS}{source}");
    fs::write(dir.path().join("main.nc"), &source).unwrap();
    let output = run(dir.path(), &["run", "main.nc"], release);
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{source}");
    assert_eq!(output.stdout, expected.as_bytes(), "{source}");
    assert!(output.status.success(), "{source}");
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
