// x64 machine code, one number for each byte.
//
// Most instructions here have a prefix for 64 bits, a code, and a byte that names two
// registers, or one and a place in memory. The first operand is the target too, so that
// a step with three registers may take a copy first.

graft std::collections::Vec;
graft machine;

// The registers of the machine that an instruction names itself.
fossil RAX: int = 0;
fossil RCX: int = 1;
fossil RDX: int = 2;
fossil RSP: int = 4;
fossil RBP: int = 5;
/// Zero as an operand, or no target.
fossil ZERO: int = -1;

fossil STACK_PAGE: int = 4096;
fossil WIDE: int = 72; // 48
/// The same without the size.
fossil NARROW: int = 64; // 40
/// Before the codes of 256 and more.
fossil SECOND_TABLE: int = 15; // 0f

// Codes with a target that may be in memory, and a register.
fossil ADD: int = 1;
fossil OR: int = 9; // 09
fossil AND: int = 33; // 21
fossil SUBTRACT: int = 41; // 29
fossil XOR: int = 49; // 31
fossil COMPARE: int = 57; // 39
fossil TEST: int = 133; // 85
fossil MOVE: int = 137; // 89
fossil STORE_BYTE: int = 136; // 88
// Codes with a register, and an operand that may be in memory.
fossil LOAD: int = 139; // 8b
fossil ADDRESS: int = 141; // 8d
fossil MULTIPLY: int = 431; // 0f af
fossil LOAD_BYTE: int = 438; // 0f b6
/// Four bytes with their sign.
fossil LOAD_FOUR: int = 99; // 63
/// Added to a code whose operands have four bytes instead of eight.
fossil FOUR: int = 512;

// Codes with a register for a number with a fraction, and an operand that may be in memory
// or another register of the class that the code is for. The first and the operations
// come after a prefix.
fossil ONE_FLOAT: int = 242; // f2
fossil MOVE_FLOAT: int = 102; // 66
/// The same byte before an operation on two numbers in one register.
fossil TWO_FLOATS: int = 102; // 66
fossil TO_FLOAT: int = 366; // 0f 6e
fossil FROM_FLOAT: int = 382; // 0f 7e
fossil LOAD_FLOAT: int = 272; // 0f 10
fossil STORE_FLOAT: int = 273; // 0f 11
/// From an integer, and to one, which cuts the fraction off.
fossil CONVERT_TO_FLOAT: int = 298; // 0f 2a
fossil CONVERT_TO_INT: int = 300; // 0f 2c
/// Set the flags for two numbers, after the prefix of `MOVE_FLOAT`.
fossil COMPARE_FLOATS: int = 302; // 0f 2e
/// These two have no prefix.
fossil COPY_FLOAT: int = 296; // 0f 28
fossil CLEAR_FLOAT: int = 343; // 0f 57
fossil FLOAT_ADD: int = 344; // 0f 58
fossil FLOAT_MULTIPLY: int = 345; // 0f 59
fossil FLOAT_SUBTRACT: int = 348; // 0f 5c
fossil FLOAT_DIVIDE: int = 350; // 0f 5e
/// Put the lower half of another register in the upper half.
fossil JOIN_FLOATS: int = 276; // 0f 14
/// A comparison, which sets all bits of its first operand or none.
fossil FLOAT_COMPARE: int = 450; // 0f c2

// Codes with a number, where the field of the other register tells what to do.
fossil WITH_BYTE: int = 131; // 83
fossil WITH_NUMBER: int = 129; // 81
fossil MOVE_NUMBER: int = 199; // c7
fossil DO_ADD: int = 0;
fossil DO_SUBTRACT: int = 5;
fossil DO_COMPARE: int = 7;
// The same for moving bits by a number of one byte.
fossil SHIFT: int = 193; // c1
fossil DO_SHIFT_UP: int = 4;
fossil DO_SHIFT_DOWN: int = 7;
/// The same by the lowest six bits of `RCX`.
fossil SHIFT_BY: int = 211; // d3
// Another code of that sort, with one operand.
fossil ON_ONE: int = 247; // f7
fossil DO_NEGATE: int = 3;
fossil DO_MULTIPLY: int = 4;
fossil DO_MULTIPLY_SIGNED: int = 5;
fossil DO_DIVIDE: int = 7;

