// The layout of MIR, and its text.
//
// All of a program is one flat vector. Rows refer to each other by index, as in the
// arena. Its header also has the state of the function that is being lowered.

graft std::collections::Vec;
graft std::fmt;
graft std::io;
graft arena;
graft lexer;
graft literal;
graft tissues;

expose fossil NONE: int = 0;

expose fossil FUNCTIONS: int = 1;
expose fossil INSTANCES: int = 3;
/// Why the program cannot be lowered, a type or a name for the text, and the place.
expose fossil FAULT: int = 5;
expose fossil DETAIL: int = 6;
expose fossil FAULT_SPAN: int = 7;

/// The block that is being filled, or `NONE` after its end.
expose fossil CURRENT: int = 8;
expose fossil OWNERS: int = 9;
expose fossil NAMES: int = 10;
expose fossil LOOP: int = 11;
expose fossil LOCALS: int = 12;
expose fossil LOCAL_COUNT: int = 14;
expose fossil TEMPS: int = 15;
expose fossil TEMP_COUNT: int = 17;
expose fossil BLOCKS: int = 18;
expose fossil BLOCK_COUNT: int = 20;
/// The function that is being lowered, as an instance.
expose fossil INSTANCE: int = 21;
expose fossil CALLBACKS: int = 22;
/// The number of the first instance that is not an item or a method.
expose fossil FIRST_INSTANCE: int = 23;
fossil HEADER: int = 24;

expose fossil NEXT: int = 0;

// A value: a kind and a number. A temporary is one too, with its tissue, and so is the
// slot of a local, with the type that the source gives it.
expose fossil KIND: int = 1;
expose fossil NUMBER: int = 2;
expose fossil TISSUE: int = 3;
expose fossil TYPE: int = 4;
expose fossil INT: int = 1;
expose fossil FLOAT: int = 2;
expose fossil CHAR: int = 3;
expose fossil BOOL: int = 4;
expose fossil TEMP: int = 5;
expose fossil LOCAL: int = 6;

// A block: its number, its instructions, and how it ends.
expose fossil BLOCK_NUMBER: int = 1;
expose fossil INSTRUCTIONS: int = 2;
expose fossil END: int = 4;
expose fossil VALUE: int = 5;
expose fossil YES: int = 6;
expose fossil NO: int = 7;
/// The cases of a switch, as a count and then a key and a block for each.
expose fossil CASES: int = 8;
expose fossil JUMP: int = 1;
expose fossil BRANCH: int = 2;
expose fossil SWITCH: int = 3;
expose fossil RETURN: int = 4;
expose fossil PANIC: int = 5;
expose fossil EXTERN: int = 6;
/// After a call that does not come back. Nothing follows, and this makes no code. Only
/// `fields` ends a block so, and `joined` copies some.
expose fossil NEVER: int = 7;

// An instruction: a place, an operation, the temporary it makes, two operands, and the
// values that it takes.
expose fossil SPAN: int = 1;
expose fossil OPERATION: int = 2;
expose fossil OUT: int = 3;
expose fossil FIRST: int = 4;
expose fossil SECOND: int = 5;
expose fossil COUNT: int = 6;
expose fossil VALUES: int = 7;

