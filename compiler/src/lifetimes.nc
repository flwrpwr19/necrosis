// How long a rite needs each of its values, and which of them count their uses.
//
// A slot is a local or a temporary. A temporary that only repeats a local, or only
// becomes one, has the place of that local, so that no code moves it. Everything else
// that needs no address gets the first and the last position where it is in use.

graft std::collections::Vec;
graft mir;
graft supply;
graft tissues;

// What is known of each slot. A slot is numbered by its local, and a temporary after all
// of those.
/// Where to read it: its place on the stack, or the negative number of its register.
expose fossil PLACE: int = 0;
expose fossil HOLDS: int = 1;
/// The slot that has its place, or `GONE`.
expose fossil SAME: int = 2;
/// The row that uses a temporary last, which is a block for the value of its end.
expose fossil LAST: int = 3;
/// The first and the last position in use, in units of half a row.
expose fossil START: int = 4;
expose fossil STOP: int = 5;
/// How much the uses cost on the stack. Writes of a counted slot go there in any case.
expose fossil WEIGHT: int = 6;
/// More than any uses cost. Two floats in one register have no place on the stack.
fossil MOST_WEIGHT: int = 4611686018427387904;
// The block and row that make a temporary, and the row that uses it last. The block of
// one that others use too is `MANY`.
fossil BLOCK: int = 7;
fossil MADE: int = 8;
fossil USED: int = 9;
fossil USES: int = 10;
/// The local that keeps a temporary alive, or for a local its next change.
fossil LENDER: int = 11;
fossil CHANGE: int = 11;
fossil LAST_CHANGE: int = 12;
fossil IS_BORROWED: int = 13;
/// The blocks that need the value of a slot from before them, and the ones that set it.
fossil NEEDED: int = 14;
fossil SET: int = 15;
/// Whether a block that ends the rite uses it after a call there.
expose fossil IS_LATE: int = 16;
/// What kind of value it is.
expose fossil TISSUE: int = 17;
/// Its place on the stack, or `GONE`. A counted slot has one beside its register, as the
/// runtime gives up what is there.
expose fossil HOME: int = 18;
expose fossil SLOT: int = 19;

expose fossil GONE: int = -1;
fossil MANY: int = -2;

/// Nothing to give up: a scalar, a mutable reference, or a text of the program itself.
expose fossil NOTHING: int = 0;
/// A reference that the slot gives up when it changes or the rite returns.
expose fossil COUNTED: int = 1;
/// An owner that is dropped at the same time.
expose fossil OWNED: int = 2;
/// A reference that ends with the last use, in the block that makes it.
expose fossil BRIEF: int = 3;
/// A value that something else keeps alive for long enough.
expose fossil LENT: int = 4;

fossil DEEPEST: int = 8;
fossil MOST_CALLS: int = 9223372036854775807;

/* ----------------------------------------------------------------- operands */

expose rite tissue_of(code: &Vec[int], value: int) -> int {
    // A constant has the number of its tissue as its kind.
    if code[value + mir::KIND] == mir::TEMP || code[value + mir::KIND] == mir::LOCAL {
        return code[value + mir::TISSUE];
    }
    return code[value + mir::KIND];
}

/// The tissue of the value of an owner. One below zero is a reference to an owner.
expose rite owned_tissue(code: &Vec[int], owner: int) -> int {
    if owner < 0 {
        return tissues::owned_value(tissues::referent(code[mir::TISSUE - owner]));
    }
    return tissues::owned_value(code[owner + mir::TISSUE]);
}

/// How many operands an instruction may have. `operand` gives `NONE` for some of them.
expose rite operand_count(code: &Vec[int], row: int) -> int {
    if code[row + mir::OPERATION] == mir::STRING {
        return 0;
    }
    return code[row + mir::COUNT] + 2;
}

/// The temporary that an instruction uses here, or `NONE`.
expose rite operand(code: &Vec[int], row: int, index: int) -> int {
    vessel operation = code[row + mir::OPERATION];
    vessel mut value = mir::NONE;
    if index >= 2 {
        value = code[row + mir::VALUES + index - 2];
    } else if index == 0 && operation < mir::UNARY {
        value = code[row + mir::FIRST];
        // An owner in the slot that a temporary points at.
        if value < 0 {
            value = -value;
        }
    } else if index == 1 && (operation == mir::STORE || operation == mir::STORE_REF || operation == mir::UNARY) {
        value = code[row + mir::SECOND];
    }
    if value != mir::NONE && code[value + mir::KIND] == mir::TEMP {
        return value;
    }
    return mir::NONE;
}

