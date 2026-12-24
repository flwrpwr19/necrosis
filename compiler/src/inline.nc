// Small rites inside the rites that call them, and rites that nothing calls.
//
// A small rite calls no rite itself, so what is copied never changes. Its blocks go directly
// after the block with the call, and then comes a block with the rest of that one. Nothing
// lives longer than it did with the call.

graft std::collections::Vec;
graft lifetimes;
graft mir;
graft tissues;

/// The largest rite that is copied.
fossil BLOCKS: int = 6;
fossil INSTRUCTIONS: int = 24;
/// The size at which a caller gets no more copies.
fossil CALLER_INSTRUCTIONS: int = 2000;

/* ------------------------------------------------------------- small rites */

rite count(code: &Vec[int], list: int) -> int {
    vessel mut found = 0;
    vessel mut row = list;
    while row != mir::NONE {
        found = found + 1;
        row = code[row + mir::NEXT];
    }
    return found;
}

/// How many instructions a rite has.
rite size(code: &Vec[int], function: int) -> int {
    vessel mut found = 0;
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        found = found + count(code, code[block + mir::INSTRUCTIONS]);
        block = code[block + mir::NEXT];
    }
    return found;
}

/// Whether no slot of a list is an owner or has a reference.
rite are_plain(code: &Vec[int], list: int) -> bool {
    vessel mut row = list;
    while row != mir::NONE {
        vessel tissue_kind = code[row + mir::TISSUE];
        if tissues::is_owner(tissue_kind) || tissues::is_reference(tissue_kind) || tissue_kind == tissues::LOCAL_RECORD {
            return false;
        }
        row = code[row + mir::NEXT];
    }
    return true;
}

rite is_small(code: &Vec[int], function: int) -> bool {
    vessel first = code[function + mir::FIRST_BLOCK];
    if code[function + mir::IS_C] == 1 || count(code, first) > BLOCKS || size(code, function) > INSTRUCTIONS {
        return false;
    } else if !are_plain(code, code[function + mir::FIRST_LOCAL]) || !are_plain(code, code[function + mir::FIRST_TEMP]) {
        return false;
    }
    vessel mut returns = false;
    vessel mut block = first;
    while block != mir::NONE {
        if code[block + mir::END] == mir::RETURN {
            returns = true;
        }
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if code[row + mir::OPERATION] == mir::CALL_RITE {
                return false;
            }
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    return returns;
}

/// The rite with each number, or `mir::NONE` if there is none or it does not count.
rite by_symbol(code: &Vec[int], only_small: bool) -> Vec[int] {
    vessel mut found = Vec::new();
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        while found.len() <= code[function + mir::SYMBOL] {
            found.push(mir::NONE);
        }
        if !only_small || is_small(code, function) {
            found[code[function + mir::SYMBOL]] = function;
        }
        function = code[function + mir::NEXT];
    }
    return found;
}

/// The small rite that an instruction calls, or `mir::NONE`.
rite callee(code: &Vec[int], small: &Vec[int], row: int) -> int {
    if code[row + mir::OPERATION] == mir::CALL_RITE {
        return small[code[row + mir::FIRST]];
    }
    return mir::NONE;
}

/* -------------------------------------------------------------- the caller */

rite calls_small(code: &Vec[int], small: &Vec[int], function: int) -> bool {
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if callee(code, small, row) != mir::NONE {
                return true;
            }
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    return false;
}

/// Put a list and its count in the header, so that more can be added to it.
rite open_list(code: &mut Vec[int], list: int, total: int, first: int) {
    vessel mut end = first;
    while end != mir::NONE && code[end + mir::NEXT] != mir::NONE {
        end = code[end + mir::NEXT];
    }
    code[list] = first;
    code[list + 1] = end;
    code[total] = count(&*code, first);
}

rite is_counted_temporary(code: &Vec[int], value: int) -> bool {
    return value != mir::NONE && code[value + mir::KIND] == mir::TEMP && tissues::is_counted(code[value + mir::TISSUE]);
}

/// For each temporary, 1 if a block uses it that has not made it before.
rite find_shared(code: &Vec[int], function: int) -> Vec[int] {
    vessel mut homes = Vec::new();
    vessel mut shared = Vec::new();
    for _ in 0..count(code, code[function + mir::FIRST_TEMP]) {
        homes.push(mir::NONE);
        shared.push(0);
    }
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            for i in 0..lifetimes::operand_count(code, row) {
                vessel value = lifetimes::operand(code, row, i);
                if value != mir::NONE && homes[code[value + mir::NUMBER]] != block {
                    shared[code[value + mir::NUMBER]] = 1;
                }
            }
            if code[row + mir::OUT] != mir::NONE {
                homes[code[code[row + mir::OUT] + mir::NUMBER]] = block;
            }
            row = code[row + mir::NEXT];
        }
        vessel value = code[block + mir::VALUE];
        if value != mir::NONE && code[value + mir::KIND] == mir::TEMP && homes[code[value + mir::NUMBER]] != block {
            shared[code[value + mir::NUMBER]] = 1;
        }
        block = code[block + mir::NEXT];
    }
    return shared;
}