fossil PUSH: int = 80; // 50
fossil POP: int = 88; // 58
fossil CONSTANT: int = 184; // b8
/// Extend the sign of the first register to the third, for a division.
fossil EXTEND: int = 153; // 99
fossil RETURN: int = 195; // c3
fossil CALL: int = 232; // e8
fossil JUMP: int = 233; // e9
fossil SHORT_JUMP: int = 235; // eb
/// Added to a condition, these are a jump, and a register that is set.
fossil SHORT_JUMP_IF: int = 112; // 70
fossil JUMP_IF: int = 128; // 0f 80
fossil SET: int = 144; // 0f 90
fossil STOP: int = 11; // 0f 0b

// The conditions as they are in codes.
fossil NO_OVERFLOW: int = 1;
fossil NOT_LESS: int = 3;
fossil IS_ZERO: int = 4;
fossil NOT_ZERO: int = 5;
/// One of two numbers with a fraction is no number.
fossil NO_NUMBER: int = 10;
/// No condition.
fossil ALWAYS: int = 16;

fossil LARGEST: int = 9223372036854775807;

/// A short jump reaches 127 bytes. This leaves room for the rest of a step after it.
fossil SHORT_REACH: int = 112;

// One for a fraction keeps its number, which is not the one in codes.
rite register_of(register: int) -> int {
    if machine::is_float_register(register) {
        return register;
    }
    return match register {
        0 => 7,
        1 => 6,
        2 => RDX,
        3 => 1,
        4 => 8,
        5 => 9,
        9 => 10,
        10 => 11,
        19 => 3,
        20 => RBP,
        21 => 12,
        22 => 13,
        23 => 14,
        24 => 15,
        30 => RSP,
        31 => ZERO,
        _ => RAX,
    };
}

rite condition_of(condition: int) -> int {
    return match condition {
        0 => IS_ZERO,
        1 => NOT_ZERO,
        2 => 3,
        3 => 2,
        10 => 13,
        11 => 12,
        12 => 15,
        13 => 14,
        _ => NO_OVERFLOW,
    };
}

/* --------------------------------------------------------------- instructions */

// The bytes of a number, the lowest first.
rite number(words: &mut Vec[int], value: int, size: int) {
    vessel mut rest = value;
    for _ in 0..size {
        vessel byte = (rest % 256 + 256) % 256;
        words.push(byte);
        rest = (rest - byte) / 256;
    }
}

rite start_code(words: &mut Vec[int], code: int, register: int, other: int) {
    vessel size = if code >= FOUR {
        NARROW
    } else {
        WIDE
    };
    words.push(size + register / 8 * 4 + other / 8);
    if code % FOUR >= 256 {
        words.push(SECOND_TABLE);
    }
    words.push(code % 256);
}

// An instruction with two registers. `other` is the one that could be in memory.
rite pair(words: &mut Vec[int], code: int, other: int, register: int) {
    start_code(&mut *words, code, register, other);
    words.push(192 + register % 8 * 8 + other % 8);
}

// An instruction with a register and a place at a distance from a base.
rite access(words: &mut Vec[int], code: int, register: int, base: int, at: int) {
    start_code(&mut *words, code, register, base);
    vessel names = register % 8 * 8 + base % 8;
    vessel is_near = at >= -128 && at < 128;
    if at == 0 && base % 8 != RBP {
        words.push(names);
    } else if is_near {
        words.push(64 + names);
    } else {
        words.push(128 + names);
    }
    if base % 8 == RSP {
        // This field has another meaning, and the base is in a byte of its own.
        words.push(36);
    }
    if at == 0 && base % 8 != RBP {
        return;
    } else if is_near {
        words.push((at + 256) % 256);
    } else {
        number(&mut *words, at, 4);
    }
}

