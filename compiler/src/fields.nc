// The fields of vectors and queues in locals through a loop.
//
// An innermost loop that calls nothing but the operations here gets a block in front of it,
// which loads the fields of each collection that the loop uses. The operations then work on
// these locals, which can be in registers. Each change of a field is also written to memory
// at once, so that the object is right on every way out of the loop. What is left of the
// calls is on the side: an index without an item, and a push without room.
//
// Two names can be the same collection. After a change of one, the fields of all others with
// the same tissue are loaded again.

graft std::collections::Vec;
graft equals;
graft inline;
graft lifetimes;
graft loops;
graft mir;
graft ranges;
graft tissues;

// A collection of a loop, and the locals that the loop uses for it.
/// The local that the loop has it from, and 1 if that has a reference to it. The local never
/// changes in the loop.
fossil FROM: int = 0;
fossil IS_REFERENCE: int = 1;
fossil TISSUE: int = 2;
/// The local that has the object itself.
fossil OBJECT: int = 3;
/// The locals with the fields, or `mir::NONE` for those that the loop does not use.
fossil LENGTH: int = 4;
fossil CAPACITY: int = 5;
fossil ITEMS: int = 6;
fossil HEAD: int = 7;
fossil COLLECTION: int = 8;

// A loop.
fossil HEADER: int = 0;
/// The block in front of the header.
fossil ENTRY: int = 1;
/// The places of its first collection and behind its last one.
fossil FIRST: int = 2;
fossil END: int = 3;
fossil LOOP: int = 4;

fossil NOTHING: int = -1;
/// More than one instruction makes a temporary.
expose fossil MANY: int = -1;

/// The instruction that makes a temporary, and the number of the block with that.
expose fossil MAKER: int = 0;
expose fossil HOME: int = 1;
expose fossil TEMPORARY: int = 2;

/// A local that never changes in a loop, and whether it has a reference to a collection
/// or the collection itself.
tissue Origin {
    from: int,
    is_reference: int,
}

/* -------------------------------------------------------------- operations */

/// The operation on a collection of plain items that an instruction is, or `mir::NONE`.
rite operation_of(code: &Vec[int], row: int) -> int {
    vessel number = lifetimes::direct(code, row);
    if number == mir::NONE {
        return mir::NONE;
    }
    vessel tissue_kind = lifetimes::tissue_of(code, code[row + mir::VALUES]);
    vessel mut item = tissues::NOTHING;
    if tissues::is_queue(tissue_kind) {
        item = tissues::value(tissue_kind);
    } else {
        item = tissues::element(tissue_kind);
    }
    if equals::is_plain(item) {
        return number;
    }
    return mir::NONE;
}

rite uses_field(number: int, field: int) -> bool {
    vessel is_length = number == mir::RT_LEN || number == mir::RT_QUEUE_LEN;
    if field == LENGTH {
        return true;
    } else if field == ITEMS {
        return !is_length;
    }
    vessel is_queue = number == mir::RT_QUEUE_TAKE || number == mir::RT_QUEUE_PUSH;
    if field == CAPACITY {
        return is_queue || number == mir::RT_VEC_PUSH;
    }
    return is_queue;
}

/// How far a field is from the start of an object.
rite distance_of(tissue_kind: int, field: int) -> int {
    if tissues::is_queue(tissue_kind) {
        return match field {
            4 => 8,
            5 => 16,
            6 => 24,
            _ => 0,
        };
    }
    return match field {
        4 => 0,
        5 => 8,
        _ => 16,
    };
}