/* ------------------------------------------------- values around the call */

/// Let an instruction use another temporary.
rite rename(code: &mut Vec[int], row: int, old: int, new: int) {
    vessel operation = code[row + mir::OPERATION];
    if operation == mir::STRING {
        return;
    }
    if operation < mir::UNARY && code[row + mir::FIRST] == old {
        code[row + mir::FIRST] = new;
    }
    if (operation == mir::STORE || operation == mir::STORE_REF || operation == mir::UNARY) && code[row + mir::SECOND] == old {
        code[row + mir::SECOND] = new;
    }
    for i in 0..code[row + mir::COUNT] {
        if code[row + mir::VALUES + i] == old {
            code[row + mir::VALUES + i] = new;
        }
    }
}

/// The counted temporaries that the current block has made and still uses in the rows from
/// `after`, or at its end. One that other blocks use lives longer in any case, and nothing
/// counts the uses of a text of the program itself.
rite find_kept(code: &Vec[int], shared: &Vec[int], after: int) -> Vec[int] {
    vessel mut made = Vec::new();
    vessel mut row = code[code[mir::CURRENT] + mir::INSTRUCTIONS];
    while row != mir::NONE {
        vessel out = code[row + mir::OUT];
        if code[row + mir::OPERATION] != mir::STRING && is_counted_temporary(code, out) {
            vessel number = code[out + mir::NUMBER];
            if number >= shared.len() || shared[number] == 0 {
                made.push(out);
            }
        }
        row = code[row + mir::NEXT];
    }
    vessel mut kept = Vec::new();
    if made.len() == 0 {
        return kept;
    }
    vessel mut is_used = Vec::new();
    for _ in 0..code[mir::TEMP_COUNT] {
        is_used.push(false);
    }
    row = after;
    while row != mir::NONE {
        for i in 0..lifetimes::operand_count(code, row) {
            vessel value = lifetimes::operand(code, row, i);
            if value != mir::NONE {
                is_used[code[value + mir::NUMBER]] = true;
            }
        }
        row = code[row + mir::NEXT];
    }
    vessel value = code[code[mir::CURRENT] + mir::VALUE];
    if value != mir::NONE && code[value + mir::KIND] == mir::TEMP {
        is_used[code[value + mir::NUMBER]] = true;
    }
    for i in 0..made.len() {
        if is_used[code[made[i] + mir::NUMBER]] {
            kept.push(made[i]);
        }
    }
    return kept;
}

/// Read a local for the last time.
rite take(code: &mut Vec[int], span: int, out: int, local: int) {
    mir::emit(&mut *code, span, mir::LOAD, out, local, mir::NONE);
    if tissues::is_counted(code[local + mir::TISSUE]) {
        mir::emit(&mut *code, span, mir::RELEASE, mir::NONE, local, mir::NONE);
    }
}

/* ---------------------------------------------------------------- the copy */

/// New slots with the tissues of a list, by the numbers in that list.
rite copy_slots(code: &mut Vec[int], kind: int, list: int, total: int, first: int) -> Vec[int] {
    vessel mut copies = Vec::new();
    vessel mut row = first;
    while row != mir::NONE {
        vessel tissue_kind = code[row + mir::TISSUE];
        copies.push(mir::add_place(&mut *code, kind, list, total, tissue_kind));
        row = code[row + mir::NEXT];
    }
    return copies;
}

/// What a value of the callee is in the caller.
rite moved(code: &Vec[int], temporaries: &Vec[int], value: int) -> int {
    if value != mir::NONE && code[value + mir::KIND] == mir::TEMP {
        return temporaries[code[value + mir::NUMBER]];
    }
    return value;
}