rite is_temporary(code: &Vec[int], value: int) -> bool {
    return value != mir::NONE && code[value + mir::KIND] == mir::TEMP;
}

rite own_index(code: &Vec[int], locals: int, slot: int) -> int {
    if code[slot + mir::KIND] == mir::LOCAL {
        return code[slot + mir::NUMBER] * SLOT;
    }
    return (locals + code[slot + mir::NUMBER]) * SLOT;
}

/// Where the slot is that has the place of this one.
expose rite index_of(code: &Vec[int], locals: int, slots: &Vec[int], slot: int) -> int {
    vessel own = own_index(code, locals, slot);
    if slots[own + SAME] != GONE {
        return slots[own + SAME];
    }
    return own;
}

/// Whether an operation on two values of this tissue sets no flags for its answer.
rite is_supplied(tissue_kind: int) -> bool {
    return tissue_kind == tissues::FLOAT || tissue_kind == tissues::STR;
}

/// Whether the runtime does an operation on this tissue.
expose rite is_called(operator: int, tissue_kind: int) -> bool {
    return tissue_kind == tissues::STR || tissue_kind == tissues::FLOAT && operator == mir::REM;
}

/// The operation on a vector or queue that an instruction does itself, or `NONE`: the
/// length, a read, taking the first item of a queue, or a write or push of what has no
/// reference to give up. A push still calls the runtime for more room.
expose rite direct(code: &Vec[int], row: int) -> int {
    if code[row + mir::OPERATION] != mir::CALL || code[row + mir::COUNT] == 0 {
        return mir::NONE;
    }
    vessel receiver = tissue_of(code, code[row + mir::VALUES]);
    vessel number = supply::plain(code[row + mir::FIRST]);
    if tissues::is_queue(receiver) {
        if (number == mir::RT_QUEUE_LEN || number == mir::RT_QUEUE_TAKE) && code[row + mir::OUT] != mir::NONE {
            return number;
        } else if number == mir::RT_QUEUE_PUSH && !tissues::is_counted(tissues::value(receiver)) {
            return number;
        }
        return mir::NONE;
    }
    if !tissues::is_vector(receiver) {
        return mir::NONE;
    }
    if (number == mir::RT_LEN || number == mir::RT_INDEX) && code[row + mir::OUT] != mir::NONE {
        return number;
    } else if (number == mir::RT_VEC_SET || number == mir::RT_VEC_PUSH) && !tissues::is_counted(tissues::element(receiver)) {
        return number;
    }
    return mir::NONE;
}

/// Whether the last instruction of a block only compares for the branch at its end.
expose rite is_condition(code: &Vec[int], locals: int, slots: &Vec[int], block: int, row: int) -> bool {
    vessel out = code[row + mir::OUT];
    if code[row + mir::OPERATION] != mir::BINARY || code[row + mir::FIRST] < mir::EQ || code[row + mir::NEXT] != mir::NONE {
        return false;
    }
    return code[block + mir::END] == mir::BRANCH && code[block + mir::VALUE] == out && !is_supplied(tissue_of(code, code[row + mir::VALUES])) && slots[own_index(code, locals, out) + USES] == 1;
}

/* --------------------------------------------------------------------- uses */

rite add_slots(code: &Vec[int], first: int, counted: int, slots: &mut Vec[int]) {
    vessel mut row = first;
    while row != mir::NONE {
        vessel mut holds = NOTHING;
        if tissues::is_counted(code[row + mir::TISSUE]) {
            holds = counted;
        } else if tissues::is_owner(code[row + mir::TISSUE]) {
            holds = OWNED;
        }
        vessel slot = slots.len();
        for _ in 0..SLOT {
            slots.push(GONE);
        }
        slots[slot + HOLDS] = holds;
        slots[slot + WEIGHT] = 0;
        if code[row + mir::TISSUE] == tissues::PAIR {
            slots[slot + WEIGHT] = MOST_WEIGHT;
        }
        slots[slot + USES] = 0;
        slots[slot + IS_BORROWED] = 0;
        slots[slot + IS_LATE] = 0;
        slots[slot + TISSUE] = code[row + mir::TISSUE];
        row = code[row + mir::NEXT];
    }
}

