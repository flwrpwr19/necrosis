// Small rites inside the rites that call them, and rites that nothing calls.
//
// A small rite calls no rite itself, so what is copied never changes. In the runtime it can,
// and then has its own copies first. Its blocks go directly after the block with the call, and
// then comes a block with the rest of that one. There is no rest if the call was the last
// step of its rite and the copy has calls: it returns itself then, so that its last calls can
// still be jumps. Nothing lives longer than it did with the call.
//
// A copy must not leave a counted value in the caller: that needs a place in the frame,
// which every call of the caller clears and releases, even if it never gets to the copy.
// Thus the only counted values are options and records that then need no objects.

graft std::collections::Vec;
graft lifetimes;
graft mir;
graft placement;
graft tissues;

/// The largest rite that is copied.
fossil BLOCKS: int = 6;
fossil INSTRUCTIONS: int = 24;
/// The size at which a caller gets no more copies.
expose fossil CALLER_INSTRUCTIONS: int = 2000;

/* ------------------------------------------------------------- small rites */

/// The length of a list.
expose rite count(code: &Vec[int], list: int) -> int {
    vessel mut found = 0;
    vessel mut row = list;
    while row != mir::NONE {
        found = found + 1;
        row = code[row + mir::NEXT];
    }
    return found;
}

/// How many instructions a rite has.
expose rite size(code: &Vec[int], function: int) -> int {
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

/// Whether every counted value of a rite does without its object in a copy.
rite needs_no_object(code: &Vec[int], function: int) -> bool {
    vessel mut groups = Vec::new();
    vessel none = Vec::new();
    vessel locals = placement::find_places(code, &none, function, true, &mut groups);
    vessel mut local = code[function + mir::FIRST_LOCAL];
    while local != mir::NONE {
        if tissues::is_counted(code[local + mir::TISSUE]) && placement::is_refused(code, locals, local, &groups) {
            return false;
        }
        local = code[local + mir::NEXT];
    }
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            vessel out = code[row + mir::OUT];
            // Nothing counts the uses of a text of the program itself.
            if code[row + mir::OPERATION] != mir::STRING && is_counted_temporary(code, out) && placement::is_refused(code, locals, out, &groups) {
                return false;
            }
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    return true;
}

/// Whether a rite returns, and a copy of it leaves nothing to release in the caller.
rite can_copy(code: &Vec[int], function: int) -> bool {
    if !are_plain(code, code[function + mir::FIRST_LOCAL]) || !are_plain(code, code[function + mir::FIRST_TEMP]) {
        return false;
    }
    vessel mut returns = false;
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        if code[block + mir::END] == mir::RETURN {
            returns = true;
        }
        block = code[block + mir::NEXT];
    }
    return returns && needs_no_object(code, function);
}

/// Whether a rite can be copied, and has no more than these blocks and instructions.
rite fits(code: &Vec[int], function: int, blocks: int, instructions: int) -> bool {
    return count(code, code[function + mir::FIRST_BLOCK]) <= blocks && size(code, function) <= instructions && can_copy(code, function);
}

rite calls_rites(code: &Vec[int], function: int) -> bool {
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if code[row + mir::OPERATION] == mir::CALL_RITE {
                return true;
            }
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    return false;
}

