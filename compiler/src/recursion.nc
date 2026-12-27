// Fewer calls and frames for rites that call themselves.
//
// A last call becomes a jump back, as nothing of the rite is needed after it. That is also
// so if the rite only adds its result to a number, or multiplies them: in release mode such
// numbers wrap, so that their order does not matter, and a local can have what the turns
// before this one made.
//
// A rite that often returns at once needs no call for that. The caller can compare the
// arguments itself.

graft std::collections::Vec;
graft frames;
graft inline;
graft lifetimes;
graft loops;
graft mir;
graft placement;
graft tissues;

/// What `argument` gives for a value that is in no register for arguments.
expose fossil IS_CONSTANT: int = -1;
expose fossil IS_OTHER: int = -2;
/// How many instructions a test before a call adds.
fossil TEST_INSTRUCTIONS: int = 4;

/* ------------------------------------------------------------- early returns */

/// The register that has a value of a block when the rite starts, if the value is a
/// parameter or a copy of one. Or else `IS_CONSTANT` or `IS_OTHER`.
expose rite argument(code: &Vec[int], function: int, block: int, value: int, arguments: int) -> int {
    if !frames::is_slot(code, value) {
        return IS_CONSTANT;
    }
    vessel mut from = value;
    vessel mut row = code[block + mir::INSTRUCTIONS];
    while row != mir::NONE {
        if code[row + mir::OPERATION] == mir::LOAD && code[row + mir::OUT] == value {
            from = code[row + mir::FIRST];
        }
        row = code[row + mir::NEXT];
    }
    vessel mut local = code[function + mir::FIRST_LOCAL];
    for i in 0..code[function + mir::PARAMETERS] {
        if local == from {
            if i < arguments {
                return i;
            }
            return IS_OTHER;
        }
        local = code[local + mir::NEXT];
    }
    return IS_OTHER;
}

/// The first instruction of a block that is no copy of a local, or `NONE`.
expose rite after_loads(code: &Vec[int], block: int) -> int {
    vessel mut row = code[block + mir::INSTRUCTIONS];
    while row != mir::NONE && code[row + mir::OPERATION] == mir::LOAD {
        row = code[row + mir::NEXT];
    }
    return row;
}

/// Whether a block only returns a parameter, a constant or nothing. What counts its uses
/// would need another one for the caller.
rite returns_at_once(code: &Vec[int], function: int, block: int, arguments: int) -> bool {
    if code[block + mir::END] != mir::RETURN || after_loads(code, block) != mir::NONE {
        return false;
    }
    vessel value = code[block + mir::VALUE];
    if value == mir::NONE {
        return true;
    }
    return !tissues::is_counted(lifetimes::tissue_of(code, value)) && argument(code, function, block, value, arguments) != IS_OTHER;
}

/// The block that can return before the frame of a rite exists, or `NONE`. The first block
/// must only compare parameters, or one with a constant. So many arguments are in
/// registers. A rite with owners has to give them up at its end.
expose rite early(code: &Vec[int], function: int, arguments: int) -> int {
    vessel mut local = code[function + mir::FIRST_LOCAL];
    for _ in 0..code[function + mir::PARAMETERS] {
        if tissues::is_owner(code[local + mir::TISSUE]) {
            return mir::NONE;
        }
        local = code[local + mir::NEXT];
    }
    vessel block = code[function + mir::FIRST_BLOCK];
    vessel row = after_loads(code, block);
    if code[block + mir::END] != mir::BRANCH || row == mir::NONE {
        return mir::NONE;
    }
    if code[row + mir::OPERATION] != mir::BINARY || code[row + mir::NEXT] != mir::NONE || code[row + mir::OUT] != code[block + mir::VALUE] {
        return mir::NONE;
    }
    vessel operator = code[row + mir::FIRST];
    vessel tissue_kind = lifetimes::tissue_of(code, code[row + mir::VALUES]);
    if operator < mir::EQ || operator > mir::GE || tissue_kind == tissues::FLOAT || tissues::is_counted(tissue_kind) {
        return mir::NONE;
    }
    vessel left = argument(code, function, block, code[row + mir::VALUES], arguments);
    vessel right = argument(code, function, block, code[row + mir::VALUES + 1], arguments);
    if left == IS_OTHER || right == IS_OTHER || left == IS_CONSTANT && right == IS_CONSTANT {
        return mir::NONE;
    }
    if returns_at_once(code, function, code[block + mir::YES], arguments) {
        return code[block + mir::YES];
    }
    if returns_at_once(code, function, code[block + mir::NO], arguments) {
        return code[block + mir::NO];
    }
    return mir::NONE;
}

