// MIR to machine code for ARM64 and x64, without a C compiler.
//
// `frames` has a register or a place on the stack for every value. The first registers
// have arguments, and values within one instruction of MIR. `lifetimes` knows which slots
// have a reference of their own, and when they give it up. Arguments are lent, and
// results are given.
//
// The code of a rite is first a list of steps from `machine`, which are the same for
// every processor.

graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;
graft arena;
graft arm64;
graft elf;
graft frames;
graft lexer;
graft lifetimes;
graft literal;
graft machine;
graft macho;
graft mir;
graft names;
graft objects;
graft recursion;
graft supply;
graft symbols;
graft tidy;
graft tissues;
graft x64;

/// The largest stack frame. On ARM64, its places and the saved registers have to fit two
/// amounts of twelve bits.
fossil LARGEST_FRAME: int = 16776192;
/// The largest amount that a comparison or an addition has in itself.
fossil LARGEST_AMOUNT: int = 4095;
/// The least distance that ARM64 has in an instruction that loads or stores.
fossil LEAST_DISTANCE: int = -256;
fossil LARGEST: int = 9223372036854775807;
/// The largest constant to divide by with a multiplication, which is 2^62.
fossil MOST_DIVISOR: int = 4611686018427387904;
// Where the runtime has the length of a vector, how many elements it has room for, and the
// address of these.
fossil VECTOR_LENGTH: int = 0;
fossil VECTOR_CAPACITY: int = 8;
fossil VECTOR_VALUES: int = 16;
// The same for a queue, which also has the place of its first item.
fossil QUEUE_HEAD: int = 0;
fossil QUEUE_LENGTH: int = 8;
fossil QUEUE_CAPACITY: int = 16;
fossil QUEUE_VALUES: int = 24;
/// The rites of the runtime that make no object or owner and keep none. Only add one here if
/// its code shows that.
fossil HARMLESS: str = "set_args share_streams flush print_int print_bool print_float print_char print_str print eprint_str add sub mul div rem float_rem str_len str_equal str_compare assert_eq assert_eq_float assert_eq_str panic";

/* ---------------------------------------------------------------- what fits */

rite refuse(rows: &Vec[int], span: int, what: str) -> Result[void, str] {
    return Err(fmt::format("{}: native code does not support {}", symbols::position(rows, span), what));
}

// C cannot have a rite of this name, because the program or its runtime needs that name.
rite is_reserved(name: str) -> bool {
    vessel known = "main atexit calloc clearerr close creat exit fclose ferror fopen fmod fprintf fputc fputs fread free fwrite getchar getenv isatty malloc memchr memcmp memcpy memmove memset open printf putc putchar puts read realloc snprintf stderr stdin stdout strerror strlen write".split(" ");
    for i in 0..known.len() {
        if known[i] == name {
            return true;
        }
    }
    vessel is_ours = match name.slice(0, 9) {
        Some(start) => start == "necrosis_",
        None => false,
    };
    return is_ours || lexer::byte(&name, 0) == 95;
}

rite is_external(code: &Vec[int], function: int) -> bool {
    return code[code[function + mir::FIRST_BLOCK] + mir::END] == mir::EXTERN;
}

// Every rite that C knows needs a name of its own there. The runtime has the names that
// others cannot have.
rite check_names(names: &Vec[str], rows: &Vec[int], code: &Vec[int], is_runtime: bool) -> Result[void, str] {
    vessel mut found = Map::new();
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if code[function + mir::IS_C] == 1 {
            vessel name = names[code[function + mir::NAME]];
            vessel is_known = match found.get(name) {
                Some(_) => true,
                None => false,
            };
            if is_known || is_reserved(name) && !is_runtime && !is_external(code, function) {
                return refuse(rows, code[function + mir::PLACE], fmt::format("`{}` as the name of this rite in C", name));
            }
            found.insert(name, function);
        }
        function = code[function + mir::NEXT];
    }
    return Ok(());
}

/* -------------------------------------------------------------- the runtime */

// The operation on memory that the runtime calls by this name, or `NONE`.
rite memory_operation(name: str) -> int {
    return match name {
        "load" => mir::READ,
        "load_byte" => mir::READ_BYTE,
        "store" => mir::WRITE,
        "store_byte" => mir::WRITE_BYTE,
        "load_four" => mir::READ_FOUR,
        "store_four" => mir::WRITE_FOUR,
        "state" => mir::STATE,
        "high" => mir::HIGH,
        _ => mir::NONE,
    };
}

/// Make operations on memory of the calls that stand for them in the runtime. Other
/// programs have no such calls: there, a rite with one of these names is from C.
expose rite find_memory(names: &Vec[str], code: &mut Vec[int]) {
    vessel mut operations = Map::new();
    vessel mut previous = mir::NONE;
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        vessel operation = memory_operation(names[code[function + mir::NAME]]);
        vessel next = code[function + mir::NEXT];
        if operation == mir::NONE || !is_external(&*code, function) {
            previous = function;
        } else {
            operations.insert(code[function + mir::SYMBOL], operation);
            if previous == mir::NONE {
                code[mir::FUNCTIONS] = next;
            } else {
                code[previous + mir::NEXT] = next;
            }
        }
        function = next;
    }
    function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        vessel mut block = code[function + mir::FIRST_BLOCK];
        while block != mir::NONE {
            find_in_block(&operations, &mut *code, block);
            block = code[block + mir::NEXT];
        }
        function = code[function + mir::NEXT];
    }
}

rite find_in_block(operations: &Map[int, int], code: &mut Vec[int], block: int) {
    vessel mut row = code[block + mir::INSTRUCTIONS];
    while row != mir::NONE {
        if code[row + mir::OPERATION] == mir::CALL_RITE {
            match operations.get(code[row + mir::FIRST]) {
                Some(operation) => {
                    code[row + mir::OPERATION] = mir::MEMORY;
                    code[row + mir::FIRST] = *operation;
                },
                None => {},
            }
        }
        row = code[row + mir::NEXT];
    }
}

// The register that has two floats. Without one the program stops here, as a wrong number
// would be worse: `lanes` never makes more of them than there are registers.
rite pair_register(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], value: int) -> int {
    vessel register = frames::target(code, frame, slots, machine::RESULT, value);
    if !machine::is_float_register(register) {
        machine::step(&mut *steps, machine::STOP, 0, 0, 0);
        return machine::FLOATS;
    }
    return register;
}

// Read, write or make two floats in one register, which is the result.
rite pairs(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], row: int) -> int {
    vessel operation = code[row + mir::FIRST];
    if operation == mir::BOTH {
        vessel mut from = frames::find(code, frame, slots, &mut *steps, machine::FLOATS, code[row + mir::VALUES]);
        if !machine::is_float_register(from) {
            machine::move(&mut *steps, machine::FLOATS, from);
            from = machine::FLOATS;
        }
        vessel twice = pair_register(code, frame, slots, &mut *steps, code[row + mir::OUT]);
        machine::step(&mut *steps, machine::BOTH, twice, from, 0);
        return twice;
    }
    vessel base = frames::find(code, frame, slots, &mut *steps, 0, code[row + mir::VALUES]);
    vessel at = code[code[row + mir::VALUES + 1] + mir::NUMBER];
    if operation == mir::WRITE_PAIR {
        vessel from = pair_register(code, frame, slots, &mut *steps, code[row + mir::VALUES + 2]);
        machine::step(&mut *steps, machine::STORE_PAIR, from, base, at);
        return from;
    }
    vessel read = pair_register(code, frame, slots, &mut *steps, code[row + mir::OUT]);
    machine::step(&mut *steps, machine::LOAD_PAIR, read, base, at);
    return read;
}