/// A text: how it is written and its tome, and then where it starts and ends.
expose fossil STRING: int = 1;
expose fossil LOAD: int = 2;
expose fossil STORE: int = 3;
expose fossil BORROW_LOCAL: int = 4;
expose fossil LOAD_REF: int = 5;
expose fossil STORE_REF: int = 6;
expose fossil TAKE_OWNED: int = 7;
expose fossil READ_OWNED: int = 8;
expose fossil DROP_OWNED: int = 9;
expose fossil RELEASE: int = 10;
/// An operation on an owned vector or collection: the owner and the operation.
expose fossil OWNED_VECTOR: int = 11;
expose fossil OWNED_COLLECTION: int = 12;
expose fossil UNARY: int = 13;
expose fossil BINARY: int = 14;
/// A call of the rite with a number, or of an intrinsic.
expose fossil CALL_RITE: int = 15;
expose fossil CALL: int = 16;
/// The second operand of a call that goes to the runtime in any case, as the code before it
/// has found that nothing faster is left. Only `fields` makes these.
expose fossil BY_RUNTIME: int = 1;
/// An operation on memory, in the code of the runtime. `native` makes these of calls, and
/// passes for release mode make some too. They take an address, a distance, and what to
/// store. `STATE` takes nothing, and `HIGH` takes two numbers.
expose fossil MEMORY: int = 17;
expose fossil READ: int = 1;
expose fossil READ_BYTE: int = 2;
expose fossil WRITE: int = 3;
expose fossil WRITE_BYTE: int = 4;
expose fossil READ_FOUR: int = 5;
expose fossil WRITE_FOUR: int = 6;
/// The address of the memory that the runtime has of its own.
expose fossil STATE: int = 7;
/// The upper half of the product of two numbers without signs.
expose fossil HIGH: int = 8;
/// An item, at an address plus eight times an index. Only `ranges` and `fields` make these.
expose fossil READ_ITEM: int = 9;
expose fossil WRITE_ITEM: int = 10;
/// Two floats at an address plus a distance, or one float twice. Only `lanes` makes these.
expose fossil READ_PAIR: int = 11;
expose fossil WRITE_PAIR: int = 12;
expose fossil BOTH: int = 13;
/// Whether one number is less than another, both without signs. Only `fields` and
/// `joined` make these.
expose fossil BELOW: int = 14;
/// What the operation before this one put in the spare place of the frame.
expose fossil SPARE: int = 18;

/// A literal, a part of a template, or the message of a match that fits nothing.
expose fossil QUOTED: int = 1;
expose fossil TEMPLATE: int = 2;
expose fossil INVALID_MATCH: int = 3;
expose fossil INVALID_MATCH_TEXT: str = "native match received an invalid value";

// A function: its number, the count of its parameters, its result, place and name, the
// first of its locals, temporaries and blocks, and whether C knows it by its name.
expose fossil SYMBOL: int = 1;
expose fossil PARAMETERS: int = 2;
expose fossil RESULT: int = 3;
expose fossil PLACE: int = 4;
expose fossil NAME: int = 5;
expose fossil FIRST_LOCAL: int = 6;
expose fossil FIRST_TEMP: int = 7;
expose fossil FIRST_BLOCK: int = 8;
expose fossil IS_C: int = 9;
expose fossil FUNCTION_SIZE: int = 10;

expose rite create() -> Vec[int] {
    vessel mut code = Vec::new();
    for _ in 0..HEADER {
        code.push(NONE);
    }
    return code;
}

/// A row of this size, with zeros.
expose rite add(code: &mut Vec[int], size: int) -> int {
    vessel row = code.len();
    for _ in 0..size {
        code.push(NONE);
    }
    return row;
}

expose rite append(code: &mut Vec[int], list: int, row: int) {
    vessel last = code[list + 1];
    if last == NONE {
        code[list] = row;
    } else {
        code[last + NEXT] = row;
    }
    code[list + 1] = row;
}

expose rite constant(code: &mut Vec[int], kind: int, number: int) -> int {
    vessel row = add(&mut *code, TYPE + 1);
    code[row + KIND] = kind;
    code[row + NUMBER] = number;
    return row;
}

/// Add a local or a temporary to its list in the header, and count it.
expose rite add_place(code: &mut Vec[int], kind: int, list: int, count: int, tissue_kind: int) -> int {
    vessel number = code[count];
    code[count] = number + 1;
    vessel place = constant(&mut *code, kind, number);
    code[place + TISSUE] = tissue_kind;
    append(&mut *code, list, place);
    return place;
}

expose rite add_block(code: &mut Vec[int]) -> int {
    vessel number = code[BLOCK_COUNT];
    code[BLOCK_COUNT] = number + 1;
    vessel row = add(&mut *code, CASES + 1);
    code[row + BLOCK_NUMBER] = number;
    append(&mut *code, BLOCKS, row);
    return row;
}