/// Whether a rite comes back to its first block.
expose rite repeats_first(code: &Vec[int], function: int) -> bool {
    vessel first = code[function + mir::FIRST_BLOCK];
    vessel mut block = first;
    while block != mir::NONE {
        for i in 0..lifetimes::successor_count(code, block) {
            if lifetimes::successor(code, block, i) == first {
                return true;
            }
        }
        block = code[block + mir::NEXT];
    }
    return false;
}

/// What a value of a block that returns early, or compares for that, is for a call. The
/// block only has parameters and constants.
rite passed(code: &Vec[int], function: int, block: int, value: int, call: int) -> int {
    vessel index = argument(code, function, block, value, code[function + mir::PARAMETERS]);
    if index == IS_CONSTANT {
        return value;
    }
    return code[call + mir::VALUES + index];
}

/* --------------------------------------------------------------- last calls */

rite is_own_call(code: &Vec[int], function: int, row: int) -> bool {
    return code[row + mir::OPERATION] == mir::CALL_RITE && code[row + mir::FIRST] == code[function + mir::SYMBOL];
}

rite calls_itself(code: &Vec[int], function: int) -> bool {
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if is_own_call(code, function, row) {
                return true;
            }
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    return false;
}

/// Whether the locals of a rite are only numbers whose address nothing has. The next turn
/// can then use them again. It stores each one before it reads it, like the first turn,
/// which finds anything in them. Each turn must also make every temporary again that it
/// uses, so it can only leave out a block whose temporaries no other block uses.
rite are_reusable(code: &Vec[int], function: int) -> bool {
    vessel mut local = code[function + mir::FIRST_LOCAL];
    while local != mir::NONE {
        vessel tissue_kind = code[local + mir::TISSUE];
        if tissue_kind != tissues::INT && tissue_kind != tissues::FLOAT && tissue_kind != tissues::BOOL {
            return false;
        }
        local = code[local + mir::NEXT];
    }
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if code[row + mir::OPERATION] == mir::BORROW_LOCAL {
                return false;
            }
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    return true;
}

/// Whether an instruction adds or multiplies the result of a call and one other integer.
rite takes_result(code: &Vec[int], row: int, result: int) -> bool {
    if result == mir::NONE || code[row + mir::OPERATION] != mir::BINARY {
        return false;
    } else if code[row + mir::FIRST] != mir::ADD && code[row + mir::FIRST] != mir::MUL {
        return false;
    } else if lifetimes::tissue_of(code, result) != tissues::INT {
        return false;
    }
    return (code[row + mir::VALUES] == result) != (code[row + mir::VALUES + 1] == result);
}

/// The call of the rite itself whose result a block returns, or `NONE`. After it, there can
/// only be loads of locals, which the call cannot change, and then one operation on it.
rite last_call(code: &Vec[int], function: int, block: int) -> int {
    if code[block + mir::END] != mir::RETURN {
        return mir::NONE;
    }
    vessel mut call = mir::NONE;
    vessel mut row = code[block + mir::INSTRUCTIONS];
    while row != mir::NONE {
        if is_own_call(code, function, row) {
            call = row;
        }
        row = code[row + mir::NEXT];
    }
    if call == mir::NONE {
        return mir::NONE;
    }
    vessel mut result = code[call + mir::OUT];
    row = code[call + mir::NEXT];
    while row != mir::NONE {
        if code[row + mir::NEXT] == mir::NONE && takes_result(code, row, result) {
            result = code[row + mir::OUT];
        } else if code[row + mir::OPERATION] != mir::LOAD {
            return mir::NONE;
        }
        row = code[row + mir::NEXT];
    }
    if code[block + mir::VALUE] != result {
        return mir::NONE;
    }
    return call;
}

/// The operation on the result of a last call, or `NONE`.
rite operation_after(code: &Vec[int], call: int) -> int {
    vessel mut row = code[call + mir::NEXT];
    while row != mir::NONE && code[row + mir::OPERATION] != mir::BINARY {
        row = code[row + mir::NEXT];
    }
    return row;
}