// Read or write memory, find that of the runtime, or multiply for the upper half. The
// result is the register with what was read or made.
rite memory(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], row: int) -> int {
    vessel operation = code[row + mir::FIRST];
    if operation == mir::STATE {
        vessel place = frames::target(code, frame, slots, 0, code[row + mir::OUT]);
        machine::step(&mut *steps, machine::STATE, place, 0, 0);
        return place;
    }
    if operation == mir::HIGH {
        vessel left = frames::find(code, frame, slots, &mut *steps, 0, code[row + mir::VALUES]);
        vessel right = frames::find(code, frame, slots, &mut *steps, 1, code[row + mir::VALUES + 1]);
        vessel product = frames::target(code, frame, slots, 0, code[row + mir::OUT]);
        machine::step(&mut *steps, machine::HIGH, product, left, right);
        return product;
    }
    if operation == mir::READ_ITEM || operation == mir::WRITE_ITEM {
        vessel items = frames::find(code, frame, slots, &mut *steps, 0, code[row + mir::VALUES]);
        vessel index = frames::find(code, frame, slots, &mut *steps, 1, code[row + mir::VALUES + 1]);
        if operation == mir::WRITE_ITEM {
            vessel from = frames::find(code, frame, slots, &mut *steps, 3, code[row + mir::VALUES + 2]);
            machine::step(&mut *steps, machine::STORE_ITEM, from, items, index);
            return from;
        }
        vessel item = frames::target(code, frame, slots, 0, code[row + mir::OUT]);
        machine::step(&mut *steps, machine::LOAD_ITEM, item, items, index);
        return item;
    }
    if operation == mir::BELOW {
        vessel condition = compare(code, frame, slots, &mut *steps, row);
        vessel answer = frames::target(code, frame, slots, 0, code[row + mir::OUT]);
        machine::step(&mut *steps, machine::SET, answer, condition, 0);
        return answer;
    }
    if operation == mir::READ_PAIR || operation == mir::WRITE_PAIR || operation == mir::BOTH {
        return pairs(code, frame, slots, &mut *steps, row);
    }
    vessel distance = code[row + mir::VALUES + 1];
    vessel mut unit = 8;
    if operation == mir::READ_BYTE || operation == mir::WRITE_BYTE {
        unit = 1;
    } else if operation == mir::READ_FOUR || operation == mir::WRITE_FOUR {
        unit = 4;
    }
    vessel mut base = frames::find(code, frame, slots, &mut *steps, 0, code[row + mir::VALUES]);
    vessel mut at = LARGEST_AMOUNT + 1;
    if !frames::is_slot(code, distance) {
        at = code[distance + mir::NUMBER];
    }
    // ARM64 counts a distance above zero in units of what it reads.
    if at < LEAST_DISTANCE || at > LARGEST_AMOUNT || at > 0 && at % unit != 0 {
        combine(code, frame, slots, &mut *steps, true, 2, base, distance);
        base = 2;
        at = 0;
    }
    if operation == mir::WRITE || operation == mir::WRITE_BYTE || operation == mir::WRITE_FOUR {
        vessel from = frames::find(code, frame, slots, &mut *steps, 1, code[row + mir::VALUES + 2]);
        vessel what = match unit {
            1 => machine::STORE_BYTE,
            4 => machine::STORE_FOUR,
            _ => machine::STORE,
        };
        machine::step(&mut *steps, what, from, base, at);
        return from;
    }
    vessel target = frames::target(code, frame, slots, 0, code[row + mir::OUT]);
    vessel what = match unit {
        1 => machine::LOAD_BYTE,
        4 => machine::LOAD_FOUR,
        _ => machine::LOAD,
    };
    machine::step(&mut *steps, what, target, base, at);
    return target;
}

/* ---------------------------------------------------------------- operations */

// The place of a name in `others`.
rite outside(ids: &mut Map[str, int], others: &mut Vec[str], name: str) -> int {
    return names::intern(&mut *ids, &mut *others, name);
}

rite condition_of(operator: int) -> int {
    return match operator {
        6 => machine::IS_EQ,
        7 => machine::IS_NE,
        8 => machine::IS_LT,
        9 => machine::IS_LE,
        10 => machine::IS_GT,
        _ => machine::IS_GE,
    };
}

// Add or subtract with flags. A small constant is a part of the instruction, and the
// second register is only for others.
rite combine(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], is_added: bool, target: int, first: int, value: int) {
    vessel mut amount = LARGEST_AMOUNT + 1;
    if !frames::is_slot(code, value) {
        amount = code[value + mir::NUMBER];
    }
    vessel mut adds = is_added;
    if amount < 0 && amount >= -LARGEST_AMOUNT {
        amount = -amount;
        adds = !is_added;
    }
    if amount >= 0 && amount <= LARGEST_AMOUNT {
        vessel instruction = if adds {
            machine::ADD_AMOUNT
        } else {
            machine::SUBTRACT_AMOUNT
        };
        machine::step(&mut *steps, instruction, target, first, amount);
        return;
    }
    vessel second = frames::find(code, frame, slots, &mut *steps, 1, value);
    vessel instruction = if is_added {
        machine::ADD
    } else {
        machine::SUBTRACT
    };
    machine::step(&mut *steps, instruction, target, first, second);
}

// Let the runtime find again what does not work, which ends the program.
rite fail(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], name: str, first: int, value: int) {
    machine::move(&mut *steps, 0, first);
    frames::load(code, frame, slots, &mut *steps, 1, value);
    objects::call(&mut *steps, &mut *ids, &mut *others, name);
}

// The places that a multiplication by this value moves bits up, or zero if it is no
// constant that is a power of two.
rite shift_of(code: &Vec[int], value: int) -> int {
    if frames::is_slot(code, value) {
        return 0;
    }
    return places_of(code[value + mir::NUMBER]);
}

// Which power of two a number is, or zero if it is none.
rite places_of(number: int) -> int {
    vessel mut rest = number;
    vessel mut places = 0;
    while rest > 1 && rest % 2 == 0 {
        rest = rest / 2;
        places = places + 1;
    }
    if rest != 1 {
        return 0;
    }
    return places;
}

// Do arithmetic on integers in one register, which may have an operand too.
rite arithmetic(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], operator: int, left: int, right: int, target: int) {
    vessel first = frames::find(code, frame, slots, &mut *steps, 0, left);
    if operator == mir::DIV || operator == mir::REM {
        divide(code, frame, slots, &mut *steps, &mut *ids, &mut *others, operator, first, right, target);
        return;
    }
    // The operands are still needed when the answer does not fit.
    vessel mut answer = target;
    if frame.checked && (target == first || frames::is_slot(code, right) && target == frames::target(code, frame, slots, 1, right)) {
        answer = 2;
    }
    vessel mut condition = machine::NO_OVERFLOW;
    if operator == mir::MUL && !frame.checked && shift_of(code, right) > 0 {
        machine::step(&mut *steps, machine::SHIFT, answer, first, shift_of(code, right));
    } else if operator == mir::MUL {
        vessel second = frames::find(code, frame, slots, &mut *steps, 1, right);
        vessel mut what = machine::MULTIPLY;
        if frame.checked {
            what = machine::MULTIPLY_CHECKED;
            condition = machine::PRODUCT_FITS;
        }
        machine::step(&mut *steps, what, answer, first, second);
    } else {
        combine(code, frame, slots, &mut *steps, operator == mir::ADD, answer, first, right);
    }
    if frame.checked {
        vessel skip = machine::jump(&mut *steps, machine::JUMP_IF, condition, 0);
        fail(code, frame, slots, &mut *steps, &mut *ids, &mut *others, mir::operator_name(operator), first, right);
        vessel after = machine::here(&*steps);
        machine::aim(&mut *steps, skip, after);
    }
    machine::move(&mut *steps, target, answer);
}

// Whether `divide_by` can divide by a value: a constant of 2 to 2^62, or its negative.
rite is_simple_divisor(code: &Vec[int], value: int) -> bool {
    vessel number = code[value + mir::NUMBER];
    return !frames::is_slot(code, value) && (number >= 2 && number <= MOST_DIVISOR || number <= -2 && number >= -MOST_DIVISOR);
}

// Divide by a power of two. Moving bits down rounds to the next lower
// number, so that a number below zero first gets the most that the bits below can be. What
// this adds is `sign - sign * size`, where `sign` is -1 for such a number and otherwise 0.
rite divide_by_power(steps: &mut Vec[int], first: int, places: int, target: int) {
    machine::step(&mut *steps, machine::SHIFT_DOWN, 3, first, 63);
    machine::step(&mut *steps, machine::SHIFT, 1, 3, places);
    machine::step(&mut *steps, machine::ADD, 3, 3, first);
    machine::step(&mut *steps, machine::SUBTRACT, 3, 3, 1);
    machine::step(&mut *steps, machine::SHIFT_DOWN, target, 3, places);
}

// Divide by another size. The quotient is the upper half of the
// product with a factor, which stands for 2^(64 + down) / size, moved down. That rounds to the
// next lower number, so that a number below zero needs one more. None of this can overflow.
rite divide_by_product(steps: &mut Vec[int], first: int, size: int, target: int) {
    // The factor is found bit by bit, with the rest of that division. It is large enough when
    // what it lacks can no longer change a quotient.
    vessel mut factor = 0;
    vessel mut rest = 1;
    vessel mut down = -64;
    vessel mut limit = 0;
    while down < 0 || size - rest > limit {
        // A factor of 2^63 or more is below zero here.
        if factor < 4611686018427387904 {
            factor = factor * 2;
        } else {
            factor = (factor - 9223372036854775807 - 1) * 2;
        }
        rest = rest * 2;
        if rest >= size {
            factor = factor + 1;
            rest = rest - size;
        }
        down = down + 1;
        if down == 0 {
            limit = 2;
        } else if down > 0 {
            limit = limit * 2;
        }
    }
    factor = factor + 1;
    machine::step(&mut *steps, machine::CONSTANT, 1, factor, 0);
    machine::step(&mut *steps, machine::HIGH_SIGNED, 1, first, 1);
    if factor < 0 {
        // The processor took 2^64 less than the factor.
        machine::step(&mut *steps, machine::ADD, 1, 1, first);
    }
    if down > 0 {
        machine::step(&mut *steps, machine::SHIFT_DOWN, 1, 1, down);
    }
    machine::step(&mut *steps, machine::SHIFT_DOWN, 3, first, 63);
    machine::step(&mut *steps, machine::SUBTRACT, target, 1, 3);
}

