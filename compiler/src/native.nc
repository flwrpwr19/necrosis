// MIR to ARM64 machine code, without a C compiler.
//
// `frames` has a register or a place on the stack for every value. The first registers
// have arguments, and values within one instruction of MIR. `lifetimes` knows which slots
// have a reference of their own, and when they give it up. Arguments are lent, and
// results are given.

graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;
graft arena;
graft arm64;
graft frames;
graft lexer;
graft lifetimes;
graft literal;
graft macho;
graft mir;
graft names;
graft supply;
graft symbols;
graft tissues;

// The kinds of places in the code that need an address: a call of a rite, a call of
// what another object has, and the page of a text and its place there.
fossil TO_RITE: int = 1;
fossil TO_OTHER: int = 2;
fossil TO_PAGE: int = 3;
fossil TO_OFFSET: int = 4;

/// The largest stack frame, whose places fit two amounts of twelve bits.
fossil LARGEST_FRAME: int = 16777216;
fossil STACK_PAGE: int = 4096;
fossil REGISTER_ARGUMENTS: int = 8;
/// The largest amount that a comparison or an addition has in itself.
fossil LARGEST_AMOUNT: int = 4095;
/// How many bytes an object has before its value.
fossil TEXT_HEADER: int = 16;

/* ---------------------------------------------------------------- what fits */

rite refuse(rows: &Vec[int], span: int, what: str) -> Result[void, str] {
    return Err(fmt::format("{}: native code does not support {}", symbols::position(rows, span), what));
}

// C cannot have a rite of this name, because the program or its runtime needs that name.
rite is_reserved(name: str) -> bool {
    vessel known = "main atexit calloc exit fclose ferror fopen fmod fprintf fputc fputs fread free fwrite getchar getenv malloc memchr memcmp memcpy memmove memset printf putc putchar puts realloc snprintf stderr stdin stdout strerror strlen".split(" ");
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

// Every rite that C knows needs a name of its own there.
rite check_names(names: &Vec[str], rows: &Vec[int], code: &Vec[int]) -> Result[void, str] {
    vessel mut found = Map::new();
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if code[function + mir::IS_C] == 1 {
            vessel name = names[code[function + mir::NAME]];
            vessel is_known = match found.get(name) {
                Some(_) => true,
                None => false,
            };
            if is_known || is_reserved(name) && !is_external(code, function) {
                return refuse(rows, code[function + mir::PLACE], fmt::format("`{}` as the name of this rite in C", name));
            }
            found.insert(name, function);
        }
        function = code[function + mir::NEXT];
    }
    return Ok(());
}

/* ---------------------------------------------------------------- operations */

rite call_rite(words: &mut Vec[int], fixes: &mut Vec[int], target: int) {
    macho::fix(&mut *fixes, words.len(), TO_RITE, target);
    words.push(arm64::CALL);
}

// The place of a name in `others`.
rite outside(ids: &mut Map[str, int], others: &mut Vec[str], name: str) -> int {
    return names::intern(&mut *ids, &mut *others, name);
}

// Call a function of the runtime.
rite call(words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], name: str) {
    vessel target = outside(&mut *ids, &mut *others, "_necrosis_rt_" ++ name);
    macho::fix(&mut *fixes, words.len(), TO_OTHER, target);
    words.push(arm64::CALL);
}

rite condition_of(operator: int) -> int {
    return match operator {
        6 => arm64::IS_EQ,
        7 => arm64::IS_NE,
        8 => arm64::IS_LT,
        9 => arm64::IS_LE,
        10 => arm64::IS_GT,
        _ => arm64::IS_GE,
    };
}

// Add or subtract with flags. A small constant is a part of the instruction, and the
// second register is only for others.
rite combine(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], words: &mut Vec[int], is_added: bool, target: int, first: int, value: int) {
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
            arm64::ADDS_AMOUNT
        } else {
            arm64::SUBS_AMOUNT
        };
        arm64::based(&mut *words, instruction, target, first, amount);
        return;
    }
    vessel second = frames::find(code, frame, slots, &mut *words, 1, value);
    vessel instruction = if is_added {
        arm64::ADDS
    } else {
        arm64::SUBS
    };
    arm64::registers(&mut *words, instruction, target, first, second);
}

// Let the runtime find again what does not work, which ends the program.
rite fail(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], name: str, first: int, value: int) {
    arm64::move(&mut *words, 0, first);
    frames::load(code, frame, slots, &mut *words, 1, value);
    call(&mut *words, &mut *fixes, &mut *ids, &mut *others, name);
}