/// The operator that all last calls with an operation have, or `NONE`.
rite shared_operator(code: &Vec[int], function: int, blocks: &Vec[int]) -> int {
    vessel mut found = mir::NONE;
    for i in 0..blocks.len() {
        vessel call = last_call(code, function, blocks[i]);
        if call != mir::NONE {
            vessel row = operation_after(code, call);
            if row != mir::NONE && found != mir::NONE && code[row + mir::FIRST] != found {
                return mir::NONE;
            } else if row != mir::NONE {
                found = code[row + mir::FIRST];
            }
        }
    }
    return found;
}

/// The last call of each block, or `NONE` if it has none or that one stays.
rite find_last_calls(code: &Vec[int], function: int, blocks: &Vec[int], operator: int) -> Vec[int] {
    vessel mut calls = Vec::new();
    for i in 0..blocks.len() {
        vessel mut call = last_call(code, function, blocks[i]);
        if call != mir::NONE {
            vessel row = operation_after(code, call);
            if row != mir::NONE && code[row + mir::FIRST] != operator {
                call = mir::NONE;
            }
        }
        calls.push(call);
    }
    return calls;
}

/* ----------------------------------------------------------------- the loop */

rite list_rows(code: &Vec[int], first: int) -> Vec[int] {
    vessel mut found = Vec::new();
    vessel mut row = first;
    while row != mir::NONE {
        found.push(row);
        row = code[row + mir::NEXT];
    }
    return found;
}

/// Copy the instructions of a block to the current one, with new temporaries. The result is
/// what the value at its end is in the copy.
rite copy_rows(code: &mut Vec[int], function: int, block: int) -> int {
    vessel locals = list_rows(&*code, code[function + mir::FIRST_LOCAL]);
    vessel mut temporaries = list_rows(&*code, code[function + mir::FIRST_TEMP]);
    vessel mut row = code[block + mir::INSTRUCTIONS];
    while row != mir::NONE {
        vessel out = code[row + mir::OUT];
        if out != mir::NONE {
            vessel tissue_kind = code[out + mir::TISSUE];
            temporaries[code[out + mir::NUMBER]] = mir::add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissue_kind);
        }
        inline::copy_row(&mut *code, &locals, &temporaries, row);
        row = code[row + mir::NEXT];
    }
    return inline::moved(&*code, &temporaries, code[block + mir::VALUE]);
}

/// Let the ways from a block to another one go to a third.
rite redirect(code: &mut Vec[int], block: int, from: int, to: int) {
    if code[block + mir::YES] == from {
        code[block + mir::YES] = to;
    }
    if code[block + mir::NO] == from {
        code[block + mir::NO] = to;
    }
    if code[block + mir::END] == mir::SWITCH {
        vessel cases = code[block + mir::CASES];
        for i in 0..code[cases] {
            if code[cases + 2 + i * 2] == from {
                code[cases + 2 + i * 2] = to;
            }
        }
    }
}

/// Apply a value to what the turns made until now, in the current block.
rite gather(code: &mut Vec[int], operator: int, made: int, value: int) -> int {
    vessel before = mir::add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissues::INT);
    vessel after = mir::add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissues::INT);
    mir::emit(&mut *code, mir::NONE, mir::LOAD, before, made, mir::NONE);
    vessel row = mir::emit(&mut *code, mir::NONE, mir::BINARY, after, operator, mir::NONE);
    mir::add_value(&mut *code, row, before);
    mir::add_value(&mut *code, row, value);
    return after;
}