/// Add an instruction to the current block. Its values are added by `add_value`.
expose rite emit(code: &mut Vec[int], span: int, operation: int, out: int, first: int, second: int) -> int {
    vessel row = add(&mut *code, VALUES);
    code[row + SPAN] = span;
    code[row + OPERATION] = operation;
    code[row + OUT] = out;
    code[row + FIRST] = first;
    code[row + SECOND] = second;
    vessel block = code[CURRENT];
    append(&mut *code, block + INSTRUCTIONS, row);
    return row;
}

/// Add a value to the instruction that was emitted last.
expose rite add_value(code: &mut Vec[int], instruction: int, value: int) {
    code.push(value);
    code[instruction + COUNT] = code[instruction + COUNT] + 1;
}

/// End a block that has no end yet.
expose rite end_block(code: &mut Vec[int], block: int, kind: int, value: int, yes: int, no: int) {
    code[block + END] = kind;
    code[block + VALUE] = value;
    code[block + YES] = yes;
    code[block + NO] = no;
}

/// End the current block.
expose rite finish(code: &mut Vec[int], kind: int, value: int, yes: int, no: int) {
    vessel block = code[CURRENT];
    end_block(&mut *code, block, kind, value, yes, no);
    code[CURRENT] = NONE;
}

expose rite jump(code: &mut Vec[int], to: int) {
    finish(&mut *code, JUMP, NONE, to, NONE);
}

/// Let the ways from a block to another one go to a third.
expose rite redirect(code: &mut Vec[int], block: int, from: int, to: int) {
    if code[block + YES] == from {
        code[block + YES] = to;
    }
    if code[block + NO] == from {
        code[block + NO] = to;
    }
    if code[block + END] == SWITCH {
        vessel cases = code[block + CASES];
        for i in 0..code[cases] {
            if code[cases + 2 + i * 2] == from {
                code[cases + 2 + i * 2] = to;
            }
        }
    }
}

/// Say why the program cannot be lowered.
expose rite fail(code: &mut Vec[int], span: int, fault: int, detail: int) -> Option[int] {
    code[FAULT] = fault;
    code[DETAIL] = detail;
    code[FAULT_SPAN] = span;
    return None;
}

/* ----------------------------------------------------------------- operations */

expose fossil ADD: int = 1;
expose fossil SUB: int = 2;
expose fossil MUL: int = 3;
expose fossil DIV: int = 4;
expose fossil REM: int = 5;
expose fossil EQ: int = 6;
expose fossil NE: int = 7;
expose fossil LT: int = 8;
expose fossil LE: int = 9;
expose fossil GT: int = 10;
expose fossil GE: int = 11;
expose fossil NEG: int = 12;
expose fossil NOT: int = 13;
// Operations on the bits of two integers. The shifts use the lowest six bits of the second
// one, and the one down keeps the sign.
expose fossil AND: int = 14;
expose fossil OR: int = 15;
expose fossil XOR: int = 16;
expose fossil SHL: int = 17;
expose fossil SHR: int = 18;
// Operations on one value again. The first gives the float nearest to an integer. The second
// cuts the fraction off a float, and gives the nearest integer there is, or zero for no number.
expose fossil TO_FLOAT: int = 19;
expose fossil TO_INT: int = 20;

expose rite operator_name(operator: int) -> str {
    return match operator {
        1 => "add",
        2 => "sub",
        3 => "mul",
        4 => "div",
        5 => "rem",
        6 => "eq",
        7 => "ne",
        8 => "lt",
        9 => "le",
        10 => "gt",
        11 => "ge",
        12 => "neg",
        14 => "and",
        15 => "or",
        16 => "xor",
        17 => "shl",
        18 => "shr",
        19 => "to_float",
        20 => "to_int",
        _ => "not",
    };
}