// Divide by a constant without a division.
rite divide_by(steps: &mut Vec[int], operator: int, first: int, divisor: int, target: int) {
    vessel size = if divisor < 0 {
        -divisor
    } else {
        divisor
    };
    vessel quotient = if operator == mir::REM {
        3
    } else {
        target
    };
    if places_of(size) > 0 {
        divide_by_power(&mut *steps, first, places_of(size), quotient);
    } else {
        divide_by_product(&mut *steps, first, size, quotient);
    }
    // The rest is the same for a divisor and its negative.
    if operator == mir::REM {
        machine::step(&mut *steps, machine::CONSTANT, 1, size, 0);
        machine::step(&mut *steps, machine::MULTIPLY, 1, 3, 1);
        machine::step(&mut *steps, machine::SUBTRACT, target, first, 1);
    } else if divisor < 0 {
        machine::step(&mut *steps, machine::NEGATE, target, target, 0);
    }
}

// The runtime ends a program that divides by zero. The least number divided by minus one
// is itself, with a rest of zero, which is right only without checks or for the rest.
rite divide(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], operator: int, first: int, right: int, target: int) {
    if is_simple_divisor(code, right) {
        divide_by(&mut *steps, operator, first, code[right + mir::NUMBER], target);
        return;
    }
    vessel second = frames::find(code, frame, slots, &mut *steps, 1, right);
    vessel is_constant = !frames::is_slot(code, right);
    vessel may_be_zero = !is_constant || code[right + mir::NUMBER] == 0;
    vessel may_not_fit = operator == mir::DIV && frame.checked && (!is_constant || code[right + mir::NUMBER] == -1);
    vessel mut at = machine::here(&*steps);
    if may_be_zero {
        at = machine::jump(&mut *steps, machine::JUMP_IF_ZERO, second, 0);
    }
    vessel mut skip = at;
    if may_not_fit {
        skip = machine::jump(&mut *steps, machine::JUMP_IF_FITS, first, second);
    } else if may_be_zero {
        skip = machine::jump(&mut *steps, machine::JUMP, 0, 0);
    }
    if may_be_zero || may_not_fit {
        vessel failure = machine::here(&*steps);
        vessel mut name = mir::operator_name(operator);
        if operator == mir::DIV && !frame.checked {
            name = "div_wrapping";
        }
        fail(code, frame, slots, &mut *steps, &mut *ids, &mut *others, name, first, right);
        vessel after = machine::here(&*steps);
        if may_be_zero {
            machine::aim(&mut *steps, at, failure);
        }
        machine::aim(&mut *steps, skip, after);
    }
    vessel what = if operator == mir::DIV {
        machine::DIVIDE
    } else {
        machine::REMAINDER
    };
    machine::step(&mut *steps, what, target, first, second);
}

// Compare two values, and give the condition for the flags: with signs, or without them for
// `mir::BELOW`. The runtime compares texts and numbers with a fraction, and `make_supplied`
// has the answer for those.
rite compare(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], row: int) -> int {
    vessel first = frames::find(code, frame, slots, &mut *steps, 0, code[row + mir::VALUES]);
    if code[row + mir::OPERATION] == mir::MEMORY {
        // An amount below zero would be added, which says nothing of numbers without signs.
        vessel second = frames::find(code, frame, slots, &mut *steps, 1, code[row + mir::VALUES + 1]);
        machine::step(&mut *steps, machine::SUBTRACT, machine::ZERO, first, second);
        return machine::IS_BELOW;
    }
    combine(code, frame, slots, &mut *steps, false, machine::ZERO, first, code[row + mir::VALUES + 1]);
    return condition_of(code[row + mir::FIRST]);
}

// Do an operation of the runtime on the values in the first registers.
rite make_supplied(steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], operator: int, tissue_kind: int) {
    if tissue_kind == tissues::FLOAT {
        objects::call(&mut *steps, &mut *ids, &mut *others, "float_rem");
    } else if operator == mir::EQ || operator == mir::NE {
        objects::call(&mut *steps, &mut *ids, &mut *others, "str_equal");
        if operator == mir::NE {
            machine::step(&mut *steps, machine::SUBTRACT_AMOUNT, machine::ZERO, machine::RESULT, 0);
            machine::step(&mut *steps, machine::SET, machine::RESULT, machine::IS_EQ, 0);
        }
    } else {
        objects::call(&mut *steps, &mut *ids, &mut *others, "str_compare");
        machine::step(&mut *steps, machine::SUBTRACT_AMOUNT, machine::ZERO, machine::RESULT, 0);
        machine::step(&mut *steps, machine::SET, machine::RESULT, condition_of(operator), 0);
    }
}

rite pair_step(operator: int) -> int {
    return match operator {
        1 => machine::PAIR_ADD,
        2 => machine::PAIR_SUBTRACT,
        3 => machine::PAIR_MULTIPLY,
        _ => machine::PAIR_DIVIDE,
    };
}

rite float_step(operator: int) -> int {
    return match operator {
        1 => machine::FLOAT_ADD,
        2 => machine::FLOAT_SUBTRACT,
        3 => machine::FLOAT_MULTIPLY,
        4 => machine::FLOAT_DIVIDE,
        6 => machine::FLOAT_EQ,
        7 => machine::FLOAT_NE,
        8 => machine::FLOAT_LT,
        9 => machine::FLOAT_LE,
        10 => machine::FLOAT_GT,
        _ => machine::FLOAT_GE,
    };
}

rite bit_step(operator: int) -> int {
    return match operator {
        14 => machine::BIT_AND,
        15 => machine::BIT_OR,
        16 => machine::BIT_XOR,
        17 => machine::SHIFT_BY,
        _ => machine::SHIFT_DOWN_BY,
    };
}

// Do an operation on the bits of two integers, which always has a result.
rite bits(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], operator: int, left: int, right: int, target: int) {
    vessel first = frames::find(code, frame, slots, &mut *steps, 0, left);
    if operator < mir::SHL || frames::is_slot(code, right) {
        vessel second = frames::find(code, frame, slots, &mut *steps, 1, right);
        machine::step(&mut *steps, bit_step(operator), target, first, second);
        return;
    }
    // The lowest six bits of the amount, also of one below zero.
    vessel places = (code[right + mir::NUMBER] % 64 + 64) % 64;
    if places == 0 {
        machine::move(&mut *steps, target, first);
    } else if operator == mir::SHL {
        machine::step(&mut *steps, machine::SHIFT, target, first, places);
    } else {
        machine::step(&mut *steps, machine::SHIFT_DOWN, target, first, places);
    }
}

// Make the result of an operation on two values in the register that this gives.
rite binary(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int) -> int {
    vessel operator = code[row + mir::FIRST];
    vessel left = code[row + mir::VALUES];
    vessel right = code[row + mir::VALUES + 1];
    if lifetimes::is_called(operator, lifetimes::tissue_of(code, left)) {
        frames::load(code, frame, slots, &mut *steps, 0, left);
        frames::load(code, frame, slots, &mut *steps, 1, right);
        make_supplied(&mut *steps, &mut *ids, &mut *others, operator, lifetimes::tissue_of(code, left));
        return machine::RESULT;
    }
    if lifetimes::tissue_of(code, left) == tissues::PAIR {
        vessel first = pair_register(code, frame, slots, &mut *steps, left);
        vessel second = pair_register(code, frame, slots, &mut *steps, right);
        vessel made = pair_register(code, frame, slots, &mut *steps, code[row + mir::OUT]);
        machine::step(&mut *steps, pair_step(operator), made, first, second);
        return made;
    }
    vessel target = frames::target(code, frame, slots, 0, code[row + mir::OUT]);
    if lifetimes::tissue_of(code, left) == tissues::FLOAT {
        vessel first = frames::find(code, frame, slots, &mut *steps, machine::FLOATS, left);
        vessel second = frames::find(code, frame, slots, &mut *steps, machine::FLOATS + 1, right);
        machine::step(&mut *steps, float_step(operator), target, first, second);
    } else if operator > mir::GE {
        bits(code, frame, slots, &mut *steps, operator, left, right, target);
    } else if operator >= mir::EQ {
        vessel condition = compare(code, frame, slots, &mut *steps, row);
        machine::step(&mut *steps, machine::SET, target, condition, 0);
    } else {
        arithmetic(code, frame, slots, &mut *steps, &mut *ids, &mut *others, operator, left, right, target);
    }
    return target;
}

