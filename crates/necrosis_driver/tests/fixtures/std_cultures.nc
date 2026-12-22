graft std::collections;
graft std::fmt;

tissue Sample { label: str, count: int, }
tissue Event { Data(str, int), Idle, }

rite present_int(option: Option[int]) -> int {
    return match option { Some(value) => value, None => -1, };
}

rite present_str(option: Option[str]) -> str {
    return match option { Some(value) => value, None => "missing", };
}

culture queue_bool_preserves_false_and_true {
    vessel mut queue: collections::Queue[bool] = collections::Queue::new();
    queue.push(false);
    queue.push(true);
    match queue.pop() { Some(value) => assert_eq(value, false), None => assert_eq(false, true), };
    match queue.pop() { Some(value) => assert_eq(value, true), None => assert_eq(false, true), };
}

culture queue_str_peek_and_pop_preserve_utf8 {
    vessel mut queue: collections::Queue[str] = collections::Queue::new();
    queue.push("é\0a");
    match queue.peek() { Some(value) => assert_eq(*value, "é\0a"), None => assert_eq(false, true), };
    assert_eq(present_str(queue.pop()), "é\0a");
    assert_eq(queue.is_empty(), true);
}

culture queue_record_peek_preserves_fields {
    vessel mut queue: collections::Queue[Sample] = collections::Queue::new();
    queue.push(Sample { label: "culture", count: 9 });
    match queue.peek() {
        Some(sample) => { assert_eq(sample.label, "culture"); assert_eq(sample.count, 9); },
        None => assert_eq(false, true),
    }
}

culture queue_tuple_pop_preserves_field_tissues {
    vessel mut queue: collections::Queue[(bool, str)] = collections::Queue::new();
    queue.push((true, "tuple"));
    match queue.pop() {
        Some((enabled, label)) => { assert_eq(enabled, true); assert_eq(label, "tuple"); },
        None => assert_eq(false, true),
    }
}

culture queue_enum_pop_preserves_variant_and_payload {
    vessel mut queue: collections::Queue[Event] = collections::Queue::new();
    queue.push(Event::Data("event", 21));
    match queue.pop() {
        Some(Event::Data(text, count)) => { assert_eq(text, "event"); assert_eq(count, 21); },
        Some(Event::Idle) => assert_eq(false, true),
        None => assert_eq(false, true),
    }
}

culture queue_nested_option_distinguishes_absence {
    vessel mut queue: collections::Queue[Option[int]] = collections::Queue::new();
    queue.push(None);
    queue.push(Some(0));
    match queue.pop() { Some(None) => {}, _ => assert_eq(false, true), };
    match queue.pop() { Some(Some(value)) => assert_eq(value, 0), _ => assert_eq(false, true), };
    match queue.pop() { None => {}, _ => assert_eq(false, true), };
}

culture queue_result_distinguishes_error_and_success {
    vessel mut queue: collections::Queue[Result[bool, str]] = collections::Queue::new();
    queue.push(Err("entry blocked"));
    queue.push(Ok(false));
    match queue.pop() { Some(Err(error)) => assert_eq(error, "entry blocked"), _ => assert_eq(false, true), };
    match queue.pop() { Some(Ok(value)) => assert_eq(value, false), _ => assert_eq(false, true), };
}

culture str_len_empty {
    assert_eq("".len(), 0);
}

culture str_len_ascii {
    assert_eq("abc".len(), 3);
}

culture str_len_utf8 {
    assert_eq("é界😀".len(), 9);
}

culture str_len_nul {
    assert_eq("a\0b".len(), 3);
}

culture str_emptiness {
    assert_eq("".is_empty() && !" ".is_empty(), true);
}

culture trim_ascii_spaces {
    assert_eq("  pulse  ".trim(), "pulse");
}

culture trim_mixed_ascii {
    assert_eq("\t\n a \r\n".trim(), "a");
}

culture trim_unicode_white_space {
    assert_eq("　é ".trim(), "é");
}

culture trim_preserves_internal_space {
    assert_eq("  a  b  ".trim(), "a  b");
}

culture trim_all_whitespace {
    assert_eq(" \t\r\n".trim(), "");
}

culture trim_keeps_nul {
    assert_eq(" \0 ".trim(), "\0");
}

culture uppercase_ascii {
    assert_eq("Pulse 42!".uppercase(), "PULSE 42!");
}

culture uppercase_unicode_latin {
    assert_eq("straße é".uppercase(), "STRASSE É");
}

culture uppercase_greek {
    assert_eq("σς".uppercase(), "ΣΣ");
}

culture uppercase_emoji {
    assert_eq("😀a".uppercase(), "😀A");
}

culture uppercase_empty {
    assert_eq("".uppercase(), "");
}

culture uppercase_nul {
    assert_eq("a\0b".uppercase(), "A\0B");
}

culture slice_full_range {
    assert_eq(present_str("abc".slice(0, 3)), "abc");
}

culture slice_utf8_boundary {
    assert_eq(present_str("aéz".slice(1, 3)), "é");
}

culture slice_empty_middle {
    assert_eq(present_str("abc".slice(2, 2)), "");
}