// An instruction with a register and a place at a base and eight times an index.
rite item(words: &mut Vec[int], code: int, register: int, base: int, index: int) {
    words.push(WIDE + register / 8 * 4 + index / 8 * 2 + base / 8);
    if code >= 256 {
        words.push(SECOND_TABLE);
    }
    words.push(code % 256);
    vessel names = 192 + index % 8 * 8 + base % 8;
    if base % 8 == RBP {
        // Without a distance, this base has another meaning.
        words.push(64 + register % 8 * 8 + RSP);
        words.push(names);
        words.push(0);
    } else {
        words.push(register % 8 * 8 + RSP);
        words.push(names);
    }
}

// Take the address of a symbol, or load from it. Its place counts from the next instruction.
rite at_symbol(words: &mut Vec[int], fixes: &mut Vec[int], code: int, target: int, kind: int, symbol: int) {
    start_code(&mut *words, code, target, 0);
    words.push(target % 8 * 8 + RBP);
    machine::fix(&mut *fixes, words.len(), kind, symbol);
    number(&mut *words, 0, 4);
}

rite move(words: &mut Vec[int], target: int, from: int) {
    if from == ZERO {
        constant(&mut *words, target, 0);
    } else if target != from {
        pair(&mut *words, MOVE, target, from);
    }
}

// Set a register to a number, without a change to the flags.
rite constant(words: &mut Vec[int], target: int, value: int) {
    if value >= 0 && value < 4294967296 {
        if target >= 8 {
            words.push(65);
        }
        words.push(CONSTANT + target % 8);
        number(&mut *words, value, 4);
    } else if value < 0 && value >= -2147483648 {
        pair(&mut *words, MOVE_NUMBER, target, 0);
        number(&mut *words, value, 4);
    } else {
        words.push(WIDE + target / 8);
        words.push(CONSTANT + target % 8);
        number(&mut *words, value, 8);
    }
}

// Add, subtract or compare a number.
rite amount(words: &mut Vec[int], what: int, target: int, value: int) {
    if value >= -128 && value < 128 {
        pair(&mut *words, WITH_BYTE, target, what);
        number(&mut *words, value, 1);
    } else {
        pair(&mut *words, WITH_NUMBER, target, what);
        number(&mut *words, value, 4);
    }
}

rite compare(words: &mut Vec[int], register: int, value: int) {
    if value == 0 {
        pair(&mut *words, TEST, register, register);
    } else {
        amount(&mut *words, DO_COMPARE, register, value);
    }
}

/* ------------------------------------------------------------------- steps */

// Shift by a register. Neither the target nor the first operand is `RCX`, which is no
// register for values, and the target can be the second one, which is not needed after that.
rite shift_by(words: &mut Vec[int], what: int, target: int, first: int, second: int) {
    move(&mut *words, RCX, second);
    move(&mut *words, target, first);
    pair(&mut *words, SHIFT_BY, target, what);
}

// Do an instruction that works in either order.
rite combine(words: &mut Vec[int], code: int, target: int, first: int, second: int) {
    vessel mut other = second;
    if target == second {
        other = first;
    } else {
        move(&mut *words, target, first);
    }
    if code == MULTIPLY {
        pair(&mut *words, code, other, target);
    } else {
        pair(&mut *words, code, target, other);
    }
}

rite subtract(words: &mut Vec[int], target: int, first: int, second: int) {
    if target == ZERO {
        pair(&mut *words, COMPARE, first, second);
    } else if target == second && target != first {
        // The flags are wrong here, and nothing reads them.
        pair(&mut *words, ON_ONE, target, DO_NEGATE);
        pair(&mut *words, ADD, target, first);
    } else {
        move(&mut *words, target, first);
        pair(&mut *words, SUBTRACT, target, second);
    }
}