rite unary(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int) -> int {
    vessel value = code[row + mir::SECOND];
    vessel target = frames::target(code, frame, slots, 0, code[row + mir::OUT]);
    if code[row + mir::FIRST] == mir::TO_FLOAT {
        vessel whole = frames::find(code, frame, slots, &mut *steps, 1, value);
        machine::step(&mut *steps, machine::TO_FLOAT, target, whole, 0);
        return target;
    } else if code[row + mir::FIRST] == mir::TO_INT {
        vessel fraction = frames::find(code, frame, slots, &mut *steps, machine::FLOATS, value);
        machine::step(&mut *steps, machine::TO_INT, target, fraction, 0);
        return target;
    }
    vessel operand = frames::find(code, frame, slots, &mut *steps, 1, value);
    if code[row + mir::FIRST] == mir::NOT {
        machine::step(&mut *steps, machine::SUBTRACT_AMOUNT, machine::ZERO, operand, 0);
        machine::step(&mut *steps, machine::SET, target, machine::IS_EQ, 0);
        return target;
    }
    if lifetimes::tissue_of(code, value) == tissues::FLOAT {
        // The sign is the highest bit, which this inverts in a register for integers.
        vessel mut bits = operand;
        if machine::is_float_register(operand) {
            machine::move(&mut *steps, 1, operand);
            bits = 1;
        }
        machine::step(&mut *steps, machine::CONSTANT, 2, -LARGEST - 1, 0);
        if machine::is_float_register(target) {
            machine::step(&mut *steps, machine::ADD, 2, bits, 2);
            machine::move(&mut *steps, target, 2);
        } else {
            machine::step(&mut *steps, machine::ADD, target, bits, 2);
        }
        return target;
    }
    machine::step(&mut *steps, machine::NEGATE, 2, operand, 0);
    if frame.checked {
        vessel skip = machine::jump(&mut *steps, machine::JUMP_IF, machine::NO_OVERFLOW, 0);
        fail(code, frame, slots, &mut *steps, &mut *ids, &mut *others, "sub", machine::ZERO, value);
        vessel after = machine::here(&*steps);
        machine::aim(&mut *steps, skip, after);
    }
    machine::move(&mut *steps, target, 2);
    return target;
}

/* ---------------------------------------------------------------- references */

// Give up what is in the first register, which was in a slot of this tissue.
rite give_up(steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], tissue_kind: int) {
    if tissues::is_owner(tissue_kind) {
        objects::call(&mut *steps, &mut *ids, &mut *others, "drop_owned");
    } else {
        objects::call(&mut *steps, &mut *ids, &mut *others, "release");
    }
}

// Find a value to give or lend it. An owner leaves its slot, as it has only one.
rite pass(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], register: int, value: int) -> int {
    vessel from = frames::find(code, frame, slots, &mut *steps, register, value);
    if tissues::is_owner(lifetimes::tissue_of(code, value)) {
        frames::store(code, frame, slots, &mut *steps, machine::ZERO, value);
    }
    return from;
}

// Put a register in a slot, which gives up what it had.
rite put(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], from: int, slot: int) {
    vessel holds = frames::holds(code, frame, slots, slot);
    if holds != lifetimes::COUNTED && holds != lifetimes::OWNED {
        frames::store(code, frame, slots, &mut *steps, from, slot);
        return;
    }
    // Its register may not have the old value yet, or no longer.
    machine::step(&mut *steps, machine::LOAD, 1, machine::SP, frames::home_of(code, frame, slots, slot));
    frames::store(code, frame, slots, &mut *steps, from, slot);
    machine::move(&mut *steps, 0, 1);
    give_up(&mut *steps, &mut *ids, &mut *others, code[slot + mir::TISSUE]);
}

// Load the address of the slot with an owner, which may be behind a reference.
rite owner_address(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], register: int, owner: int) {
    if owner < 0 {
        frames::load(code, frame, slots, &mut *steps, register, -owner);
    } else {
        machine::step(&mut *steps, machine::ADDRESS, register, machine::SP, frames::place_of(code, frame, slots, owner));
    }
}

/* ------------------------------------------------------------------- runtime */

// Do an operation with the runtime. An owned one has its value in the spare place, and
// the rest of its arguments in the instruction.
rite supplied(code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int, form: str, receiver: int, is_owned: bool) {
    vessel parts = form.split(" ");
    vessel mut values = row + mir::VALUES;
    if is_owned {
        values = values - 1;
    }
    for i in 1..parts.len() {
        if lexer::byte(&parts[i], 0) == 64 {
            objects::acquire(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row, code[values + lexer::byte(&parts[i], 1) - 48]);
        }
    }
    if is_owned {
        owner_address(code, frame, &*slots, &mut *steps, 0, code[row + mir::FIRST]);
        machine::step(&mut *steps, machine::LOAD, 0, 0, 0);
        vessel mut from = 0;
        if parts.len() == 1 || parts[1] != "^" {
            objects::call(&mut *steps, &mut *ids, &mut *others, "owner_payload");
            from = machine::RESULT;
        }
        machine::step(&mut *steps, machine::STORE, from, machine::SP, frame.spare);
    }
    for i in 1..parts.len() {
        vessel part = parts[i];
        vessel first = lexer::byte(&part, 0);
        if first == 35 {
            vessel of = lexer::byte(&part, 1);
            vessel tissue_kind = match of {
                107 => tissues::key(receiver),
                118 => tissues::value(receiver),
                114 => code[code[row + mir::OUT] + mir::TISSUE],
                _ => lifetimes::tissue_of(code, code[values + of - 48]),
            };
            machine::step(&mut *steps, machine::CONSTANT, i - 1, supply::tag(tissue_kind), 0);
        } else if is_owned && (first == 94 || first == 48) {
            machine::step(&mut *steps, machine::LOAD, i - 1, machine::SP, frame.spare);
        } else if first == 38 {
            machine::step(&mut *steps, machine::ADDRESS, i - 1, machine::SP, frame.spare);
        } else {
            vessel mut index = first - 48;
            if first == 64 {
                index = lexer::byte(&part, 1) - 48;
            }
            frames::load(code, frame, &*slots, &mut *steps, i - 1, code[values + index]);
        }
    }
    objects::call(&mut *steps, &mut *ids, &mut *others, parts[0]);
}

// Add a value at the end of a vector or queue. Only a full one needs the runtime, which
// gets more room for it.
rite push_direct(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int, number: int) -> int {
    vessel is_queue = number == mir::RT_QUEUE_PUSH;
    vessel mut length_at = VECTOR_LENGTH;
    vessel mut capacity_at = VECTOR_CAPACITY;
    vessel mut values_at = VECTOR_VALUES;
    vessel mut name = "vec_push_bits";
    if is_queue {
        length_at = QUEUE_LENGTH;
        capacity_at = QUEUE_CAPACITY;
        values_at = QUEUE_VALUES;
        name = "queue_push";
    }
    vessel holder = frames::find(code, frame, slots, &mut *steps, 0, code[row + mir::VALUES]);
    vessel value = frames::find(code, frame, slots, &mut *steps, 1, code[row + mir::VALUES + 1]);
    machine::step(&mut *steps, machine::LOAD, 2, holder, length_at);
    machine::step(&mut *steps, machine::LOAD, 3, holder, capacity_at);
    machine::step(&mut *steps, machine::SUBTRACT, machine::ZERO, 2, 3);
    vessel has_room = machine::jump(&mut *steps, machine::JUMP_IF, machine::IS_NE, 0);
    machine::move(&mut *steps, 1, value);
    machine::move(&mut *steps, 0, holder);
    objects::call(&mut *steps, &mut *ids, &mut *others, name);
    vessel done = machine::jump(&mut *steps, machine::JUMP, 0, 0);
    vessel store = machine::here(&*steps);
    machine::aim(&mut *steps, has_room, store);
    vessel mut place = 2;
    if is_queue {
        // The items go on at the start of the memory after its end.
        place = 4;
        machine::step(&mut *steps, machine::LOAD, place, holder, QUEUE_HEAD);
        machine::step(&mut *steps, machine::ADD, place, place, 2);
        machine::step(&mut *steps, machine::SUBTRACT, machine::ZERO, place, 3);
        vessel is_inside = machine::jump(&mut *steps, machine::JUMP_IF, machine::IS_LT, 0);
        machine::step(&mut *steps, machine::SUBTRACT, place, place, 3);
        vessel inside = machine::here(&*steps);
        machine::aim(&mut *steps, is_inside, inside);
    }
    machine::step(&mut *steps, machine::LOAD, 3, holder, values_at);
    machine::step(&mut *steps, machine::STORE_ITEM, value, 3, place);
    machine::step(&mut *steps, machine::ADD_AMOUNT, 2, 2, 1);
    machine::step(&mut *steps, machine::STORE, 2, holder, length_at);
    vessel after = machine::here(&*steps);
    machine::aim(&mut *steps, done, after);
    return machine::RESULT;
}

// Take the first item of a queue out and put it in the spare place. The result is whether
// there is one.
rite take_direct(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], row: int) -> int {
    vessel queue = frames::find(code, frame, slots, &mut *steps, 0, code[row + mir::VALUES]);
    vessel mut target = frames::target(code, frame, slots, 1, code[row + mir::OUT]);
    if target == queue {
        // The result can have the register of a queue that nothing uses later, but the
        // steps below still do.
        target = 1;
    }
    machine::step(&mut *steps, machine::LOAD, 2, queue, QUEUE_LENGTH);
    machine::step(&mut *steps, machine::CONSTANT, target, 0, 0);
    vessel is_empty = machine::jump(&mut *steps, machine::JUMP_IF_ZERO, 2, 0);
    machine::step(&mut *steps, machine::SUBTRACT_AMOUNT, 2, 2, 1);
    machine::step(&mut *steps, machine::STORE, 2, queue, QUEUE_LENGTH);
    machine::step(&mut *steps, machine::LOAD, 3, queue, QUEUE_HEAD);
    machine::step(&mut *steps, machine::LOAD, 4, queue, QUEUE_VALUES);
    machine::step(&mut *steps, machine::LOAD_ITEM, 4, 4, 3);
    machine::step(&mut *steps, machine::STORE, 4, machine::SP, frame.spare);
    machine::step(&mut *steps, machine::LOAD, 4, queue, QUEUE_CAPACITY);
    machine::step(&mut *steps, machine::ADD_AMOUNT, 3, 3, 1);
    machine::step(&mut *steps, machine::SUBTRACT, machine::ZERO, 3, 4);
    vessel is_inside = machine::jump(&mut *steps, machine::JUMP_IF, machine::IS_NE, 0);
    machine::step(&mut *steps, machine::CONSTANT, 3, 0, 0);
    vessel inside = machine::here(&*steps);
    machine::aim(&mut *steps, is_inside, inside);
    machine::step(&mut *steps, machine::STORE, 3, queue, QUEUE_HEAD);
    machine::step(&mut *steps, machine::CONSTANT, target, 1, 0);
    vessel after = machine::here(&*steps);
    machine::aim(&mut *steps, is_empty, after);
    return target;
}