/// Whether a loop with this instruction can keep fields. No other instruction may call
/// anything, or change what is behind a reference. No vector may lose items here: `joined`
/// compares with the length from before the loop.
rite is_fit(code: &Vec[int], block: int, row: int) -> bool {
    vessel operation = code[row + mir::OPERATION];
    if operation == mir::BINARY {
        return !lifetimes::is_called(code[row + mir::FIRST], lifetimes::tissue_of(code, code[row + mir::VALUES]));
    } else if operation == mir::STORE {
        vessel tissue_kind = code[code[row + mir::FIRST] + mir::TISSUE];
        return !tissues::is_counted(tissue_kind) && !tissues::is_owner(tissue_kind);
    } else if operation == mir::LOAD || operation == mir::LOAD_REF {
        return !tissues::is_owner(code[code[row + mir::OUT] + mir::TISSUE]);
    } else if operation == mir::CALL {
        vessel number = operation_of(code, row);
        if number == mir::RT_QUEUE_TAKE {
            // Its answer is what the block ends with, and only the way with an item uses that.
            vessel spare = code[row + mir::NEXT];
            vessel is_last = spare != mir::NONE && code[spare + mir::OPERATION] == mir::SPARE && code[spare + mir::NEXT] == mir::NONE;
            return is_last && code[block + mir::END] == mir::BRANCH && code[block + mir::VALUE] == code[row + mir::OUT];
        }
        return number != mir::NONE;
    }
    return operation == mir::UNARY || operation == mir::MEMORY || operation == mir::SPARE || operation == mir::BORROW_LOCAL;
}

/* ------------------------------------------------------------------- loops */

expose rite filled(total: int, value: int) -> Vec[int] {
    vessel mut list = Vec::new();
    for _ in 0..total {
        list.push(value);
    }
    return list;
}

/// Find what makes each temporary of a rite, how many uses it has, and which locals something
/// takes a reference to.
expose rite look_at(code: &Vec[int], blocks: &Vec[int], makers: &mut Vec[int], uses: &mut Vec[int], borrowed: &mut Vec[int]) {
    for number in 0..blocks.len() {
        loops::count_block(code, blocks[number], 1, &mut *uses);
        vessel mut row = code[blocks[number] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            vessel out = code[row + mir::OUT];
            if out != mir::NONE {
                vessel slot = code[out + mir::NUMBER] * TEMPORARY;
                makers[slot + HOME] = number;
                if makers[slot + MAKER] == mir::NONE {
                    makers[slot + MAKER] = row;
                } else {
                    makers[slot + MAKER] = MANY;
                }
            }
            if code[row + mir::OPERATION] == mir::BORROW_LOCAL {
                borrowed[code[code[row + mir::FIRST] + mir::NUMBER]] = 1;
            }
            row = code[row + mir::NEXT];
        }
    }
}

/// The instruction in the loop that makes a temporary, if no other one does, or `mir::NONE`.
rite made(code: &Vec[int], makers: &Vec[int], inside: &Vec[int], value: int) -> int {
    if code[value + mir::KIND] != mir::TEMP {
        return mir::NONE;
    }
    vessel slot = code[value + mir::NUMBER] * TEMPORARY;
    vessel maker = makers[slot + MAKER];
    if maker == mir::NONE || maker == MANY || inside[makers[slot + HOME]] == 0 {
        return mir::NONE;
    }
    return maker;
}

/// Where a loop has a collection from, if that never changes. `changed` has a 1 for each
/// local that the loop changes, and a last one if a reference may lead to one of those.
rite origin(code: &Vec[int], makers: &Vec[int], inside: &Vec[int], changed: &Vec[int], value: int) -> Option[Origin] {
    vessel mut row = made(code, makers, inside, value);
    vessel mut is_reference = 0;
    if row != mir::NONE && code[row + mir::OPERATION] == mir::LOAD_REF {
        row = made(code, makers, inside, code[row + mir::FIRST]);
        if row != mir::NONE && code[row + mir::OPERATION] == mir::LOAD {
            is_reference = 1;
        } else if row != mir::NONE && code[row + mir::OPERATION] != mir::BORROW_LOCAL {
            row = mir::NONE;
        }
    } else if row != mir::NONE && code[row + mir::OPERATION] != mir::LOAD {
        row = mir::NONE;
    }
    if row == mir::NONE {
        return None;
    }
    vessel local = code[row + mir::FIRST];
    if changed[code[local + mir::NUMBER]] == 1 || is_reference == 1 && changed[changed.len() - 1] == 1 {
        return None;
    }
    return Some(Origin { from: local, is_reference: is_reference, });
}