rite is_small(code: &Vec[int], function: int) -> bool {
    return code[function + mir::IS_C] != 1 && !calls_rites(code, function) && fits(code, function, BLOCKS, INSTRUCTIONS);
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

/* -------------------------------------------------------------- the caller */

/// Whether a rite calls one that `small` has.
expose rite calls_small(code: &Vec[int], small: &Vec[int], function: int) -> bool {
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if placement::callee(code, small, row) != mir::NONE {
                return true;
            }
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    return false;
}

/// Put a list and its count in the header, so that more can be added to it.
expose rite open_list(code: &mut Vec[int], list: int, total: int, first: int) {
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
expose rite find_shared(code: &Vec[int], function: int) -> Vec[int] {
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

/* ------------------------------------------------------ the calls to copy */

// What is known of each call of a small rite.
fossil CALL: int = 0;
/// Whether it stays a call.
fossil STAYS: int = 1;
/// How many instructions a copy adds.
fossil ADDS: int = 2;
fossil SITE: int = 3;

// What is known of each counted value of a call.
fossil OF: int = 0;
fossil SLOT: int = 1;
/// Whether it only lives during the call, and is no argument or result.
fossil IS_AROUND: int = 2;
fossil VALUE: int = 3;

/// For each temporary, the place of its last use in the rite. A block has a place for each
/// instruction, and one for its end.
rite find_last_uses(code: &Vec[int], function: int, temporaries: int) -> Vec[int] {
    vessel mut last = Vec::new();
    for _ in 0..temporaries {
        last.push(-1);
    }
    vessel mut place = 0;
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            for i in 0..lifetimes::operand_count(code, row) {
                vessel value = lifetimes::operand(code, row, i);
                if value != mir::NONE {
                    last[code[value + mir::NUMBER]] = place;
                }
            }
            place = place + 1;
            row = code[row + mir::NEXT];
        }
        vessel value = code[block + mir::VALUE];
        if value != mir::NONE && code[value + mir::KIND] == mir::TEMP {
            last[code[value + mir::NUMBER]] = place;
        }
        place = place + 1;
        block = code[block + mir::NEXT];
    }
    return last;
}

rite add_value(values: &mut Vec[int], site: int, slot: int, is_around: int) {
    values.push(site);
    values.push(slot);
    values.push(is_around);
}

/// Note a call of a small rite, with the counted values that it takes, gives, and has around
/// it. The last ones are those of `made` with a use after it, and only they stay in `made`.
rite add_site(code: &Vec[int], called: int, row: int, place: int, last: &Vec[int], made: &mut Vec[int], sites: &mut Vec[int], values: &mut Vec[int]) {
    vessel site = sites.len();
    for i in 0..lifetimes::operand_count(code, row) {
        vessel value = lifetimes::operand(code, row, i);
        if is_counted_temporary(code, value) {
            add_value(&mut *values, site, value, 0);
        }
    }
    if is_counted_temporary(code, code[row + mir::OUT]) {
        add_value(&mut *values, site, code[row + mir::OUT], 0);
    }
    vessel mut around = 0;
    for i in 0..made.len() {
        vessel value = made[i];
        if last[code[value + mir::NUMBER]] > place {
            add_value(&mut *values, site, value, 1);
            made[around] = value;
            around = around + 1;
        }
    }
    while made.len() > around {
        made.pop();
    }
    sites.push(row);
    sites.push(0);
    // Each value around it is stored, loaded and released.
    sites.push(size(code, called) + code[row + mir::COUNT] + 3 * around);
}

/// Let every call stay that would leave a value with an object, until no other call has such
/// a value for that reason.
rite settle(code: &Vec[int], locals: int, groups: &mut Vec[int], sites: &mut Vec[int], values: &Vec[int]) {
    vessel mut is_done = false;
    while !is_done {
        is_done = true;
        for i in 0..values.len() / VALUE {
            vessel site = values[i * VALUE + OF];
            vessel slot = values[i * VALUE + SLOT];
            vessel needs_object = placement::is_refused(code, locals, slot, &*groups);
            if needs_object && sites[site + STAYS] == 0 {
                sites[site + STAYS] = 1;
                is_done = false;
            } else if !needs_object && sites[site + STAYS] == 1 && values[i * VALUE + IS_AROUND] == 0 {
                placement::refuse(code, locals, slot, &mut *groups);
                is_done = false;
            }
        }
    }
}

/// The calls of a rite to replace, in their order.
rite find_calls(code: &Vec[int], small: &Vec[int], shared: &Vec[int], function: int) -> Vec[int] {
    vessel last = find_last_uses(code, function, shared.len());
    vessel mut sites = Vec::new();
    vessel mut values = Vec::new();
    vessel mut place = 0;
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut made = Vec::new();
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            vessel called = placement::callee(code, small, row);
            if called != mir::NONE {
                add_site(code, called, row, place, &last, &mut made, &mut sites, &mut values);
            }
            vessel out = code[row + mir::OUT];
            if code[row + mir::OPERATION] != mir::STRING && is_counted_temporary(code, out) && shared[code[out + mir::NUMBER]] == 0 {
                made.push(out);
            }
            place = place + 1;
            row = code[row + mir::NEXT];
        }
        place = place + 1;
        block = code[block + mir::NEXT];
    }

    vessel mut groups = Vec::new();
    vessel locals = placement::find_places(code, small, function, false, &mut groups);
    settle(code, locals, &mut groups, &mut sites, &values);
    vessel mut total = size(code, function);
    for i in 0..sites.len() / SITE {
        if sites[i * SITE + STAYS] == 1 {
            // It adds nothing.
        } else if total < CALLER_INSTRUCTIONS {
            total = total + sites[i * SITE + ADDS];
        } else {
            sites[i * SITE + STAYS] = 1;
        }
    }
    settle(code, locals, &mut groups, &mut sites, &values);
    vessel mut calls = Vec::new();
    for i in 0..sites.len() / SITE {
        if sites[i * SITE + STAYS] == 0 {
            calls.push(sites[i * SITE + CALL]);
        }
    }
    return calls;
}

/* ------------------------------------------------- values around the call */