// Do arithmetic on integers in one register, which may have an operand too.
rite arithmetic(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], operator: int, left: int, right: int, target: int) {
    vessel first = frames::find(code, frame, slots, &mut *words, 0, left);
    if operator == mir::DIV || operator == mir::REM {
        divide(code, frame, slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, operator, first, right, target);
        return;
    }
    // The operands are still needed when the answer does not fit.
    vessel mut answer = target;
    if frame.checked && (target == first || frames::is_slot(code, right) && target == frames::target(code, frame, slots, 1, right)) {
        answer = 2;
    }
    vessel mut condition = arm64::NO_OVERFLOW;
    if operator == mir::MUL {
        vessel second = frames::find(code, frame, slots, &mut *words, 1, right);
        arm64::registers(&mut *words, arm64::MUL, answer, first, second);
        if frame.checked {
            arm64::registers(&mut *words, arm64::MUL_HIGH, 3, first, second);
            arm64::registers(&mut *words, arm64::SUBS_SIGN, arm64::ZERO, 3, answer);
            condition = arm64::IS_EQ;
        }
    } else {
        combine(code, frame, slots, &mut *words, operator == mir::ADD, answer, first, right);
    }
    if frame.checked {
        vessel skip = words.len();
        words.push(arm64::JUMP_IF + condition);
        fail(code, frame, slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, mir::operator_name(operator), first, right);
        vessel after = words.len();
        arm64::aim_near(&mut *words, skip, after);
    }
    arm64::move(&mut *words, target, answer);
}

// The machine gives zero for a division by zero. The least number divided by minus one
// is itself, with a rest of zero, which is right only without checks or for the rest.
rite divide(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], operator: int, first: int, right: int, target: int) {
    vessel second = frames::find(code, frame, slots, &mut *words, 1, right);
    vessel is_constant = !frames::is_slot(code, right);
    vessel may_be_zero = !is_constant || code[right + mir::NUMBER] == 0;
    vessel may_not_fit = operator == mir::DIV && frame.checked && (!is_constant || code[right + mir::NUMBER] == -1);
    vessel at = words.len();
    if may_be_zero {
        words.push(arm64::JUMP_IF_ZERO + second);
    }
    vessel mut skip = words.len();
    if may_not_fit {
        arm64::based(&mut *words, arm64::ADDS_AMOUNT, arm64::ZERO, second, 1);
        words.push(arm64::COMPARE_ONE_IF_EQ + first * 32);
        skip = words.len();
        words.push(arm64::JUMP_IF + arm64::NO_OVERFLOW);
    } else if may_be_zero {
        words.push(arm64::JUMP);
    }
    if may_be_zero || may_not_fit {
        vessel failure = words.len();
        vessel mut name = mir::operator_name(operator);
        if operator == mir::DIV && !frame.checked {
            name = "div_wrapping";
        }
        fail(code, frame, slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, name, first, right);
        vessel after = words.len();
        if may_be_zero {
            arm64::aim_near(&mut *words, at, failure);
        }
        if may_not_fit {
            arm64::aim_near(&mut *words, skip, after);
        } else {
            arm64::aim(&mut *words, skip, after);
        }
    }
    if operator == mir::DIV {
        arm64::registers(&mut *words, arm64::DIVIDE, target, first, second);
    } else {
        arm64::registers(&mut *words, arm64::DIVIDE, 2, first, second);
        arm64::take_product(&mut *words, target, first, 2, second);
    }
}

// Compare two values, and give the condition for the flags. The runtime compares texts
// and numbers with a fraction, and `make_supplied` has the answer for those.
rite compare(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], words: &mut Vec[int], row: int) -> int {
    vessel first = frames::find(code, frame, slots, &mut *words, 0, code[row + mir::VALUES]);
    combine(code, frame, slots, &mut *words, false, arm64::ZERO, first, code[row + mir::VALUES + 1]);
    return condition_of(code[row + mir::FIRST]);
}

// Do an operation on two texts or two numbers with a fraction in the first registers.
rite make_supplied(words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], operator: int, tissue_kind: int) {
    if tissue_kind == tissues::FLOAT {
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "float_" ++ mir::operator_name(operator));
    } else if operator == mir::EQ || operator == mir::NE {
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "str_equal");
        if operator == mir::NE {
            arm64::based(&mut *words, arm64::SUBS_AMOUNT, arm64::ZERO, 0, 0);
            arm64::set_if(&mut *words, 0, arm64::IS_EQ);
        }
    } else {
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "str_compare");
        arm64::based(&mut *words, arm64::SUBS_AMOUNT, arm64::ZERO, 0, 0);
        arm64::set_if(&mut *words, 0, condition_of(operator));
    }
}