/// The place of a collection among those from `first` on. A new one goes to the end.
rite place_of(held: &mut Vec[int], first: int, origin: &Origin, tissue_kind: int) -> int {
    vessel mut at = first;
    while at < held.len() {
        if held[at + FROM] == origin.from && held[at + IS_REFERENCE] == origin.is_reference {
            return at;
        }
        at = at + COLLECTION;
    }
    held.push(origin.from);
    held.push(origin.is_reference);
    held.push(tissue_kind);
    for _ in OBJECT..COLLECTION {
        held.push(mir::NONE);
    }
    return at;
}

/// Mark what a loop changes, as `origin` needs it. False if the loop has to stay as it is.
rite find_changed(code: &Vec[int], blocks: &Vec[int], borrowed: &Vec[int], members: &Vec[int], changed: &mut Vec[int]) -> bool {
    for at in 0..members.len() {
        vessel block = blocks[members[at]];
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if !is_fit(code, block, row) {
                return false;
            }
            if code[row + mir::OPERATION] == mir::STORE {
                vessel local = code[code[row + mir::FIRST] + mir::NUMBER];
                changed[local] = 1;
                if borrowed[local] == 1 {
                    changed[borrowed.len()] = 1;
                }
            }
            row = code[row + mir::NEXT];
        }
    }
    return true;
}

/// Give the locals that a loop changes their 0 in `changed` back, for the next loop.
rite forget_changed(code: &Vec[int], blocks: &Vec[int], members: &Vec[int], changed: &mut Vec[int]) {
    vessel reference = changed.len() - 1;
    changed[reference] = 0;
    for at in 0..members.len() {
        vessel mut row = code[blocks[members[at]] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if code[row + mir::OPERATION] == mir::STORE {
                changed[code[code[row + mir::FIRST] + mir::NUMBER]] = 0;
            }
            row = code[row + mir::NEXT];
        }
    }
}

/// Find the collections of a loop, and mark their fields that it uses. `places` gets the
/// place of the collection for each temporary that has one, and `uses` loses those uses.
/// False if the loop does more with one, or may have it from somewhere else on each turn.
rite find_collections(code: &Vec[int], blocks: &Vec[int], makers: &Vec[int], borrowed: &Vec[int], members: &Vec[int], inside: &Vec[int], changed: &mut Vec[int], uses: &mut Vec[int], places: &mut Vec[int], held: &mut Vec[int]) -> bool {
    if !find_changed(code, blocks, borrowed, members, &mut *changed) {
        return false;
    }
    vessel first = held.len();
    vessel mut counted = Vec::new();
    for i in 0..members.len() {
        vessel mut row = code[blocks[members[i]] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            vessel operation = operation_of(code, row);
            vessel out = code[row + mir::OUT];
            if operation != mir::NONE {
                vessel value = code[row + mir::VALUES];
                vessel from = match origin(code, makers, inside, &*changed, value) {
                    Some(found) => found,
                    None => return false,
                };
                vessel at = place_of(&mut *held, first, &from, code[value + mir::TISSUE]);
                for field in LENGTH..COLLECTION {
                    if uses_field(operation, field) {
                        held[at + field] = 1;
                    }
                }
                vessel slot = code[value + mir::NUMBER];
                places[slot] = at;
                uses[slot] = uses[slot] - 1;
            } else if out != mir::NONE && tissues::is_counted(code[out + mir::TISSUE]) {
                counted.push(code[out + mir::NUMBER]);
            }
            row = code[row + mir::NEXT];
        }
    }
    for i in 0..counted.len() {
        if uses[counted[i]] != 0 {
            return false;
        }
    }
    return held.len() > first;
}