rite copy_row(code: &mut Vec[int], locals: &Vec[int], temporaries: &Vec[int], row: int) {
    vessel operation = code[row + mir::OPERATION];
    vessel span = code[row + mir::SPAN];
    vessel out = moved(&*code, temporaries, code[row + mir::OUT]);
    vessel mut first = code[row + mir::FIRST];
    vessel mut second = code[row + mir::SECOND];
    if operation == mir::LOAD || operation == mir::STORE || operation == mir::RELEASE {
        first = locals[code[first + mir::NUMBER]];
    }
    if operation == mir::STORE || operation == mir::UNARY {
        second = moved(&*code, temporaries, second);
    }
    vessel copy = mir::emit(&mut *code, span, operation, out, first, second);
    for i in 0..code[row + mir::COUNT] {
        vessel mut value = code[row + mir::VALUES + i];
        // A text has places in a tome here.
        if operation != mir::STRING {
            value = moved(&*code, temporaries, value);
        }
        mir::add_value(&mut *code, copy, value);
    }
}

rite copy_end(code: &mut Vec[int], blocks: &Vec[int], temporaries: &Vec[int], block: int) {
    vessel kind = code[block + mir::END];
    vessel value = moved(&*code, temporaries, code[block + mir::VALUE]);
    vessel mut yes = code[block + mir::YES];
    vessel mut no = code[block + mir::NO];
    if yes != mir::NONE {
        yes = blocks[code[yes + mir::BLOCK_NUMBER]];
    }
    if no != mir::NONE {
        no = blocks[code[no + mir::BLOCK_NUMBER]];
    }
    if kind == mir::SWITCH {
        vessel cases = code[block + mir::CASES];
        vessel total = code[cases];
        vessel copy = mir::add(&mut *code, total * 2 + 1);
        code[copy] = total;
        for i in 0..total {
            code[copy + 1 + i * 2] = code[cases + 1 + i * 2];
            code[copy + 2 + i * 2] = blocks[code[code[cases + 2 + i * 2] + mir::BLOCK_NUMBER]];
        }
        vessel current = code[mir::CURRENT];
        code[current + mir::CASES] = copy;
    }
    mir::finish(&mut *code, kind, value, yes, no);
}

/// Copy the blocks of a small rite. Each return stores its value in `result`, releases the
/// locals of the rite, and goes to `rest`.
rite copy_blocks(code: &mut Vec[int], function: int, span: int, locals: &Vec[int], blocks: &Vec[int], result: int, rest: int) {
    vessel first_temp = code[function + mir::FIRST_TEMP];
    vessel temporaries = copy_slots(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, first_temp);
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        code[mir::CURRENT] = blocks[code[block + mir::BLOCK_NUMBER]];
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            copy_row(&mut *code, locals, &temporaries, row);
            row = code[row + mir::NEXT];
        }
        if code[block + mir::END] == mir::RETURN {
            vessel value = moved(&*code, &temporaries, code[block + mir::VALUE]);
            if result != mir::NONE && value != mir::NONE {
                mir::emit(&mut *code, span, mir::STORE, mir::NONE, result, value);
            }
            for i in 0..locals.len() {
                if tissues::is_counted(code[locals[i] + mir::TISSUE]) {
                    mir::emit(&mut *code, span, mir::RELEASE, mir::NONE, locals[i], mir::NONE);
                }
            }
            mir::jump(&mut *code, rest);
        } else {
            copy_end(&mut *code, blocks, &temporaries, block);
        }
        block = code[block + mir::NEXT];
    }
}

/// Put a small rite where the current block calls it. The rows after the call are not in the
/// block yet, and the current block becomes a new one for them.
rite replace(code: &mut Vec[int], shared: &Vec[int], function: int, call: int) {
    vessel span = code[call + mir::SPAN];
    vessel after = code[call + mir::NEXT];
    vessel here = code[mir::CURRENT];
    vessel kept = find_kept(&*code, shared, after);
    vessel mut places = Vec::new();
    vessel mut others = Vec::new();
    for i in 0..kept.len() {
        vessel old = kept[i];
        vessel tissue_kind = code[old + mir::TISSUE];
        vessel local = mir::add_place(&mut *code, mir::LOCAL, mir::LOCALS, mir::LOCAL_COUNT, tissue_kind);
        vessel new = mir::add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissue_kind);
        mir::emit(&mut *code, span, mir::STORE, mir::NONE, local, old);
        vessel mut row = after;
        while row != mir::NONE {
            rename(&mut *code, row, old, new);
            row = code[row + mir::NEXT];
        }
        if code[here + mir::VALUE] == old {
            code[here + mir::VALUE] = new;
        }
        places.push(local);
        others.push(new);
    }
    vessel first_local = code[function + mir::FIRST_LOCAL];
    vessel locals = copy_slots(&mut *code, mir::LOCAL, mir::LOCALS, mir::LOCAL_COUNT, first_local);
    for i in 0..code[call + mir::COUNT] {
        vessel value = code[call + mir::VALUES + i];
        mir::emit(&mut *code, span, mir::STORE, mir::NONE, locals[i], value);
    }
    vessel out = code[call + mir::OUT];
    vessel mut result = mir::NONE;
    if out != mir::NONE {
        vessel tissue_kind = code[out + mir::TISSUE];
        result = mir::add_place(&mut *code, mir::LOCAL, mir::LOCALS, mir::LOCAL_COUNT, tissue_kind);
    }

    vessel mut blocks = Vec::new();
    for _ in 0..count(&*code, code[function + mir::FIRST_BLOCK]) {
        blocks.push(mir::add_block(&mut *code));
    }
    vessel rest = mir::add_block(&mut *code);
    for at in mir::END..mir::CASES + 1 {
        code[rest + at] = code[here + at];
    }
    mir::jump(&mut *code, blocks[0]);
    copy_blocks(&mut *code, function, span, &locals, &blocks, result, rest);

    code[mir::CURRENT] = rest;
    if out != mir::NONE {
        take(&mut *code, span, out, result);
    }
    for i in 0..places.len() {
        take(&mut *code, span, others[i], places[i]);
    }
}

