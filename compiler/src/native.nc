// MIR to ARM64 machine code, without a C compiler.
//
// Every slot and temporary has a place on the stack, and a value is in a register only
// within one instruction of MIR. Values that count their uses are not supported yet, so
// the only texts are the literals of a program, and nothing has to be released.

graft std::collections::Vec;
graft std::fmt;
graft arena;
graft arm64;
graft lexer;
graft literal;
graft macho;
graft mir;
graft symbols;
graft tissues;

// The kinds of places in the code that need an address: a call of a rite, a call of the
// runtime, and the page of a text and its place there.
fossil TO_RITE: int = 1;
fossil TO_RUNTIME: int = 2;
fossil TO_PAGE: int = 3;
fossil TO_OFFSET: int = 4;

// What the runtime supplies. Operations on floats come first, as their operators.
fossil CHECKED_ADD: int = 13;
fossil CHECKED_SUB: int = 14;
fossil CHECKED_MUL: int = 15;
fossil CHECKED_DIV: int = 16;
fossil WRAPPED_DIV: int = 17;
fossil INT_REM: int = 18;
fossil STR_EQUAL: int = 19;
fossil STR_COMPARE: int = 20;
fossil STR_LEN: int = 21;
fossil PRINT_INT: int = 22;
fossil PRINT_FLOAT: int = 23;
fossil PRINT_CHAR: int = 24;
fossil PRINT_BOOL: int = 25;
fossil PRINT_STR: int = 26;
fossil PRINT_PART: int = 27;
fossil PRINT_ERROR: int = 28;
fossil ASSERT_EQ: int = 29;
fossil ASSERT_EQ_FLOAT: int = 30;
fossil ASSERT_EQ_STR: int = 31;
fossil PANIC: int = 32;
fossil SET_ARGS: int = 33;
fossil CHECK_OWNERS: int = 34;
fossil CHECK_LIVE: int = 35;
fossil RUNTIME_COUNT: int = 36;

/// The largest stack frame, whose places fit two amounts of twelve bits.
fossil LARGEST_FRAME: int = 16777216;
fossil STACK_PAGE: int = 4096;
fossil REGISTER_ARGUMENTS: int = 8;
fossil HIGHEST: int = 9223372036854775807;
/// How many bytes an object has before its value.
fossil TEXT_HEADER: int = 16;

/// Where a rite keeps its values, above the arguments that it passes on the stack.
tissue Frame {
    locals: int,
    temps: int,
    size: int,
    checked: bool,
}

rite runtime_name(number: int) -> str {
    if number <= mir::NEG {
        return "float_" ++ mir::operator_name(number);
    }
    return match number {
        13 => "add",
        14 => "sub",
        15 => "mul",
        16 => "div",
        17 => "div_wrapping",
        18 => "rem",
        19 => "str_equal",
        20 => "str_compare",
        21 => "str_len",
        22 => "print_int",
        23 => "print_float",
        24 => "print_char",
        25 => "print_bool",
        26 => "print_str",
        27 => "print",
        28 => "eprint_str",
        29 => "assert_eq",
        30 => "assert_eq_float",
        31 => "assert_eq_str",
        32 => "panic",
        33 => "set_args",
        34 => "check_owners",
        _ => "check_live",
    };
}

/* ---------------------------------------------------------------- what fits */

rite is_supported(tissue_kind: int) -> bool {
    vessel mut value = tissue_kind;
    if tissues::is_reference(value) {
        value = tissues::referent(value);
    }
    return value >= tissues::INT && value <= tissues::STR;
}

rite refuse(rows: &Vec[int], span: int, what: str) -> Result[void, str] {
    return Err(fmt::format("{}: native code does not support {} yet", symbols::position(rows, span), what));
}

rite count(code: &Vec[int], first: int) -> int {
    vessel mut found = 0;
    vessel mut row = first;
    while row != mir::NONE {
        found = found + 1;
        row = code[row + mir::NEXT];
    }
    return found;
}