/// Find the loops that can keep fields. `homes` gets the loop of each block that is in one.
rite find_loops(code: &mut Vec[int], blocks: &Vec[int], makers: &Vec[int], borrowed: &Vec[int], uses: &mut Vec[int], places: &mut Vec[int], held: &mut Vec[int], homes: &mut Vec[int]) -> Vec[int] {
    vessel total = blocks.len();
    vessel mut found = Vec::new();
    // How many operations on collections come before each block, and the last block that
    // goes back to it.
    vessel mut before = filled(total + 1, 0);
    vessel mut last = filled(total, NOTHING);
    for number in 0..total {
        vessel block = blocks[number];
        vessel mut operations = before[number];
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if operation_of(&*code, row) != mir::NONE {
                operations = operations + 1;
            }
            row = code[row + mir::NEXT];
        }
        before[number + 1] = operations;
        for i in 0..lifetimes::successor_count(&*code, block) {
            vessel to = lifetimes::successor(&*code, block, i);
            if to != mir::NONE && code[to + mir::BLOCK_NUMBER] <= number {
                last[code[to + mir::BLOCK_NUMBER]] = number;
            }
        }
    }
    vessel ways = loops::find_ways(&*code, blocks);
    vessel mut inside = Vec::new();
    vessel mut changed = filled(borrowed.len() + 1, 0);
    for header in 0..total {
        // Most loops without an operation need no closer look.
        if last[header] == NOTHING || before[last[header] + 1] == before[header] {
            continue;
        }
        vessel end = loops::find_loop(&*code, blocks, &ways, header, &mut inside);
        if end < 0 {
            continue;
        }
        vessel members = loops::list_members(&ways, header, end, &mut inside);
        vessel mut is_free = loops::has_no_loop(&*code, blocks, &members, &inside, blocks[header]);
        for i in 0..members.len() {
            if homes[members[i]] != NOTHING {
                is_free = false;
            }
        }
        vessel first = held.len();
        if is_free && find_collections(&*code, blocks, makers, borrowed, &members, &inside, &mut changed, &mut *uses, &mut *places, &mut *held) {
            for i in 0..members.len() {
                homes[members[i]] = found.len();
            }
            found.push(blocks[header]);
            found.push(mir::add(&mut *code, mir::CASES + 1));
            found.push(first);
            found.push(held.len());
        }
        forget_changed(&*code, blocks, &members, &mut changed);
        loops::leave(&members, &mut inside);
    }
    return found;
}

/// Let what goes to a header from outside of the loop go to the block in front of it.
rite enter(code: &mut Vec[int], blocks: &Vec[int], found: &Vec[int], homes: &Vec[int]) {
    vessel mut entries = filled(blocks.len(), mir::NONE);
    vessel mut at = 0;
    while at < found.len() {
        entries[code[found[at + HEADER] + mir::BLOCK_NUMBER]] = at + 1;
        at = at + LOOP;
    }
    for number in 0..blocks.len() {
        vessel block = blocks[number];
        for i in 0..lifetimes::successor_count(&*code, block) {
            vessel to = lifetimes::successor(&*code, block, i);
            if to != mir::NONE && entries[code[to + mir::BLOCK_NUMBER]] != mir::NONE {
                vessel into = entries[code[to + mir::BLOCK_NUMBER]] - 1;
                if homes[number] != into {
                    vessel mut place = block + mir::YES + i;
                    if i >= 2 {
                        place = code[block + mir::CASES] + 2 + (i - 2) * 2;
                    }
                    code[place] = found[into + ENTRY];
                }
            }
        }
    }
}

/* ------------------------------------------------------------------ fields */

rite load(code: &mut Vec[int], local: int) -> int {
    return loops::emit(&mut *code, mir::LOAD, local, mir::NONE, mir::NONE, tissues::INT);
}

rite store(code: &mut Vec[int], local: int, value: int) {
    mir::emit(&mut *code, mir::NONE, mir::STORE, mir::NONE, local, value);
}

rite new_local(code: &mut Vec[int]) -> int {
    return mir::add_place(&mut *code, mir::LOCAL, mir::LOCALS, mir::LOCAL_COUNT, tissues::INT);
}

rite calculate(code: &mut Vec[int], operator: int, left: int, right: int, tissue_kind: int) -> int {
    return loops::emit(&mut *code, mir::BINARY, operator, left, right, tissue_kind);
}