// The processor stops a program that divides the least number by minus one, so that
// every division by minus one is a change of the sign, without a rest.
rite divide(words: &mut Vec[int], result: int, target: int, first: int, second: int) {
    move(&mut *words, RAX, first);
    amount(&mut *words, DO_COMPARE, second, -1);
    vessel other = short_jump(&mut *words, SHORT_JUMP_IF + NOT_ZERO);
    pair(&mut *words, ON_ONE, RAX, DO_NEGATE);
    constant(&mut *words, RDX, 0);
    vessel after = short_jump(&mut *words, SHORT_JUMP);
    words[other - 1] = words.len() - other;
    words.push(WIDE);
    words.push(EXTEND);
    pair(&mut *words, ON_ONE, second, DO_DIVIDE);
    words[after - 1] = words.len() - after;
    move(&mut *words, target, result);
}

// The processor multiplies by RAX, and gives the upper half in RDX.
rite multiply_high(words: &mut Vec[int], how: int, target: int, first: int, second: int) {
    vessel mut other = second;
    if second == RAX {
        other = first;
    } else {
        move(&mut *words, RAX, first);
    }
    pair(&mut *words, ON_ONE, other, how);
    move(&mut *words, target, RDX);
}

// Copy a register to another. Each of them can be one for a fraction.
rite move_any(words: &mut Vec[int], target: int, from: int) {
    if machine::is_float_register(target) && from == ZERO {
        pair(&mut *words, CLEAR_FLOAT, target - machine::FLOATS, target - machine::FLOATS);
    } else if machine::is_float_register(target) && machine::is_float_register(from) {
        if target != from {
            pair(&mut *words, COPY_FLOAT, from - machine::FLOATS, target - machine::FLOATS);
        }
    } else if machine::is_float_register(target) {
        words.push(MOVE_FLOAT);
        pair(&mut *words, TO_FLOAT, from, target - machine::FLOATS);
    } else if machine::is_float_register(from) {
        words.push(MOVE_FLOAT);
        pair(&mut *words, FROM_FLOAT, target, from - machine::FLOATS);
    } else {
        move(&mut *words, target, from);
    }
}

// The register for a fraction with this number, which is a copy if only its bits are in
// another register.
rite as_float(words: &mut Vec[int], register: int, copy: int) -> int {
    if machine::is_float_register(register) {
        return register;
    }
    move_any(&mut *words, copy, register);
    return copy;
}

// Do an operation on two numbers with a fraction. The order of the operands stays, as it
// decides the bits of a result that is no number.
rite float(words: &mut Vec[int], what: int, target: int, left: int, right: int) {
    vessel first = as_float(&mut *words, left, machine::FLOATS);
    vessel second = as_float(&mut *words, right, machine::FLOATS + 1);
    if what >= machine::FLOAT_EQ {
        compare_floats(&mut *words, what, target, first, second);
        return;
    }
    // The operation changes its first operand, which must not be the second one too.
    vessel mut result = target;
    if !machine::is_float_register(target) || target == second && target != first {
        result = machine::FLOATS;
    }
    move_any(&mut *words, result, first);
    words.push(ONE_FLOAT);
    pair(&mut *words, match what {
        38 => FLOAT_ADD,
        39 => FLOAT_SUBTRACT,
        40 => FLOAT_MULTIPLY,
        _ => FLOAT_DIVIDE,
    }, second - machine::FLOATS, result - machine::FLOATS);
    move_any(&mut *words, target, result);
}

// Do an operation on the two numbers in each of two registers, in the order of `float`.
rite float_pair(words: &mut Vec[int], what: int, target: int, left: int, right: int) {
    vessel mut result = target;
    if target == right && target != left {
        result = machine::FLOATS;
    }
    move_any(&mut *words, result, left);
    words.push(TWO_FLOATS);
    pair(&mut *words, match what {
        53 => FLOAT_ADD,
        54 => FLOAT_SUBTRACT,
        55 => FLOAT_MULTIPLY,
        _ => FLOAT_DIVIDE,
    }, right - machine::FLOATS, result - machine::FLOATS);
    move_any(&mut *words, target, result);
}