/// Let an instruction use another temporary.
expose rite rename(code: &mut Vec[int], row: int, old: int, new: int) {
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
expose rite find_kept(code: &Vec[int], shared: &Vec[int], after: int) -> Vec[int] {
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

/// What a value is in the copy.
expose rite moved(code: &Vec[int], temporaries: &Vec[int], value: int) -> int {
    if value != mir::NONE && code[value + mir::KIND] == mir::TEMP {
        return temporaries[code[value + mir::NUMBER]];
    }
    return value;
}

expose rite copy_row(code: &mut Vec[int], locals: &Vec[int], temporaries: &Vec[int], row: int) {
    vessel operation = code[row + mir::OPERATION];
    vessel span = code[row + mir::SPAN];
    vessel out = moved(&*code, temporaries, code[row + mir::OUT]);
    vessel mut first = code[row + mir::FIRST];
    vessel mut second = code[row + mir::SECOND];
    if operation == mir::LOAD || operation == mir::STORE || operation == mir::RELEASE {
        first = locals[code[first + mir::NUMBER]];
    } else if operation == mir::LOAD_REF {
        first = moved(&*code, temporaries, first);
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

expose rite copy_end(code: &mut Vec[int], blocks: &Vec[int], temporaries: &Vec[int], block: int) {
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
/// locals of the rite, and goes to `rest`. Without a rest, the caller returns that value there.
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
        if code[block + mir::END] == mir::RETURN && rest == mir::NONE {
            vessel mut value = mir::NONE;
            if result != mir::NONE {
                value = moved(&*code, &temporaries, code[block + mir::VALUE]);
            }
            mir::finish(&mut *code, mir::RETURN, value, mir::NONE, mir::NONE);
        } else if code[block + mir::END] == mir::RETURN {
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
    // The last calls of the copy have to stay the last ones of the caller, so that they become
    // jumps there too.
    vessel ends = calls_rites(&*code, function) && is_last(&*code, here, call) && are_plain(&*code, first_local);
    vessel out = code[call + mir::OUT];
    vessel mut result = mir::NONE;
    if ends {
        result = code[end_of(&*code, here) + mir::VALUE];
    } else if out != mir::NONE {
        vessel tissue_kind = code[out + mir::TISSUE];
        result = mir::add_place(&mut *code, mir::LOCAL, mir::LOCALS, mir::LOCAL_COUNT, tissue_kind);
    }

    vessel mut blocks = Vec::new();
    for _ in 0..count(&*code, code[function + mir::FIRST_BLOCK]) {
        blocks.push(mir::add_block(&mut *code));
    }
    if ends {
        mir::jump(&mut *code, blocks[0]);
        copy_blocks(&mut *code, function, span, &locals, &blocks, result, mir::NONE);
        return;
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

/// Number the blocks again. The other passes take the number for the place in the list.
expose rite number_blocks(code: &mut Vec[int], function: int) {
    vessel mut number = 0;
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        code[block + mir::BLOCK_NUMBER] = number;
        number = number + 1;
        block = code[block + mir::NEXT];
    }
}

rite inline_in(code: &mut Vec[int], small: &Vec[int], function: int) {
    vessel shared = find_shared(&*code, function);
    vessel calls = find_calls(&*code, small, &shared, function);
    if calls.len() == 0 {
        return;
    }
    vessel first_local = code[function + mir::FIRST_LOCAL];
    vessel first_temp = code[function + mir::FIRST_TEMP];
    open_list(&mut *code, mir::LOCALS, mir::LOCAL_COUNT, first_local);
    open_list(&mut *code, mir::TEMPS, mir::TEMP_COUNT, first_temp);
    vessel mut block = code[function + mir::FIRST_BLOCK];
    code[mir::BLOCKS] = mir::NONE;
    code[mir::BLOCKS + 1] = mir::NONE;
    vessel mut done = 0;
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
            if done < calls.len() && calls[done] == row {
                vessel called = placement::callee(&*code, small, row);
                replace(&mut *code, &shared, called, row);
                done = done + 1;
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
    number_blocks(&mut *code, function);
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

/* ------------------------------------------------------------- the runtime */

// The rites that count references have up to ten blocks, and most others call them.
fossil RUNTIME_BLOCKS: int = 10;

/// How many calls each rite has, by its number.
rite count_calls(code: &Vec[int], total: int) -> Vec[int] {
    vessel mut calls = Vec::new();
    for _ in 0..total {
        calls.push(0);
    }
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        vessel mut block = code[function + mir::FIRST_BLOCK];
        while block != mir::NONE {
            vessel mut row = code[block + mir::INSTRUCTIONS];
            while row != mir::NONE {
                if code[row + mir::OPERATION] == mir::CALL_RITE {
                    calls[code[row + mir::FIRST]] = calls[code[row + mir::FIRST]] + 1;
                }
                row = code[row + mir::NEXT];
            }
            block = code[block + mir::NEXT];
        }
        function = code[function + mir::NEXT];
    }
    return calls;
}

/// The block where a block goes without a choice, or the block itself.
rite end_of(code: &Vec[int], block: int) -> int {
    if code[block + mir::END] == mir::JUMP {
        return code[block + mir::YES];
    }
    return block;
}

rite returns_nothing(code: &Vec[int], block: int) -> bool {
    return code[end_of(code, block) + mir::VALUE] == mir::NONE;
}

/// Whether only the end of the rite comes after a call. In the runtime it becomes a jump.
rite is_last(code: &Vec[int], block: int, row: int) -> bool {
    vessel end = end_of(code, block);
    if code[row + mir::NEXT] != mir::NONE || code[end + mir::END] != mir::RETURN {
        return false;
    } else if end != block && code[end + mir::INSTRUCTIONS] != mir::NONE {
        return false;
    }
    return code[end + mir::VALUE] == mir::NONE || code[end + mir::VALUE] == code[row + mir::OUT];
}

/// Whether a rite needs a frame for its calls, once it has copies of those in `small` that
/// need none themselves. The last call of a copy is not the last one here if more comes after
/// the copy.
rite needs_frame(code: &Vec[int], small: &Vec[int], has_frame: &Vec[bool], function: int) -> bool {
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if code[row + mir::OPERATION] == mir::CALL_RITE && !is_last(code, block, row) {
                vessel called = code[row + mir::FIRST];
                if small[called] == mir::NONE || has_frame[called] || calls_rites(code, small[called]) {
                    return true;
                }
            }
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    return false;
}

/// Put copies into a rite, after all rites that it calls have theirs, and choose whether it is
/// copied itself. A rite that is not done yet is not in `small`, so its call stays, and rites
/// that call each other come to an end.
rite fill(code: &mut Vec[int], functions: &Vec[int], calls: &Vec[int], small: &mut Vec[int], has_frame: &mut Vec[bool], is_seen: &mut Vec[bool], function: int) {
    vessel number = code[function + mir::SYMBOL];
    if is_seen[number] {
        return;
    }
    is_seen[number] = true;
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if code[row + mir::OPERATION] == mir::CALL_RITE {
                vessel called = functions[code[row + mir::FIRST]];
                fill(&mut *code, functions, calls, &mut *small, &mut *has_frame, &mut *is_seen, called);
                // Even a result that nobody reads would come after the call.
                if is_last(&*code, block, row) && returns_nothing(&*code, block) {
                    code[row + mir::OUT] = mir::NONE;
                }
            }
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    // A rite without a frame often does the frequent case by itself, and jumps to another for
    // the rest. A copy of that one would make the frequent case save registers.
    vessel needs = needs_frame(&*code, &*small, &*has_frame, function);
    vessel mut chosen = Vec::new();
    for i in 0..small.len() {
        if needs || !has_frame[i] {
            chosen.push(small[i]);
        } else {
            chosen.push(mir::NONE);
        }
    }
    if calls_small(&*code, &chosen, function) {
        inline_in(&mut *code, &chosen, function);
    }
    has_frame[number] = needs;
    // The copy of a rite with one call takes the place of the rite, or of a call from C.
    if fits(&*code, function, RUNTIME_BLOCKS, INSTRUCTIONS) || calls[number] == 1 && can_copy(&*code, function) {
        small[number] = function;
    }
}

/// Copy rites of the runtime to where they are called. Others than in a program, these can
/// call rites themselves, and C can call them too.
expose rite runtime_rites(code: &mut Vec[int]) {
    vessel functions = by_symbol(&*code, false);
    vessel calls = count_calls(&*code, functions.len());
    vessel mut small = Vec::new();
    vessel mut has_frame = Vec::new();
    vessel mut is_seen = Vec::new();
    for _ in 0..functions.len() {
        small.push(mir::NONE);
        has_frame.push(false);
        is_seen.push(false);
    }
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        fill(&mut *code, &functions, &calls, &mut small, &mut has_frame, &mut is_seen, function);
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
/// The runtime has no entry, which is `mir::NONE`.
expose rite drop_unused(code: &mut Vec[int], entry: int) {
    vessel functions = by_symbol(&*code, false);
    vessel mut is_used = Vec::new();
    for _ in 0..functions.len() {
        is_used.push(false);
    }
    vessel mut pending = Vec::new();
    if entry != mir::NONE {
        reach(&*code, entry, &mut is_used, &mut pending);
    }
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