/// The object of a collection. Each block reads it again: a temporary of only one block shares
/// the place of the local, and needs no reference of its own.
rite object(code: &mut Vec[int], held: &Vec[int], at: int) -> int {
    return loops::emit(&mut *code, mir::LOAD, held[at + OBJECT], mir::NONE, mir::NONE, held[at + TISSUE]);
}

/// Write to memory: a place, a distance or index, and a value.
rite write(code: &mut Vec[int], kind: int, address: int, distance: int, value: int) {
    vessel row = mir::emit(&mut *code, mir::NONE, mir::MEMORY, mir::NONE, kind, mir::NONE);
    mir::add_value(&mut *code, row, address);
    mir::add_value(&mut *code, row, distance);
    mir::add_value(&mut *code, row, value);
}

/// Change a field in its local and in the object.
rite change(code: &mut Vec[int], held: &Vec[int], at: int, field: int, value: int) {
    store(&mut *code, held[at + field], value);
    vessel address = object(&mut *code, held, at);
    vessel distance = loops::number(&mut *code, distance_of(held[at + TISSUE], field));
    write(&mut *code, mir::WRITE, address, distance, value);
}

/// Load the fields of a collection from its object.
rite load_fields(code: &mut Vec[int], held: &Vec[int], at: int) {
    for field in LENGTH..COLLECTION {
        if held[at + field] != mir::NONE {
            vessel address = object(&mut *code, held, at);
            vessel distance = loops::number(&mut *code, distance_of(held[at + TISSUE], field));
            vessel value = loops::emit(&mut *code, mir::MEMORY, mir::READ, address, distance, tissues::INT);
            store(&mut *code, held[at + field], value);
        }
    }
}

/// After a change of one collection, load the fields of those that may be the same one.
rite load_others(code: &mut Vec[int], held: &Vec[int], first: int, end: int, changed: int) {
    vessel mut at = first;
    while at < end {
        if at != changed && held[at + TISSUE] == held[changed + TISSUE] {
            load_fields(&mut *code, held, at);
        }
        at = at + COLLECTION;
    }
}

/// Fill the block in front of a loop, which gets the objects and their fields.
rite fill_entry(code: &mut Vec[int], borrowed: &Vec[int], held: &mut Vec[int], first: int, end: int) {
    vessel mut at = first;
    while at < end {
        vessel from = held[at + FROM];
        if held[at + IS_REFERENCE] == 0 && borrowed[code[from + mir::NUMBER]] == 0 {
            held[at + OBJECT] = from;
        } else {
            // The object is behind a reference, and a local of its own can be in a register. It
            // is a number there, as the local does not keep it alive.
            vessel mut to = mir::LOAD;
            if held[at + IS_REFERENCE] == 0 {
                to = mir::BORROW_LOCAL;
            }
            vessel reference = loops::emit(&mut *code, to, from, mir::NONE, mir::NONE, tissues::INT);
            vessel address = loops::emit(&mut *code, mir::LOAD_REF, reference, mir::NONE, mir::NONE, tissues::INT);
            vessel own = new_local(&mut *code);
            store(&mut *code, own, address);
            held[at + OBJECT] = own;
        }
        for field in LENGTH..COLLECTION {
            if held[at + field] != mir::NONE {
                held[at + field] = new_local(&mut *code);
            }
        }
        load_fields(&mut *code, &*held, at);
        at = at + COLLECTION;
    }
}

/* -------------------------------------------------------------- operations */

/// A block that is not yet in the list.
rite new_block(code: &mut Vec[int]) -> int {
    return mir::add(&mut *code, mir::CASES + 1);
}

/// Put a block at the end of the list, and go on there.
rite start(code: &mut Vec[int], block: int) {
    mir::append(&mut *code, mir::BLOCKS, block);
    code[mir::CURRENT] = block;
}