/// Go on with the next turn instead of a last call. Every argument has its value before the
/// first parameter changes. If the rite has an early block, the comparison before it is
/// made here, as a loop with its test at the end needs one jump less on each turn. `leaves`
/// is where it then goes instead of the early block.
rite jump_back(code: &mut Vec[int], function: int, block: int, call: int, operator: int, made: int, early_block: int, leaves: int) {
    vessel operation = operation_after(&*code, call);
    vessel rows = list_rows(&*code, code[block + mir::INSTRUCTIONS]);
    code[block + mir::INSTRUCTIONS] = mir::NONE;
    code[block + mir::INSTRUCTIONS + 1] = mir::NONE;
    for i in 0..rows.len() {
        if rows[i] != call && rows[i] != operation {
            code[rows[i] + mir::NEXT] = mir::NONE;
            mir::append(&mut *code, block + mir::INSTRUCTIONS, rows[i]);
        }
    }
    code[mir::CURRENT] = block;
    if operation != mir::NONE {
        vessel mut other = code[operation + mir::VALUES];
        if other == code[call + mir::OUT] {
            other = code[operation + mir::VALUES + 1];
        }
        vessel value = gather(&mut *code, operator, made, other);
        mir::emit(&mut *code, mir::NONE, mir::STORE, mir::NONE, made, value);
    }
    vessel mut local = code[function + mir::FIRST_LOCAL];
    for i in 0..code[call + mir::COUNT] {
        vessel value = code[call + mir::VALUES + i];
        mir::emit(&mut *code, mir::NONE, mir::STORE, mir::NONE, local, value);
        local = code[local + mir::NEXT];
    }
    vessel first = code[function + mir::FIRST_BLOCK];
    if early_block == mir::NONE {
        mir::jump(&mut *code, first);
        return;
    }
    vessel yes = code[first + mir::YES];
    vessel no = code[first + mir::NO];
    vessel value = copy_rows(&mut *code, function, first);
    mir::finish(&mut *code, mir::BRANCH, value, yes, no);
    redirect(&mut *code, block, early_block, leaves);
}

/// Add a block that stores what is there before the first turn.
rite add_start(code: &mut Vec[int], operator: int, made: int, next: int) -> int {
    vessel block = mir::add_block(&mut *code);
    code[mir::CURRENT] = block;
    vessel mut number = 0;
    if operator == mir::MUL {
        number = 1;
    }
    vessel value = mir::constant(&mut *code, mir::INT, number);
    mir::emit(&mut *code, mir::NONE, mir::STORE, mir::NONE, made, value);
    mir::jump(&mut *code, next);
    return block;
}

/// Let a block that returns apply what the turns before made.
rite gather_at_end(code: &mut Vec[int], block: int, operator: int, made: int) {
    code[mir::CURRENT] = block;
    vessel value = code[block + mir::VALUE];
    vessel result = gather(&mut *code, operator, made, value);
    code[block + mir::VALUE] = result;
}

/// Add a copy of the early block for all turns but the first one.
rite add_leaves(code: &mut Vec[int], function: int, early_block: int, operator: int, made: int) -> int {
    vessel copy = mir::add_block(&mut *code);
    code[mir::CURRENT] = copy;
    vessel value = copy_rows(&mut *code, function, early_block);
    mir::finish(&mut *code, mir::RETURN, value, mir::NONE, mir::NONE);
    gather_at_end(&mut *code, copy, operator, made);
    return copy;
}

/// Whether another block uses a temporary of the first one.
rite is_first_used(code: &Vec[int], function: int) -> bool {
    vessel shared = inline::find_shared(code, function);
    vessel mut row = code[code[function + mir::FIRST_BLOCK] + mir::INSTRUCTIONS];
    while row != mir::NONE {
        vessel out = code[row + mir::OUT];
        if out != mir::NONE && shared[code[out + mir::NUMBER]] == 1 {
            return true;
        }
        row = code[row + mir::NEXT];
    }
    return false;
}

