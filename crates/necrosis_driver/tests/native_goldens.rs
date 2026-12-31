#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]

mod emitted_c;

use std::fs;
use std::path::Path;
use std::process::Command;

fn golden(source: &str, expected: &str, release: bool) {
    // scripts/compiler-parity.py collects these programs without running them.
    if let Some(corpus) = std::env::var_os("NECROSIS_CORPUS_DIR") {
        if !release {
            let test = std::thread::current().name().unwrap().to_owned();
            fs::write(Path::new(&corpus).join(test + ".nc"), source).unwrap();
        }
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("main.nc"), source).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_necrosis"));
    command
        .current_dir(dir.path())
        .env("NECROSIS_DEBUG_LEAKS", "1")
        .args(["run", "main.nc", "--no-color"]);
    if release {
        command.arg("--release");
        if std::env::var_os("NECROSIS_TEST_LLVM").is_some() {
            command.args(["--backend", "llvm"]);
        }
    }
    if let Some(reader) = emitted_c::reader().filter(|_| release) {
        command = emitted_c::build(&reader, dir.path(), &[]);
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{source}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, expected.as_bytes(), "{source}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

// Run each source through both CLI profiles with the same output oracle.
macro_rules! profile_pair {
    ($name:ident, $source:expr, $expected:literal) => {
        #[test]
        fn $name() {
            golden($source, $expected, false);
        }
        mod $name {
            #[test]
            fn release() {
                super::golden($source, $expected, true);
            }
        }
    };
}

macro_rules! programs {
    ($($name:ident($source:literal) => $expected:literal;)*) => {
        $(profile_pair!($name, $source, $expected);)*
    }
}

macro_rules! bodies {
    ($($name:ident($source:literal) => $expected:literal;)*) => {
        $(profile_pair!($name, concat!("rite main() { ", $source, " }"), $expected);)*
    }
}

programs! {
    // The second rite has literals only, so it tests constant folding.
    bit_operators(r"
rite variables() {
    vessel a = 12;
    vessel b = 10;
    vessel low = -9223372036854775808;
    io::println(a & b);
    io::println(a | b);
    io::println(a ^ b);
    io::println(a ^ -1);
    vessel one = 1;
    io::println(one << 63 == low);
    io::println(low >> 63);
    vessel odd = -5;
    io::println(odd >> one);
    io::println(a << 64);
    io::println(a >> -1);
    vessel four = 4;
    io::println(a & four == four);
    vessel two = 2;
    vessel three = 3;
    vessel six = 6;
    io::println(one | two ^ three & six << one);
    io::println(one + one << two);
}
rite literals() {
    io::println(12 & 10);
    io::println(12 | 10);
    io::println(12 ^ 10);
    io::println(12 ^ -1);
    io::println(1 << 63 == -9223372036854775808);
    io::println(-9223372036854775808 >> 63);
    io::println(-5 >> 1);
    io::println(12 << 64);
    io::println(12 >> -1);
    io::println(12 & 4 == 4);
    io::println(1 | 2 ^ 3 & 6 << 1);
    io::println(1 + 1 << 2);
}
rite main() { variables(); literals(); }
") => "8\n14\n6\n-13\ntrue\n-1\n-3\n12\n0\ntrue\n3\n8\n8\n14\n6\n-13\ntrue\n-1\n-3\n12\n0\ntrue\n3\n8\n";
}

bodies! {
    empty_entry("") => "";
    minimum_i64_literal_in_a_pattern("match -9_223_372_036_854_775_808 { -9223372036854775808 => io::println(42), _ => io::println(0), }") => "42\n";
    positive_i64_boundary("io::println(9223372036854775807);") => "9223372036854775807\n";
    negative_i64_boundary("io::println(-9223372036854775807 - 1);") => "-9223372036854775808\n";
    strings_order_by_their_bytes(r#"
        io::println("a" < "b"); io::println("b" < "a"); io::println("a" < "ab"); io::println("ab" <= "a");
        io::println("a" <= "a"); io::println("a" > "a"); io::println("z" < "é"); io::println("" < "\0");
        io::println("a\0b" >= "a\0a");
    "#) => "true\nfalse\ntrue\nfalse\ntrue\nfalse\ntrue\ntrue\ntrue\n";
    a_byte_is_read_by_index(r#"
        vessel text = "né\0";
        vessel mut at = 0 - 1;
        while at < 5 {
            match text.byte_at(at) { Some(byte) => io::println(byte), None => io::println("none"), }
            at = at + 1;
        }
    "#) => "none\n110\n195\n169\n0\nnone\n";
    integer_addition("io::println(27 + 15);") => "42\n";
    integer_subtraction("io::println(3 - 10);") => "-7\n";
    signed_multiplication("io::println(-3 * -4);") => "12\n";
    signed_negation("vessel n = 17; io::println(-n);") => "-17\n";
    checked_precedence("io::println(2 + 3 * 4); io::println((2 + 3) * 4);") => "14\n20\n";
    wide_multiplication("io::println(4294967296 * 1000);") => "4294967296000\n";
    boolean_constants("io::println(true); io::println(false);") => "true\nfalse\n";
    boolean_negation("vessel flag = false; io::println(!flag);") => "true\n";
    boolean_equality("io::println(true == true); io::println(true == false);") => "true\nfalse\n";
    boolean_inequality("io::println(false != true); io::println(false != false);") => "true\nfalse\n";
    integer_equality("io::println(-7 == -7); io::println(-7 == 7);") => "true\nfalse\n";
    integer_inequality("io::println(107 != 7); io::println(7 != 7);") => "true\nfalse\n";
    signed_less_than("io::println(-1 < 1); io::println(-1 < -1);") => "true\nfalse\n";
    signed_less_or_equal("io::println(-1 <= -1); io::println(1 <= -1);") => "true\nfalse\n";
    signed_greater_than("io::println(1 > -1); io::println(1 > 1);") => "true\nfalse\n";
    signed_greater_or_equal("io::println(1 >= 1); io::println(-1 >= 1);") => "true\nfalse\n";
    local_reload("vessel n = 2; io::println(n); io::println(n * n);") => "2\n4\n";
    mutable_assignment("vessel mut n = 2; n = n + 3; io::println(n);") => "5\n";
    mutable_boolean("vessel mut flag = true; flag = !flag; io::println(flag);") => "false\n";
    dependent_locals("vessel a = 4; vessel b = a + 3; vessel c = a * b; io::println(c);") => "28\n";
    nested_shadowing("vessel n = 7; if true { vessel n = 3; io::println(n); } io::println(n);") => "3\n7\n";
    condition_taken("if 1 != 2 { io::println(11); }") => "11\n";
    condition_skipped("if 1 == 2 { io::println(11); } io::println(12);") => "12\n";
    else_taken("if false { io::println(11); } else { io::println(13); }") => "13\n";
    else_if_taken("if false { io::println(11); } else if true { io::println(13); } else { io::println(19); }") => "13\n";
    else_after_else_if("if false { io::println(11); } else if false { io::println(13); } else { io::println(19); }") => "19\n";
    value_if("vessel n = if false { 10 } else { 20 }; io::println(n);") => "20\n";
    join_mutable_local("vessel mut n = 0; if true { n = 8; } else { n = 9; } io::println(n);") => "8\n";
    integer_range("for i in 3..6 { io::println(i); }") => "3\n4\n5\n";
    signed_range("for i in -2..1 { io::println(i); }") => "-2\n-1\n0\n";
    empty_range("for i in 2..2 { io::println(i); } io::println(9);") => "9\n";
    reversed_range("for i in 4..1 { io::println(i); } io::println(9);") => "9\n";
    range_at_i64_boundary("for i in 9223372036854775806..9223372036854775807 { io::println(i); }") => "9223372036854775806\n";
    loop_accumulation("vessel mut sum = 0; for i in 0..5 { sum = sum + i; } io::println(sum);") => "10\n";
    nested_ranges("for i in 1..3 { for j in 1..3 { io::println(i * 10 + j); } }") => "11\n12\n21\n22\n";
    branch_in_loop("for i in 0..3 { if i != 1 { io::println(i); } }") => "0\n2\n";
    while_with_break_and_continue("vessel mut n = 0; while n < 9 { n = n + 1; if n == 2 { continue; } if n == 4 { break; } io::println(n); } io::println(n);") => "1\n3\n4\n";
    nested_loop_jumps_use_the_inner_targets("vessel mut n = 0; while n < 2 { n = n + 1; for i in 0..5 { if i == 1 { continue; } if i == 3 { break; } io::println(n * 10 + i); } }") => "10\n12\n20\n22\n";
    collection_continue_advances_the_cursor("vessel numbers = [3, 5, 7]; for item in &numbers { if *item == 3 { continue; } io::println(item); break; }") => "5\n";
    embedded_zero_in_string(r#"io::println("a\0b");"#) => "a\0b\n";
    signed_remainder("io::println(-7 % 3);") => "-1\n";
    string_equality_is_length_aware(r#"io::println("a\0b" == "a\0b"); io::println("a\0b" != "a\0c"); io::println("a" != "a\0");"#) => "true\ntrue\ntrue\n";
}

programs! {
    empty_exclusive_reference_array_preserves_its_type(
        "rite empty(items: [&mut int; 0]) {} rite main() { empty([]); }"
    ) => "";
    exclusive_array_slot_replacement_preserves_other_slots(r"
        rite main() {
            vessel mut old = 1;
            vessel mut other = 2;
            vessel mut next = 3;
            vessel mut values = [&mut old, &mut other];
            vessel first = values[0];
            *first = 4;
            values[0] = &mut next;
            *values[0] = 5;
            *values[1] = 6;
            io::println(old);
            io::println(next);
            io::println(other);
        }") => "4\n5\n6\n";
    exclusive_array_element_move_and_dynamic_dereference(r"
        rite set(values: [&mut int; 2], index: int) {
            *values[index] = 7;
            vessel second = values[1];
            *second = *second + 1;
        }
        rite main() {
            vessel mut first = 0;
            vessel mut second = 1;
            set([&mut first, &mut second], 1);
            io::println(first);
            io::println(second);
        }") => "0\n8\n";
    direct_call("rite double(x: int) -> int { return x * 2; } rite main() { io::println(double(8)); }") => "16\n";
    forward_call("rite main() { io::println(answer()); } rite answer() -> int { return 42; }") => "42\n";
    two_argument_order("rite sub(a: int, b: int) -> int { return a - b; } rite main() { io::println(sub(20, 3)); }") => "17\n";
    void_call("rite print(n: int) { io::println(n); } rite main() { print(17); print(8); }") => "17\n8\n";
    mixed_call_abi("rite select(flag: bool, n: int) -> int { if flag { return n; } return -n; } rite main() { io::println(select(false, 9)); }") => "-9\n";
    boolean_call_result("rite odd(n: int) -> bool { return n == 1; } rite main() { io::println(odd(1)); io::println(odd(2)); }") => "true\nfalse\n";
    nested_call("rite add(a: int, b: int) -> int { return a + b; } rite main() { io::println(add(add(1, 2), add(4, 8))); }") => "15\n";
    two_terminal_branches("rite choose(flag: bool) -> int { if flag { return 3; } else { return 5; } } rite main() { io::println(choose(true)); io::println(choose(false)); }") => "3\n5\n";
    return_inside_loop("rite find() -> int { for i in 0..10 { if i > 3 { return i; } } return 0; } rite main() { io::println(find()); }") => "4\n";
    recursive_factorial("rite fac(n: int) -> int { if n == 0 { return 1; } return n * fac(n - 1); } rite main() { io::println(fac(10)); }") => "3628800\n";
    mutual_recursion("rite even(n: int) -> bool { if n == 0 { return true; } return odd(n - 1); } rite odd(n: int) -> bool { if n == 0 { return false; } return even(n - 1); } rite main() { io::println(even(17)); io::println(odd(17)); }") => "false\ntrue\n";
    argument_shadowing("rite shadow(n: int) -> int { if true { vessel n = 4; io::println(n); } return n; } rite main() { io::println(shadow(9)); }") => "4\n9\n";
    string_argument_and_result(r#"rite text(prefix: str) -> str { return prefix ++ "rosis"; } rite main() { io::println(text("Nec")); }"#) => "Necrosis\n";
    successful_result_entry("rite main() -> Result[int, str] { return Ok(9); }") => "";
    native_exclusive_scalar_borrows_write_through_calls("rite bump(value: &mut int) { *value = *value + 1; } rite toggle(value: &mut bool) { *value = !*value; } rite main() { vessel mut n = 41; vessel mut enabled = false; bump(&mut n); toggle(&mut enabled); io::println(n); io::println(enabled); }") => "42\ntrue\n";
    native_named_region_can_return_an_input_mutable_borrow("rite forward(value: &'a mut int) -> &'a mut int { return value; } rite main() { vessel mut n = 3; { vessel alias = forward(&mut n); *alias = 9; io::println(*alias); }; io::println(n); }") => "9\n9\n";
    native_string_borrow_replaces_the_callers_handle(r#"rite replace(value: &mut str) { *value = "necrosis"; } rite relay(value: &mut str) { replace(&mut *value); } rite main() { vessel mut value = "culture"; relay(&mut value); io::println(value); }"#) => "necrosis\n";
    native_shared_borrows_in_tuple_and_record_fields(r#"tissue View { title: &str, }
         rite main() {
             vessel mut n = 42;
             vessel text = "culture";
             vessel pair = (&n, 17);
             match pair { (value, other) => { io::println(*value); io::println(other); }, }
             n = 43;
             vessel view = View { title: &text };
             io::println(*view.title);
             io::println(n);
         }"#) => "42\n17\nculture\n43\n";
    native_record_field_replacement_redirects_mutable_access(r"tissue View { item: &mut int, }
         rite main() {
             vessel mut old = 1;
             vessel mut next = 2;
             vessel mut view = View { item: &mut old };
             *view.item = 3;
             view.item = &mut next;
             old = 4;
             *view.item = 42;
             io::println(old);
             io::println(next);
         }") => "4\n42\n";
    native_local_aggregates_keep_mutable_borrows(r"tissue View { item: &mut int, }
         rite update(view: View) { *view.item = 42; }
         rite main() {
             vessel mut n = 1;
             vessel view = View { item: &mut n };
             update(view);
             io::println(n);
             vessel mut flag = false;
             vessel pair = (&mut flag, 17);
             match pair { (reference, count) => { *reference = count == 17; }, }
             io::println(flag);
         }") => "42\ntrue\n";
    native_borrowed_aggregate_can_be_forwarded_from_a_parameter(r"tissue View { item: &mut int, }
         rite forward(view: View) -> View { return view; }
         rite wrap(item: &mut int) -> View { return View { item: item }; }
         rite main() {
             vessel mut number = 1;
             vessel view = forward(wrap(&mut number));
             *view.item = 42;
             io::println(number);
         }") => "42\n";
    native_record_projection_keeps_a_distinct_field_lifetime(r"tissue Pair { chosen: &mut int, scratch: &mut int, }
         rite choose(input: &'a mut int) -> &'a mut int {
             vessel mut scratch = 0;
             vessel pair = Pair { chosen: input, scratch: &mut scratch };
             return pair.chosen;
         }
         rite main() {
             vessel mut number = 1;
             vessel chosen = choose(&mut number);
             *chosen = 42;
             io::println(number);
         }") => "42\n";
    native_region_preserves_small_allocations_across_oversized_pages(r#"rite main() { vessel mut text = "é"; for n in 0..14 { text = text ++ text; } vessel tail = "before" ++ " after"; io::println(text.len()); io::println(tail); match text.slice(0, 2) { Some(prefix) => io::println(prefix), None => io::println("bad slice"), } }"#) => "32768\nbefore after\né\n";
    native_owned_strings_move_between_rites(r#"rite consume(s: ~str) { io::println(s); } rite make() -> ~str { return ~"hello"; } rite main() { vessel msg: ~str = make(); consume(msg); }"#) => "hello\n";
    native_owned_strings_survive_shadowing_and_loop_exits(r#"rite main() { vessel label = ~"outer"; for i in 0..4 { vessel mut label = ~"inner"; if i == 0 { continue; } label = ~"replaced"; io::println(label); break; } io::println(label); }"#) => "replaced\nouter\n";
    native_owned_vectors_transfer_elements_between_rites("graft std::collections::Vec; rite inspect(values: ~Vec[int]) { io::println((*values).len()); io::println((*values)[1]); } rite main() { vessel mut items: Vec[int] = Vec::new(); items.push(3); items.push(7); inspect(~items); }") => "2\n7\n";
    native_owned_vector_push_and_pop_preserve_element_tissues("graft std::collections::Vec; rite main() { vessel mut items: ~Vec[bool] = ~Vec::new(); items.push(false); (*items).push(true); match (*items).pop() { Some(flag) => io::println(flag), None => io::println(-1), } match items.get(0) { Some(flag) => io::println(*flag), None => io::println(-1), } io::println(items.len()); }") => "true\nfalse\n1\n";
    owned_collections_keep_data_through_growth_and_moves(r#"graft std::collections::Map; graft std::collections::Set; graft std::collections::Queue;
         rite take(values: ~Map[int, str]) { match values.get(37) { Some(value) => io::println(*value), None => io::println("missing"), } }
         rite main() {
             vessel mut values: ~Map[int, str] = ~Map::new();
             vessel mut seen: ~Set[str] = ~Set::new();
             vessel mut flags: ~Queue[bool] = ~Queue::new();
             for index in 0..80 { values.insert(index, "value"); flags.push(index == 1); }
             (*values).insert(37, "updated"); take(values);
             io::println(seen.insert("é")); io::println(seen.contains("é"));
             match flags.pop() { Some(flag) => io::println(flag), None => io::println(-1), }
             match (*flags).peek() { Some(flag) => io::println(*flag), None => io::println(-1), }
             io::println(flags.len());
         }"#) => "updated\ntrue\ntrue\nfalse\ntrue\n79\n";
    owned_aggregates_move_and_release_at_scope_exit(r#"tissue Count { value: int, }
         rite count(item: ~Count) -> int { return item.value; }
         rite unpack(value: ~Result[int, str], alternate: ~Option[int]) -> int {
             match *value { Ok(n) => return n, Err(_) => {}, }
             match *alternate { Some(n) => return n, None => return 0, }
         }
         rite main() {
             vessel mut item = ~(Count { value: 1 });
             (*item).value = 42;
             io::println(count(item));
             io::println(unpack(~Err("missing"), ~Some(15)));
         }"#) => "42\n15\n";
    owned_primitives_can_be_updated_and_moved("rite inspect(value: ~int, flag: ~bool) { io::println(*value); io::println(*flag); } rite main() { vessel mut value = ~1; *value = 42; inspect(value, ~true); }") => "42\ntrue\n";
    string_sets_compare_full_utf8_bytes_after_rehashing(r#"graft std::collections::Set; graft std::fmt; rite main() { vessel mut seen: Set[str] = Set::new(); io::println(seen.is_empty()); for n in 0..20 { vessel _inserted = seen.insert(fmt::format("key {}", n)); } io::println(seen.insert("é\0")); io::println(seen.insert("é" ++ "\0")); io::println(seen.contains("é")); io::println(seen.contains("key 11")); io::println(seen.len()); }"#) => "true\ntrue\nfalse\nfalse\ntrue\n21\n";
    boolean_sets_keep_false_and_true_distinct("graft std::collections::Set; rite main() { vessel mut seen: Set[bool] = Set::new(); io::println(seen.insert(false)); io::println(seen.contains(false)); io::println(seen.contains(true)); io::println(seen.insert(true)); io::println(seen.insert(false)); io::println(seen.len()); }") => "true\ntrue\nfalse\ntrue\nfalse\n2\n";
    maps_with_int_keys_rehash_and_replace_signed_entries(r#"graft std::collections::Map; rite main() { vessel mut data: Map[int, str] = Map::new(); for key in -12..12 { data.insert(key, "stored"); } data.insert(0, "zero"); data.insert(-9223372036854775807 - 1, "min"); match data.get(0) { Some(value) => io::println(*value), None => io::println("missing"), } match data.get(-9223372036854775807 - 1) { Some(value) => io::println(*value), None => io::println("missing"), } match data.get(99) { Some(_) => io::println("unexpected"), None => io::println("absent"), } io::println(data.len()); }"#) => "zero\nmin\nabsent\n25\n";
    maps_with_bool_keys_and_aggregate_values_preserve_payloads(r#"graft std::collections::Map; tissue Entry { content: Result[int, str], } rite inspect(data: &Map[bool, Entry], key: bool) { match data.get(key) { Some(value) => match value.content { Ok(n) => io::println(n), Err(message) => io::println(message), }, None => io::println("missing"), } } rite main() { vessel mut data: Map[bool, Entry] = Map::new(); data.insert(false, Entry { content: Err("false key") }); inspect(&data, true); data.insert(true, Entry { content: Ok(42) }); inspect(&data, true); inspect(&data, false); }"#) => "missing\n42\nfalse key\n";
    maps_with_nested_values_distinguish_a_missing_key_from_none(r#"graft std::collections::Map; rite main() { vessel mut data: Map[str, Option[bool]] = Map::new(); data.insert("é\0", None); data.insert("é", Some(true)); match data.get("é\0") { Some(value) => match *value { None => io::println("stored none"), Some(_) => io::println("unexpected"), }, None => io::println("missing"), } match data.get("é") { Some(value) => match *value { Some(flag) => io::println(flag), None => io::println("unexpected"), }, None => io::println("missing"), } }"#) => "stored none\ntrue\n";
    boolean_vector_reads_and_iterates_its_element_tissue("graft std::collections::Vec; rite main() { vessel mut flags: Vec[bool] = Vec::new(); flags.push(true); flags.push(false); io::println(flags[0]); match flags.get(1) { Some(flag) => io::println(*flag), None => io::println(-1), } match flags.pop() { Some(flag) => io::println(flag), None => io::println(-1), } for flag in &flags { io::println(*flag); } }") => "true\nfalse\nfalse\ntrue\n";
    record_vector_passes_elements_between_rites(r#"graft std::collections::Vec; tissue Sample { label: str, count: int, } rite inspect(values: &Vec[Sample]) -> str { match values.get(0) { Some(sample) => return sample.label, None => return "missing", } } rite main() { vessel mut samples: Vec[Sample] = Vec::new(); samples.push(Sample { label: "culture", count: 7 }); io::println(inspect(&samples)); for sample in &samples { io::println(sample.count); } }"#) => "culture\n7\n";
    variant_vector_keeps_empty_vector_and_none_element_distinct("graft std::collections::Vec; rite main() { vessel mut values: Vec[Option[int]] = Vec::new(); values.push(None); values.push(Some(7)); match values.pop() { Some(Some(n)) => io::println(n), _ => io::println(-1), } match values.pop() { Some(None) => io::println(0), _ => io::println(-1), } match values.pop() { None => io::println(1), _ => io::println(-1), } }") => "7\n0\n1\n";
    result_vector_preserves_both_variants(r#"graft std::collections::Vec; rite main() { vessel mut values: Vec[Result[int, str]] = Vec::new(); values.push(Ok(3)); values.push(Err("absent")); for value in values { match value { Ok(n) => io::println(n), Err(text) => io::println(text), } } }"#) => "3\nabsent\n";
    tuple_array_iteration_exposes_each_tuple_tissue("rite main() { vessel values = [(false, 4), (true, 7)]; for entry in values { match entry { (false, n) => io::println(-n), (true, n) => io::println(n), } } }") => "-4\n7\n";
    formatting_substitutes_values_and_escapes_braces(r#"graft std::fmt as text; rite main() { io::println(text::format("{{{}}}: {} {}", "ready", -12, true)); io::println(text::format("α{{β}}")); io::println("{}"); }"#) => "{ready}: -12 true\nα{β}\n{}\n";
    formatting_evaluates_each_argument_once_in_order(r#"graft std::fmt::format as render; rite mark(n: int) -> int { io::println(n); return n; } rite main() { io::println(render("{}{}", mark(4), mark(2))); }"#) => "4\n2\n42\n";
    formatting_preserves_embedded_zero_bytes(r#"graft std::fmt; rite main() { io::println(fmt::format("a\0{}c", "b\0")); }"#) => "a\0b\0c\n";
    split_preserves_empty_fields_and_matches_utf8_delimiters(r#"rite main() { vessel fields = "💀é💀💀z💀".split("💀"); io::println(fields.len()); for field in &fields { io::println("[" ++ *field ++ "]"); } }"#) => "5\n[]\n[é]\n[]\n[z]\n[]\n";
    empty_split_delimiter_uses_unicode_scalar_boundaries(r#"rite main() { vessel pieces = "é💀".split(""); for piece in &pieces { io::println("[" ++ *piece ++ "]"); } vessel empty = "".split(""); io::println(empty.len()); }"#) => "[]\n[é]\n[💀]\n[]\n2\n";
    split_result_supports_string_vector_operations(r#"rite main() { vessel mut parts = "left::right".split("::"); io::println(parts[0]); match parts.get(1) { Some(field) => io::println(*field), None => io::println("missing"), } parts.push("tail"); match parts.pop() { Some(field) => io::println(field), None => io::println("missing"), } match parts.get(-1) { Some(_) => io::println("unexpected"), None => io::println("absent"), } io::println(parts.len()); }"#) => "left\nright\ntail\nabsent\n2\n";
    string_vector_constructor_and_zero_byte_split(r#"graft std::collections::Vec; rite main() { vessel mut values: Vec[str] = Vec::new(); io::println(values.is_empty()); vessel parts = "a\0b\0".split("\0"); values.push(parts[1]); io::println(values[0]); io::println(parts.len()); }"#) => "true\nb\n3\n";
    integer_vectors_preserve_signed_values_across_projections("graft std::collections::Vec; rite main() { vessel mut values: Vec[int] = Vec::new(); values.push(-4); values.push(-9223372036854775807 - 1); io::println(values[0]); match values.pop() { Some(n) => io::println(n), None => io::println(0), } match values.get(0) { Some(n) => io::println(*n), None => io::println(0), } }") => "-4\n-9223372036854775808\n-4\n";
    unicode_trim_preserves_interior_space_and_removes_boundary_whitespace(r#"rite main() { io::println("   é 💀　 ".trim()); io::println("  　".trim().is_empty()); }"#) => "é 💀\ntrue\n";
    utf8_slice_checks_both_byte_boundaries(r#"rite display(part: Option[str]) { match part { Some(text) => io::println(text ++ "!"), None => io::println("invalid"), } } rite main() { vessel text = "Aé💀Z"; display(text.slice(1, 7)); display(text.slice(2, 7)); display(text.slice(1, 6)); display(text.slice(8, 8)); display(text.slice(-1, 0)); display(text.slice(7, 1)); display(text.slice(0, 9)); }"#) => "é💀!\ninvalid\ninvalid\n!\ninvalid\ninvalid\ninvalid\n";
    decimal_parse_validates_sign_digits_and_i64_bounds(r#"rite display(part: Option[int]) { match part { Some(n) => io::println(n), None => io::println("invalid"), } } rite main() { display("+17".parse()); display("-9223372036854775808".parse()); display("9223372036854775807".parse()); display("9223372036854775808".parse()); display("-9223372036854775809".parse()); display("42 ".parse()); display("-".parse()); display("12\0".parse()); display("".parse()); display("１３".parse()); }"#) => "17\n-9223372036854775808\n9223372036854775807\ninvalid\ninvalid\ninvalid\ninvalid\ninvalid\ninvalid\ninvalid\n";
    unicode_uppercase_handles_expanding_and_supplementary_mappings(r#"rite main() { io::println("Straße élève ﬃ 𐐨".uppercase()); }"#) => "STRASSE ÉLÈVE FFI 𐐀\n";
    enum_constructor_arguments_evaluate_in_order("tissue Event { Data(int, int), Idle, } rite effect(n: int) -> int { io::println(n); return n; } rite main() { match Event::Data(effect(5), effect(7)) { Event::Data(a, b) => io::println(a * 10 + b), Event::Idle => io::println(0), } }") => "5\n7\n57\n";
    enum_match_handles_unit_and_payload_variants(r#"tissue Event { Idle, Data(int, str), } rite classify(event: Event) -> int { return match event { Event::Data(0, "start") => 1, Event::Data(n, text) => n + text.len(), Event::Idle => 0, }; } rite main() { io::println(classify(Event::Data(0, "start"))); io::println(classify(Event::Data(17, "log"))); io::println(classify(Event::Idle)); }"#) => "1\n20\n0\n";
    recursive_enum_patterns_project_only_matching_payloads("tissue Chain { Link(bool, Chain), End, } rite classify(value: Chain) -> int { return match value { Chain::Link(true, Chain::Link(false, _)) => 1, Chain::Link(_, Chain::End) => 2, Chain::Link(_, _) => 3, Chain::End => 4, }; } rite main() { io::println(classify(Chain::Link(true, Chain::Link(false, Chain::End)))); io::println(classify(Chain::Link(false, Chain::End))); io::println(classify(Chain::End)); }") => "1\n2\n4\n";
    generic_enum_payloads_work_inside_an_option("tissue Packet[T] { Value(T), Empty, } rite classify(value: Option[Packet[bool]]) -> int { return match value { Some(Packet::Value(true)) => 1, Some(Packet::Value(false)) => 2, Some(Packet::Empty) => 3, None => 4, }; } rite main() { io::println(classify(Some(Packet::Value(true)))); io::println(classify(Some(Packet::Value(false)))); io::println(classify(Some(Packet::Empty))); io::println(classify(None)); }") => "1\n2\n3\n4\n";
    generic_enum_can_destructure_a_tuple_payload(r#"tissue Packet[T] { Value(T), Empty, } rite classify(packet: Packet[(bool, str)]) -> int { return match packet { Packet::Value((true, text)) => text.len(), Packet::Value((false, _)) => 0, Packet::Empty => -1, }; } rite main() { io::println(classify(Packet::Value((true, "hello")))); io::println(classify(Packet::Value((false, "hello")))); io::println(classify(Packet::Empty)); }"#) => "5\n0\n-1\n";
    tuple_match_checks_fields_and_preserves_nested_bindings("rite classify(input: (int, (bool, int))) -> int { return match input { (1, (true, n)) => n, (1, (false, n)) => n + 1, _ => 0, }; } rite main() { io::println(classify((1, (true, 42)))); io::println(classify((1, (false, 42)))); io::println(classify((2, (false, 42)))); }") => "42\n43\n0\n";
    option_propagation_preserves_absence_and_boolean_payloads("rite invert(v: Option[bool]) -> Option[bool] { vessel flag = v?; return Some(!flag); } rite print(v: Option[bool]) { match invert(v) { Some(flag) => io::println(flag), None => io::println(0), } } rite main() { print(Some(true)); print(Some(false)); print(None); }") => "false\ntrue\n0\n";
    match_container_inside_a_record(r#"tissue Entry { item: Option[Result[bool, str]], } rite classify(v: Entry) -> int { return match v { Entry { item: Some(Ok(true)) } => 1, Entry { item: Some(Ok(false)) } => 2, Entry { item: Some(Err(_)) } => 3, Entry { item: None } => 4, }; } rite main() { io::println(classify(Entry { item: Some(Ok(true)) })); io::println(classify(Entry { item: Some(Ok(false)) })); io::println(classify(Entry { item: Some(Err("bad")) })); io::println(classify(Entry { item: None })); }"#) => "1\n2\n3\n4\n";
    nested_options_distinguish_both_none_cases_and_boolean_values("rite classify(v: Option[Option[bool]]) -> int { return match v { Some(Some(true)) => 1, Some(Some(false)) => 2, Some(None) => 3, None => 4, }; } rite main() { io::println(classify(Some(Some(true)))); io::println(classify(Some(Some(false)))); io::println(classify(Some(None))); io::println(classify(None)); }") => "1\n2\n3\n4\n";
    nested_result_payload_patterns_work_with_propagation(r#"rite read(flag: bool) -> Result[Option[int], str] { if flag { return Ok(Some(7)); } return Err("bad"); } rite forward(flag: bool) -> Result[Option[int], str] { vessel value = read(flag)?; return Ok(value); } rite classify(flag: bool) -> int { return match forward(flag) { Ok(Some(n)) => n, Ok(None) => 2, Err("bad") => 3, Err(_) => 4, }; } rite main() { io::println(classify(true)); io::println(classify(false)); }"#) => "7\n3\n";
    option_can_contain_a_result(r#"rite select(v: Option[Result[int, str]]) -> int { return match v { Some(Ok(n)) => n, Some(Err(_)) => 0, None => -1, }; } rite main() { io::println(select(Some(Ok(5)))); io::println(select(Some(Err("bad")))); io::println(select(None)); }"#) => "5\n0\n-1\n";
    nested_record_match_checks_both_levels(r#"tissue Label { text: str, } tissue Ticket { label: Label, urgent: bool, code: int, } rite classify(ticket: Ticket) -> int { return match ticket { Ticket { label: Label { text: "open" }, urgent: true, code: n } => n, Ticket { label: Label { text } } => text.len(), }; } rite main() { io::println(classify(Ticket { code: 42, urgent: true, label: Label { text: "open" } })); io::println(classify(Ticket { code: 42, urgent: false, label: Label { text: "open" } })); io::println(classify(Ticket { code: 42, urgent: true, label: Label { text: "closed" } })); }"#) => "42\n4\n6\n";
    record_fields_preserve_scalar_tissues_across_calls(r#"tissue Label { text: str, enabled: bool, } tissue Ticket { label: Label, } rite active(ticket: &Ticket) -> bool { return ticket.label.enabled; } rite main() { vessel ticket = Ticket { label: Label { text: "pulse", enabled: true } }; if active(&ticket) { io::println(ticket.label.text); } }"#) => "pulse\n";
    record_match_uses_named_fields_and_tests_them_together("tissue Point { x: int, y: int, } rite classify(p: Point) -> int { return match p { Point { y: -1, x: 2 } => 10, Point { x: 2, y: n } => n + 20, Point { y: n } => n + 30, }; } rite main() { io::println(classify(Point { y: -1, x: 2 })); io::println(classify(Point { y: 5, x: 2 })); io::println(classify(Point { y: -1, x: 9 })); }") => "10\n25\n29\n";
    record_match_evaluates_scrutinee_once_and_preserves_fallback_binding("tissue Point { x: int, y: int, } rite point() -> Point { io::println(1); return Point { y: 20, x: 5 }; } rite main() { match point() { Point { x: 0 } => io::println(99), other => io::println(other.y), } }") => "1\n20\n";
    irrefutable_record_match_scopes_its_field_bindings("tissue Point { x: int, y: int, } rite main() { vessel x = 8; vessel p = Point { x: 1, y: 2 }; match p { Point { y: x, x: _ } => io::println(x), } io::println(x); }") => "2\n8\n";
    option_payload_patterns_preserve_arm_order("rite classify(item: Option[int]) -> int { return match item { Option::Some(0) => 10, Some(-1) => 20, Some(other) => other + 1, Option::None => 99, }; } rite main() { io::println(classify(Some(0))); io::println(classify(Some(-1))); io::println(classify(Some(40))); io::println(classify(None)); }") => "10\n20\n41\n99\n";
    result_payload_patterns_fall_through_without_projecting_wrong_tag(r#"rite classify(item: Result[str, str]) -> int { return match item { Err("missing") => 1, Ok("yes") => 2, Ok(other) => other.len(), _ => 4, }; } rite main() { io::println(classify(Err("missing"))); io::println(classify(Ok("yes"))); io::println(classify(Ok("other"))); io::println(classify(Err("different"))); }"#) => "1\n2\n5\n4\n";
    variant_match_binds_the_whole_fallback_value("rite value(input: Option[int]) -> int { return match input { Some(n) => n, None => 0, }; } rite classify(input: Option[int]) { match input { Some(0) => io::println(10), rest => io::println(value(rest)), } } rite main() { classify(Some(7)); classify(None); }") => "7\n0\n";
    result_unit_payload_can_be_matched("rite classify(item: Result[(), str]) -> int { return match item { Ok(()) => 1, Err(_) => 0, }; } rite main() { io::println(classify(Ok(()))); }") => "1\n";
    result_unit_payload_can_be_bound_after_propagation("rite initial() -> Result[(), str] { return Ok(()); } rite next() -> Result[(), str] { vessel value = initial()?; return Ok(value); } rite main() { match next() { Ok(()) => io::println(1), Err(_) => io::println(0), } }") => "1\n";
    integer_match_uses_literal_cases_and_binding("rite classify(n: int) -> int { return match n { -2 => 20, -1 => 10, 0 => 0, 1000 => 1, other => other + 1, }; } rite main() { io::println(classify(-2)); io::println(classify(1000)); io::println(classify(41)); }") => "20\n1\n42\n";
    exhaustive_boolean_match_needs_no_wildcard("rite classify(flag: bool) -> int { return match flag { false => 10, true => 20, }; } rite main() { io::println(classify(false)); io::println(classify(true)); }") => "10\n20\n";
    match_evaluates_scrutinee_once_and_only_runs_selected_arm(r#"rite subject() -> int { io::println(7); return 5; } rite main() { match subject() { 0 => panic("wrong arm"), 5 => io::println(42), _ => panic("fallthrough"), } }"#) => "7\n42\n";
    literal_fossils(r#"fossil N: int = -7; fossil FLAG: bool = true; fossil LABEL: str = "culture"; rite main() { if FLAG { io::println(LABEL); io::println(N); } }"#) => "culture\n-7\n";
    match_result_success(r"rite read() -> Result[int, str] { return Ok(12); } rite main() { match read() { Ok(n) => io::println(n), Err(e) => io::println(e), } }") => "12\n";
    borrowed_array_iteration("rite main() { vessel numbers = [3, 5, 7]; for n in &numbers { io::println(n); } }") => "3\n5\n7\n";
    shared_reference_array_indexes_and_passes_snapshots(r#"
        rite select(values: [&int; 2], index: int) -> int { return *values[index]; }
        rite main() {
            vessel mut first = -7;
            vessel second = 42;
            vessel values = [&first, &second];
            vessel reference = values[0];
            io::println(*reference);
            io::println(select(values, 1));
            first = 8;
            io::println(first);
            vessel enabled = true;
            vessel flags = [&enabled];
            io::println(*flags[0]);
            vessel label = "culture";
            vessel labels = [&label];
            io::println(*labels[0]);
        }"#) => "-7\n42\n8\ntrue\nculture\n";
    iterating_an_array_of_shared_references_preserves_order(r"
        rite main() {
            vessel first = 3;
            vessel second = 5;
            vessel values = [&second, &first];
            for reference in values { io::println(*reference); }
            for reference in &values { io::println(**reference); }
        }") => "5\n3\n5\n3\n";
    shared_reference_array_can_supply_a_borrowed_slice(r"
        rite sum(values: &[&int]) -> int { return *values[0] + *values[1]; }
        rite main() {
            vessel left = 19;
            vessel right = 23;
            vessel items = [&left, &right];
            io::println(sum(&items));
        }") => "42\n";
}

programs! {
    shared_borrow_of_an_owner_reads_each_primitive(r#"
        rite whole(value: &~int) -> int { return **value; }
        rite half(value: &~float) -> float { return **value / 2.0; }
        rite pick(value: &~bool) -> int { if **value { return 1; } return 0; }
        rite text(value: &~str) -> str { return **value; }
        rite main() {
            vessel count = ~7;
            vessel ratio = ~3.0;
            vessel ready = ~true;
            vessel label = ~("cul" ++ "ture");
            io::println(whole(&count));
            io::println(half(&ratio));
            io::println(pick(&ready));
            io::println(text(&label));
            vessel view = &count;
            vessel first = **view;
            io::println(first + **view);
            io::println(*count);
            io::println(*label);
        }"#) => "7\n1.5\n1\nculture\n14\n7\nculture\n";
    shared_borrow_of_an_owner_passes_on(r"
        rite read(value: &int) -> int { return *value; }
        rite whole(value: &~int) -> int { return **value; }
        rite inner(value: &~int) -> int { return read(&**value); }
        rite again(value: &~int) -> int { return whole(value) + whole(&*value); }
        rite twice(value: & &~int) -> int { return ***value; }
        rite main() {
            vessel count = ~7;
            vessel view = &count;
            io::println(inner(&count));
            io::println(again(&count));
            io::println(twice(&view));
        }") => "7\n14\n7\n";
    shared_borrow_of_an_owner_reads_texts_options_and_records(r#"
        tissue Cell { name: str, size: int, }
        rite length(value: &~str) -> int { return (**value).len() + (*value).len(); }
        rite louder(value: &~str) -> str { return **value ++ "!"; }
        rite show(value: &~Option[str]) {
            match **value {
                Some(text) => io::println(text),
                None => io::println("none"),
            }
        }
        rite size(value: &~Cell) -> int { return (**value).size + (*value).size + value.size; }
        rite name(value: &~Cell) -> str { return (**value).name; }
        rite main() {
            vessel label = ~("a" ++ "b");
            io::println(length(&label));
            io::println(louder(&label));
            vessel found: Option[str] = Some("c" ++ "d");
            vessel kept = ~found;
            show(&kept);
            show(&kept);
            vessel cell = ~Cell { name: "e" ++ "f", size: 3 };
            io::println(size(&cell));
            io::println(name(&cell));
            io::println((*cell).name);
        }"#) => "4\nab!\ncd\ncd\n9\nef\nef\n";
    shared_borrow_of_an_owner_reads_collections(r"
        graft std::collections::Vec;
        graft std::collections::Map;
        rite total(values: &~Vec[int]) -> int {
            vessel mut sum = (**values).len() * 100 + (**values)[1] * 10 + (*values)[1];
            for value in &**values { sum = sum + *value; }
            return sum;
        }
        rite count(values: &~Map[int, int]) -> int { return (**values).len(); }
        rite main() {
            vessel mut values = ~Vec::new();
            values.push(4);
            values.push(5);
            io::println(total(&values));
            vessel mut pairs = ~Map::new();
            pairs.insert(1, 4);
            io::println(count(&pairs));
        }") => "264\n1\n";
}

programs! {
    set_keeps_distinct_integer_values(r"
        graft std::collections::Set;
        rite main() {
            vessel mut values: Set[int] = Set::new();
            io::println(values.is_empty());
            for i in 0..64 { assert_eq(values.insert(0 - i), true); }
            io::println(values.insert(0));
            io::println(values.contains(-63));
            io::println(values.contains(63));
            io::println(values.len());
        }
    ") => "true\nfalse\ntrue\nfalse\n64\n";
    queue_preserves_fifo_order_across_wraparound_and_growth(r"
        graft std::collections::Queue;
        rite main() {
            vessel mut values: Queue[int] = Queue::new();
            match values.pop() { Some(_) => assert_eq(true, false), None => {}, };
            for i in 0..4 { values.push(i); }
            for i in 0..2 {
                match values.pop() { Some(n) => assert_eq(n, i), None => assert_eq(true, false), };
            }
            for i in 4..12 { values.push(i); }
            match values.peek() { Some(n) => io::println(n), None => assert_eq(true, false), };
            io::println(values.len());
            for i in 2..12 {
                match values.pop() { Some(n) => assert_eq(n, i), None => assert_eq(true, false), };
            }
            io::println(values.is_empty());
        }
    ") => "2\n10\ntrue\n";
}

programs! {
    native_float_records_preserve_copy_arithmetic_and_results(r#"
        tissue Point { x: float, y: float, }
        derive Copy for Point;
        fossil OFFSET: float = -0.5;
        rite divide(a: float, b: float) -> Result[float, str] {
            if b == 0.0 { return Err("division by zero"); }
            return Ok(a / b);
        }
        rite compute(p: Point) -> Result[float, str] {
            vessel ratio = divide(p.x + OFFSET, p.y)?;
            return Ok(ratio % 2.0);
        }
        rite main() {
            vessel point = Point { x: 7.0, y: 2.0 };
            vessel copy = point;
            io::println(point.x);
            match compute(copy) {
                Ok(value) => io::println(value),
                Err(error) => io::println(error),
            }
            match divide(1.0, -0.0) {
                Ok(value) => io::println(value),
                Err(error) => io::println(error),
            }
        }
    "#) => "7\n1.25\ndivision by zero\n";
    native_float_vectors_and_mutable_references(r#"
        graft std::collections::Vec;
        rite double(value: &mut float) { *value = *value * 2.0; }
        rite main() {
            vessel mut scalar = 3.25;
            double(&mut scalar);
            vessel mut samples: Vec[float] = Vec::new();
            samples.push(scalar);
            samples.push(-1.25);
            io::println(samples[0]);
            match samples.pop() { Some(sample) => io::println(sample), None => io::println("empty"), }
            vessel owned = ~scalar;
            io::println(*owned);
        }
    "#) => "6.5\n-1.25\n6.5\n";
}

bodies! {
    native_float_ieee_comparisons("vessel nan = 0.0 / 0.0; assert_eq(0.0, -0.0); io::println(nan == nan); io::println(nan != nan); io::println(nan < 1.0); io::println(3.5 >= 2.5); io::println(-0.0);") => "false\ntrue\nfalse\ntrue\n-0\n";
}

programs! {
    native_char_records_collections_and_patterns(r#"
        graft std::collections::Vec;
        tissue Sample { glyph: char, }
        fossil A: char = 'A';
        rite main() {
            vessel sample = Sample { glyph: '🔥' };
            vessel mut glyphs: Vec[char] = Vec::new();
            glyphs.push(A);
            glyphs.push(sample.glyph);
            match glyphs[0] {
                'A' => io::println(sample.glyph),
                _ => io::println("wrong"),
            }
            io::println('é');
            io::println('雪');
            io::println('a' < 'é');
            io::println('\0');
        }
    "#) => "🔥\né\n雪\ntrue\n\0\n";
    native_float_and_string_literal_matches(r#"
        rite main() {
            match -1.25 {
                -1.25 => io::println("matched float"),
                _ => io::println("wrong"),
            }
            match "é" {
                "é" => io::println("matched string"),
                _ => io::println("wrong"),
            }
        }
    "#) => "matched float\nmatched string\n";
}

programs! {
    print_leaves_the_line_open(r#"
        graft std::fmt;
        rite main() {
            io::print("a");
            io::print(1);
            io::print(true);
            io::print('c');
            io::print(1.5);
            io::print(fmt::format("{}!", 2));
            io::print("");
            io::println("");
        }"#) => "a1truec1.52!\n";
    void_is_a_value_that_carries_nothing(r#"
        graft std::fmt;
        rite check(n: int) -> Result[void, str] {
            if n > 1 { return Err(fmt::format("{} is too many", n)); }
            return Ok(());
        }
        rite both(n: int) -> Result[void, str] {
            check(n)?;
            return check(n + 1);
        }
        rite same[T](item: T) -> T { return item; }
        rite nothing() -> void { return; }
        rite main() {
            for n in 0..3 {
                match both(n) {
                    Ok(_) => io::println("fine"),
                    Err(problem) => io::println(problem),
                }
            }
            vessel mut held = nothing();
            held = ();
            held = same(held);
            match held { () => io::println("nothing"), }
            vessel (left, right) = ((), 4);
            match Some(left) {
                Some(_) => io::println(right),
                None => io::println("none"),
            }
        }"#) => "fine\n2 is too many\n2 is too many\nnothing\n4\n";
    calls_and_literals_can_be_borrowed_in_place(r#"
        graft std::collections::Vec;
        graft std::fmt;
        rite numbers(count: int) -> Vec[int] {
            vessel mut items = Vec::new();
            for n in 0..count { items.push(n); }
            return items;
        }
        rite total(items: &Vec[int]) -> int {
            vessel mut sum = 0;
            for n in 0..items.len() { sum = sum + items[n]; }
            return sum;
        }
        rite size(text: &str) -> int { return text.len(); }
        rite twice(n: &int) -> int { return *n * 2; }
        rite main() {
            io::println(total(&numbers(4)));
            io::println(size(&fmt::format("{}{}", 10, 20)));
            io::println(size(&"abc"));
            io::println(twice(&(3 + 4)));
            vessel kept = &numbers(5);
            io::println(total(kept) + total(&numbers(3)));
        }"#) => "6\n4\n3\n14\n13\n";
}

// Texts around the steps of eight bytes in which they are copied, compared and searched.
const SHORT_TEXTS: &str = r##"
graft std::collections::Vec;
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
"##;

// Each text is equal to a copy of itself, and not to one that differs in its first, middle or last
// byte. Then the second part of three, and the edges of split.
fn short_texts_output() -> String {
    let base = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!$%&()*+-./:;<=>?";
    let mut expected = String::from("true\n");
    expected += &"true\nfalse\nfalse\nfalse\n".repeat(70);
    for length in 0..71 {
        expected += &format!("<{}>\n", &base[3..3 + length]);
    }
    expected
        + r#"[""]
["", ""]
["", "a"]
["a", ""]
["a", "", "b"]
["ab"]
["a", "a", ""]
["0123456", "89abcdef", "0123456789abcdef", ""]
["abc", "defghijklm", "èmnopqrstuvwxyzABCDEF", "GHIJKLMNOPQR"]
["ab", "-cdefghij", "-"]
"#
}

#[test]
fn short_texts() {
    golden(SHORT_TEXTS, &short_texts_output(), false);
}

mod short_texts {
    #[test]
    fn release() {
        super::golden(super::SHORT_TEXTS, &super::short_texts_output(), true);
    }
}

#[test]
fn void_cannot_be_printed() {
    for call in [
        "io::println(())",
        "io::print(())",
        "io::eprintln(())",
        "io::println(io::println(1))",
    ] {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("main.nc"),
            format!("rite main() {{ {call}; }}"),
        )
        .unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
            .current_dir(dir.path())
            .args(["run", "main.nc", "--no-color"])
            .output()
            .unwrap();
        assert!(!output.status.success(), "{call}");
        assert!(output.stdout.is_empty(), "{call}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("`void` has no text form"), "{stderr}");
    }
}