/// Let the runtime do an operation, with the object as it is in memory.
rite let_runtime(code: &mut Vec[int], held: &Vec[int], at: int, row: int, out: int) {
    vessel address = object(&mut *code, held, at);
    vessel span = code[row + mir::SPAN];
    vessel number = code[row + mir::FIRST];
    vessel copy = mir::emit(&mut *code, span, mir::CALL, out, number, mir::BY_RUNTIME);
    mir::add_value(&mut *code, copy, address);
    for i in 1..code[row + mir::COUNT] {
        vessel value = code[row + mir::VALUES + i];
        mir::add_value(&mut *code, copy, value);
    }
}

/// Read or write an item. An index without one goes to a block from which the runtime does
/// not come back. `native` puts its code out of the way.
rite access(code: &mut Vec[int], held: &Vec[int], at: int, row: int) {
    vessel index = code[row + mir::VALUES + 1];
    vessel out = code[row + mir::OUT];
    vessel length = load(&mut *code, held[at + LENGTH]);
    vessel is_item = loops::emit(&mut *code, mir::MEMORY, mir::BELOW, index, length, tissues::BOOL);
    vessel inside = new_block(&mut *code);
    vessel outside = new_block(&mut *code);
    mir::finish(&mut *code, mir::BRANCH, is_item, inside, outside);

    start(&mut *code, outside);
    vessel mut unused = mir::NONE;
    if out != mir::NONE {
        vessel tissue_kind = code[out + mir::TISSUE];
        unused = mir::add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissue_kind);
    }
    let_runtime(&mut *code, held, at, row, unused);
    mir::finish(&mut *code, mir::NEVER, mir::NONE, mir::NONE, mir::NONE);

    start(&mut *code, inside);
    vessel items = load(&mut *code, held[at + ITEMS]);
    if operation_of(&*code, row) == mir::RT_VEC_SET {
        vessel value = code[row + mir::VALUES + 2];
        write(&mut *code, mir::WRITE_ITEM, items, index, value);
    } else {
        read_item(&mut *code, items, index, out);
    }
}

rite read_item(code: &mut Vec[int], items: int, index: int, out: int) {
    vessel read = mir::emit(&mut *code, mir::NONE, mir::MEMORY, out, mir::READ_ITEM, mir::NONE);
    mir::add_value(&mut *code, read, items);
    mir::add_value(&mut *code, read, index);
}

/// Add an item at the end. The runtime does it if there is no room, and gets more. Its block
/// comes last, so that what only the operation needs is not in use over the call. For the
/// same reason each block loads the fields again: that costs nothing, as such a temporary
/// shares the place of the local.
rite push(code: &mut Vec[int], held: &Vec[int], at: int, row: int) {
    vessel old = load(&mut *code, held[at + LENGTH]);
    vessel most = load(&mut *code, held[at + CAPACITY]);
    vessel is_full = calculate(&mut *code, mir::EQ, old, most, tissues::BOOL);
    vessel full = new_block(&mut *code);
    vessel room = new_block(&mut *code);
    vessel after = new_block(&mut *code);
    mir::finish(&mut *code, mir::BRANCH, is_full, full, room);

    start(&mut *code, room);
    vessel mut own = held[at + LENGTH];
    if held[at + HEAD] != mir::NONE {
        // The items go on at the start of the memory after its end.
        own = new_local(&mut *code);
        vessel head = load(&mut *code, held[at + HEAD]);
        vessel count = load(&mut *code, held[at + LENGTH]);
        vessel far = calculate(&mut *code, mir::ADD, head, count, tissues::INT);
        store(&mut *code, own, far);
        vessel place = load(&mut *code, own);
        vessel end = load(&mut *code, held[at + CAPACITY]);
        vessel is_past = calculate(&mut *code, mir::GE, place, end, tissues::BOOL);
        vessel past = new_block(&mut *code);
        vessel fits = new_block(&mut *code);
        mir::finish(&mut *code, mir::BRANCH, is_past, past, fits);
        start(&mut *code, past);
        vessel beyond = load(&mut *code, own);
        vessel size = load(&mut *code, held[at + CAPACITY]);
        vessel near = calculate(&mut *code, mir::SUB, beyond, size, tissues::INT);
        store(&mut *code, own, near);
        mir::jump(&mut *code, fits);
        start(&mut *code, fits);
    }
    vessel items = load(&mut *code, held[at + ITEMS]);
    vessel free = load(&mut *code, own);
    vessel value = code[row + mir::VALUES + 1];
    write(&mut *code, mir::WRITE_ITEM, items, free, value);
    vessel length = load(&mut *code, held[at + LENGTH]);
    vessel one = loops::number(&mut *code, 1);
    vessel longer = calculate(&mut *code, mir::ADD, length, one, tissues::INT);
    change(&mut *code, held, at, LENGTH, longer);
    mir::jump(&mut *code, after);

    start(&mut *code, full);
    let_runtime(&mut *code, held, at, row, mir::NONE);
    load_fields(&mut *code, held, at);
    mir::jump(&mut *code, after);

    start(&mut *code, after);
}