rite use(code: &Vec[int], locals: int, value: int, number: int, at: int, row: int, slots: &mut Vec[int]) {
    if !is_temporary(code, value) {
        return;
    }
    vessel slot = own_index(code, locals, value);
    if slots[slot + BLOCK] != number {
        slots[slot + BLOCK] = MANY;
    }
    slots[slot + LAST] = row;
    slots[slot + USED] = at;
    slots[slot + USES] = slots[slot + USES] + 1;
}

// Find what makes and uses every temporary, and what changes every local. `changes` has
// a row and the next change of the same local. The rows are numbered from one, with the
// end of each block after its instructions, and `spans` gets the first and the last row
// of each block. The result is how many arguments of a call are on the stack at most.
rite find_uses(code: &Vec[int], function: int, locals: int, slots: &mut Vec[int], spans: &mut Vec[int], changes: &mut Vec[int]) -> int {
    vessel mut passed = 0;
    vessel mut at = 0;
    vessel mut number = 0;
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        spans.push(at + 1);
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            at = at + 1;
            for i in 0..operand_count(code, row) {
                use(code, locals, operand(code, row, i), number, at, row, &mut *slots);
            }
            vessel operation = code[row + mir::OPERATION];
            vessel out = code[row + mir::OUT];
            if out != mir::NONE {
                vessel slot = own_index(code, locals, out);
                // A use before this one is in another turn of a loop.
                if slots[slot + USES] == 0 && slots[slot + BLOCK] == GONE {
                    slots[slot + BLOCK] = number;
                } else {
                    slots[slot + BLOCK] = MANY;
                }
                slots[slot + LAST] = row;
                slots[slot + MADE] = at;
                slots[slot + USED] = at;
            }
            if operation == mir::STORE || operation == mir::RELEASE {
                vessel slot = own_index(code, locals, code[row + mir::FIRST]);
                vessel change = changes.len();
                changes.push(at);
                changes.push(GONE);
                if slots[slot + CHANGE] == GONE {
                    slots[slot + CHANGE] = change;
                } else {
                    changes[slots[slot + LAST_CHANGE] + 1] = change;
                }
                slots[slot + LAST_CHANGE] = change;
            } else if operation == mir::BORROW_LOCAL {
                slots[own_index(code, locals, code[row + mir::FIRST]) + IS_BORROWED] = 1;
            } else if operation == mir::CALL_RITE && code[row + mir::COUNT] > passed {
                passed = code[row + mir::COUNT];
            }
            row = code[row + mir::NEXT];
        }
        at = at + 1;
        use(code, locals, code[block + mir::VALUE], number, at, block, &mut *slots);
        spans.push(at);
        number = number + 1;
        block = code[block + mir::NEXT];
    }
    return passed;
}

/* ------------------------------------------------------------------ lending */

// Whether a local keeps its value from here to the last use of a temporary.
rite outlasts(slots: &Vec[int], changes: &Vec[int], local: int, slot: int) -> bool {
    vessel change = slots[local + CHANGE];
    if slots[local + HOLDS] == LENT {
        return true;
    }
    return slots[slot + BLOCK] >= 0 && (change == GONE || changes[change] >= slots[slot + USED]);
}

// The local that keeps the result of an instruction alive, or `GONE`. Records, options
// and results never replace what they hold.
rite lender(code: &Vec[int], locals: int, slots: &Vec[int], row: int) -> int {
    vessel operation = code[row + mir::OPERATION];
    if operation == mir::LOAD {
        vessel local = own_index(code, locals, code[row + mir::FIRST]);
        if slots[local + IS_BORROWED] == 0 && slots[local + HOLDS] != OWNED {
            return local;
        }
    } else if operation == mir::CALL && supply::is_lent(code[row + mir::FIRST]) && !supply::is_element(code[row + mir::FIRST]) && is_temporary(code, code[row + mir::VALUES]) && tissues::is_counted(code[code[row + mir::OUT] + mir::TISSUE]) {
        return slots[own_index(code, locals, code[row + mir::VALUES]) + LENDER];
    }
    return GONE;
}