rite compare_floats(words: &mut Vec[int], what: int, target: int, left: int, right: int) {
    vessel mut first = left;
    vessel mut second = right;
    if what == machine::FLOAT_GT || what == machine::FLOAT_GE {
        first = right;
        second = left;
    }
    vessel mut result = first;
    if first >= machine::FREE_FLOAT {
        // The comparison must not change a value. One of the first two registers is free.
        result = machine::FLOATS;
        if second == machine::FLOATS {
            result = machine::FLOATS + 1;
        }
        move_any(&mut *words, result, first);
    }
    words.push(ONE_FLOAT);
    pair(&mut *words, FLOAT_COMPARE, second - machine::FLOATS, result - machine::FLOATS);
    // Equal, not equal, less, or less or equal. Only the second is true for what is no
    // number.
    words.push(match what {
        42 => 0,
        43 => 4,
        44 => 1,
        46 => 1,
        _ => 2,
    });
    move_any(&mut *words, target, result);
    pair(&mut *words, ON_ONE, target, DO_NEGATE);
}

rite to_float(words: &mut Vec[int], target: int, from: int) {
    vessel mut result = target;
    if !machine::is_float_register(target) {
        result = machine::FLOATS;
    }
    // The instruction keeps the upper half, and would wait for what was in the register.
    move_any(&mut *words, result, ZERO);
    words.push(ONE_FLOAT);
    pair(&mut *words, CONVERT_TO_FLOAT, from, result - machine::FLOATS);
    move_any(&mut *words, target, result);
}

// The processor gives the least integer for every number that does not fit and for what is
// no number. Only that one overflows when it loses one.
rite to_int(words: &mut Vec[int], target: int, from: int) {
    vessel fraction = as_float(&mut *words, from, machine::FLOATS) - machine::FLOATS;
    words.push(ONE_FLOAT);
    pair(&mut *words, CONVERT_TO_INT, fraction, target);
    compare(&mut *words, target, 1);
    vessel fits = short_jump(&mut *words, SHORT_JUMP_IF + NO_OVERFLOW);
    // Compare zero with the number. One of the first two registers is free for that, and
    // constants keep the flags.
    vessel mut zero = 0;
    if fraction == 0 {
        zero = 1;
    }
    pair(&mut *words, CLEAR_FLOAT, zero, zero);
    words.push(MOVE_FLOAT);
    pair(&mut *words, COMPARE_FLOATS, fraction, zero);
    vessel least = short_jump(&mut *words, SHORT_JUMP_IF + NOT_LESS);
    constant(&mut *words, target, 0);
    vessel nothing = short_jump(&mut *words, SHORT_JUMP_IF + NO_NUMBER);
    constant(&mut *words, target, LARGEST);
    words[fits - 1] = words.len() - fits;
    words[least - 1] = words.len() - least;
    words[nothing - 1] = words.len() - nothing;
}

// Add a short jump, and give the place after it.
rite short_jump(words: &mut Vec[int], code: int) -> int {
    words.push(code);
    words.push(0);
    return words.len();
}

rite set_if(words: &mut Vec[int], target: int, condition: int) {
    words.push(64 + target / 8);
    words.push(SECOND_TABLE);
    words.push(SET + condition);
    words.push(192 + target % 8);
    pair(&mut *words, LOAD_BYTE, target, target);
}

// The size of the stack below the saved registers. With those and the place to return
// to, it is a multiple of sixteen.
rite area_of(size: int, saved: int) -> int {
    vessel others = saved * 8 + 8;
    return (size + others + 15) / 16 * 16 - others;
}

// Every page of the stack is touched in order, so that a program without any left stops
// at the page that guards its end.
rite start(words: &mut Vec[int], area: int, saved: int) {
    for i in 0..saved {
        push_or_pop(&mut *words, PUSH, i);
    }
    for _ in 0..area / STACK_PAGE {
        amount(&mut *words, DO_SUBTRACT, RSP, STACK_PAGE);
        access(&mut *words, MOVE_NUMBER, 0, RSP, 0);
        number(&mut *words, 0, 4);
    }
    if area % STACK_PAGE != 0 {
        amount(&mut *words, DO_SUBTRACT, RSP, area % STACK_PAGE);
    }
}