rite check_slots(rows: &Vec[int], code: &Vec[int], place: int, first: int) -> Result[void, str] {
    vessel mut row = first;
    while row != mir::NONE {
        if !is_supported(code[row + mir::TISSUE]) {
            return refuse(rows, place, "values of tissue " ++ tissues::name(code[row + mir::TISSUE]));
        }
        row = code[row + mir::NEXT];
    }
    return Ok(());
}

rite check_instruction(rows: &Vec[int], code: &Vec[int], row: int) -> Result[void, str] {
    vessel operation = code[row + mir::OPERATION];
    vessel first = code[row + mir::FIRST];
    if operation == mir::CALL {
        if first != mir::RT_PRINTLN && first != mir::RT_EPRINTLN && first != mir::RT_PRINT && first != mir::RT_STR_LEN && first != mir::RT_ASSERT_EQ {
            return refuse(rows, code[row + mir::SPAN], "the operation " ++ mir::intrinsic_name(first));
        }
    } else if operation >= mir::TAKE_OWNED && operation <= mir::OWNED_COLLECTION && operation != mir::RELEASE {
        return refuse(rows, code[row + mir::SPAN], "owners");
    }
    return Ok(());
}

rite check_function(rows: &Vec[int], code: &Vec[int], function: int) -> Result[void, str] {
    vessel place = code[function + mir::PLACE];
    vessel result = code[function + mir::RESULT];
    if result != tissues::NOTHING && !is_supported(result) {
        return refuse(rows, place, "a result of tissue " ++ tissues::name(result));
    }
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        if code[block + mir::END] == mir::EXTERN {
            return refuse(rows, place, "external rites");
        }
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            check_instruction(rows, code, row)?;
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    check_slots(rows, code, place, code[function + mir::FIRST_LOCAL])?;
    check_slots(rows, code, place, code[function + mir::FIRST_TEMP])?;
    vessel frame = frame_of(code, function, true);
    if frame.size >= LARGEST_FRAME {
        return refuse(rows, place, "a rite with this many values");
    }
    return Ok(());
}

/* -------------------------------------------------------------------- values */

rite frame_of(code: &Vec[int], function: int, checked: bool) -> Frame {
    vessel mut passed = 0;
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if code[row + mir::OPERATION] == mir::CALL_RITE && code[row + mir::COUNT] - REGISTER_ARGUMENTS > passed {
                passed = code[row + mir::COUNT] - REGISTER_ARGUMENTS;
            }
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    vessel temps = passed + count(code, code[function + mir::FIRST_LOCAL]);
    vessel slots = temps + count(code, code[function + mir::FIRST_TEMP]);
    // The stack pointer is a multiple of sixteen.
    return Frame { locals: passed * 8, temps: temps * 8, size: (slots + 1) / 2 * 16, checked: checked };
}

rite address(words: &mut Vec[int], register: int, base: int, amount: int) {
    if amount < STACK_PAGE {
        arm64::based(&mut *words, arm64::ADD_AMOUNT, register, base, amount);
        return;
    }
    arm64::based(&mut *words, arm64::ADD_AMOUNT + arm64::IN_PAGES, register, base, amount / STACK_PAGE);
    arm64::based(&mut *words, arm64::ADD_AMOUNT, register, register, amount % STACK_PAGE);
}

// Load or store a register at a place on the stack.
rite access(words: &mut Vec[int], instruction: int, register: int, base: int, at: int) {
    if at / 8 < STACK_PAGE {
        arm64::based(&mut *words, instruction, register, base, at / 8);
        return;
    }
    address(&mut *words, arm64::SCRATCH, base, at);
    arm64::based(&mut *words, instruction, register, arm64::SCRATCH, 0);
}

rite place_of(code: &Vec[int], frame: &Frame, slot: int) -> int {
    if code[slot + mir::KIND] == mir::LOCAL {
        return frame.locals + code[slot + mir::NUMBER] * 8;
    }
    return frame.temps + code[slot + mir::NUMBER] * 8;
}