// A value that is made only to be stored next is made in the local.
rite join_store(code: &Vec[int], locals: int, slots: &mut Vec[int], row: int, previous: int) {
    vessel value = code[row + mir::SECOND];
    if previous == mir::NONE || !is_temporary(code, value) || code[previous + mir::OUT] != value || code[previous + mir::OPERATION] == mir::STRING {
        return;
    }
    vessel local = own_index(code, locals, code[row + mir::FIRST]);
    vessel slot = own_index(code, locals, value);
    if slots[slot + SAME] == GONE && slots[slot + USES] == 1 && slots[slot + HOLDS] == NOTHING && slots[local + HOLDS] == NOTHING && slots[local + IS_BORROWED] == 0 {
        slots[slot + SAME] = local;
    }
}

// Decide what every slot holds, and which ones share a place.
rite settle(code: &Vec[int], function: int, locals: int, slots: &mut Vec[int], changes: &Vec[int]) {
    for i in 0..code[function + mir::PARAMETERS] {
        vessel slot = i * SLOT;
        if slots[slot + HOLDS] == COUNTED && slots[slot + CHANGE] == GONE && slots[slot + IS_BORROWED] == 0 {
            slots[slot + HOLDS] = LENT;
        }
    }
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut previous = mir::NONE;
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            vessel operation = code[row + mir::OPERATION];
            vessel out = code[row + mir::OUT];
            if operation == mir::STORE || operation == mir::RELEASE {
                vessel local = own_index(code, locals, code[row + mir::FIRST]);
                slots[local + CHANGE] = changes[slots[local + CHANGE] + 1];
            }
            if operation == mir::STORE {
                join_store(code, locals, &mut *slots, row, previous);
            }
            if out != mir::NONE {
                vessel slot = own_index(code, locals, out);
                vessel local = lender(code, locals, &*slots, row);
                if operation == mir::STRING {
                    slots[slot + HOLDS] = NOTHING;
                } else if local != GONE && outlasts(&*slots, changes, local, slot) {
                    if operation == mir::LOAD {
                        slots[slot + SAME] = local;
                    } else {
                        slots[slot + HOLDS] = LENT;
                    }
                    slots[slot + LENDER] = local;
                } else if slots[slot + BLOCK] == MANY && slots[slot + HOLDS] == BRIEF {
                    slots[slot + HOLDS] = COUNTED;
                }
            }
            previous = row;
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
}

/* -------------------------------------------------------------------- calls */

/// Whether the code of an instruction leaves the registers alone that a call may change.
rite is_quiet(code: &Vec[int], locals: int, slots: &Vec[int], row: int) -> bool {
    vessel operation = code[row + mir::OPERATION];
    vessel first = code[row + mir::FIRST];
    vessel out = code[row + mir::OUT];
    if operation == mir::STRING || operation == mir::BORROW_LOCAL || operation == mir::MEMORY || operation == mir::SPARE {
        return true;
    } else if operation == mir::LOAD {
        return slots[own_index(code, locals, out) + SAME] != GONE || slots[own_index(code, locals, out) + HOLDS] == NOTHING;
    } else if operation == mir::STORE || operation == mir::RELEASE {
        return slots[own_index(code, locals, first) + HOLDS] == NOTHING;
    } else if operation == mir::LOAD_REF {
        return slots[own_index(code, locals, out) + HOLDS] == NOTHING;
    } else if operation == mir::STORE_REF {
        return !tissues::is_owner(tissues::referent(code[first + mir::TISSUE])) && !tissues::is_counted(tissues::referent(code[first + mir::TISSUE]));
    } else if operation == mir::UNARY {
        return true;
    } else if operation == mir::BINARY {
        return !is_called(first, tissue_of(code, code[row + mir::VALUES]));
    }
    vessel number = direct(code, row);
    if number == mir::RT_INDEX {
        vessel holds = slots[own_index(code, locals, out) + HOLDS];
        return holds == NOTHING || holds == LENT;
    }
    // A push calls the runtime when there is no room.
    return number != mir::NONE && number != mir::RT_VEC_PUSH && number != mir::RT_QUEUE_PUSH;
}