rite repeat_in(code: &mut Vec[int], function: int) {
    vessel blocks = loops::list_blocks(&*code, function);
    vessel operator = shared_operator(&*code, function, &blocks);
    vessel calls = find_last_calls(&*code, function, &blocks, operator);
    vessel mut last = -1;
    for i in 0..calls.len() {
        if calls[i] != mir::NONE {
            last = i;
        }
    }
    if last < 0 {
        return;
    }
    // The early block returns before the frame of the rite exists, and stays as it is for
    // that. So nothing can come to it, or to the first block, with what other turns made.
    vessel mut early_block = early(&*code, function, code[function + mir::PARAMETERS]);
    // Without an early block, later turns start with the first block itself.
    if is_first_used(&*code, function) || operator != mir::NONE && repeats_first(&*code, function) {
        early_block = mir::NONE;
    }
    vessel first_local = code[function + mir::FIRST_LOCAL];
    vessel first_temp = code[function + mir::FIRST_TEMP];
    inline::open_list(&mut *code, mir::LOCALS, mir::LOCAL_COUNT, first_local);
    inline::open_list(&mut *code, mir::TEMPS, mir::TEMP_COUNT, first_temp);
    code[mir::BLOCKS] = mir::NONE;
    code[mir::BLOCKS + 1] = mir::NONE;
    vessel mut made = mir::NONE;
    if operator != mir::NONE {
        made = mir::add_place(&mut *code, mir::LOCAL, mir::LOCALS, mir::LOCAL_COUNT, tissues::INT);
    }

    vessel first = blocks[0];
    vessel mut second = code[first + mir::YES];
    if second == early_block {
        second = code[first + mir::NO];
    }
    vessel mut start = mir::NONE;
    vessel mut leaves = early_block;
    if operator != mir::NONE && early_block == mir::NONE {
        add_start(&mut *code, operator, made, first);
    }
    for i in 0..blocks.len() {
        code[blocks[i] + mir::NEXT] = mir::NONE;
        mir::append(&mut *code, mir::BLOCKS, blocks[i]);
        if i == 0 && operator != mir::NONE && early_block != mir::NONE {
            start = add_start(&mut *code, operator, made, second);
        }
        if i == last && operator != mir::NONE && early_block != mir::NONE {
            leaves = add_leaves(&mut *code, function, early_block, operator, made);
        }
    }
    for i in 0..blocks.len() {
        if calls[i] != mir::NONE {
            jump_back(&mut *code, function, blocks[i], calls[i], operator, made, early_block, leaves);
        } else if operator != mir::NONE && blocks[i] != early_block && code[blocks[i] + mir::END] == mir::RETURN {
            gather_at_end(&mut *code, blocks[i], operator, made);
        }
        if i > 0 {
            redirect(&mut *code, blocks[i], early_block, leaves);
        }
    }
    if start != mir::NONE {
        redirect(&mut *code, first, second, start);
    }
    code[mir::CURRENT] = mir::NONE;
    code[function + mir::FIRST_LOCAL] = code[mir::LOCALS];
    code[function + mir::FIRST_TEMP] = code[mir::TEMPS];
    code[function + mir::FIRST_BLOCK] = code[mir::BLOCKS];
    inline::number_blocks(&mut *code, function);
}

/// Make loops of the last calls that rites have of themselves.
expose rite repeat_last_calls(code: &mut Vec[int]) {
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if calls_itself(&*code, function) && are_reusable(&*code, function) {
            repeat_in(&mut *code, function);
        }
        function = code[function + mir::NEXT];
    }
}

/* ------------------------------------------------------ tests before a call */

/// The rite with each number that calls itself and can return early, or else `NONE`.
rite find_early(code: &Vec[int]) -> Vec[int] {
    vessel mut found = Vec::new();
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        while found.len() <= code[function + mir::SYMBOL] {
            found.push(mir::NONE);
        }
        if calls_itself(code, function) && early(code, function, code[function + mir::PARAMETERS]) != mir::NONE {
            found[code[function + mir::SYMBOL]] = function;
        }
        function = code[function + mir::NEXT];
    }
    return found;
}

/// Whether the current block can test the arguments of a call, and the rows from `after` go
/// to another block. A counted value would live until the rite returns if two blocks used
/// it. Nothing needs a test if both of its values are constants.
rite can_test(code: &Vec[int], shared: &Vec[int], function: int, call: int, after: int) -> bool {
    for i in 0..code[call + mir::COUNT] {
        if tissues::is_counted(lifetimes::tissue_of(code, code[call + mir::VALUES + i])) {
            return false;
        }
    }
    vessel first = code[function + mir::FIRST_BLOCK];
    vessel test = after_loads(code, first);
    vessel left = passed(code, function, first, code[test + mir::VALUES], call);
    vessel right = passed(code, function, first, code[test + mir::VALUES + 1], call);
    if !frames::is_slot(code, left) && !frames::is_slot(code, right) {
        return false;
    }
    return inline::find_kept(code, shared, after).len() == 0;
}