rite load(code: &Vec[int], frame: &Frame, words: &mut Vec[int], register: int, value: int) {
    vessel kind = code[value + mir::KIND];
    if kind == mir::TEMP || kind == mir::LOCAL {
        access(&mut *words, arm64::LOAD, register, arm64::SP, place_of(code, frame, value));
    } else if kind == mir::FLOAT && code[value + mir::NUMBER] < 0 {
        // MIR has one less than the negative of the magnitude. The sign is the highest bit.
        arm64::constant(&mut *words, register, -1 - code[value + mir::NUMBER] - HIGHEST - 1);
    } else {
        arm64::constant(&mut *words, register, code[value + mir::NUMBER]);
    }
}

rite store(code: &Vec[int], frame: &Frame, words: &mut Vec[int], register: int, slot: int) {
    access(&mut *words, arm64::STORE, register, arm64::SP, place_of(code, frame, slot));
}

rite tissue_of(code: &Vec[int], value: int) -> int {
    // A constant has the number of its tissue as its kind.
    if code[value + mir::KIND] == mir::TEMP {
        return code[value + mir::TISSUE];
    }
    return code[value + mir::KIND];
}

/* ---------------------------------------------------------------- operations */

rite call(words: &mut Vec[int], fixes: &mut Vec[int], kind: int, target: int) {
    macho::fix(&mut *fixes, words.len(), kind, target);
    words.push(arm64::CALL);
}

// Compare the first two registers, and leave the answer in the first.
rite compare(words: &mut Vec[int], operator: int) {
    arm64::registers(&mut *words, arm64::SUBS, arm64::ZERO, 0, 1);
    vessel condition = match operator {
        6 => arm64::IS_EQ,
        7 => arm64::IS_NE,
        8 => arm64::IS_LT,
        9 => arm64::IS_LE,
        10 => arm64::IS_GT,
        _ => arm64::IS_GE,
    };
    arm64::set_if(&mut *words, 0, condition);
}

// Do arithmetic on the first two registers, and leave the answer in the first. When the
// answer does not fit, the runtime finds that again and ends the program.
rite arithmetic(words: &mut Vec[int], fixes: &mut Vec[int], operator: int, checked: bool) {
    if operator == mir::REM {
        call(&mut *words, &mut *fixes, TO_RUNTIME, INT_REM);
    } else if operator == mir::DIV {
        if checked {
            call(&mut *words, &mut *fixes, TO_RUNTIME, CHECKED_DIV);
        } else {
            call(&mut *words, &mut *fixes, TO_RUNTIME, WRAPPED_DIV);
        }
    } else if operator == mir::MUL {
        arm64::registers(&mut *words, arm64::MUL, 2, 0, 1);
        if checked {
            arm64::registers(&mut *words, arm64::MUL_HIGH, 3, 0, 1);
            arm64::registers(&mut *words, arm64::SUBS_SIGN, arm64::ZERO, 3, 2);
            arm64::skip_if(&mut *words, arm64::IS_EQ, 1);
            call(&mut *words, &mut *fixes, TO_RUNTIME, CHECKED_MUL);
        }
        arm64::move(&mut *words, 0, 2);
    } else {
        vessel mut instruction = arm64::ADDS;
        vessel mut check = CHECKED_ADD;
        if operator == mir::SUB {
            instruction = arm64::SUBS;
            check = CHECKED_SUB;
        }
        arm64::registers(&mut *words, instruction, 2, 0, 1);
        if checked {
            arm64::skip_if(&mut *words, arm64::NO_OVERFLOW, 1);
            call(&mut *words, &mut *fixes, TO_RUNTIME, check);
        }
        arm64::move(&mut *words, 0, 2);
    }
}