rite leave(words: &mut Vec[int], area: int, saved: int) {
    amount(&mut *words, DO_ADD, RSP, area);
    for i in 0..saved {
        push_or_pop(&mut *words, POP, saved - 1 - i);
    }
    words.push(RETURN);
}

rite push_or_pop(words: &mut Vec[int], code: int, index: int) {
    vessel register = register_of(machine::KEPT + index);
    if register >= 8 {
        words.push(65);
    }
    words.push(code + register % 8);
}

// Add a jump. If the places of the steps are known from code with only long jumps, it is
// short where it can be, as the code gets no longer.
rite jump(words: &mut Vec[int], jumps: &mut Vec[int], known: &Vec[int], step: int, condition: int, to: int) {
    vessel mut is_short = false;
    if known.len() > 0 {
        vessel distance = known[to] - known[step + 1];
        is_short = distance <= SHORT_REACH && distance >= -SHORT_REACH;
    }
    vessel mut size = 4;
    if is_short {
        size = 1;
        if condition == ALWAYS {
            words.push(SHORT_JUMP);
        } else {
            words.push(SHORT_JUMP_IF + condition);
        }
    } else if condition == ALWAYS {
        words.push(JUMP);
    } else {
        words.push(SECOND_TABLE);
        words.push(JUMP_IF + condition);
    }
    jumps.push(words.len());
    jumps.push(size);
    jumps.push(to);
    number(&mut *words, 0, size);
}

rite set_number(words: &mut Vec[int], at: int, value: int, size: int) {
    vessel mut rest = value;
    for i in 0..size {
        vessel byte = (rest % 256 + 256) % 256;
        words[at + i] = byte;
        rest = (rest - byte) / 256;
    }
}

/// Point the long jump or call with its distance at one place to another.
expose rite aim(words: &mut Vec[int], at: int, to: int) {
    set_number(&mut *words, at, to - at - 4, 4);
}

/// Make code of the steps of a rite. What needs an address goes to `fixes`.
expose rite encode(steps: &Vec[int], words: &mut Vec[int], fixes: &mut Vec[int]) {
    vessel mut long_code = Vec::new();
    vessel mut no_fixes = Vec::new();
    vessel mut known = Vec::new();
    vessel nothing = Vec::new();
    make(steps, &nothing, &mut known, &mut long_code, &mut no_fixes);
    vessel mut places = Vec::new();
    make(steps, &known, &mut places, &mut *words, &mut *fixes);
}