// What the runtime supplies.
expose fossil RT_PRINTLN: int = 1;
expose fossil RT_EPRINTLN: int = 2;
expose fossil RT_PRINT: int = 3;
expose fossil RT_STR_CONCAT: int = 4;
expose fossil RT_STR_UPPERCASE: int = 5;
expose fossil RT_STR_LEN: int = 6;
expose fossil RT_STR_TRIM: int = 7;
expose fossil RT_STR_SLICE: int = 8;
expose fossil RT_STR_PARSE: int = 9;
expose fossil RT_STR_SPLIT: int = 10;
expose fossil RT_STR_BYTE_AT: int = 11;
expose fossil RT_DISPLAY: int = 12;
expose fossil RT_FORMAT_JOIN: int = 13;
expose fossil RT_RESULT_OK: int = 14;
expose fossil RT_RESULT_OK_STR: int = 15;
expose fossil RT_RESULT_ERR: int = 16;
expose fossil RT_RESULT_IS_OK: int = 17;
expose fossil RT_RESULT_INT: int = 18;
expose fossil RT_RESULT_PAYLOAD: int = 19;
expose fossil RT_RESULT_STR: int = 20;
expose fossil RT_RESULT_ERROR: int = 21;
expose fossil RT_READ_TO_STRING: int = 22;
expose fossil RT_READ_LINE: int = 23;
expose fossil RT_READ_ALL: int = 24;
expose fossil RT_ARGS: int = 25;
expose fossil RT_OWN_STR: int = 26;
expose fossil RT_OWN_VECTOR: int = 27;
expose fossil RT_OWN_COLLECTION: int = 28;
expose fossil RT_OWN_AGGREGATE: int = 29;
expose fossil RT_OWN_BITS: int = 30;
expose fossil RT_WRITE: int = 31;
expose fossil RT_ASSERT_EQ: int = 32;
expose fossil RT_VEC_NEW: int = 33;
expose fossil RT_STR_VEC_NEW: int = 34;
expose fossil RT_STR_VEC_PUSH: int = 35;
expose fossil RT_STR_VEC_GET: int = 36;
expose fossil RT_STR_VEC_POP: int = 37;
expose fossil RT_STR_VEC_LEN: int = 38;
expose fossil RT_STR_VEC_INDEX: int = 39;
expose fossil RT_STR_VEC_SET: int = 40;
expose fossil RT_TYPED_VEC_NEW: int = 41;
expose fossil RT_TYPED_VEC_PUSH: int = 42;
expose fossil RT_TYPED_VEC_GET: int = 43;
expose fossil RT_TYPED_VEC_POP: int = 44;
expose fossil RT_TYPED_VEC_LEN: int = 45;
expose fossil RT_TYPED_VEC_INDEX: int = 46;
expose fossil RT_TYPED_VEC_SET: int = 47;
expose fossil RT_RECORD_NEW: int = 48;
expose fossil RT_RECORD_SET: int = 49;
expose fossil RT_RECORD_GET: int = 50;
expose fossil RT_VEC_PUSH: int = 51;
expose fossil RT_VEC_GET: int = 52;
expose fossil RT_VEC_POP: int = 53;
expose fossil RT_VEC_SET: int = 54;
expose fossil RT_MAP_NEW: int = 55;
expose fossil RT_MAP_INSERT: int = 56;
expose fossil RT_MAP_GET: int = 57;
expose fossil RT_MAP_LEN: int = 58;
expose fossil RT_SET_NEW: int = 59;
expose fossil RT_SET_INSERT: int = 60;
expose fossil RT_SET_CONTAINS: int = 61;
expose fossil RT_SET_LEN: int = 62;
expose fossil RT_QUEUE_NEW: int = 63;
expose fossil RT_QUEUE_PUSH: int = 64;
expose fossil RT_QUEUE_POP: int = 65;
expose fossil RT_QUEUE_PEEK: int = 66;
expose fossil RT_QUEUE_LEN: int = 67;
expose fossil RT_OPTION_SOME: int = 68;
expose fossil RT_OPTION_NONE: int = 69;
expose fossil RT_OPTION_IS_SOME: int = 70;
expose fossil RT_OPTION_INT: int = 71;
expose fossil RT_OPTION_PAYLOAD: int = 72;
expose fossil RT_LEN: int = 73;
expose fossil RT_INDEX: int = 74;
expose fossil RT_WRITE_BYTES: int = 75;
// These read a number from a collection, or take it out, and tell whether there is one.
// `SPARE` directly after one of them gives the number. Only `placement` makes them.
expose fossil RT_VEC_FIND: int = 76;
expose fossil RT_VEC_TAKE: int = 77;
expose fossil RT_MAP_FIND: int = 78;
expose fossil RT_QUEUE_FIRST: int = 79;
expose fossil RT_QUEUE_TAKE: int = 80;
expose fossil RT_READ_BYTES: int = 81;
expose fossil RT_STR_FROM_BYTES: int = 82;