// Make the result of an operation on two values in the register that this gives.
rite binary(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int) -> int {
    vessel operator = code[row + mir::FIRST];
    vessel left = code[row + mir::VALUES];
    vessel right = code[row + mir::VALUES + 1];
    if lifetimes::is_supplied(lifetimes::tissue_of(code, left)) {
        frames::load(code, frame, slots, &mut *words, 0, left);
        frames::load(code, frame, slots, &mut *words, 1, right);
        make_supplied(&mut *words, &mut *fixes, &mut *ids, &mut *others, operator, lifetimes::tissue_of(code, left));
        return 0;
    }
    vessel target = frames::target(code, frame, slots, 0, code[row + mir::OUT]);
    if operator >= mir::EQ {
        vessel condition = compare(code, frame, slots, &mut *words, row);
        arm64::set_if(&mut *words, target, condition);
    } else {
        arithmetic(code, frame, slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, operator, left, right, target);
    }
    return target;
}

rite unary(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int) -> int {
    vessel value = code[row + mir::SECOND];
    if lifetimes::tissue_of(code, value) == tissues::FLOAT {
        frames::load(code, frame, slots, &mut *words, 0, value);
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "float_neg");
        return 0;
    }
    vessel target = frames::target(code, frame, slots, 0, code[row + mir::OUT]);
    vessel operand = frames::find(code, frame, slots, &mut *words, 1, value);
    if code[row + mir::FIRST] == mir::NOT {
        arm64::based(&mut *words, arm64::SUBS_AMOUNT, arm64::ZERO, operand, 0);
        arm64::set_if(&mut *words, target, arm64::IS_EQ);
        return target;
    }
    arm64::registers(&mut *words, arm64::SUBS, 2, arm64::ZERO, operand);
    if frame.checked {
        vessel skip = words.len();
        words.push(arm64::JUMP_IF + arm64::NO_OVERFLOW);
        fail(code, frame, slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, "sub", arm64::ZERO, value);
        vessel after = words.len();
        arm64::aim_near(&mut *words, skip, after);
    }
    arm64::move(&mut *words, target, 2);
    return target;
}

/* ---------------------------------------------------------------- references */

// Give up what is in the first register, which was in a slot of this tissue.
rite give_up(words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], tissue_kind: int) {
    if tissues::is_owner(tissue_kind) {
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "drop_owned");
    } else {
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "release");
    }
}

// Make sure that there is a reference to give with this value. The last use of a
// temporary gives the one that it has.
rite acquire(code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int, value: int) {
    if !tissues::is_counted(lifetimes::tissue_of(code, value)) || frames::holds(code, frame, &*slots, value) == lifetimes::NOTHING {
        return;
    }
    vessel mut uses = 0;
    for i in 0..lifetimes::operand_count(code, row) {
        vessel used = lifetimes::operand(code, row, i);
        if used != mir::NONE && code[used + mir::NUMBER] == code[value + mir::NUMBER] {
            uses = uses + 1;
        }
    }
    if uses == 1 && frames::ends(code, frame, &mut *slots, row, value) {
        return;
    }
    frames::load(code, frame, &*slots, &mut *words, 0, value);
    call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "retain");
}

// Find a value to give or lend it. An owner leaves its slot, as it has only one.
rite pass(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], words: &mut Vec[int], register: int, value: int) -> int {
    vessel from = frames::find(code, frame, slots, &mut *words, register, value);
    if tissues::is_owner(lifetimes::tissue_of(code, value)) {
        frames::store(code, frame, slots, &mut *words, arm64::ZERO, value);
    }
    return from;
}

// Put a register in a slot, which gives up what it had.
rite put(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], from: int, slot: int) {
    vessel holds = frames::holds(code, frame, slots, slot);
    if holds != lifetimes::COUNTED && holds != lifetimes::OWNED {
        frames::store(code, frame, slots, &mut *words, from, slot);
        return;
    }
    frames::load(code, frame, slots, &mut *words, 1, slot);
    frames::store(code, frame, slots, &mut *words, from, slot);
    arm64::move(&mut *words, 0, 1);
    give_up(&mut *words, &mut *fixes, &mut *ids, &mut *others, code[slot + mir::TISSUE]);
}

// Load the address of the slot with an owner, which may be behind a reference.
rite owner_address(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], words: &mut Vec[int], register: int, owner: int) {
    if owner < 0 {
        frames::load(code, frame, slots, &mut *words, register, -owner);
    } else {
        frames::address(&mut *words, register, arm64::SP, frames::place_of(code, frame, slots, owner));
    }
}