// Do an operation on a vector or queue in the code itself, and give the register with the
// result. The runtime ends the program if the index has no element.
rite direct(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int, number: int) -> int {
    if number == mir::RT_VEC_PUSH || number == mir::RT_QUEUE_PUSH {
        return push_direct(code, frame, slots, &mut *steps, &mut *ids, &mut *others, row, number);
    } else if number == mir::RT_QUEUE_TAKE {
        return take_direct(code, frame, slots, &mut *steps, row);
    }
    vessel out = code[row + mir::OUT];
    vessel vector = frames::find(code, frame, slots, &mut *steps, 0, code[row + mir::VALUES]);
    if number == mir::RT_LEN || number == mir::RT_QUEUE_LEN {
        vessel length_at = if number == mir::RT_LEN {
            VECTOR_LENGTH
        } else {
            QUEUE_LENGTH
        };
        vessel target = frames::target(code, frame, slots, 0, out);
        machine::step(&mut *steps, machine::LOAD, target, vector, length_at);
        return target;
    }
    vessel index = frames::find(code, frame, slots, &mut *steps, 1, code[row + mir::VALUES + 1]);
    machine::step(&mut *steps, machine::LOAD, 2, vector, VECTOR_LENGTH);
    // Without its sign, an index below zero is above every length.
    machine::step(&mut *steps, machine::SUBTRACT, machine::ZERO, index, 2);
    vessel skip = machine::jump(&mut *steps, machine::JUMP_IF, machine::IS_BELOW, 0);
    vessel name = if number == mir::RT_INDEX {
        "vec_index_bits"
    } else {
        "vec_set"
    };
    fail(code, frame, slots, &mut *steps, &mut *ids, &mut *others, name, vector, code[row + mir::VALUES + 1]);
    vessel after = machine::here(&*steps);
    machine::aim(&mut *steps, skip, after);
    if number == mir::RT_VEC_SET {
        vessel value = frames::find(code, frame, slots, &mut *steps, 3, code[row + mir::VALUES + 2]);
        machine::step(&mut *steps, machine::LOAD, 2, vector, VECTOR_VALUES);
        machine::step(&mut *steps, machine::STORE_ITEM, value, 2, index);
        return machine::RESULT;
    }
    vessel tissue_kind = code[out + mir::TISSUE];
    vessel is_shared = tissues::is_counted(tissue_kind) && frames::holds(code, frame, slots, out) != lifetimes::LENT;
    vessel mut target = machine::RESULT;
    if !is_shared {
        target = frames::target(code, frame, slots, 0, out);
    }
    machine::step(&mut *steps, machine::LOAD, 2, vector, VECTOR_VALUES);
    machine::step(&mut *steps, machine::LOAD_ITEM, target, 2, index);
    if is_shared {
        objects::share(frame, &mut *steps, &mut *ids, &mut *others, tissue_kind);
    }
    return target;
}

// The result is the register that has the one of the operation.
rite intrinsic(code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int) -> int {
    vessel number = code[row + mir::FIRST];
    vessel out = code[row + mir::OUT];
    if lifetimes::direct(code, row) != mir::NONE {
        return direct(code, frame, &*slots, &mut *steps, &mut *ids, &mut *others, row, lifetimes::direct(code, row));
    } else if objects::is_read(code, row) {
        return objects::read(code, frame, &*slots, &mut *steps, &mut *ids, &mut *others, row, number);
    } else if objects::is_made(code, row) {
        return objects::make(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row, number);
    }
    vessel mut receiver = tissues::NOTHING;
    if code[row + mir::COUNT] > 0 {
        receiver = lifetimes::tissue_of(code, code[row + mir::VALUES]);
    } else if out != mir::NONE {
        receiver = code[out + mir::TISSUE];
    }
    vessel mut form = supply::form(number, receiver);
    if tissues::is_owner(receiver) {
        receiver = tissues::owned_value(receiver);
        form = supply::new_owner(receiver);
    }
    supplied(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row, form, receiver, false);
    // What an argument keeps alive needs no reference.
    if out != mir::NONE && supply::is_lent(number) && frames::holds(code, frame, &*slots, out) != lifetimes::LENT {
        objects::share(frame, &mut *steps, &mut *ids, &mut *others, code[out + mir::TISSUE]);
    }
    return machine::RESULT;
}

rite owned(code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int) {
    vessel receiver = lifetimes::owned_tissue(code, code[row + mir::FIRST]);
    vessel out = code[row + mir::OUT];
    vessel mut number = code[row + mir::SECOND];
    vessel is_vector = code[row + mir::OPERATION] == mir::OWNED_VECTOR;
    if is_vector && number == mir::VEC_OP_PUSH {
        supplied(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row, "owned_vector_push ^ @1", receiver, true);
        return;
    }
    if is_vector {
        number = supply::owned_operation(number);
    }
    supplied(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row, supply::form(number, receiver), receiver, true);
    if out != mir::NONE && supply::is_lent(number) {
        objects::share(frame, &mut *steps, &mut *ids, &mut *others, code[out + mir::TISSUE]);
    }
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
    add_number(&mut *data, 1, machine::TEXT_HEADER - 4);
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

rite instruction(texts: &Vec[str], code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], row: int, steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], data: &mut Vec[int], literals: &mut Vec[int]) {
    vessel operation = code[row + mir::OPERATION];
    vessel first = code[row + mir::FIRST];
    vessel second = code[row + mir::SECOND];
    vessel out = code[row + mir::OUT];
    vessel mut made = machine::RESULT;
    if operation == mir::STRING {
        made = frames::target(code, frame, &*slots, 0, out);
        machine::step(&mut *steps, machine::TEXT, made, literals.len(), 0);
        add_text(texts, code, row, &mut *data, &mut *literals);
    } else if operation == mir::LOAD {
        if frames::is_same(code, frame, &*slots, out, first) {
            return;
        }
        objects::acquire(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row, first);
        made = frames::find(code, frame, &*slots, &mut *steps, frames::target(code, frame, &*slots, 0, out), first);
    } else if operation == mir::STORE {
        if frames::is_same(code, frame, &*slots, first, second) {
            return;
        }
        // A local that borrows its value needs no reference to it.
        if frames::holds(code, frame, &*slots, first) != lifetimes::LENT {
            objects::acquire(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row, second);
        }
        vessel from = pass(code, frame, &*slots, &mut *steps, frames::target(code, frame, &*slots, 0, first), second);
        put(code, frame, &*slots, &mut *steps, &mut *ids, &mut *others, from, first);
    } else if operation == mir::BORROW_LOCAL {
        made = frames::target(code, frame, &*slots, 0, out);
        machine::step(&mut *steps, machine::ADDRESS, made, machine::SP, frames::place_of(code, frame, &*slots, first));
    } else if operation == mir::SPARE {
        made = frames::target(code, frame, &*slots, 0, out);
        machine::step(&mut *steps, machine::LOAD, made, machine::SP, frame.spare);
    } else if operation == mir::LOAD_REF {
        vessel from = frames::find(code, frame, &*slots, &mut *steps, 0, first);
        if !tissues::is_counted(code[out + mir::TISSUE]) {
            made = frames::target(code, frame, &*slots, 0, out);
        }
        machine::step(&mut *steps, machine::LOAD, made, from, 0);
        objects::share(frame, &mut *steps, &mut *ids, &mut *others, code[out + mir::TISSUE]);
    } else if operation == mir::STORE_REF {
        vessel tissue_kind = tissues::referent(code[first + mir::TISSUE]);
        objects::acquire(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row, second);
        vessel to = frames::find(code, frame, &*slots, &mut *steps, 2, first);
        vessel from = pass(code, frame, &*slots, &mut *steps, 1, second);
        if tissues::is_owner(tissue_kind) || tissues::is_counted(tissue_kind) {
            machine::step(&mut *steps, machine::LOAD, 0, to, 0);
            machine::step(&mut *steps, machine::STORE, from, to, 0);
            give_up(&mut *steps, &mut *ids, &mut *others, tissue_kind);
        } else {
            machine::step(&mut *steps, machine::STORE, from, to, 0);
        }
    } else if operation == mir::TAKE_OWNED {
        made = pass(code, frame, &*slots, &mut *steps, 0, first);
    } else if operation == mir::READ_OWNED {
        owner_address(code, frame, &*slots, &mut *steps, 0, first);
        machine::step(&mut *steps, machine::LOAD, 0, 0, 0);
        vessel tissue_kind = lifetimes::owned_tissue(code, first);
        if tissue_kind == tissues::OPTION {
            objects::read_owned(frame, &mut *steps, &mut *ids, &mut *others);
        } else {
            objects::call(&mut *steps, &mut *ids, &mut *others, supply::reader(tissue_kind));
        }
    } else if operation == mir::DROP_OWNED {
        owner_address(code, frame, &*slots, &mut *steps, 1, first);
        machine::step(&mut *steps, machine::LOAD, 0, 1, 0);
        machine::step(&mut *steps, machine::STORE, machine::ZERO, 1, 0);
        objects::call(&mut *steps, &mut *ids, &mut *others, "drop_owned");
    } else if operation == mir::RELEASE {
        if frames::holds(code, frame, &*slots, first) == lifetimes::LENT {
            return;
        }
        put(code, frame, &*slots, &mut *steps, &mut *ids, &mut *others, machine::ZERO, first);
    } else if operation == mir::OWNED_VECTOR || operation == mir::OWNED_COLLECTION {
        owned(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row);
    } else if operation == mir::UNARY {
        made = unary(code, frame, &*slots, &mut *steps, &mut *ids, &mut *others, row);
    } else if operation == mir::BINARY {
        made = binary(code, frame, &*slots, &mut *steps, &mut *ids, &mut *others, row);
    } else if operation == mir::CALL {
        made = intrinsic(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row);
    } else if operation == mir::MEMORY {
        made = memory(code, frame, &*slots, &mut *steps, row);
    } else {
        for i in 0..code[row + mir::COUNT] {
            vessel value = code[row + mir::VALUES + i];
            if i < frame.arguments {
                vessel from = pass(code, frame, &*slots, &mut *steps, i, value);
                machine::move(&mut *steps, i, from);
            } else {
                vessel from = pass(code, frame, &*slots, &mut *steps, machine::EXTRA, value);
                machine::step(&mut *steps, machine::STORE, from, machine::SP, (i - frame.arguments) * 8);
            }
        }
        machine::step(&mut *steps, machine::CALL_RITE, first, 0, 0);
    }
    if out != mir::NONE {
        put(code, frame, &*slots, &mut *steps, &mut *ids, &mut *others, made, out);
        end_use(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row, out);
    }
    end_uses(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row);
}