expose rite intrinsic_name(intrinsic: int) -> str {
    return match intrinsic {
        1 => "println",
        2 => "eprintln",
        3 => "print",
        4 => "str_concat",
        5 => "str_uppercase",
        6 => "str_len",
        7 => "str_trim",
        8 => "str_slice",
        9 => "str_parse",
        10 => "str_split",
        11 => "str_byte_at",
        12 => "display",
        13 => "format_join",
        14 => "result_ok",
        15 => "result_ok_str",
        16 => "result_err",
        17 => "result_is_ok",
        18 => "result_int",
        19 => "result_payload",
        20 => "result_str",
        21 => "result_error",
        22 => "read_to_string",
        23 => "read_line",
        24 => "read_all",
        25 => "args",
        26 => "own_str",
        27 => "own_vector",
        28 => "own_collection",
        29 => "own_aggregate",
        30 => "own_bits",
        31 => "write",
        32 => "assert_eq",
        33 => "vec_new",
        34 => "str_vec_new",
        35 => "str_vec_push",
        36 => "str_vec_get",
        37 => "str_vec_pop",
        38 => "str_vec_len",
        39 => "str_vec_index",
        40 => "str_vec_set",
        41 => "typed_vec_new",
        42 => "typed_vec_push",
        43 => "typed_vec_get",
        44 => "typed_vec_pop",
        45 => "typed_vec_len",
        46 => "typed_vec_index",
        47 => "typed_vec_set",
        48 => "record_new",
        49 => "record_set",
        50 => "record_get",
        51 => "vec_push",
        52 => "vec_get",
        53 => "vec_pop",
        54 => "vec_set",
        55 => "map_new",
        56 => "map_insert",
        57 => "map_get",
        58 => "map_len",
        59 => "set_new",
        60 => "set_insert",
        61 => "set_contains",
        62 => "set_len",
        63 => "queue_new",
        64 => "queue_push",
        65 => "queue_pop",
        66 => "queue_peek",
        67 => "queue_len",
        68 => "option_some",
        69 => "option_none",
        70 => "option_is_some",
        71 => "option_int",
        72 => "option_payload",
        73 => "len",
        74 => "index",
        75 => "write_bytes",
        81 => "read_bytes",
        _ => "str_from_bytes",
    };
}

// The operations on an owned vector.
expose fossil VEC_OP_LEN: int = 1;
expose fossil VEC_OP_INDEX: int = 2;
expose fossil VEC_OP_GET: int = 3;
expose fossil VEC_OP_PUSH: int = 4;
expose fossil VEC_OP_POP: int = 5;
expose fossil VEC_OP_SET: int = 6;
expose fossil VEC_OP_FIND: int = 7;
expose fossil VEC_OP_TAKE: int = 8;

rite vector_name(operation: int) -> str {
    return match operation {
        1 => "len",
        2 => "index",
        3 => "get",
        4 => "push",
        5 => "pop",
        _ => "set",
    };
}

/* ---------------------------------------------------------------------- text */

rite hex(value: int, width: int) -> str {
    vessel mut digits = "";
    vessel mut rest = value;
    while rest > 0 || digits.len() < width {
        digits = hex_digit(rest % 16) ++ digits;
        rest = rest / 16;
    }
    return digits;
}