rite owned_tissue(code: &Vec[int], owner: int) -> int {
    if owner < 0 {
        return tissues::owned_value(tissues::referent(code[mir::TISSUE - owner]));
    }
    return tissues::owned_value(code[owner + mir::TISSUE]);
}

/* ------------------------------------------------------------------- runtime */

// Do an operation with the runtime. An owned one has its value in the spare place, and
// the rest of its arguments in the instruction.
rite supplied(code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int, form: str, receiver: int, is_owned: bool) {
    vessel parts = form.split(" ");
    vessel mut values = row + mir::VALUES;
    if is_owned {
        values = values - 1;
    }
    for i in 1..parts.len() {
        if lexer::byte(&parts[i], 0) == 64 {
            acquire(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, code[values + lexer::byte(&parts[i], 1) - 48]);
        }
    }
    if is_owned {
        owner_address(code, frame, &*slots, &mut *words, 0, code[row + mir::FIRST]);
        arm64::based(&mut *words, arm64::LOAD, 0, 0, 0);
        if parts.len() == 1 || parts[1] != "^" {
            call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "owner_payload");
        }
        frames::access(&mut *words, arm64::STORE, 0, arm64::SP, frame.spare);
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
            arm64::constant(&mut *words, i - 1, supply::tag(tissue_kind));
        } else if is_owned && (first == 94 || first == 48) {
            frames::access(&mut *words, arm64::LOAD, i - 1, arm64::SP, frame.spare);
        } else {
            vessel mut index = first - 48;
            if first == 64 {
                index = lexer::byte(&part, 1) - 48;
            }
            frames::load(code, frame, &*slots, &mut *words, i - 1, code[values + index]);
        }
    }
    call(&mut *words, &mut *fixes, &mut *ids, &mut *others, parts[0]);
}

// A part of a value that is still in use needs a reference of its own.
rite share(frame: &frames::Frame, words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], tissue_kind: int) {
    if tissues::is_counted(tissue_kind) {
        frames::access(&mut *words, arm64::STORE, 0, arm64::SP, frame.spare);
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "retain");
        frames::access(&mut *words, arm64::LOAD, 0, arm64::SP, frame.spare);
    }
}

rite intrinsic(code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int) {
    vessel number = code[row + mir::FIRST];
    vessel out = code[row + mir::OUT];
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
    supplied(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, form, receiver, false);
    // What an argument keeps alive needs no reference.
    if out != mir::NONE && supply::is_lent(number) && frames::holds(code, frame, &*slots, out) != lifetimes::LENT {
        share(frame, &mut *words, &mut *fixes, &mut *ids, &mut *others, code[out + mir::TISSUE]);
    }
}