culture slice_empty_end {
    assert_eq(present_str("abc".slice(3, 3)), "");
}

culture slice_contains_nul {
    assert_eq(present_str("a\0z".slice(1, 2)), "\0");
}

culture slice_rejects_negative {
    match "abc".slice(-1, 2) { None => {}, Some(_) => assert_eq(false, true), }
}

culture slice_rejects_reversed {
    match "abc".slice(2, 1) { None => {}, Some(_) => assert_eq(false, true), }
}

culture slice_rejects_past_end {
    match "abc".slice(0, 4) { None => {}, Some(_) => assert_eq(false, true), }
}

culture slice_rejects_mid_codepoint {
    match "é".slice(1, 2) { None => {}, Some(_) => assert_eq(false, true), }
}

culture split_ascii {
    vessel parts = "a,b,c".split(",");
    assert_eq(parts.len(), 3);
    assert_eq(parts[0], "a");
    assert_eq(parts[1], "b");
    assert_eq(parts[2], "c");
}

culture split_consecutive {
    vessel parts = "a,,b".split(",");
    assert_eq(parts.len(), 3);
    assert_eq(parts[0], "a");
    assert_eq(parts[1], "");
    assert_eq(parts[2], "b");
}

culture split_boundary_empty {
    vessel parts = ",a,".split(",");
    assert_eq(parts.len(), 3);
    assert_eq(parts[0], "");
    assert_eq(parts[1], "a");
    assert_eq(parts[2], "");
}

culture split_no_delimiter {
    vessel parts = "abc".split(",");
    assert_eq(parts.len(), 1);
    assert_eq(parts[0], "abc");
}

culture split_empty_input {
    vessel parts = "".split(",");
    assert_eq(parts.len(), 1);
    assert_eq(parts[0], "");
}

culture split_utf8_delimiter {
    vessel parts = "a界b界c".split("界");
    assert_eq(parts.len(), 3);
    assert_eq(parts[0], "a");
    assert_eq(parts[1], "b");
    assert_eq(parts[2], "c");
}

culture split_empty_separator {
    vessel parts = "é😀".split("");
    assert_eq(parts.len(), 4);
    assert_eq(parts[0], "");
    assert_eq(parts[1], "é");
    assert_eq(parts[2], "😀");
    assert_eq(parts[3], "");
}

culture split_nul_delimiter {
    vessel parts = "a\0b".split("\0");
    assert_eq(parts.len(), 2);
    assert_eq(parts[0], "a");
    assert_eq(parts[1], "b");
}

culture parse_zero {
    assert_eq(present_int("0".parse()), 0);
}

culture parse_positive {
    assert_eq(present_int("123".parse()), 123);
}

culture parse_negative {
    assert_eq(present_int("-27".parse()), -27);
}

culture parse_plus_sign {
    assert_eq(present_int("+17".parse()), 17);
}

culture parse_max_int {
    assert_eq(present_int("9223372036854775807".parse()), 9223372036854775807);
}

culture parse_min_int {
    assert_eq(present_int("-9223372036854775808".parse()), -9223372036854775807 - 1);
}

culture parse_rejects_empty {
    match "".parse() { None => {}, Some(_) => assert_eq(false, true), }
}

culture parse_rejects_sign_only {
    match "-".parse() { None => {}, Some(_) => assert_eq(false, true), }
}

culture parse_rejects_leading_space {
    match " 1".parse() { None => {}, Some(_) => assert_eq(false, true), }
}

culture parse_rejects_trailing_data {
    match "17x".parse() { None => {}, Some(_) => assert_eq(false, true), }
}

culture parse_rejects_non_ascii_digits {
    match "４２".parse() { None => {}, Some(_) => assert_eq(false, true), }
}

culture parse_rejects_overflow {
    match "9223372036854775808".parse() { None => {}, Some(_) => assert_eq(false, true), }
}

culture fmt_display_int {
    assert_eq(fmt::display(-42), "-42");
}

culture fmt_display_bool_true {
    assert_eq(fmt::display(true), "true");
}

culture fmt_display_bool_false {
    assert_eq(fmt::display(false), "false");
}

culture fmt_display_str {
    assert_eq(fmt::display("a\0é"), "a\0é");
}

culture fmt_escaped_braces {
    assert_eq(fmt::format("{{}}"), "{}");
}

culture fmt_mixed_types {
    assert_eq(fmt::format("{} {} {}", "pulse", 7, false), "pulse 7 false");
}

culture fmt_joins_empty_fields {
    assert_eq(fmt::format("{}/{}", "", ""), "/");
}

culture fmt_retains_nul {
    assert_eq(fmt::format("é{}b", "\0"), "é\0b");
}

culture io_println_and_eprintln_return {
    io::println("ready");
    io::println(42);
    io::println(false);
    io::eprintln("notice");
}

culture io_read_line_returns_empty_at_eof {
    match io::read_line() { Ok(value) => assert_eq(value, ""), Err(_) => assert_eq(false, true), }
}

