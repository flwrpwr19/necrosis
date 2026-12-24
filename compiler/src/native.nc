// MIR to ARM64 machine code, without a C compiler.
//
// Every slot and temporary has a place on the stack, and a value is in a register only
// within one instruction of MIR. A slot has a reference of its own to what it holds, and
// `frames` knows when it gives that up. Arguments are lent, and results are given.

graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;
graft arena;
graft arm64;
graft frames;
graft lexer;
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
rite arithmetic(words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], operator: int, checked: bool) {
    if operator == mir::REM {
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "rem");
    } else if operator == mir::DIV {
        if checked {
            call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "div");
        } else {
            call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "div_wrapping");
        }
    } else if operator == mir::MUL {
        arm64::registers(&mut *words, arm64::MUL, 2, 0, 1);
        if checked {
            arm64::registers(&mut *words, arm64::MUL_HIGH, 3, 0, 1);
            arm64::registers(&mut *words, arm64::SUBS_SIGN, arm64::ZERO, 3, 2);
            arm64::skip_if(&mut *words, arm64::IS_EQ, 1);
            call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "mul");
        }
        arm64::move(&mut *words, 0, 2);
    } else {
        vessel mut instruction = arm64::ADDS;
        vessel mut check = "add";
        if operator == mir::SUB {
            instruction = arm64::SUBS;
            check = "sub";
        }
        arm64::registers(&mut *words, instruction, 2, 0, 1);
        if checked {
            arm64::skip_if(&mut *words, arm64::NO_OVERFLOW, 1);
            call(&mut *words, &mut *fixes, &mut *ids, &mut *others, check);
        }
        arm64::move(&mut *words, 0, 2);
    }
}

rite binary(words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], operator: int, tissue_kind: int, checked: bool) {
    if tissue_kind == tissues::FLOAT {
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "float_" ++ mir::operator_name(operator));
    } else if tissue_kind == tissues::STR {
        if operator == mir::EQ || operator == mir::NE {
            call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "str_equal");
            if operator == mir::EQ {
                return;
            }
            arm64::constant(&mut *words, 1, 1);
        } else {
            call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "str_compare");
            arm64::constant(&mut *words, 1, 0);
        }
        compare(&mut *words, operator);
    } else if operator >= mir::EQ {
        compare(&mut *words, operator);
    } else {
        arithmetic(&mut *words, &mut *fixes, &mut *ids, &mut *others, operator, checked);
    }
}

rite unary(words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], operator: int, tissue_kind: int, checked: bool) {
    if tissue_kind == tissues::FLOAT {
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "float_neg");
    } else if operator == mir::NOT {
        arm64::constant(&mut *words, 1, 0);
        compare(&mut *words, mir::EQ);
    } else {
        arm64::move(&mut *words, 1, 0);
        arm64::constant(&mut *words, 0, 0);
        arithmetic(&mut *words, &mut *fixes, &mut *ids, &mut *others, mir::SUB, checked);
    }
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
    if !tissues::is_counted(frames::tissue_of(code, value)) || frames::holds(code, frame, &*slots, value) == frames::NOTHING {
        return;
    }
    vessel mut uses = 0;
    for i in 0..frames::operand_count(code, row) {
        vessel used = frames::operand(code, row, i);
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

// Load a value to give or lend it. An owner leaves its slot, as it has only one.
rite pass(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], words: &mut Vec[int], register: int, value: int) {
    frames::load(code, frame, slots, &mut *words, register, value);
    if tissues::is_owner(frames::tissue_of(code, value)) {
        frames::store(code, frame, slots, &mut *words, arm64::ZERO, value);
    }
}