rite owned(code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int) {
    vessel receiver = owned_tissue(code, code[row + mir::FIRST]);
    vessel out = code[row + mir::OUT];
    vessel mut number = code[row + mir::SECOND];
    vessel is_vector = code[row + mir::OPERATION] == mir::OWNED_VECTOR;
    if is_vector && number == mir::VEC_OP_PUSH {
        supplied(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, "owned_vector_push ^ @1", receiver, true);
        return;
    }
    if is_vector {
        number = supply::owned_operation(number);
    }
    supplied(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, supply::form(number, receiver), receiver, true);
    if out != mir::NONE && supply::is_lent(number) {
        share(frame, &mut *words, &mut *fixes, &mut *ids, &mut *others, code[out + mir::TISSUE]);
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

rite instruction(texts: &Vec[str], code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], row: int, words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], data: &mut Vec[int], literals: &mut Vec[int]) {
    vessel operation = code[row + mir::OPERATION];
    vessel first = code[row + mir::FIRST];
    vessel second = code[row + mir::SECOND];
    vessel out = code[row + mir::OUT];
    vessel mut made = 0;
    if operation == mir::STRING {
        made = frames::target(code, frame, &*slots, 0, out);
        macho::fix(&mut *fixes, words.len(), TO_PAGE, literals.len());
        words.push(arm64::PAGE + made);
        macho::fix(&mut *fixes, words.len(), TO_OFFSET, literals.len());
        arm64::based(&mut *words, arm64::ADD_AMOUNT, made, made, 0);
        arm64::based(&mut *words, arm64::ADD_AMOUNT, made, made, TEXT_HEADER);
        add_text(texts, code, row, &mut *data, &mut *literals);
    } else if operation == mir::LOAD {
        if frames::is_same(code, frame, &*slots, out, first) {
            return;
        }
        acquire(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, first);
        made = frames::find(code, frame, &*slots, &mut *words, frames::target(code, frame, &*slots, 0, out), first);
    } else if operation == mir::STORE {
        if frames::is_same(code, frame, &*slots, first, second) {
            return;
        }
        acquire(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, second);
        vessel from = pass(code, frame, &*slots, &mut *words, frames::target(code, frame, &*slots, 0, first), second);
        put(code, frame, &*slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, from, first);
    } else if operation == mir::BORROW_LOCAL {
        made = frames::target(code, frame, &*slots, 0, out);
        frames::address(&mut *words, made, arm64::SP, frames::place_of(code, frame, &*slots, first));
    } else if operation == mir::LOAD_REF {
        vessel from = frames::find(code, frame, &*slots, &mut *words, 0, first);
        if !tissues::is_counted(code[out + mir::TISSUE]) {
            made = frames::target(code, frame, &*slots, 0, out);
        }
        arm64::based(&mut *words, arm64::LOAD, made, from, 0);
        share(frame, &mut *words, &mut *fixes, &mut *ids, &mut *others, code[out + mir::TISSUE]);
    } else if operation == mir::STORE_REF {
        vessel tissue_kind = tissues::referent(code[first + mir::TISSUE]);
        acquire(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, second);
        vessel to = frames::find(code, frame, &*slots, &mut *words, 2, first);
        vessel from = pass(code, frame, &*slots, &mut *words, 1, second);
        if tissues::is_owner(tissue_kind) || tissues::is_counted(tissue_kind) {
            arm64::based(&mut *words, arm64::LOAD, 0, to, 0);
            arm64::based(&mut *words, arm64::STORE, from, to, 0);
            give_up(&mut *words, &mut *fixes, &mut *ids, &mut *others, tissue_kind);
        } else {
            arm64::based(&mut *words, arm64::STORE, from, to, 0);
        }
    } else if operation == mir::TAKE_OWNED {
        pass(code, frame, &*slots, &mut *words, 0, first);
    } else if operation == mir::READ_OWNED {
        owner_address(code, frame, &*slots, &mut *words, 0, first);
        arm64::based(&mut *words, arm64::LOAD, 0, 0, 0);
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, supply::reader(owned_tissue(code, first)));
    } else if operation == mir::DROP_OWNED {
        owner_address(code, frame, &*slots, &mut *words, 1, first);
        arm64::based(&mut *words, arm64::LOAD, 0, 1, 0);
        arm64::based(&mut *words, arm64::STORE, arm64::ZERO, 1, 0);
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "drop_owned");
    } else if operation == mir::RELEASE {
        put(code, frame, &*slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, arm64::ZERO, first);
    } else if operation == mir::OWNED_VECTOR || operation == mir::OWNED_COLLECTION {
        owned(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row);
    } else if operation == mir::UNARY {
        made = unary(code, frame, &*slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row);
    } else if operation == mir::BINARY {
        made = binary(code, frame, &*slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row);
    } else if operation == mir::CALL {
        intrinsic(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row);
    } else {
        for i in 0..code[row + mir::COUNT] {
            vessel value = code[row + mir::VALUES + i];
            if i < REGISTER_ARGUMENTS {
                vessel from = pass(code, frame, &*slots, &mut *words, i, value);
                arm64::move(&mut *words, i, from);
            } else {
                vessel from = pass(code, frame, &*slots, &mut *words, REGISTER_ARGUMENTS, value);
                frames::access(&mut *words, arm64::STORE, from, arm64::SP, (i - REGISTER_ARGUMENTS) * 8);
            }
        }
        call_rite(&mut *words, &mut *fixes, first);
    }
    if out != mir::NONE {
        put(code, frame, &*slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, made, out);
        end_use(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, out);
    }
    for i in 0..lifetimes::operand_count(code, row) {
        end_use(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, lifetimes::operand(code, row, i));
    }
}

rite end_use(code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int, value: int) {
    if value != mir::NONE && frames::ends(code, frame, &mut *slots, row, value) {
        frames::load(code, frame, &*slots, &mut *words, 0, value);
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "release");
    }
}

rite jump(code: &Vec[int], words: &mut Vec[int], jumps: &mut Vec[int], block: int) {
    jumps.push(words.len());
    jumps.push(code[block + mir::BLOCK_NUMBER]);
    words.push(arm64::JUMP);
}