culture io_read_missing_file_returns_err {
    match io::read_to_string("absent-culture-file.txt") { Ok(_) => assert_eq(false, true), Err(message) => assert_eq(message.is_empty(), false), }
}

culture io_write_and_read_utf8_bytes {
    match io::write("stdlib-utf8.txt", "a\0é") { Err(_) => assert_eq(false, true), Ok(_) => {}, };
    match io::read_to_string("stdlib-utf8.txt") { Ok(value) => assert_eq(value, "a\0é"), Err(_) => assert_eq(false, true), }
}

culture io_write_rejects_path_with_nul {
    match io::write("blocked\0path.txt", "") { Ok(_) => assert_eq(false, true), Err(message) => assert_eq(message.is_empty(), false), }
}

culture vec_empty_get {
    vessel values: collections::Vec[int] = collections::Vec::new();
    match values.get(0) { None => {}, Some(_) => assert_eq(false, true), }
}

culture vec_negative_get {
    vessel mut values: collections::Vec[int] = collections::Vec::new();
    values.push(42);
    match values.get(-1) { None => {}, Some(_) => assert_eq(false, true), }
}

culture vec_push_then_index {
    vessel mut values: collections::Vec[int] = collections::Vec::new();
    values.push(42);
    assert_eq(values[0], 42);
}

culture vec_pop_is_lifo {
    vessel mut values: collections::Vec[int] = collections::Vec::new();
    values.push(4);
    values.push(7);
    assert_eq(present_int(values.pop()), 7);
    assert_eq(present_int(values.pop()), 4);
}

culture vec_mutable_push_grows_buffer {
    vessel mut values: collections::Vec[int] = collections::Vec::new();
    for i in 0..128 { values.push(i); }
    assert_eq(values.len(), 128);
    assert_eq(values[127], 127);
}

culture vec_borrowed_element_is_present {
    vessel mut values: collections::Vec[int] = collections::Vec::new();
    values.push(9);
    match values.get(0) { Some(value) => assert_eq(*value, 9), None => assert_eq(false, true), }
}

culture vec_empty_pop {
    vessel mut values: collections::Vec[int] = collections::Vec::new();
    match values.pop() { None => {}, Some(_) => assert_eq(false, true), }
}

culture map_replace_keeps_length {
    vessel mut values: collections::Map[str, int] = collections::Map::new();
    values.insert("a", 1);
    values.insert("a", 2);
    assert_eq(values.len(), 1);
    match values.get("a") { Some(value) => assert_eq(*value, 2), None => assert_eq(false, true), }
}

culture map_distinguishes_utf8_and_nul_keys {
    vessel mut values: collections::Map[str, int] = collections::Map::new();
    values.insert("é", 1);
    values.insert("é\0", 2);
    match values.get("é\0") { Some(value) => assert_eq(*value, 2), None => assert_eq(false, true), }
}

culture map_missing_key_after_insert {
    vessel mut values: collections::Map[bool, str] = collections::Map::new();
    values.insert(true, "one");
    match values.get(false) { None => {}, Some(_) => assert_eq(false, true), }
}

culture set_duplicate_does_not_grow {
    vessel mut values: collections::Set[int] = collections::Set::new();
    assert_eq(values.insert(-7), true);
    assert_eq(values.insert(-7), false);
    assert_eq(values.len(), 1);
}

culture set_string_key_compares_full_bytes {
    vessel mut values: collections::Set[str] = collections::Set::new();
    assert_eq(values.insert("é\0"), true);
    assert_eq(values.contains("é" ++ "\0"), true);
    assert_eq(values.contains("é"), false);
}

culture queue_pop_is_fifo {
    vessel mut values: collections::Queue[int] = collections::Queue::new();
    values.push(4);
    values.push(7);
    assert_eq(present_int(values.pop()), 4);
    assert_eq(present_int(values.pop()), 7);
}

culture queue_empty_peek {
    vessel values: collections::Queue[int] = collections::Queue::new();
    match values.peek() { None => {}, Some(_) => assert_eq(false, true), }
}

rite append_twice(values: &mut collections::Vec[str], value: str) {
    values.push(value);
    values.push(value);
}

culture vec_reference_edits_the_callers_values {
    vessel mut values: collections::Vec[str] = collections::Vec::new();
    append_twice(&mut values, "né");
    values[0] = "first";
    assert_eq(values.len(), 2);
    assert_eq(values[0], "first");
    assert_eq(values[1], "né");
}

culture string_order_follows_utf8_bytes {
    assert_eq("a" < "b", true);
    assert_eq("a" < "a\0", true);
    assert_eq("é" > "z", true);
    assert_eq("a" >= "aa", false);
}

culture byte_at_reads_utf8_and_rejects_bad_indices {
    vessel text = "é";
    assert_eq(present_int(std::str::byte_at(&text, 1)), 169);
    match text.byte_at(2) { None => {}, Some(_) => assert_eq(false, true), }
    match text.byte_at(-1) { None => {}, Some(_) => assert_eq(false, true), }
}

culture tuple_vessels_bind_each_part {
    vessel (count, (name, _)) = (2, ("spore", true));
    assert_eq(count, 2);
    assert_eq(name, "spore");
}