// Give up the references of the operands that an instruction uses last.
rite end_uses(code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int) {
    for i in 0..lifetimes::operand_count(code, row) {
        end_use(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row, lifetimes::operand(code, row, i));
    }
}

rite end_use(code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int, value: int) {
    if value != mir::NONE && frames::ends(code, frame, &mut *slots, row, value) {
        frames::load(code, frame, &*slots, &mut *steps, 0, value);
        objects::call(&mut *steps, &mut *ids, &mut *others, "release");
    }
}

// Jump to a block, whose place is known later.
rite jump_to(code: &Vec[int], steps: &mut Vec[int], jumps: &mut Vec[int], what: int, second: int, block: int) {
    jumps.push(machine::jump(&mut *steps, what, second, 0));
    jumps.push(code[block + mir::BLOCK_NUMBER]);
}

// Leave the rite with its result in the register for that. Only an end where a slot may
// still have something has to give it up.
rite leave(frame: &frames::Frame, is_kept: bool, steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str]) {
    if is_kept || frame.owned > 0 {
        machine::step(&mut *steps, machine::STORE, machine::RESULT, machine::SP, frame.spare);
        machine::step(&mut *steps, machine::ADDRESS, 0, machine::SP, frame.held);
        machine::step(&mut *steps, machine::CONSTANT, 1, frame.counted, 0);
        machine::step(&mut *steps, machine::CONSTANT, 2, frame.owned, 0);
        objects::call(&mut *steps, &mut *ids, &mut *others, "clean_up");
        machine::step(&mut *steps, machine::LOAD, machine::RESULT, machine::SP, frame.spare);
    }
    machine::step(&mut *steps, machine::LEAVE, frame.size, frame.saved, 0);
}

// Return a value with a reference for the caller.
rite give_back(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], value: int) {
    frames::load(code, frame, slots, &mut *steps, machine::RESULT, value);
    if !frames::is_slot(code, value) {
        return;
    }
    vessel holds = frames::holds(code, frame, slots, value);
    if holds == lifetimes::COUNTED || holds == lifetimes::OWNED {
        // The result takes the reference of its slot.
        frames::store(code, frame, slots, &mut *steps, machine::ZERO, value);
    } else if holds == lifetimes::LENT {
        objects::share(frame, &mut *steps, &mut *ids, &mut *others, lifetimes::tissue_of(code, value));
    }
}

// End a block. `condition` is for the flags of the last instruction, if that compares for
// a branch. After a call that does not come back there is nothing to do. `is_kept` is for a
// return with references that are still in slots.
rite end(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], block: int, condition: int, is_kept: bool, steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], jumps: &mut Vec[int]) {
    vessel kind = code[block + mir::END];
    vessel value = code[block + mir::VALUE];
    // The code of a block with this end comes after all others.
    vessel mut next = code[block + mir::NEXT];
    while next != mir::NONE && code[next + mir::END] == mir::NEVER {
        next = code[next + mir::NEXT];
    }
    vessel yes = code[block + mir::YES];
    vessel no = code[block + mir::NO];
    if kind == mir::NEVER {
        return;
    }
    if kind == mir::RETURN {
        if value != mir::NONE {
            give_back(code, frame, slots, &mut *steps, &mut *ids, &mut *others, value);
        }
        leave(frame, is_kept, &mut *steps, &mut *ids, &mut *others);
    } else if kind == mir::PANIC {
        frames::load(code, frame, slots, &mut *steps, 0, value);
        objects::call(&mut *steps, &mut *ids, &mut *others, "panic");
        machine::step(&mut *steps, machine::STOP, 0, 0, 0);
    } else if kind == mir::BRANCH {
        vessel mut if_yes = machine::JUMP_IF;
        vessel mut if_no = machine::JUMP_IF;
        vessel mut on_yes = condition;
        vessel mut on_no = machine::opposite(condition);
        if condition == lifetimes::GONE {
            if_yes = machine::JUMP_UNLESS_ZERO;
            if_no = machine::JUMP_IF_ZERO;
            on_yes = frames::find(code, frame, slots, &mut *steps, 0, value);
            on_no = on_yes;
        }
        if no == next {
            jump_to(code, &mut *steps, &mut *jumps, if_yes, on_yes, yes);
            return;
        }
        jump_to(code, &mut *steps, &mut *jumps, if_no, on_no, no);
        if yes != next {
            jump_to(code, &mut *steps, &mut *jumps, machine::JUMP, 0, yes);
        }
    } else {
        if kind == mir::SWITCH {
            vessel from = frames::find(code, frame, slots, &mut *steps, 0, value);
            vessel cases = code[block + mir::CASES];
            for i in 0..code[cases] {
                vessel key = code[cases + 1 + i * 2];
                if key >= 0 && key <= LARGEST_AMOUNT {
                    machine::step(&mut *steps, machine::SUBTRACT_AMOUNT, machine::ZERO, from, key);
                } else {
                    machine::step(&mut *steps, machine::CONSTANT, 1, key, 0);
                    machine::step(&mut *steps, machine::SUBTRACT, machine::ZERO, from, 1);
                }
                jump_to(code, &mut *steps, &mut *jumps, machine::JUMP_IF, machine::IS_EQ, code[cases + 2 + i * 2]);
            }
        }
        if yes != next {
            jump_to(code, &mut *steps, &mut *jumps, machine::JUMP, 0, yes);
        }
    }
}

// Slots with something to give up start without it.
rite start(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], function: int, steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str]) {
    machine::step(&mut *steps, machine::START, frame.size, frame.saved, 0);
    for i in 0..frame.counted + frame.owned {
        machine::step(&mut *steps, machine::STORE, machine::ZERO, machine::SP, frame.held + i * 8);
    }
    vessel mut slot = code[function + mir::FIRST_LOCAL];
    for i in 0..code[function + mir::PARAMETERS] {
        if i < frame.arguments {
            frames::store(code, frame, slots, &mut *steps, i, slot);
        } else {
            vessel mut to = frames::target(code, frame, slots, machine::EXTRA, slot);
            if machine::is_float_register(to) {
                to = machine::EXTRA;
            }
            machine::step(&mut *steps, machine::LOAD_PASSED, to, i - frame.arguments, 0);
            frames::store(code, frame, slots, &mut *steps, to, slot);
        }
        slot = code[slot + mir::NEXT];
    }
    slot = code[function + mir::FIRST_LOCAL];
    for _ in 0..code[function + mir::PARAMETERS] {
        if frames::holds(code, frame, slots, slot) == lifetimes::COUNTED {
            frames::load(code, frame, slots, &mut *steps, 0, slot);
            objects::call(&mut *steps, &mut *ids, &mut *others, "retain");
        }
        slot = code[slot + mir::NEXT];
    }
}