rite binary(words: &mut Vec[int], fixes: &mut Vec[int], operator: int, tissue_kind: int, checked: bool) {
    if tissue_kind == tissues::FLOAT {
        call(&mut *words, &mut *fixes, TO_RUNTIME, operator);
    } else if tissue_kind == tissues::STR {
        if operator == mir::EQ || operator == mir::NE {
            call(&mut *words, &mut *fixes, TO_RUNTIME, STR_EQUAL);
            if operator == mir::EQ {
                return;
            }
            arm64::constant(&mut *words, 1, 1);
        } else {
            call(&mut *words, &mut *fixes, TO_RUNTIME, STR_COMPARE);
            arm64::constant(&mut *words, 1, 0);
        }
        compare(&mut *words, operator);
    } else if operator >= mir::EQ {
        compare(&mut *words, operator);
    } else {
        arithmetic(&mut *words, &mut *fixes, operator, checked);
    }
}

rite unary(code: &Vec[int], frame: &Frame, words: &mut Vec[int], fixes: &mut Vec[int], operator: int, value: int) {
    if tissue_of(code, value) == tissues::FLOAT {
        load(code, frame, &mut *words, 0, value);
        call(&mut *words, &mut *fixes, TO_RUNTIME, mir::NEG);
    } else if operator == mir::NOT {
        load(code, frame, &mut *words, 0, value);
        arm64::constant(&mut *words, 1, 0);
        compare(&mut *words, mir::EQ);
    } else {
        load(code, frame, &mut *words, 1, value);
        arm64::constant(&mut *words, 0, 0);
        arithmetic(&mut *words, &mut *fixes, mir::SUB, frame.checked);
    }
}

rite supplied(intrinsic: int, tissue_kind: int) -> int {
    if intrinsic == mir::RT_PRINTLN {
        // These are in the order of the tissues.
        return PRINT_INT + tissue_kind - tissues::INT;
    } else if intrinsic == mir::RT_EPRINTLN {
        return PRINT_ERROR;
    } else if intrinsic == mir::RT_PRINT {
        return PRINT_PART;
    } else if intrinsic == mir::RT_STR_LEN {
        return STR_LEN;
    } else if tissue_kind == tissues::FLOAT {
        return ASSERT_EQ_FLOAT;
    } else if tissue_kind == tissues::STR {
        return ASSERT_EQ_STR;
    }
    return ASSERT_EQ;
}

/* --------------------------------------------------------------------- texts */

rite add_number(data: &mut Vec[int], number: int, size: int) {
    vessel mut rest = number;
    for _ in 0..size {
        data.push(rest % 256);
        rest = rest / 256;
    }
}