// Jump with a condition. In a large rite a short jump goes around a long one, which can
// reach every block.
rite jump_if(code: &Vec[int], frame: &frames::Frame, words: &mut Vec[int], jumps: &mut Vec[int], condition: int, block: int) {
    if frame.is_near {
        jumps.push(words.len());
        jumps.push(code[block + mir::BLOCK_NUMBER]);
        words.push(condition);
        return;
    }
    vessel at = words.len();
    words.push(arm64::opposite(condition));
    arm64::aim_near(&mut *words, at, at + 2);
    jump(code, &mut *words, &mut *jumps, block);
}

// Leave the rite with the first register as its result.
rite leave(frame: &frames::Frame, words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str]) {
    if frame.counted + frame.owned > 0 {
        frames::access(&mut *words, arm64::STORE, 0, arm64::SP, frame.spare);
        frames::address(&mut *words, 0, arm64::SP, frame.held);
        arm64::constant(&mut *words, 1, frame.counted);
        arm64::constant(&mut *words, 2, frame.owned);
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "clean_up");
        frames::access(&mut *words, arm64::LOAD, 0, arm64::SP, frame.spare);
    }
    for i in 0..(frame.saved + 1) / 2 {
        arm64::restore_pair(&mut *words, frames::KEPT + i * 2, i);
    }
    words.push(arm64::END_FRAME);
    words.push(arm64::RESTORE_FRAME);
    words.push(arm64::RETURN);
}

// Return a value with a reference for the caller.
rite give_back(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], value: int) {
    frames::load(code, frame, slots, &mut *words, 0, value);
    if !frames::is_slot(code, value) {
        return;
    }
    vessel holds = frames::holds(code, frame, slots, value);
    if holds == lifetimes::COUNTED || holds == lifetimes::OWNED {
        // The result takes the reference of its slot.
        frames::store(code, frame, slots, &mut *words, arm64::ZERO, value);
    } else if holds == lifetimes::LENT {
        share(frame, &mut *words, &mut *fixes, &mut *ids, &mut *others, lifetimes::tissue_of(code, value));
    }
}

// End a block. `condition` is for the flags of the last instruction, if that compares for
// a branch.
rite end(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], block: int, condition: int, words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], jumps: &mut Vec[int]) {
    vessel kind = code[block + mir::END];
    vessel value = code[block + mir::VALUE];
    vessel next = code[block + mir::NEXT];
    vessel yes = code[block + mir::YES];
    vessel no = code[block + mir::NO];
    if kind == mir::RETURN {
        if value != mir::NONE {
            give_back(code, frame, slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, value);
        }
        leave(frame, &mut *words, &mut *fixes, &mut *ids, &mut *others);
    } else if kind == mir::PANIC {
        frames::load(code, frame, slots, &mut *words, 0, value);
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "panic");
        words.push(arm64::STOP);
    } else if kind == mir::BRANCH {
        vessel mut if_no = arm64::JUMP_IF + arm64::opposite(condition);
        if condition == lifetimes::GONE {
            if_no = arm64::JUMP_IF_ZERO + frames::find(code, frame, slots, &mut *words, 0, value);
        }
        if no == next {
            jump_if(code, frame, &mut *words, &mut *jumps, arm64::opposite(if_no), yes);
            return;
        }
        jump_if(code, frame, &mut *words, &mut *jumps, if_no, no);
        if yes != next {
            jump(code, &mut *words, &mut *jumps, yes);
        }
    } else {
        if kind == mir::SWITCH {
            vessel from = frames::find(code, frame, slots, &mut *words, 0, value);
            vessel cases = code[block + mir::CASES];
            for i in 0..code[cases] {
                vessel key = code[cases + 1 + i * 2];
                if key >= 0 && key <= LARGEST_AMOUNT {
                    arm64::based(&mut *words, arm64::SUBS_AMOUNT, arm64::ZERO, from, key);
                } else {
                    arm64::constant(&mut *words, 1, key);
                    arm64::registers(&mut *words, arm64::SUBS, arm64::ZERO, from, 1);
                }
                jump_if(code, frame, &mut *words, &mut *jumps, arm64::JUMP_IF + arm64::IS_EQ, code[cases + 2 + i * 2]);
            }
        }
        if yes != next {
            jump(code, &mut *words, &mut *jumps, yes);
        }
    }
}