// Whether an instruction reads its operands before it calls anything.
rite reads_first(code: &Vec[int], locals: int, slots: &Vec[int], row: int) -> bool {
    vessel operation = code[row + mir::OPERATION];
    if is_quiet(code, locals, slots, row) {
        return true;
    } else if operation == mir::CALL {
        for i in 0..code[row + mir::COUNT] {
            if tissues::is_counted(tissue_of(code, code[row + mir::VALUES + i])) {
                return false;
            }
        }
        return true;
    }
    return operation == mir::CALL_RITE || operation == mir::BINARY;
}

/* ---------------------------------------------------------------- positions */

expose rite successor(code: &Vec[int], block: int, index: int) -> int {
    vessel kind = code[block + mir::END];
    if index == 0 && (kind == mir::JUMP || kind == mir::BRANCH || kind == mir::SWITCH) {
        return code[block + mir::YES];
    } else if index == 1 && kind == mir::BRANCH {
        return code[block + mir::NO];
    } else if index >= 2 && kind == mir::SWITCH {
        return code[code[block + mir::CASES] + 2 + (index - 2) * 2];
    }
    return mir::NONE;
}

expose rite successor_count(code: &Vec[int], block: int) -> int {
    if code[block + mir::END] == mir::SWITCH {
        return code[code[block + mir::CASES]] + 2;
    }
    return 2;
}

// The blocks that lead to each block, as lists in `lists`, and how much a use in each
// block costs. A jump back makes a loop of all the blocks between.
rite find_ways(code: &Vec[int], function: int, count: int, before: &mut Vec[int], costs: &mut Vec[int], lists: &mut Vec[int]) {
    vessel mut ends = Vec::new();
    vessel mut depths = Vec::new();
    for _ in 0..count {
        before.push(GONE);
        ends.push(GONE);
        depths.push(0);
    }
    depths.push(0);
    vessel mut number = 0;
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        for i in 0..successor_count(code, block) {
            vessel to = successor(code, block, i);
            if to != mir::NONE {
                vessel target = code[to + mir::BLOCK_NUMBER];
                lists.push(number);
                lists.push(before[target]);
                before[target] = lists.len() - 2;
                if target <= number {
                    ends[target] = number;
                }
            }
        }
        number = number + 1;
        block = code[block + mir::NEXT];
    }
    for i in 0..count {
        if ends[i] != GONE {
            depths[i] = depths[i] + 1;
            depths[ends[i] + 1] = depths[ends[i] + 1] - 1;
        }
    }
    vessel mut depth = 0;
    for i in 0..count {
        depth = depth + depths[i];
        vessel mut cost = 1;
        for j in 0..depth {
            if j < DEEPEST {
                cost = cost * 8;
            }
        }
        costs.push(cost);
    }
}

rite extend(slots: &mut Vec[int], slot: int, position: int) {
    if slots[slot + START] == GONE || position < slots[slot + START] {
        slots[slot + START] = position;
    }
    if position > slots[slot + STOP] {
        slots[slot + STOP] = position;
    }
}

/// Whether a slot may be in a register, as nothing needs its address.
expose rite is_free(slots: &Vec[int], slot: int) -> bool {
    vessel holds = slots[slot + HOLDS];
    return slots[slot + IS_BORROWED] == 0 && holds != OWNED;
}

rite add_block(lists: &mut Vec[int], slots: &mut Vec[int], list: int, number: int) {
    vessel first = slots[list];
    if first != GONE && lists[first] == number {
        return;
    }
    lists.push(number);
    lists.push(first);
    slots[list] = lists.len() - 2;
}

rite read(slots: &mut Vec[int], lists: &mut Vec[int], slot: int, number: int, position: int, cost: int, is_late: bool) {
    if !is_free(&*slots, slot) {
        return;
    }
    if is_late {
        slots[slot + IS_LATE] = 1;
    }
    extend(&mut *slots, slot, position);
    slots[slot + WEIGHT] = slots[slot + WEIGHT] + cost;
    vessel is_set = slots[slot + SET] != GONE && lists[slots[slot + SET]] == number;
    if !is_set {
        add_block(&mut *lists, &mut *slots, slot + NEEDED, number);
    }
}