// Put the first register in a slot, which gives up what it had.
rite put(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], slot: int) {
    vessel holds = frames::holds(code, frame, slots, slot);
    if holds == frames::NOTHING || holds == frames::BRIEF {
        frames::store(code, frame, slots, &mut *words, 0, slot);
        return;
    }
    frames::load(code, frame, slots, &mut *words, 1, slot);
    frames::store(code, frame, slots, &mut *words, 0, slot);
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
                _ => frames::tissue_of(code, code[values + of - 48]),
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
        receiver = frames::tissue_of(code, code[row + mir::VALUES]);
    } else if out != mir::NONE {
        receiver = code[out + mir::TISSUE];
    }
    vessel mut form = supply::form(number, receiver);
    if tissues::is_owner(receiver) {
        receiver = tissues::owned_value(receiver);
        form = supply::new_owner(receiver);
    }
    supplied(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, form, receiver, false);
    if out != mir::NONE && supply::is_lent(number) {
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
    if operation == mir::STRING {
        macho::fix(&mut *fixes, words.len(), TO_PAGE, literals.len());
        words.push(arm64::PAGE);
        macho::fix(&mut *fixes, words.len(), TO_OFFSET, literals.len());
        arm64::based(&mut *words, arm64::ADD_AMOUNT, 0, 0, 0);
        arm64::based(&mut *words, arm64::ADD_AMOUNT, 0, 0, TEXT_HEADER);
        add_text(texts, code, row, &mut *data, &mut *literals);
    } else if operation == mir::LOAD {
        acquire(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, first);
        frames::load(code, frame, &*slots, &mut *words, 0, first);
    } else if operation == mir::STORE {
        acquire(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, second);
        pass(code, frame, &*slots, &mut *words, 0, second);
        put(code, frame, &*slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, first);
    } else if operation == mir::BORROW_LOCAL {
        frames::address(&mut *words, 0, arm64::SP, frames::place_of(code, frame, &*slots, first));
    } else if operation == mir::LOAD_REF {
        frames::load(code, frame, &*slots, &mut *words, 0, first);
        arm64::based(&mut *words, arm64::LOAD, 0, 0, 0);
        share(frame, &mut *words, &mut *fixes, &mut *ids, &mut *others, code[out + mir::TISSUE]);
    } else if operation == mir::STORE_REF {
        vessel tissue_kind = tissues::referent(code[first + mir::TISSUE]);
        acquire(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, second);
        frames::load(code, frame, &*slots, &mut *words, 2, first);
        pass(code, frame, &*slots, &mut *words, 1, second);
        arm64::based(&mut *words, arm64::LOAD, 0, 2, 0);
        arm64::based(&mut *words, arm64::STORE, 1, 2, 0);
        if tissues::is_owner(tissue_kind) || tissues::is_counted(tissue_kind) {
            give_up(&mut *words, &mut *fixes, &mut *ids, &mut *others, tissue_kind);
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
        arm64::constant(&mut *words, 0, 0);
        put(code, frame, &*slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, first);
    } else if operation == mir::OWNED_VECTOR || operation == mir::OWNED_COLLECTION {
        owned(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row);
    } else if operation == mir::UNARY {
        frames::load(code, frame, &*slots, &mut *words, 0, second);
        unary(&mut *words, &mut *fixes, &mut *ids, &mut *others, first, frames::tissue_of(code, second), frame.checked);
    } else if operation == mir::CALL {
        intrinsic(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row);
    } else {
        for i in 0..code[row + mir::COUNT] {
            vessel value = code[row + mir::VALUES + i];
            if i < REGISTER_ARGUMENTS {
                pass(code, frame, &*slots, &mut *words, i, value);
            } else {
                pass(code, frame, &*slots, &mut *words, REGISTER_ARGUMENTS, value);
                frames::access(&mut *words, arm64::STORE, REGISTER_ARGUMENTS, arm64::SP, (i - REGISTER_ARGUMENTS) * 8);
            }
        }
        if operation == mir::BINARY {
            binary(&mut *words, &mut *fixes, &mut *ids, &mut *others, first, frames::tissue_of(code, code[row + mir::VALUES]), frame.checked);
        } else {
            call_rite(&mut *words, &mut *fixes, first);
        }
    }
    if out != mir::NONE {
        put(code, frame, &*slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, out);
        end_use(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, out);
    }
    for i in 0..frames::operand_count(code, row) {
        end_use(code, frame, &mut *slots, &mut *words, &mut *fixes, &mut *ids, &mut *others, row, frames::operand(code, row, i));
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
    words.push(arm64::END_FRAME);
    words.push(arm64::RESTORE_FRAME);
    words.push(arm64::RETURN);
}

rite end(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], block: int, words: &mut Vec[int], fixes: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], jumps: &mut Vec[int]) {
    vessel kind = code[block + mir::END];
    vessel value = code[block + mir::VALUE];
    if value != mir::NONE {
        frames::load(code, frame, slots, &mut *words, 0, value);
    }
    if kind == mir::RETURN {
        if value != mir::NONE && (code[value + mir::KIND] == mir::TEMP || code[value + mir::KIND] == mir::LOCAL) {
            vessel holds = frames::holds(code, frame, slots, value);
            // The result takes the reference of its slot.
            if holds == frames::COUNTED || holds == frames::OWNED {
                frames::store(code, frame, slots, &mut *words, arm64::ZERO, value);
            }
        }
        leave(frame, &mut *words, &mut *fixes, &mut *ids, &mut *others);
    } else if kind == mir::PANIC {
        call(&mut *words, &mut *fixes, &mut *ids, &mut *others, "panic");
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
    for i in 0..frame.counted + frame.owned {
        frames::access(&mut *words, arm64::STORE, arm64::ZERO, arm64::SP, frame.held + i * 8);
    }
    vessel mut slot = code[function + mir::FIRST_LOCAL];
    for i in 0..code[function + mir::PARAMETERS] {
        if i < REGISTER_ARGUMENTS {
            frames::store(code, frame, slots, &mut *words, i, slot);
        } else {
            // The frame of the caller starts after the two registers that are saved.
            vessel frame_pointer = 29;
            frames::access(&mut *words, arm64::LOAD, REGISTER_ARGUMENTS, frame_pointer, 16 + (i - REGISTER_ARGUMENTS) * 8);
            frames::store(code, frame, slots, &mut *words, REGISTER_ARGUMENTS, slot);
        }
        slot = code[slot + mir::NEXT];
    }
    slot = code[function + mir::FIRST_LOCAL];
    for _ in 0..code[function + mir::PARAMETERS] {
        if frames::holds(code, frame, slots, slot) == frames::COUNTED {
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
        while row != mir::NONE {
            instruction(texts, code, frame, &mut *slots, row, &mut *words, &mut *fixes, &mut *ids, &mut *others, &mut *data, &mut *literals);
            row = code[row + mir::NEXT];
        }
        end(code, frame, &*slots, block, &mut *words, &mut *fixes, &mut *ids, &mut *others, &mut jumps);
        block = code[block + mir::NEXT];
    }
    for i in 0..jumps.len() / 2 {
        arm64::aim(&mut *words, jumps[i * 2], blocks[jumps[i * 2 + 1]]);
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