rite add_bytes(data: &mut Vec[int], text: &str, start: int, end: int, is_template: bool) {
    vessel mut at = start;
    while at < end {
        vessel (character, next) = literal::character(text, at);
        if lexer::byte(text, at) == 92 {
            data.push(character);
        } else {
            for i in at..next {
                data.push(lexer::byte(text, i));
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

// Add a text as the runtime lays it out: a header that says it is never released, its
// length, its bytes and a zero.
rite add_text(texts: &Vec[str], code: &Vec[int], instruction: int, data: &mut Vec[int], literals: &mut Vec[int]) {
    while data.len() % 8 != 0 {
        data.push(0);
    }
    literals.push(data.len());
    add_number(&mut *data, 2147483648, 4);
    add_number(&mut *data, 1, TEXT_HEADER - 4);
    vessel length = data.len();
    add_number(&mut *data, 0, 8);
    vessel written = code[instruction + mir::FIRST];
    if written == mir::INVALID_MATCH {
        vessel message = mir::INVALID_MATCH_TEXT;
        add_bytes(&mut *data, &message, 0, message.len(), false);
    } else {
        add_bytes(&mut *data, &texts[code[instruction + mir::SECOND]], code[instruction + mir::VALUES], code[instruction + mir::VALUES + 1], written == mir::TEMPLATE);
    }
    vessel mut rest = data.len() - length - 8;
    for i in 0..8 {
        data[length + i] = rest % 256;
        rest = rest / 256;
    }
    data.push(0);
}

/* --------------------------------------------------------------------- rites */

rite instruction(texts: &Vec[str], code: &Vec[int], frame: &Frame, row: int, words: &mut Vec[int], fixes: &mut Vec[int], data: &mut Vec[int], literals: &mut Vec[int]) {
    vessel operation = code[row + mir::OPERATION];
    vessel first = code[row + mir::FIRST];
    vessel second = code[row + mir::SECOND];
    if operation == mir::RELEASE {
        return;
    } else if operation == mir::STRING {
        macho::fix(&mut *fixes, words.len(), TO_PAGE, literals.len());
        words.push(arm64::PAGE);
        macho::fix(&mut *fixes, words.len(), TO_OFFSET, literals.len());
        arm64::based(&mut *words, arm64::ADD_AMOUNT, 0, 0, 0);
        arm64::based(&mut *words, arm64::ADD_AMOUNT, 0, 0, TEXT_HEADER);
        add_text(texts, code, row, &mut *data, &mut *literals);
    } else if operation == mir::LOAD {
        load(code, frame, &mut *words, 0, first);
    } else if operation == mir::STORE {
        load(code, frame, &mut *words, 0, second);
        store(code, frame, &mut *words, 0, first);
    } else if operation == mir::BORROW_LOCAL {
        address(&mut *words, 0, arm64::SP, place_of(code, frame, first));
    } else if operation == mir::LOAD_REF {
        load(code, frame, &mut *words, 0, first);
        arm64::based(&mut *words, arm64::LOAD, 0, 0, 0);
    } else if operation == mir::STORE_REF {
        load(code, frame, &mut *words, 0, first);
        load(code, frame, &mut *words, 1, second);
        arm64::based(&mut *words, arm64::STORE, 1, 0, 0);
    } else if operation == mir::UNARY {
        unary(code, frame, &mut *words, &mut *fixes, first, second);
    } else {
        for i in 0..code[row + mir::COUNT] {
            vessel value = code[row + mir::VALUES + i];
            if i < REGISTER_ARGUMENTS {
                load(code, frame, &mut *words, i, value);
            } else {
                load(code, frame, &mut *words, REGISTER_ARGUMENTS, value);
                access(&mut *words, arm64::STORE, REGISTER_ARGUMENTS, arm64::SP, (i - REGISTER_ARGUMENTS) * 8);
            }
        }
        if operation == mir::BINARY {
            binary(&mut *words, &mut *fixes, first, tissue_of(code, code[row + mir::VALUES]), frame.checked);
        } else if operation == mir::CALL_RITE {
            call(&mut *words, &mut *fixes, TO_RITE, first);
        } else {
            call(&mut *words, &mut *fixes, TO_RUNTIME, supplied(first, tissue_of(code, code[row + mir::VALUES])));
        }
    }
    if code[row + mir::OUT] != mir::NONE {
        store(code, frame, &mut *words, 0, code[row + mir::OUT]);
    }
}

rite jump(code: &Vec[int], words: &mut Vec[int], jumps: &mut Vec[int], block: int) {
    jumps.push(words.len());
    jumps.push(code[block + mir::BLOCK_NUMBER]);
    words.push(arm64::JUMP);
}

rite end(code: &Vec[int], frame: &Frame, block: int, words: &mut Vec[int], fixes: &mut Vec[int], jumps: &mut Vec[int]) {
    vessel kind = code[block + mir::END];
    vessel value = code[block + mir::VALUE];
    if value != mir::NONE {
        load(code, frame, &mut *words, 0, value);
    }
    if kind == mir::RETURN {
        words.push(arm64::END_FRAME);
        words.push(arm64::RESTORE_FRAME);
        words.push(arm64::RETURN);
    } else if kind == mir::PANIC {
        call(&mut *words, &mut *fixes, TO_RUNTIME, PANIC);
        words.push(arm64::STOP);
    } else {
        // A short jump goes around a long one, which can reach every block.
        if kind == mir::BRANCH {
            arm64::skip_if_zero(&mut *words, 0, 1);
        } else if kind == mir::SWITCH {
            vessel cases = code[block + mir::CASES];
            for i in 0..code[cases] {
                arm64::constant(&mut *words, 1, code[cases + 1 + i * 2]);
                arm64::registers(&mut *words, arm64::SUBS, arm64::ZERO, 0, 1);
                arm64::skip_if(&mut *words, arm64::IS_NE, 1);
                jump(code, &mut *words, &mut *jumps, code[cases + 2 + i * 2]);
            }
        }
        jump(code, &mut *words, &mut *jumps, code[block + mir::YES]);
        if kind == mir::BRANCH {
            jump(code, &mut *words, &mut *jumps, code[block + mir::NO]);
        }
    }
}

// Every page of the stack is touched in order, so that a program without any left stops
// at the page that guards its end.
rite start(code: &Vec[int], frame: &Frame, function: int, words: &mut Vec[int]) {
    words.push(arm64::SAVE_FRAME);
    words.push(arm64::START_FRAME);
    for _ in 0..frame.size / STACK_PAGE {
        arm64::based(&mut *words, arm64::SUB_AMOUNT + arm64::IN_PAGES, arm64::SP, arm64::SP, 1);
        arm64::based(&mut *words, arm64::STORE, arm64::ZERO, arm64::SP, 0);
    }
    if frame.size % STACK_PAGE != 0 {
        arm64::based(&mut *words, arm64::SUB_AMOUNT, arm64::SP, arm64::SP, frame.size % STACK_PAGE);
    }
    vessel mut slot = code[function + mir::FIRST_LOCAL];
    for i in 0..code[function + mir::PARAMETERS] {
        if i < REGISTER_ARGUMENTS {
            store(code, frame, &mut *words, i, slot);
        } else {
            // The frame of the caller starts after the two registers that are saved.
            vessel frame_pointer = 29;
            access(&mut *words, arm64::LOAD, REGISTER_ARGUMENTS, frame_pointer, 16 + (i - REGISTER_ARGUMENTS) * 8);
            store(code, frame, &mut *words, REGISTER_ARGUMENTS, slot);
        }
        slot = code[slot + mir::NEXT];
    }
}

rite function_code(texts: &Vec[str], code: &Vec[int], function: int, checked: bool, words: &mut Vec[int], fixes: &mut Vec[int], data: &mut Vec[int], literals: &mut Vec[int]) {
    vessel frame = frame_of(code, function, checked);
    start(code, &frame, function, &mut *words);
    vessel mut blocks = Vec::new();
    vessel mut jumps = Vec::new();
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        blocks.push(words.len());
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            instruction(texts, code, &frame, row, &mut *words, &mut *fixes, &mut *data, &mut *literals);
            row = code[row + mir::NEXT];
        }
        end(code, &frame, block, &mut *words, &mut *fixes, &mut jumps);
        block = code[block + mir::NEXT];
    }
    for i in 0..jumps.len() / 2 {
        arm64::aim(&mut *words, jumps[i * 2], blocks[jumps[i * 2 + 1]]);
    }
}

// What the system starts. The program ends with the lowest byte of the entry's number.
rite main_code(code: &Vec[int], entry: int, words: &mut Vec[int], fixes: &mut Vec[int]) {
    words.push(arm64::SAVE_FRAME);
    words.push(arm64::START_FRAME);
    arm64::based(&mut *words, arm64::SUB_AMOUNT, arm64::SP, arm64::SP, 16);
    call(&mut *words, &mut *fixes, TO_RUNTIME, SET_ARGS);
    call(&mut *words, &mut *fixes, TO_RITE, code[entry + mir::SYMBOL]);
    if code[entry + mir::RESULT] == tissues::NOTHING {
        arm64::constant(&mut *words, 0, 0);
    }
    arm64::based(&mut *words, arm64::STORE, 0, arm64::SP, 0);
    call(&mut *words, &mut *fixes, TO_RUNTIME, CHECK_OWNERS);
    call(&mut *words, &mut *fixes, TO_RUNTIME, CHECK_LIVE);
    arm64::based(&mut *words, arm64::LOAD_BYTE, 0, arm64::SP, 0);
    words.push(arm64::END_FRAME);
    words.push(arm64::RESTORE_FRAME);
    words.push(arm64::RETURN);
}

/* ------------------------------------------------------------------- program */

rite entry_of(names: &Vec[str], rows: &Vec[int], code: &Vec[int]) -> Result[int, str] {
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if names[code[function + mir::NAME]] == "main" {
            vessel result = code[function + mir::RESULT];
            if code[function + mir::PARAMETERS] == 0 && (result == tissues::NOTHING || result == tissues::INT) {
                return Ok(function);
            }
            refuse(rows, code[function + mir::PLACE], "this signature of `main`")?;
        }
        function = code[function + mir::NEXT];
    }
    return Err("there is no rite `main` to start with");
}

// Point the calls of rites at them, and name what is left for the linker.
rite resolve(words: &mut Vec[int], fixes: &Vec[int], starts: &Vec[int], literals: &Vec[int], entry: int, names: &mut Vec[str], symbols: &mut Vec[int], left: &mut Vec[int]) {
    for i in 0..literals.len() {
        names.push(fmt::format("l_necrosis_text_{}", i));
        macho::symbol(&mut *symbols, macho::CONSTANT, literals[i]);
    }
    for i in 0..starts.len() {
        if starts[i] != -1 {
            names.push(fmt::format("_necrosis_rite_{}", i));
            macho::symbol(&mut *symbols, macho::CODE, starts[i] * 4);
        }
    }
    names.push("_main");
    macho::symbol(&mut *symbols, macho::EXPOSED, entry * 4);
    vessel mut runtime = Vec::new();
    for _ in 0..RUNTIME_COUNT {
        runtime.push(-1);
    }
    for i in 0..fixes.len() / macho::FIX {
        vessel at = fixes[i * macho::FIX];
        vessel kind = fixes[i * macho::FIX + 1];
        vessel target = fixes[i * macho::FIX + 2];
        if kind == TO_RITE {
            arm64::aim(&mut *words, at, starts[target]);
        } else if kind == TO_RUNTIME {
            if runtime[target] == -1 {
                runtime[target] = names.len();
                names.push("_necrosis_rt_" ++ runtime_name(target));
                macho::symbol(&mut *symbols, macho::MISSING, 0);
            }
            macho::fix(&mut *left, at, macho::BRANCH, runtime[target]);
        } else if kind == TO_PAGE {
            macho::fix(&mut *left, at, macho::PAGE, target);
        } else {
            macho::fix(&mut *left, at, macho::PAGE_OFFSET, target);
        }
    }
}

/// Put the bytes of an object file for macOS on ARM64 in `object`, or say why there are
/// none. It needs the runtime to make a program.
expose rite write(texts: &Vec[str], names: &Vec[str], rows: &Vec[int], code: &Vec[int], checked: bool, object: &mut Vec[int]) -> Result[void, str] {
    vessel entry = entry_of(names, rows, code)?;
    vessel mut words = Vec::new();
    vessel mut fixes = Vec::new();
    vessel mut data = Vec::new();
    vessel mut literals = Vec::new();
    vessel mut starts = Vec::new();
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        check_function(rows, code, function)?;
        while starts.len() <= code[function + mir::SYMBOL] {
            starts.push(-1);
        }
        starts[code[function + mir::SYMBOL]] = words.len();
        function_code(texts, code, function, checked, &mut words, &mut fixes, &mut data, &mut literals);
        function = code[function + mir::NEXT];
    }
    vessel start_of_main = words.len();
    main_code(code, entry, &mut words, &mut fixes);
    vessel mut labels = Vec::new();
    vessel mut symbols = Vec::new();
    vessel mut left = Vec::new();
    resolve(&mut words, &fixes, &starts, &literals, start_of_main, &mut labels, &mut symbols, &mut left);
    macho::write(&words, &data, &labels, &symbols, &left, &mut *object);
    return Ok(());
}