rite write(slots: &mut Vec[int], lists: &mut Vec[int], slot: int, number: int, position: int, cost: int) {
    if !is_free(&*slots, slot) {
        return;
    }
    extend(&mut *slots, slot, position);
    if slots[slot + HOLDS] == COUNTED {
        // The old value is released after the new one is there, so that the register has to
        // keep it over that call.
        extend(&mut *slots, slot, position - 1);
    } else {
        slots[slot + WEIGHT] = slots[slot + WEIGHT] + cost;
    }
    add_block(&mut *lists, &mut *slots, slot + SET, number);
}

// Note where one instruction reads and writes its slots. `calls` counts the positions
// after which a call has changed registers. `first_calls` is how many there are before the
// block if that ends the rite, or else more than there can be.
rite note(code: &Vec[int], locals: int, slots: &mut Vec[int], lists: &mut Vec[int], row: int, number: int, at: int, cost: int, first_calls: int, calls: &mut Vec[int]) {
    vessel mut before = calls[calls.len() - 1];
    vessel mut is_late = before > first_calls;
    if !is_quiet(code, locals, &*slots, row) {
        before = before + 1;
    }
    vessel is_later = before > first_calls;
    vessel operation = code[row + mir::OPERATION];
    vessel out = code[row + mir::OUT];
    vessel mut late = at * 2;
    if !reads_first(code, locals, &*slots, row) {
        late = late + 1;
        is_late = is_later;
    }
    vessel mut gives_up = 0;
    for i in 0..operand_count(code, row) {
        vessel value = operand(code, row, i);
        if value != mir::NONE {
            vessel slot = index_of(code, locals, &*slots, value);
            if slots[slot + HOLDS] == BRIEF {
                read(&mut *slots, &mut *lists, slot, number, at * 2 + 1, cost, is_later);
                gives_up = 1;
            } else if operation != mir::STORE || slot != own_index(code, locals, code[row + mir::FIRST]) {
                read(&mut *slots, &mut *lists, slot, number, late, cost, is_late);
            }
        }
    }
    if operation == mir::LOAD && slots[own_index(code, locals, out) + SAME] != own_index(code, locals, code[row + mir::FIRST]) {
        read(&mut *slots, &mut *lists, own_index(code, locals, code[row + mir::FIRST]), number, late, cost, is_late);
    }
    if operation == mir::STORE || operation == mir::RELEASE {
        vessel local = own_index(code, locals, code[row + mir::FIRST]);
        if operation == mir::RELEASE || !is_temporary(code, code[row + mir::SECOND]) || index_of(code, locals, &*slots, code[row + mir::SECOND]) != local {
            write(&mut *slots, &mut *lists, local, number, at * 2 + 1, cost);
        }
    } else if out != mir::NONE {
        vessel slot = index_of(code, locals, &*slots, out);
        if operation != mir::LOAD || slot != own_index(code, locals, code[row + mir::FIRST]) {
            write(&mut *slots, &mut *lists, slot, number, at * 2 + 1, cost);
        }
        if slots[slot + HOLDS] == BRIEF {
            gives_up = 1;
        }
    }
    calls.push(before);
    calls.push(before + gives_up);
}

// A slot is also in use on every way from where it is set to a block that needs it.
rite follow(slots: &mut Vec[int], slot: int, spans: &Vec[int], before: &Vec[int], lists: &Vec[int], is_set: &mut Vec[int], is_seen: &mut Vec[int], pending: &mut Vec[int]) {
    vessel mut entry = slots[slot + SET];
    while entry != GONE {
        is_set[lists[entry]] = slot;
        entry = lists[entry + 1];
    }
    entry = slots[slot + NEEDED];
    while entry != GONE {
        is_seen[lists[entry]] = slot;
        pending.push(lists[entry]);
        entry = lists[entry + 1];
    }
    while pending.len() > 0 {
        vessel block = match pending.pop() {
            Some(found) => found,
            None => 0,
        };
        extend(&mut *slots, slot, spans[block * 2] * 2);
        vessel mut way = before[block];
        while way != GONE {
            vessel from = lists[way];
            extend(&mut *slots, slot, spans[from * 2 + 1] * 2 + 1);
            if is_set[from] != slot && is_seen[from] != slot {
                is_seen[from] = slot;
                pending.push(from);
            }
            way = lists[way + 1];
        }
    }
}