rite inline_in(code: &mut Vec[int], small: &Vec[int], function: int) {
    vessel shared = find_shared(&*code, function);
    vessel first_local = code[function + mir::FIRST_LOCAL];
    vessel first_temp = code[function + mir::FIRST_TEMP];
    open_list(&mut *code, mir::LOCALS, mir::LOCAL_COUNT, first_local);
    open_list(&mut *code, mir::TEMPS, mir::TEMP_COUNT, first_temp);
    vessel mut block = code[function + mir::FIRST_BLOCK];
    code[mir::BLOCKS] = mir::NONE;
    code[mir::BLOCKS + 1] = mir::NONE;
    vessel mut total = size(&*code, function);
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
            vessel called = callee(&*code, small, row);
            if called != mir::NONE && total < CALLER_INSTRUCTIONS {
                replace(&mut *code, &shared, called, row);
                total = total + size(&*code, called) + code[row + mir::COUNT];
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
    // The other passes take the number of a block for its place in the list.
    vessel mut number = 0;
    block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        code[block + mir::BLOCK_NUMBER] = number;
        number = number + 1;
        block = code[block + mir::NEXT];
    }
}

/// Copy small rites that call no rite themselves to where they are called.
expose rite small_rites(code: &mut Vec[int]) {
    vessel small = by_symbol(&*code, true);
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if calls_small(&*code, &small, function) {
            inline_in(&mut *code, &small, function);
        }
        function = code[function + mir::NEXT];
    }
}

/* ------------------------------------------------------------ unused rites */

rite reach(code: &Vec[int], function: int, is_used: &mut Vec[bool], pending: &mut Vec[int]) {
    vessel number = code[function + mir::SYMBOL];
    if !is_used[number] {
        is_used[number] = true;
        pending.push(function);
    }
}

/// Leave out every rite that neither `entry` nor C can reach. The others keep their numbers.
expose rite drop_unused(code: &mut Vec[int], entry: int) {
    vessel functions = by_symbol(&*code, false);
    vessel mut is_used = Vec::new();
    for _ in 0..functions.len() {
        is_used.push(false);
    }
    vessel mut pending = Vec::new();
    reach(&*code, entry, &mut is_used, &mut pending);
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if code[function + mir::IS_C] == 1 {
            reach(&*code, function, &mut is_used, &mut pending);
        }
        function = code[function + mir::NEXT];
    }
    while pending.len() > 0 {
        vessel from = match pending.pop() {
            Some(found) => found,
            None => entry,
        };
        vessel mut block = code[from + mir::FIRST_BLOCK];
        while block != mir::NONE {
            vessel mut row = code[block + mir::INSTRUCTIONS];
            while row != mir::NONE {
                if code[row + mir::OPERATION] == mir::CALL_RITE {
                    reach(&*code, functions[code[row + mir::FIRST]], &mut is_used, &mut pending);
                }
                row = code[row + mir::NEXT];
            }
            block = code[block + mir::NEXT];
        }
    }
    function = code[mir::FUNCTIONS];
    code[mir::FUNCTIONS] = mir::NONE;
    code[mir::FUNCTIONS + 1] = mir::NONE;
    while function != mir::NONE {
        vessel next = code[function + mir::NEXT];
        code[function + mir::NEXT] = mir::NONE;
        if is_used[code[function + mir::SYMBOL]] {
            mir::append(&mut *code, mir::FUNCTIONS, function);
        }
        function = next;
    }
}