// Every page of the stack is touched in order, so that a program without any left stops
// at the page that guards its end. Slots with something to give up start without it.
rite start(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], function: int, words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str]) {
    words.push(arm64::SAVE_FRAME);
    words.push(arm64::START_FRAME);
    for _ in 0..frame.size / STACK_PAGE {
        arm64::based(&mut *words, arm64::SUB_AMOUNT + arm64::IN_PAGES, arm64::SP, arm64::SP, 1);
        arm64::based(&mut *words, arm64::STORE, arm64::ZERO, arm64::SP, 0);
    }
    if frame.size % STACK_PAGE != 0 {
        arm64::based(&mut *words, arm64::SUB_AMOUNT, arm64::SP, arm64::SP, frame.size % STACK_PAGE);
    }
    for i in 0..(frame.saved + 1) / 2 {
        arm64::save_pair(&mut *words, frames::KEPT + i * 2, i);
    }
    for i in 0..frame.counted + frame.owned {
        frames::access(&mut *words, arm64::STORE, arm64::ZERO, arm64::SP, frame.held + i * 8);
    }
    vessel mut slot = code[function + mir::FIRST_LOCAL];
    for i in 0..code[function + mir::PARAMETERS] {
        if i < REGISTER_ARGUMENTS {
            frames::store(code, frame, slots, &mut *words, i, slot);
        } else {
            // The frame of the caller starts after the two registers that are saved.
            frames::access(&mut *words, arm64::LOAD, REGISTER_ARGUMENTS, arm64::FRAME, 16 + (i - REGISTER_ARGUMENTS) * 8);
            frames::store(code, frame, slots, &mut *words, REGISTER_ARGUMENTS, slot);
        }
        slot = code[slot + mir::NEXT];
    }
    slot = code[function + mir::FIRST_LOCAL];
    for _ in 0..code[function + mir::PARAMETERS] {
        if frames::holds(code, frame, slots, slot) == lifetimes::COUNTED {
            frames::load(code, frame, slots, &mut *words, 0, slot);
            call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "retain");
        }
        slot = code[slot + mir::NEXT];
    }
}

rite function_code(texts: &Vec[str], code: &Vec[int], function: int, frame: &frames::Frame, slots: &mut Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], data: &mut Vec[int], literals: &mut Vec[int]) {
    start(code, frame, &*slots, function, &mut *words, &mut *fixes, &mut *ids, &mut *others);
    vessel mut blocks = Vec::new();
    vessel mut jumps = Vec::new();
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        blocks.push(words.len());
        vessel mut row = code[block + mir::INSTRUCTIONS];
        vessel mut condition = lifetimes::GONE;
        while row != mir::NONE {
            if lifetimes::is_condition(code, frame.locals, &*slots, block, row) {
                condition = compare(code, frame, &*slots, &mut *words, row);
                break;
            }
            instruction(texts, code, frame, &mut *slots, row, &mut *words, &mut *fixes, &mut *ids, &mut *others, &mut *data, &mut *literals);
            row = code[row + mir::NEXT];
        }
        end(code, frame, &*slots, block, condition, &mut *words, &mut *fixes, &mut *ids, &mut *others, &mut jumps);
        block = code[block + mir::NEXT];
    }
    for i in 0..jumps.len() / 2 {
        if words[jumps[i * 2]] == arm64::JUMP {
            arm64::aim(&mut *words, jumps[i * 2], blocks[jumps[i * 2 + 1]]);
        } else {
            arm64::aim_near(&mut *words, jumps[i * 2], blocks[jumps[i * 2 + 1]]);
        }
    }
}

// What the system starts. The program ends with the lowest byte of the entry's number,
// or with what the runtime makes of its `Result`.
rite main_code(code: &Vec[int], entry: int, words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str]) {
    vessel result = code[entry + mir::RESULT];
    words.push(arm64::SAVE_FRAME);
    words.push(arm64::START_FRAME);
    arm64::based(&mut *words, arm64::SUB_AMOUNT, arm64::SP, arm64::SP, 16);
    call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "set_args");
    call_rite(&mut *words, &mut *fixes, code[entry + mir::SYMBOL]);
    if result == tissues::NOTHING {
        arm64::constant(&mut *words, 0, 0);
    }
    arm64::based(&mut *words, arm64::STORE, 0, arm64::SP, 0);
    call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "check_owners");
    if result == tissues::RESULT {
        arm64::based(&mut *words, arm64::LOAD, 0, arm64::SP, 0);
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "result_status");
        arm64::based(&mut *words, arm64::STORE, 0, arm64::SP, 1);
        arm64::based(&mut *words, arm64::LOAD, 0, arm64::SP, 0);
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "release");
        arm64::based(&mut *words, arm64::LOAD, 0, arm64::SP, 1);
        arm64::based(&mut *words, arm64::STORE, 0, arm64::SP, 0);
    }
    call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "check_live");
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
            if code[function + mir::PARAMETERS] == 0 && (result == tissues::NOTHING || result == tissues::INT || result == tissues::RESULT) {
                return Ok(function);
            }
            refuse(rows, code[function + mir::PLACE], "this signature of `main`")?;
        }
        function = code[function + mir::NEXT];
    }
    return Err("there is no rite `main` to start with");
}