/* ------------------------------------------------------------- early returns */

// Return from a rite as its early block does, or go on with its frame. The registers
// still have the arguments, and no value is in the one for others.
rite return_early(code: &Vec[int], function: int, block: int, frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int]) {
    vessel first = code[function + mir::FIRST_BLOCK];
    vessel row = recursion::after_loads(code, first);
    vessel mut left = recursion::argument(code, function, first, code[row + mir::VALUES], frame.arguments);
    vessel mut right = recursion::argument(code, function, first, code[row + mir::VALUES + 1], frame.arguments);
    vessel number = code[code[row + mir::VALUES + 1] + mir::NUMBER];
    if left == recursion::IS_CONSTANT {
        frames::load(code, frame, slots, &mut *steps, machine::EXTRA, code[row + mir::VALUES]);
        left = machine::EXTRA;
    }
    if right == recursion::IS_CONSTANT && number >= 0 && number <= LARGEST_AMOUNT {
        machine::step(&mut *steps, machine::SUBTRACT_AMOUNT, machine::ZERO, left, number);
    } else if right == recursion::IS_CONSTANT && number < 0 && number >= -LARGEST_AMOUNT {
        machine::step(&mut *steps, machine::ADD_AMOUNT, machine::ZERO, left, -number);
    } else {
        if right == recursion::IS_CONSTANT {
            frames::load(code, frame, slots, &mut *steps, machine::EXTRA, code[row + mir::VALUES + 1]);
            right = machine::EXTRA;
        }
        machine::step(&mut *steps, machine::SUBTRACT, machine::ZERO, left, right);
    }
    vessel mut condition = condition_of(code[row + mir::FIRST]);
    if block == code[first + mir::YES] {
        condition = machine::opposite(condition);
    }
    vessel other = machine::jump(&mut *steps, machine::JUMP_IF, condition, 0);
    vessel value = code[block + mir::VALUE];
    if value != mir::NONE {
        vessel from = recursion::argument(code, function, block, value, frame.arguments);
        if from == recursion::IS_CONSTANT {
            frames::load(code, frame, slots, &mut *steps, machine::RESULT, value);
        } else {
            machine::move(&mut *steps, machine::RESULT, from);
        }
    }
    machine::step(&mut *steps, machine::RETURN, 0, 0, 0);
    vessel next = machine::here(&*steps);
    machine::aim(&mut *steps, other, next);
}

rite function_code(texts: &Vec[str], code: &Vec[int], function: int, frame: &frames::Frame, slots: &mut Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], data: &mut Vec[int], literals: &mut Vec[int]) {
    vessel early_block = recursion::early(code, function, frame.arguments);
    if early_block != mir::NONE {
        return_early(code, function, early_block, frame, &*slots, &mut *steps);
    }
    // The first block does not have to compare again.
    vessel is_settled = early_block != mir::NONE && !recursion::repeats_first(code, function);
    start(code, frame, &*slots, function, &mut *steps, &mut *ids, &mut *others);
    vessel mut kept = Vec::new();
    lifetimes::find_kept(code, function, &*slots, &mut kept);
    // What the program seldom needs comes last, so that the rest is close together. In the
    // list it is where it is needed, and values are in use no longer than that.
    vessel mut order = Vec::new();
    vessel mut seldom = Vec::new();
    vessel mut blocks = Vec::new();
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        if code[block + mir::END] == mir::NEVER {
            seldom.push(block);
        } else {
            order.push(block);
        }
        blocks.push(0);
        block = code[block + mir::NEXT];
    }
    for i in 0..seldom.len() {
        order.push(seldom[i]);
    }
    vessel mut jumps = Vec::new();
    for i in 0..order.len() {
        block = order[i];
        blocks[code[block + mir::BLOCK_NUMBER]] = machine::here(&*steps);
        vessel mut row = code[block + mir::INSTRUCTIONS];
        vessel mut condition = lifetimes::GONE;
        vessel mut is_known = false;
        // How many of the next rows set fields that a new record already has.
        vessel mut filled = 0;
        while row != mir::NONE {
            if lifetimes::is_condition(code, frame.locals, &*slots, block, row) {
                is_known = is_settled && block == code[function + mir::FIRST_BLOCK];
                if !is_known {
                    condition = compare(code, frame, &*slots, &mut *steps, row);
                }
                break;
            }
            if filled > 0 {
                end_uses(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row);
                filled = filled - 1;
            } else {
                instruction(texts, code, frame, &mut *slots, row, &mut *steps, &mut *ids, &mut *others, &mut *data, &mut *literals);
                filled = objects::field_count(code, row);
            }
            row = code[row + mir::NEXT];
        }
        if is_known {
            vessel other = if early_block == code[block + mir::YES] {
                code[block + mir::NO]
            } else {
                code[block + mir::YES]
            };
            jump_to(code, &mut *steps, &mut jumps, machine::JUMP, 0, other);
        } else {
            end(code, frame, &*slots, block, condition, kept[code[block + mir::BLOCK_NUMBER]] == 1, &mut *steps, &mut *ids, &mut *others, &mut jumps);
        }
    }
    for i in 0..jumps.len() / 2 {
        machine::aim(&mut *steps, jumps[i * 2], blocks[jumps[i * 2 + 1]]);
    }
}

// Whether a program that uses these names can leave an object or an owner at its end. All
// names count as ones that can, except for `main` and the rites of the runtime in `HARMLESS`.
rite can_leak(others: &Vec[str]) -> bool {
    vessel mut harmless = Map::new();
    harmless.insert("main", true);
    for name in HARMLESS.split(" ") {
        harmless.insert("necrosis_rt_" ++ name, true);
    }
    for i in 0..others.len() {
        match harmless.get(others[i]) {
            Some(_) => {},
            None => {
                return true;
            },
        }
    }
    return false;
}

// Whether the program has a part in C: it calls a rite in C, or has one that C can call.
rite has_c(code: &Vec[int]) -> bool {
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if code[function + mir::IS_C] == 1 {
            return true;
        }
        function = code[function + mir::NEXT];
    }
    return false;
}

// Give the runtime the addresses of the variables with C's output and input streams. The runtime
// cannot name them, and a program without a part in C must not need them.
rite share_streams(processor: int, steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str]) {
    vessel streams = if processor == machine::X64_LINUX {
        "stdout stdin".split(" ")
    } else {
        "__stdoutp __stdinp".split(" ")
    };
    for i in 0..streams.len() {
        vessel stream = outside(&mut *ids, &mut *others, streams[i]);
        machine::step(&mut *steps, machine::VARIABLE, i, stream, 0);
    }
    objects::call(&mut *steps, &mut *ids, &mut *others, "share_streams");
}

// What C calls for a rite of the program. C code can run before `main`, so this shares the
// streams, and then calls the rite with the same arguments. Once they are shared, it only goes
// on to the rite, with the arguments and the stack as they are.
rite code_for_c(code: &Vec[int], function: int, processor: int, steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str]) {
    vessel count = code[function + mir::PARAMETERS];
    vessel in_registers = if count < machine::arguments(processor) {
        count
    } else {
        machine::arguments(processor)
    };
    // The arguments that the rite expects on the stack have to be the lowest ones there.
    vessel passed = count - in_registers;
    machine::step(&mut *steps, machine::STATE, machine::EXTRA, 0, 0);
    machine::step(&mut *steps, machine::LOAD, machine::EXTRA, machine::EXTRA, machine::STREAM);
    vessel jump = machine::here(&*steps);
    machine::step(&mut *steps, machine::JUMP_IF_ZERO, jump + 2, machine::EXTRA, 0);
    machine::step(&mut *steps, machine::JUMP_RITE, code[function + mir::SYMBOL], 0, 0);
    machine::step(&mut *steps, machine::START, count * 8, 0, 0);
    for i in 0..in_registers {
        machine::step(&mut *steps, machine::STORE, i, machine::SP, (passed + i) * 8);
    }
    share_streams(processor, &mut *steps, &mut *ids, &mut *others);
    for i in 0..passed {
        machine::step(&mut *steps, machine::LOAD_PASSED, machine::EXTRA, i, 0);
        machine::step(&mut *steps, machine::STORE, machine::EXTRA, machine::SP, i * 8);
    }
    for i in 0..in_registers {
        machine::step(&mut *steps, machine::LOAD, i, machine::SP, (passed + i) * 8);
    }
    machine::step(&mut *steps, machine::CALL_RITE, code[function + mir::SYMBOL], 0, 0);
    machine::step(&mut *steps, machine::LEAVE, count * 8, 0, 0);
}

rite reads_input(others: &Vec[str]) -> bool {
    for i in 0..others.len() {
        if others[i] == "necrosis_rt_read_line" || others[i] == "necrosis_rt_read_all" {
            return true;
        }
    }
    return false;
}