rite hex_digit(digit: int) -> str {
    return match "0123456789abcdef".slice(digit, digit + 1) {
        Some(found) => found,
        None => "",
    };
}

// The bits of a float. A negative one is one less than the negative of its magnitude.
rite float_text(bits: int) -> str {
    if bits >= 0 {
        return hex(bits, 16);
    }
    vessel magnitude = -1 - bits;
    vessel low = magnitude % 1152921504606846976;
    return hex_digit(magnitude / 1152921504606846976 + 8) ++ hex(low, 15);
}

rite value_text(code: &Vec[int], value: int) -> str {
    vessel number = code[value + NUMBER];
    vessel kind = code[value + KIND];
    if kind == TEMP {
        return fmt::format("%{}", number);
    } else if kind == FLOAT {
        return "f64:" ++ float_text(number);
    } else if kind == CHAR {
        return "char:" ++ hex(number, 1);
    } else if kind == BOOL {
        return fmt::format("{}", number == 1);
    }
    return fmt::format("{}", number);
}

// An owner is a slot, a temporary, or the slot that a temporary points at.
rite owner_text(code: &Vec[int], owner: int) -> str {
    if owner < 0 {
        return fmt::format("*%{}", code[NUMBER - owner]);
    } else if code[owner + KIND] == LOCAL {
        return fmt::format("{}", code[owner + NUMBER]);
    }
    return fmt::format("%{}", code[owner + NUMBER]);
}

rite print_values(code: &Vec[int], instruction: int) {
    for i in 0..code[instruction + COUNT] {
        io::print(" ");
        io::print(value_text(code, code[instruction + VALUES + i]));
    }
}

rite print_bytes(text: &str, start: int, end: int, is_template: bool) {
    vessel mut at = start;
    while at < end {
        vessel (character, next) = literal::character(text, at);
        if lexer::byte(text, at) == 92 {
            io::print(hex(character, 2));
        } else {
            for i in at..next {
                io::print(hex(lexer::byte(text, i), 2));
            }
        }
        at = next;
        // A brace of a template is written twice.
        if is_template && (character == 123 || character == 125) {
            vessel (_, after) = literal::character(text, at);
            at = after;
        }
    }
}

rite print_string(texts: &Vec[str], code: &Vec[int], instruction: int) {
    vessel written = code[instruction + FIRST];
    io::print(fmt::format("string {} -", code[code[instruction + OUT] + NUMBER]));
    if written == INVALID_MATCH {
        vessel message = INVALID_MATCH_TEXT;
        print_bytes(&message, 0, message.len(), false);
    } else {
        print_bytes(&texts[code[instruction + SECOND]], code[instruction + VALUES], code[instruction + VALUES + 1], written == TEMPLATE);
    }
}

rite print_instruction(texts: &Vec[str], code: &Vec[int], row: int) {
    vessel operation = code[row + OPERATION];
    vessel first = code[row + FIRST];
    vessel second = code[row + SECOND];
    vessel mut out = "_";
    if code[row + OUT] != NONE {
        out = fmt::format("{}", code[code[row + OUT] + NUMBER]);
    }
    if operation == STRING {
        print_string(texts, code, row);
    } else if operation == LOAD {
        io::print(fmt::format("load {} {}", out, code[first + NUMBER]));
    } else if operation == STORE {
        io::print(fmt::format("store {} {}", code[first + NUMBER], value_text(code, second)));
    } else if operation == BORROW_LOCAL {
        io::print(fmt::format("borrow_local {} {}", out, code[first + NUMBER]));
    } else if operation == LOAD_REF {
        io::print(fmt::format("load_ref {} {}", out, value_text(code, first)));
    } else if operation == STORE_REF {
        io::print(fmt::format("store_ref {} {}", value_text(code, first), value_text(code, second)));
    } else if operation == TAKE_OWNED {
        io::print(fmt::format("take_owned {} {}", out, code[first + NUMBER]));
    } else if operation == READ_OWNED {
        io::print(fmt::format("read_owned {} {}", out, owner_text(code, first)));
    } else if operation == DROP_OWNED {
        io::print(fmt::format("drop_owned {}", owner_text(code, first)));
    } else if operation == RELEASE {
        io::print(fmt::format("release {}", code[first + NUMBER]));
    } else if operation == OWNED_VECTOR {
        io::print(fmt::format("owned_vec {} {} {}", out, owner_text(code, first), vector_name(second)));
        if code[row + COUNT] == 0 {
            io::print(" _");
        }
        print_values(code, row);
    } else if operation == OWNED_COLLECTION {
        io::print(fmt::format("owned_collection {} {} {}", out, owner_text(code, first), intrinsic_name(second)));
        print_values(code, row);
    } else if operation == UNARY {
        io::print(fmt::format("{} {} {}", operator_name(first), out, value_text(code, second)));
    } else if operation == BINARY {
        io::print(fmt::format("{} {}", operator_name(first), out));
        print_values(code, row);
    } else if operation == CALL_RITE {
        io::print(fmt::format("call {} @{}", out, first));
        print_values(code, row);
    } else {
        io::print(fmt::format("call {} {}", out, intrinsic_name(first)));
        print_values(code, row);
    }
    io::println("");
}