/// Compare the arguments as the first block of the rite does, and only call it if it would
/// not return at once. The current block becomes a new one for the rows after the call.
rite add_test(code: &mut Vec[int], function: int, call: int) {
    vessel span = code[call + mir::SPAN];
    vessel here = code[mir::CURRENT];
    vessel first = code[function + mir::FIRST_BLOCK];
    vessel test = after_loads(&*code, first);
    vessel left = passed(&*code, function, first, code[test + mir::VALUES], call);
    vessel right = passed(&*code, function, first, code[test + mir::VALUES + 1], call);
    vessel answer = mir::add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissues::BOOL);
    vessel operator = code[test + mir::FIRST];
    vessel row = mir::emit(&mut *code, span, mir::BINARY, answer, operator, mir::NONE);
    mir::add_value(&mut *code, row, left);
    mir::add_value(&mut *code, row, right);

    vessel calls = mir::add_block(&mut *code);
    vessel returns = mir::add_block(&mut *code);
    vessel rest = mir::add_block(&mut *code);
    for at in mir::END..mir::CASES + 1 {
        code[rest + at] = code[here + at];
    }
    vessel early_block = early(&*code, function, code[function + mir::PARAMETERS]);
    if early_block == code[first + mir::YES] {
        mir::finish(&mut *code, mir::BRANCH, answer, returns, calls);
    } else {
        mir::finish(&mut *code, mir::BRANCH, answer, calls, returns);
    }

    code[call + mir::NEXT] = mir::NONE;
    mir::append(&mut *code, calls + mir::INSTRUCTIONS, call);
    vessel out = code[call + mir::OUT];
    if out != mir::NONE {
        vessel tissue_kind = code[out + mir::TISSUE];
        vessel result = mir::add_place(&mut *code, mir::LOCAL, mir::LOCALS, mir::LOCAL_COUNT, tissue_kind);
        vessel given = mir::add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissue_kind);
        code[call + mir::OUT] = given;
        code[mir::CURRENT] = calls;
        mir::emit(&mut *code, span, mir::STORE, mir::NONE, result, given);
        code[mir::CURRENT] = returns;
        vessel value = passed(&*code, function, early_block, code[early_block + mir::VALUE], call);
        mir::emit(&mut *code, span, mir::STORE, mir::NONE, result, value);
        code[mir::CURRENT] = rest;
        mir::emit(&mut *code, span, mir::LOAD, out, result, mir::NONE);
    }
    mir::end_block(&mut *code, calls, mir::JUMP, mir::NONE, rest, mir::NONE);
    mir::end_block(&mut *code, returns, mir::JUMP, mir::NONE, rest, mir::NONE);
    code[mir::CURRENT] = rest;
}

rite test_in(code: &mut Vec[int], tested: &Vec[int], function: int) {
    vessel shared = inline::find_shared(&*code, function);
    vessel mut total = inline::size(&*code, function);
    vessel first_local = code[function + mir::FIRST_LOCAL];
    vessel first_temp = code[function + mir::FIRST_TEMP];
    inline::open_list(&mut *code, mir::LOCALS, mir::LOCAL_COUNT, first_local);
    inline::open_list(&mut *code, mir::TEMPS, mir::TEMP_COUNT, first_temp);
    vessel mut block = code[function + mir::FIRST_BLOCK];
    code[mir::BLOCKS] = mir::NONE;
    code[mir::BLOCKS + 1] = mir::NONE;
    while block != mir::NONE {
        vessel next = code[block + mir::NEXT];
        code[block + mir::NEXT] = mir::NONE;
        mir::append(&mut *code, mir::BLOCKS, block);
        vessel mut row = code[block + mir::INSTRUCTIONS];
        code[block + mir::INSTRUCTIONS] = mir::NONE;
        code[block + mir::INSTRUCTIONS + 1] = mir::NONE;
        code[mir::CURRENT] = block;
        while row != mir::NONE {
            vessel after = code[row + mir::NEXT];
            vessel called = placement::callee(&*code, tested, row);
            if called != mir::NONE && total < inline::CALLER_INSTRUCTIONS && can_test(&*code, &shared, called, row, after) {
                add_test(&mut *code, called, row);
                total = total + TEST_INSTRUCTIONS;
            } else {
                vessel current = code[mir::CURRENT];
                code[row + mir::NEXT] = mir::NONE;
                mir::append(&mut *code, current + mir::INSTRUCTIONS, row);
            }
            row = after;
        }
        block = next;
    }
    code[mir::CURRENT] = mir::NONE;
    code[function + mir::FIRST_LOCAL] = code[mir::LOCALS];
    code[function + mir::FIRST_TEMP] = code[mir::TEMPS];
    inline::number_blocks(&mut *code, function);
}

/// Let the callers of rites that call themselves and often return at once find that out
/// before the call.
expose rite test_before_calls(code: &mut Vec[int]) {
    vessel tested = find_early(&*code);
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if inline::calls_small(&*code, &tested, function) {
            test_in(&mut *code, &tested, function);
        }
        function = code[function + mir::NEXT];
    }
}