// What the system starts. The program ends with the lowest byte of the entry's number,
// or with what the runtime makes of its `Result`. `others` has all names that the rites use.
rite main_code(code: &Vec[int], entry: int, processor: int, steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str]) {
    vessel result = code[entry + mir::RESULT];
    vessel is_checked = result == tissues::RESULT || can_leak(&*others);
    machine::step(&mut *steps, machine::START, 16, 0, 0);
    objects::call(&mut *steps, &mut *ids, &mut *others, "set_args");
    if has_c(code) {
        share_streams(processor, &mut *steps, &mut *ids, &mut *others);
    }
    machine::step(&mut *steps, machine::CALL_RITE, code[entry + mir::SYMBOL], 0, 0);
    if result == tissues::NOTHING {
        machine::step(&mut *steps, machine::CONSTANT, machine::RESULT, 0, 0);
    }
    machine::step(&mut *steps, machine::STORE, machine::RESULT, machine::SP, 0);
    if is_checked {
        objects::call(&mut *steps, &mut *ids, &mut *others, "check_owners");
    }
    if result == tissues::RESULT {
        machine::step(&mut *steps, machine::LOAD, 0, machine::SP, 0);
        objects::call(&mut *steps, &mut *ids, &mut *others, "result_status");
        machine::step(&mut *steps, machine::STORE, machine::RESULT, machine::SP, 8);
        machine::step(&mut *steps, machine::LOAD, 0, machine::SP, 0);
        objects::call(&mut *steps, &mut *ids, &mut *others, "release");
        machine::step(&mut *steps, machine::LOAD, machine::RESULT, machine::SP, 8);
        machine::step(&mut *steps, machine::STORE, machine::RESULT, machine::SP, 0);
    }
    if is_checked {
        objects::call(&mut *steps, &mut *ids, &mut *others, "check_live");
    }
    if reads_input(&*others) {
        // This gives back what the program has not used of its input.
        machine::step(&mut *steps, machine::LOAD_BYTE, 0, machine::SP, 0);
        objects::call(&mut *steps, &mut *ids, &mut *others, "exit");
    } else {
        objects::call(&mut *steps, &mut *ids, &mut *others, "flush");
    }
    machine::step(&mut *steps, machine::LOAD_BYTE, machine::RESULT, machine::SP, 0);
    machine::step(&mut *steps, machine::LEAVE, 16, 0, 0);
}

/* ------------------------------------------------------------------- program */

expose rite entry_of(names: &Vec[str], rows: &Vec[int], code: &Vec[int]) -> Result[int, str] {
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if names[code[function + mir::NAME]] == "main" {
            vessel result = code[function + mir::RESULT];
            if code[function + mir::PARAMETERS] == 0 && (result == tissues::NOTHING || result == tissues::INT || result == tissues::RESULT) {
                return Ok(function);
            }
            refuse(rows, code[function + mir::PLACE], "this signature of `main`")?;
        }
        function = code[function + mir::NEXT];
    }
    return Err("there is no rite `main` to start with");
}

// Name what the linker has to fill. On x64 the calls of rites are filled here. On macOS they
// are left too, so that the linker can move a rite or drop it.
rite resolve(processor: int, words: &mut Vec[int], fixes: &Vec[int], starts: &Vec[int], literals: &Vec[int], exposed: &Vec[int], others: &Vec[str], labels: &mut Vec[str], symbols: &mut Vec[int], left: &mut Vec[int]) {
    for i in 0..literals.len() {
        labels.push(fmt::format("necrosis_text_{}", i));
        machine::symbol(&mut *symbols, machine::CONSTANT_TEXT, literals[i]);
    }
    // The label of each rite, or -1 for one without code.
    vessel mut rites = Vec::new();
    for i in 0..starts.len() {
        rites.push(-1);
        if starts[i] != -1 {
            rites[i] = labels.len();
            labels.push(fmt::format("necrosis_rite_{}", i));
            machine::symbol(&mut *symbols, machine::CODE, starts[i]);
        }
    }
    // The names that others know are first in `others`.
    vessel first = labels.len();
    for i in 0..others.len() {
        labels.push(others[i]);
        if i < exposed.len() {
            machine::symbol(&mut *symbols, machine::EXPOSED, exposed[i]);
        } else {
            machine::symbol(&mut *symbols, machine::MISSING, 0);
        }
    }
    vessel state = labels.len();
    for i in 0..fixes.len() / machine::FIX {
        vessel at = fixes[i * machine::FIX];
        vessel kind = fixes[i * machine::FIX + 1];
        vessel target = fixes[i * machine::FIX + 2];
        if kind == machine::TO_RITE && processor == machine::X64_LINUX {
            x64::aim(&mut *words, at, starts[target]);
        } else if kind == machine::TO_RITE {
            machine::fix(&mut *left, at, kind, rites[target]);
        } else if kind == machine::TO_OTHER || kind == machine::TO_ENTRY || kind == machine::TO_ENTRY_PLACE {
            machine::fix(&mut *left, at, kind, first + target);
        } else if kind == machine::TO_STATE || kind == machine::TO_STATE_PLACE {
            if labels.len() == state {
                labels.push("necrosis_state");
                machine::symbol(&mut *symbols, machine::ZEROED, machine::STATE_SIZE);
            }
            machine::fix(&mut *left, at, kind, state);
        } else {
            machine::fix(&mut *left, at, kind, target);
        }
    }
}

rite encode(processor: int, steps: &Vec[int], words: &mut Vec[int], fixes: &mut Vec[int]) {
    if processor == machine::X64_LINUX {
        x64::encode(steps, &mut *words, &mut *fixes);
    } else {
        arm64::encode(steps, &mut *words, &mut *fixes);
    }
}

// The names that this object has for others, which are in the order of their rites.
rite add_exposed(names: &Vec[str], code: &Vec[int], ids: &mut Map[str, int], others: &mut Vec[str]) {
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if code[function + mir::IS_C] == 1 && !is_external(code, function) {
            outside(&mut *ids, &mut *others, names[code[function + mir::NAME]]);
        }
        function = code[function + mir::NEXT];
    }
}

/// Put the bytes of an object file for this processor and its system in `object`, or say
/// why there are none. A program needs the object of the runtime too, which has no `main`.
expose rite write(texts: &Vec[str], names: &Vec[str], rows: &Vec[int], code: &Vec[int], processor: int, purpose: int, object: &mut Vec[int]) -> Result[void, str] {
    check_names(names, rows, code, purpose == machine::RUNTIME)?;
    vessel mut words = Vec::new();
    vessel mut fixes = Vec::new();
    vessel mut data = Vec::new();
    vessel mut literals = Vec::new();
    vessel mut starts = Vec::new();
    vessel mut ids = Map::new();
    vessel mut others = Vec::new();
    vessel mut exposed = Vec::new();
    vessel mut entry = mir::NONE;
    if purpose != machine::RUNTIME {
        entry = entry_of(names, rows, code)?;
        // Its place is known after the other rites.
        outside(&mut ids, &mut others, "main");
        exposed.push(0);
    }
    add_exposed(names, code, &mut ids, &mut others);
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        while starts.len() <= code[function + mir::SYMBOL] {
            starts.push(-1);
        }
        vessel is_exposed = code[function + mir::IS_C] == 1 && !is_external(code, function);
        if is_exposed {
            exposed.push(words.len());
        }
        if is_exposed && purpose != machine::RUNTIME {
            vessel mut steps = Vec::new();
            code_for_c(code, function, processor, &mut steps, &mut ids, &mut others);
            encode(processor, &steps, &mut words, &mut fixes);
        }
        starts[code[function + mir::SYMBOL]] = words.len();
        vessel mut own_steps = Vec::new();
        if is_external(code, function) {
            // The registers and the stack already have what C expects.
            vessel target = outside(&mut ids, &mut others, names[code[function + mir::NAME]]);
            machine::step(&mut own_steps, machine::JUMP_OTHER, target, 0, 0);
        } else {
            vessel mut slots = Vec::new();
            vessel frame = frames::layout(code, function, purpose == machine::CHECKED, processor, &mut slots);
            if frame.size > LARGEST_FRAME {
                refuse(rows, code[function + mir::PLACE], "a rite with this many values")?;
            }
            function_code(texts, code, function, &frame, &mut slots, &mut own_steps, &mut ids, &mut others, &mut data, &mut literals);
        }
        vessel mut short = tidy::shorten(&own_steps, purpose == machine::RUNTIME);
        // A rite can end with a call that does not come back. What follows it there may be
        // any other rite, so this makes sure that nothing runs on.
        if processor == machine::ARM64_MACOS && tidy::goes_on(short[short.len() - machine::STEP]) {
            machine::step(&mut short, machine::STOP, 0, 0, 0);
        }
        encode(processor, &short, &mut words, &mut fixes);
        function = code[function + mir::NEXT];
    }
    if purpose != machine::RUNTIME {
        exposed[0] = words.len();
        vessel mut steps = Vec::new();
        main_code(code, entry, processor, &mut steps, &mut ids, &mut others);
        encode(processor, &steps, &mut words, &mut fixes);
    }
    vessel mut labels = Vec::new();
    vessel mut symbols = Vec::new();
    vessel mut left = Vec::new();
    resolve(processor, &mut words, &fixes, &starts, &literals, &exposed, &others, &mut labels, &mut symbols, &mut left);
    if processor == machine::X64_LINUX {
        elf::write(&words, &data, &labels, &symbols, &left, &mut *object);
    } else {
        macho::write(&words, &data, &labels, &symbols, &left, &mut *object);
    }
    return Ok(());
}