rite make(steps: &Vec[int], known: &Vec[int], places: &mut Vec[int], words: &mut Vec[int], fixes: &mut Vec[int]) {
    vessel count = machine::here(steps);
    vessel mut jumps = Vec::new();
    vessel mut area = 0;
    vessel mut above = 0;
    for i in 0..count {
        places.push(words.len());
        vessel row = i * machine::STEP;
        vessel what = steps[row];
        vessel to = steps[row + 1];
        vessel second = steps[row + 2];
        vessel third = steps[row + 3];
        vessel target = register_of(to);
        vessel first = register_of(second);
        if what == machine::MOVE {
            move_any(&mut *words, target, first);
        } else if what == machine::CONSTANT {
            constant(&mut *words, target, second);
        } else if what == machine::LOAD && machine::is_float_register(target) {
            words.push(ONE_FLOAT);
            access(&mut *words, LOAD_FLOAT, target - machine::FLOATS, first, third);
        } else if what == machine::LOAD {
            access(&mut *words, LOAD, target, first, third);
        } else if what == machine::STORE && target == ZERO {
            access(&mut *words, MOVE_NUMBER, 0, first, third);
            number(&mut *words, 0, 4);
        } else if what == machine::STORE && machine::is_float_register(target) {
            words.push(ONE_FLOAT);
            access(&mut *words, STORE_FLOAT, target - machine::FLOATS, first, third);
        } else if what == machine::STORE {
            access(&mut *words, MOVE, target, first, third);
        } else if what == machine::LOAD_BYTE {
            access(&mut *words, LOAD_BYTE, target, first, third);
        } else if what == machine::STORE_BYTE {
            access(&mut *words, STORE_BYTE, target, first, third);
        } else if what == machine::LOAD_FOUR {
            access(&mut *words, LOAD_FOUR, target, first, third);
        } else if what == machine::STORE_FOUR && target == ZERO {
            access(&mut *words, FOUR + MOVE_NUMBER, 0, first, third);
            number(&mut *words, 0, 4);
        } else if what == machine::STORE_FOUR {
            access(&mut *words, FOUR + MOVE, target, first, third);
        } else if what == machine::ADDRESS {
            access(&mut *words, ADDRESS, target, first, third);
        } else if what == machine::TEXT {
            at_symbol(&mut *words, &mut *fixes, ADDRESS, target, machine::TO_TEXT, second);
        } else if what == machine::STATE {
            at_symbol(&mut *words, &mut *fixes, ADDRESS, target, machine::TO_STATE, 0);
        } else if what == machine::VARIABLE {
            at_symbol(&mut *words, &mut *fixes, LOAD, target, machine::TO_ENTRY, second);
        } else if what == machine::LOAD_PASSED {
            access(&mut *words, LOAD, target, RSP, above + second * 8);
        } else if what == machine::ADD {
            combine(&mut *words, ADD, target, first, register_of(third));
        } else if what == machine::SUBTRACT {
            subtract(&mut *words, target, first, register_of(third));
        } else if what == machine::ADD_AMOUNT && target == ZERO {
            compare(&mut *words, first, -third);
        } else if what == machine::SUBTRACT_AMOUNT && target == ZERO {
            compare(&mut *words, first, third);
        } else if what == machine::ADD_AMOUNT {
            move(&mut *words, target, first);
            amount(&mut *words, DO_ADD, target, third);
        } else if what == machine::SUBTRACT_AMOUNT {
            move(&mut *words, target, first);
            amount(&mut *words, DO_SUBTRACT, target, third);
        } else if what == machine::NEGATE {
            move(&mut *words, target, first);
            pair(&mut *words, ON_ONE, target, DO_NEGATE);
        } else if what == machine::MULTIPLY || what == machine::MULTIPLY_CHECKED {
            combine(&mut *words, MULTIPLY, target, first, register_of(third));
        } else if what == machine::HIGH {
            multiply_high(&mut *words, DO_MULTIPLY, target, first, register_of(third));
        } else if what == machine::HIGH_SIGNED {
            multiply_high(&mut *words, DO_MULTIPLY_SIGNED, target, first, register_of(third));
        } else if what == machine::SHIFT {
            move(&mut *words, target, first);
            pair(&mut *words, SHIFT, target, DO_SHIFT_UP);
            words.push(third);
        } else if what == machine::SHIFT_DOWN {
            move(&mut *words, target, first);
            pair(&mut *words, SHIFT, target, DO_SHIFT_DOWN);
            words.push(third);
        } else if what == machine::BIT_AND {
            combine(&mut *words, AND, target, first, register_of(third));
        } else if what == machine::BIT_OR {
            combine(&mut *words, OR, target, first, register_of(third));
        } else if what == machine::BIT_XOR {
            combine(&mut *words, XOR, target, first, register_of(third));
        } else if what == machine::SHIFT_BY {
            shift_by(&mut *words, DO_SHIFT_UP, target, first, register_of(third));
        } else if what == machine::SHIFT_DOWN_BY {
            shift_by(&mut *words, DO_SHIFT_DOWN, target, first, register_of(third));
        } else if what == machine::DIVIDE {
            divide(&mut *words, RAX, target, first, register_of(third));
        } else if what == machine::REMAINDER {
            divide(&mut *words, RDX, target, first, register_of(third));
        } else if what == machine::SET {
            set_if(&mut *words, target, condition_of(second));
        } else if what == machine::JUMP {
            jump(&mut *words, &mut jumps, known, i, ALWAYS, to);
        } else if what == machine::JUMP_IF {
            jump(&mut *words, &mut jumps, known, i, condition_of(second), to);
        } else if what == machine::JUMP_IF_ZERO {
            compare(&mut *words, first, 0);
            jump(&mut *words, &mut jumps, known, i, IS_ZERO, to);
        } else if what == machine::JUMP_UNLESS_ZERO {
            compare(&mut *words, first, 0);
            jump(&mut *words, &mut jumps, known, i, NOT_ZERO, to);
        } else if what == machine::JUMP_IF_FITS {
            // Only the least number overflows when it loses one.
            compare(&mut *words, register_of(third), -1);
            jump(&mut *words, &mut jumps, known, i, NOT_ZERO, to);
            compare(&mut *words, first, 1);
            jump(&mut *words, &mut jumps, known, i, NO_OVERFLOW, to);
        } else if what == machine::CALL_RITE {
            words.push(CALL);
            machine::fix(&mut *fixes, words.len(), machine::TO_RITE, to);
            number(&mut *words, 0, 4);
        } else if what == machine::CALL_OTHER {
            words.push(CALL);
            machine::fix(&mut *fixes, words.len(), machine::TO_OTHER, to);
            number(&mut *words, 0, 4);
        } else if what == machine::JUMP_OTHER {
            words.push(JUMP);
            machine::fix(&mut *fixes, words.len(), machine::TO_OTHER, to);
            number(&mut *words, 0, 4);
        } else if what == machine::JUMP_RITE {
            words.push(JUMP);
            machine::fix(&mut *fixes, words.len(), machine::TO_RITE, to);
            number(&mut *words, 0, 4);
        } else if what == machine::RETURN {
            words.push(RETURN);
        } else if what == machine::START {
            area = area_of(to, second);
            // The arguments of the caller come after the place to return to.
            above = area + second * 8 + 8;
            start(&mut *words, area, second);
        } else if what == machine::LEAVE {
            leave(&mut *words, area, second);
        } else if what >= machine::FLOAT_ADD && what <= machine::FLOAT_GE {
            float(&mut *words, what, target, first, register_of(third));
        } else if what == machine::TO_FLOAT {
            to_float(&mut *words, target, first);
        } else if what == machine::TO_INT {
            to_int(&mut *words, target, first);
        } else if what == machine::LOAD_ITEM && machine::is_float_register(target) {
            words.push(ONE_FLOAT);
            item(&mut *words, LOAD_FLOAT, target - machine::FLOATS, first, register_of(third));
        } else if what == machine::LOAD_ITEM {
            item(&mut *words, LOAD, target, first, register_of(third));
        } else if what == machine::STORE_ITEM && machine::is_float_register(target) {
            words.push(ONE_FLOAT);
            item(&mut *words, STORE_FLOAT, target - machine::FLOATS, first, register_of(third));
        } else if what == machine::STORE_ITEM {
            item(&mut *words, MOVE, target, first, register_of(third));
        } else if what == machine::LOAD_PAIR {
            access(&mut *words, LOAD_FLOAT, target - machine::FLOATS, first, third);
        } else if what == machine::STORE_PAIR {
            access(&mut *words, STORE_FLOAT, target - machine::FLOATS, first, third);
        } else if what == machine::BOTH {
            move_any(&mut *words, target, first);
            words.push(TWO_FLOATS);
            pair(&mut *words, JOIN_FLOATS, target - machine::FLOATS, target - machine::FLOATS);
        } else if what >= machine::PAIR_ADD && what <= machine::PAIR_DIVIDE {
            float_pair(&mut *words, what, target, first, register_of(third));
        } else {
            words.push(SECOND_TABLE);
            words.push(STOP);
        }
    }
    places.push(words.len());
    for i in 0..jumps.len() / 3 {
        vessel at = jumps[i * 3];
        vessel size = jumps[i * 3 + 1];
        set_number(&mut *words, at, places[jumps[i * 3 + 2]] - at - size, size);
    }
}