/// Take the first item out of a queue that has one, in a block of its own, and go on at `to`.
rite take(code: &mut Vec[int], held: &Vec[int], first: int, end: int, at: int, item: int, to: int) {
    vessel head = load(&mut *code, held[at + HEAD]);
    vessel items = load(&mut *code, held[at + ITEMS]);
    read_item(&mut *code, items, head, item);
    vessel one = loops::number(&mut *code, 1);
    vessel own = new_local(&mut *code);
    vessel next = calculate(&mut *code, mir::ADD, head, one, tissues::INT);
    store(&mut *code, own, next);
    vessel capacity = load(&mut *code, held[at + CAPACITY]);
    vessel is_past = calculate(&mut *code, mir::EQ, next, capacity, tissues::BOOL);
    vessel past = new_block(&mut *code);
    vessel fits = new_block(&mut *code);
    mir::finish(&mut *code, mir::BRANCH, is_past, past, fits);

    start(&mut *code, past);
    vessel zero = loops::number(&mut *code, 0);
    store(&mut *code, own, zero);
    mir::jump(&mut *code, fits);

    start(&mut *code, fits);
    vessel place = load(&mut *code, own);
    change(&mut *code, held, at, HEAD, place);
    vessel length = load(&mut *code, held[at + LENGTH]);
    vessel shorter = calculate(&mut *code, mir::SUB, length, one, tissues::INT);
    change(&mut *code, held, at, LENGTH, shorter);
    load_others(&mut *code, held, first, end, at);
    mir::jump(&mut *code, to);
}

/// Write a block of a loop again, with the operations on locals.
rite write_block(code: &mut Vec[int], held: &Vec[int], places: &Vec[int], first: int, end: int, block: int) {
    vessel kind = code[block + mir::END];
    vessel value = code[block + mir::VALUE];
    vessel mut yes = code[block + mir::YES];
    vessel no = code[block + mir::NO];
    vessel cases = code[block + mir::CASES];
    vessel mut row = code[block + mir::INSTRUCTIONS];
    code[block + mir::INSTRUCTIONS] = mir::NONE;
    code[block + mir::INSTRUCTIONS + 1] = mir::NONE;
    start(&mut *code, block);
    // The queue that the end of the block takes from, the item, and where that goes on.
    vessel mut taken = NOTHING;
    vessel mut item = mir::NONE;
    vessel to = yes;
    while row != mir::NONE {
        vessel mut next = code[row + mir::NEXT];
        code[row + mir::NEXT] = mir::NONE;
        vessel number = operation_of(&*code, row);
        vessel mut at = NOTHING;
        if number != mir::NONE {
            at = places[code[code[row + mir::VALUES] + mir::NUMBER]];
        }
        if number == mir::RT_INDEX || number == mir::RT_VEC_SET {
            access(&mut *code, held, at, row);
        } else if number == mir::RT_VEC_PUSH || number == mir::RT_QUEUE_PUSH {
            push(&mut *code, held, at, row);
            load_others(&mut *code, held, first, end, at);
        } else if number == mir::RT_QUEUE_TAKE {
            // The result is whether there is an item. `SPARE` is next, and then the end.
            taken = at;
            item = code[next + mir::OUT];
            next = mir::NONE;
            yes = new_block(&mut *code);
            vessel length = load(&mut *code, held[at + LENGTH]);
            vessel zero = loops::number(&mut *code, 0);
            vessel out = code[row + mir::OUT];
            vessel test = mir::emit(&mut *code, mir::NONE, mir::BINARY, out, mir::GT, mir::NONE);
            mir::add_value(&mut *code, test, length);
            mir::add_value(&mut *code, test, zero);
        } else {
            if number != mir::NONE {
                // Only a length is left.
                code[row + mir::OPERATION] = mir::LOAD;
                code[row + mir::FIRST] = held[at + LENGTH];
                code[row + mir::COUNT] = 0;
            }
            vessel current = code[mir::CURRENT];
            mir::append(&mut *code, current + mir::INSTRUCTIONS, row);
        }
        row = next;
    }
    vessel current = code[mir::CURRENT];
    code[current + mir::CASES] = cases;
    mir::finish(&mut *code, kind, value, yes, no);
    if taken != NOTHING {
        start(&mut *code, yes);
        take(&mut *code, held, first, end, taken, item, to);
    }
}