// Count the calls of the last two positions, unless their block ends the rite.
rite count_lasting(calls: &Vec[int], is_last: bool, lasting: &mut Vec[int]) {
    for i in calls.len() - 2..calls.len() {
        vessel mut made = 0;
        if !is_last {
            made = calls[i] - calls[i - 1];
        }
        lasting.push(lasting[i - 1] + made);
    }
}

/// Fill `slots` with the locals and then the temporaries of a rite. `calls` gets the
/// number of calls until each position, and `lasting` the same without those in blocks that
/// end the rite: what no such block needs after a call can be in a register that calls
/// change. The result is how many arguments a call has at
/// most.
expose rite measure(code: &Vec[int], function: int, slots: &mut Vec[int], calls: &mut Vec[int], lasting: &mut Vec[int]) -> int {
    add_slots(code, code[function + mir::FIRST_LOCAL], COUNTED, &mut *slots);
    vessel locals = slots.len() / SLOT;
    add_slots(code, code[function + mir::FIRST_TEMP], BRIEF, &mut *slots);
    vessel mut spans = Vec::new();
    vessel mut changes = Vec::new();
    vessel passed = find_uses(code, function, locals, &mut *slots, &mut spans, &mut changes);
    settle(code, function, locals, &mut *slots, &changes);

    vessel count = spans.len() / 2;
    vessel mut before = Vec::new();
    vessel mut costs = Vec::new();
    vessel mut lists = Vec::new();
    find_ways(code, function, count, &mut before, &mut costs, &mut lists);
    // The start of the rite is before its first row. It calls the runtime for references.
    calls.push(0);
    for i in 0..code[function + mir::PARAMETERS] {
        if slots[i * SLOT + HOLDS] == COUNTED {
            calls[0] = 1;
        }
        if is_free(&*slots, i * SLOT) {
            extend(&mut *slots, i * SLOT, 0);
            slots[i * SLOT + WEIGHT] = 1;
        }
    }
    calls.push(calls[0]);
    lasting.push(calls[0]);
    lasting.push(calls[0]);
    vessel mut number = 0;
    vessel mut at = 0;
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut is_fused = false;
        vessel is_last = code[block + mir::END] == mir::RETURN || code[block + mir::END] == mir::PANIC;
        vessel mut first_calls = MOST_CALLS;
        if is_last {
            first_calls = calls[calls.len() - 1];
        }
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            at = at + 1;
            note(code, locals, &mut *slots, &mut lists, row, number, at, costs[number], first_calls, &mut *calls);
            count_lasting(&*calls, is_last, &mut *lasting);
            if is_condition(code, locals, &*slots, block, row) {
                // Nothing makes the answer, as the branch uses the flags.
                is_fused = true;
                slots[own_index(code, locals, code[row + mir::OUT]) + START] = GONE;
            }
            row = code[row + mir::NEXT];
        }
        at = at + 1;
        if is_temporary(code, code[block + mir::VALUE]) && !is_fused {
            vessel slot = index_of(code, locals, &*slots, code[block + mir::VALUE]);
            read(&mut *slots, &mut lists, slot, number, at * 2, costs[number], calls[calls.len() - 1] > first_calls);
        }
        calls.push(calls[calls.len() - 1]);
        calls.push(calls[calls.len() - 1]);
        count_lasting(&*calls, is_last, &mut *lasting);
        number = number + 1;
        block = code[block + mir::NEXT];
    }

    vessel mut is_set = Vec::new();
    vessel mut is_seen = Vec::new();
    vessel mut pending = Vec::new();
    for _ in 0..count {
        is_set.push(GONE);
        is_seen.push(GONE);
    }
    for i in 0..slots.len() / SLOT {
        if slots[i * SLOT + NEEDED] != GONE {
            follow(&mut *slots, i * SLOT, &spans, &before, &lists, &mut is_set, &mut is_seen, &mut pending);
        }
    }
    return passed;
}