// Point the calls of rites at them, and name what is left for the linker.
rite resolve(words: &mut Vec[int], fixes: &Vec[int], starts: &Vec[int], literals: &Vec[int], exposed: &Vec[int], others: &Vec[str], labels: &mut Vec[str], symbols: &mut Vec[int], left: &mut Vec[int]) {
    for i in 0..literals.len() {
        labels.push(fmt::format("l_necrosis_text_{}", i));
        macho::symbol(&mut *symbols, macho::CONSTANT, literals[i]);
    }
    for i in 0..starts.len() {
        if starts[i] != -1 {
            labels.push(fmt::format("_necrosis_rite_{}", i));
            macho::symbol(&mut *symbols, macho::CODE, starts[i] * 4);
        }
    }
    // The names that others know are first in `others`.
    vessel first = labels.len();
    for i in 0..others.len() {
        labels.push(others[i]);
        if i < exposed.len() {
            macho::symbol(&mut *symbols, macho::EXPOSED, exposed[i] * 4);
        } else {
            macho::symbol(&mut *symbols, macho::MISSING, 0);
        }
    }
    for i in 0..fixes.len() / macho::FIX {
        vessel at = fixes[i * macho::FIX];
        vessel kind = fixes[i * macho::FIX + 1];
        vessel target = fixes[i * macho::FIX + 2];
        if kind == TO_RITE {
            arm64::aim(&mut *words, at, starts[target]);
        } else if kind == TO_OTHER {
            macho::fix(&mut *left, at, macho::BRANCH, first + target);
        } else if kind == TO_PAGE {
            macho::fix(&mut *left, at, macho::PAGE, target);
        } else {
            macho::fix(&mut *left, at, macho::PAGE_OFFSET, target);
        }
    }
}

// The names that this object has for others, which are in the order of their rites.
rite add_exposed(names: &Vec[str], code: &Vec[int], ids: &mut Map[str, int], others: &mut Vec[str]) {
    outside(&mut *ids, &mut *others, "_main");
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if code[function + mir::IS_C] == 1 && !is_external(code, function) {
            outside(&mut *ids, &mut *others, "_" ++ names[code[function + mir::NAME]]);
        }
        function = code[function + mir::NEXT];
    }
}

/// Put the bytes of an object file for macOS on ARM64 in `object`, or say why there are
/// none. It needs the runtime to make a program.
expose rite write(texts: &Vec[str], names: &Vec[str], rows: &Vec[int], code: &Vec[int], checked: bool, object: &mut Vec[int]) -> Result[void, str] {
    vessel entry = entry_of(names, rows, code)?;
    check_names(names, rows, code)?;
    vessel mut words = Vec::new();
    vessel mut fixes = Vec::new();
    vessel mut data = Vec::new();
    vessel mut literals = Vec::new();
    vessel mut starts = Vec::new();
    vessel mut ids = Map::new();
    vessel mut others = Vec::new();
    add_exposed(names, code, &mut ids, &mut others);
    // The program starts with the first word.
    vessel mut exposed = Vec::new();
    exposed.push(0);
    main_code(code, entry, &mut words, &mut fixes, &mut ids, &mut others);
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        while starts.len() <= code[function + mir::SYMBOL] {
            starts.push(-1);
        }
        starts[code[function + mir::SYMBOL]] = words.len();
        if is_external(code, function) {
            // The registers and the stack already have what C expects.
            macho::fix(&mut fixes, words.len(), TO_OTHER, outside(&mut ids, &mut others, "_" ++ names[code[function + mir::NAME]]));
            words.push(arm64::JUMP);
        } else {
            if code[function + mir::IS_C] == 1 {
                exposed.push(words.len());
            }
            vessel mut slots = Vec::new();
            vessel frame = frames::layout(code, function, checked, &mut slots);
            if frame.size >= LARGEST_FRAME {
                refuse(rows, code[function + mir::PLACE], "a rite with this many values")?;
            }
            function_code(texts, code, function, &frame, &mut slots, &mut words, &mut fixes, &mut ids, &mut others, &mut data, &mut literals);
        }
        function = code[function + mir::NEXT];
    }
    vessel mut labels = Vec::new();
    vessel mut symbols = Vec::new();
    vessel mut left = Vec::new();
    resolve(&mut words, &fixes, &starts, &literals, &exposed, &others, &mut labels, &mut symbols, &mut left);
    macho::write(&words, &data, &labels, &symbols, &left, &mut *object);
    return Ok(());
}