/* ------------------------------------------------------------------- rites */

rite hold_in(code: &mut Vec[int], function: int) {
    vessel blocks = loops::list_blocks(&*code, function);
    vessel temporaries = inline::count(&*code, code[function + mir::FIRST_TEMP]);
    vessel mut makers = filled(temporaries * TEMPORARY, mir::NONE);
    vessel mut uses = filled(temporaries, 0);
    vessel mut borrowed = filled(inline::count(&*code, code[function + mir::FIRST_LOCAL]), 0);
    look_at(&*code, &blocks, &mut makers, &mut uses, &mut borrowed);
    vessel mut places = filled(temporaries, NOTHING);
    vessel mut homes = filled(blocks.len(), NOTHING);
    vessel mut held = Vec::new();
    vessel found = find_loops(&mut *code, &blocks, &makers, &borrowed, &mut uses, &mut places, &mut held, &mut homes);
    if found.len() == 0 {
        return;
    }
    enter(&mut *code, &blocks, &found, &homes);
    vessel first_local = code[function + mir::FIRST_LOCAL];
    vessel first_temp = code[function + mir::FIRST_TEMP];
    inline::open_list(&mut *code, mir::LOCALS, mir::LOCAL_COUNT, first_local);
    inline::open_list(&mut *code, mir::TEMPS, mir::TEMP_COUNT, first_temp);
    code[mir::BLOCKS] = mir::NONE;
    code[mir::BLOCKS + 1] = mir::NONE;
    for number in 0..blocks.len() {
        vessel block = blocks[number];
        vessel home = homes[number];
        code[block + mir::NEXT] = mir::NONE;
        if home == NOTHING {
            mir::append(&mut *code, mir::BLOCKS, block);
            continue;
        }
        vessel first = found[home + FIRST];
        vessel end = found[home + END];
        if block == found[home + HEADER] {
            start(&mut *code, found[home + ENTRY]);
            fill_entry(&mut *code, &borrowed, &mut held, first, end);
            mir::jump(&mut *code, block);
        }
        write_block(&mut *code, &held, &places, first, end, block);
    }
    code[mir::CURRENT] = mir::NONE;
    vessel mut counts = Vec::new();
    ranges::drop_unused(&mut *code, &mut counts);
    code[function + mir::FIRST_LOCAL] = code[mir::LOCALS];
    code[function + mir::FIRST_TEMP] = code[mir::TEMPS];
    code[function + mir::FIRST_BLOCK] = code[mir::BLOCKS];
    inline::number_blocks(&mut *code, function);
}

/// Keep the fields of collections in locals through the innermost loops of all rites.
expose rite hold(code: &mut Vec[int]) {
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if code[code[function + mir::FIRST_BLOCK] + mir::END] != mir::EXTERN {
            hold_in(&mut *code, function);
        }
        function = code[function + mir::NEXT];
    }
}