rite print_end(code: &Vec[int], block: int) {
    vessel kind = code[block + END];
    vessel value = code[block + VALUE];
    if kind == JUMP {
        io::println(fmt::format("  jump {}", code[code[block + YES] + BLOCK_NUMBER]));
    } else if kind == BRANCH {
        io::println(fmt::format("  branch {} {} {}", value_text(code, value), code[code[block + YES] + BLOCK_NUMBER], code[code[block + NO] + BLOCK_NUMBER]));
    } else if kind == SWITCH {
        io::print(fmt::format("  switch {} {}", value_text(code, value), code[code[block + YES] + BLOCK_NUMBER]));
        vessel cases = code[block + CASES];
        for i in 0..code[cases] {
            io::print(fmt::format(" {} {}", code[cases + 1 + i * 2], code[code[cases + 2 + i * 2] + BLOCK_NUMBER]));
        }
        io::println("");
    } else if kind == EXTERN {
        io::println("  extern");
    } else if kind == PANIC {
        io::println(fmt::format("  panic {}", value_text(code, value)));
    } else if value == NONE {
        io::println("  return");
    } else {
        io::println(fmt::format("  return {}", value_text(code, value)));
    }
}

rite position(rows: &Vec[int], span: int) -> str {
    return fmt::format("{}:{}:{}", rows[rows[span + arena::PLACE] + arena::ID], rows[span + arena::START], rows[span + arena::END]);
}

rite print_tissues(code: &Vec[int], label: str, first: int) {
    io::print(label);
    vessel mut row = first;
    while row != NONE {
        io::print(" ");
        io::print(tissues::name(code[row + TISSUE]));
        row = code[row + NEXT];
    }
    io::println("");
}

/// Write a program in the format of `necrosis mir`.
expose rite print_program(texts: &Vec[str], names: &Vec[str], rows: &Vec[int], code: &Vec[int]) {
    io::println("mir 1");
    vessel mut function = code[FUNCTIONS];
    while function != NONE {
        io::println(fmt::format("rite {} {} {} {}", code[function + SYMBOL], code[function + PARAMETERS], tissues::name(code[function + RESULT]), position(rows, code[function + PLACE])));
        io::println(fmt::format("name {}", names[code[function + NAME]]));
        print_tissues(code, "locals", code[function + FIRST_LOCAL]);
        print_tissues(code, "temps", code[function + FIRST_TEMP]);
        vessel mut block = code[function + FIRST_BLOCK];
        while block != NONE {
            io::println("block");
            vessel mut row = code[block + INSTRUCTIONS];
            while row != NONE {
                io::print(fmt::format("  at {} ", position(rows, code[row + SPAN])));
                print_instruction(texts, code, row);
                row = code[row + NEXT];
            }
            print_end(code, block);
            block = code[block + NEXT];
        }
        io::println("end");
        function = code[function + NEXT];
    }
}
