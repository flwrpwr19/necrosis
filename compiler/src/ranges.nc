// Bounds of vectors that are checked once before a loop instead of on each turn.
//
// An innermost loop that counts from `start` to `end` gets a copy in front of it, which
// reads and writes its items without a check. The blocks before the copy test the first and
// the last index of each access, and go to the original loop if one may not fit.
//
// No vector changes its length in such a loop, so its items stay where they are. The copy
// therefore uses an address that is calculated once for each vector and base.

graft std::collections::Vec;
graft inline;
graft lanes;
graft lifetimes;
graft loops;
graft mir;
graft tissues;

/// The fewest turns that are worth the tests.
fossil SHORTEST: int = 8;
/// Where a vector has its length and the address of its items, and the size of an item.
fossil VECTOR_LENGTH: int = 0;
fossil VECTOR_VALUES: int = 16;
fossil ITEM: int = 8;

/// The index `base + counter * step`, and the temporary that has the counter.
tissue Index {
    base: int,
    step: int,
    counter: int,
}

/// How to have a vector before the loop: `mir::NONE` and a temporary that has it already,
/// or the operation that reads it, and from where.
tissue Origin {
    operation: int,
    from: int,
}

/* ---------------------------------------------------------- before the loop */

/// Take an index apart. Its parts may wrap: the sum is still the index in the numbers of 64
/// bits, and the tests keep the sum itself from it.
rite index(code: &mut Vec[int], known: &mut Vec[int], counted: &Vec[int], value: int) -> Option[Index] {
    vessel same = loops::fixed(&mut *code, &mut *known, counted, value);
    if same != mir::NONE {
        return Some(Index { base: same, step: loops::number(&mut *code, 0), counter: mir::NONE, });
    }
    vessel row = loops::made(&*code, counted, value);
    vessel operator = code[row + mir::FIRST];
    if code[row + mir::OPERATION] == mir::LOAD && operator == counted[loops::COUNTER] && !loops::is_late(&*code, counted, value) {
        return Some(Index { base: loops::number(&mut *code, 0), step: loops::number(&mut *code, 1), counter: value, });
    } else if code[row + mir::OPERATION] != mir::BINARY || code[value + mir::TISSUE] != tissues::INT {
        return None;
    }
    vessel one = code[row + mir::VALUES];
    vessel other = code[row + mir::VALUES + 1];
    vessel left = index(&mut *code, &mut *known, counted, one)?;
    vessel right = index(&mut *code, &mut *known, counted, other)?;
    vessel counter = if left.counter != mir::NONE {
        left.counter
    } else {
        right.counter
    };
    if operator == mir::ADD || operator == mir::SUB {
        vessel base = loops::binary(&mut *code, &mut *known, operator, left.base, right.base);
        vessel step = loops::binary(&mut *code, &mut *known, operator, left.step, right.step);
        return Some(Index { base: base, step: step, counter: counter, });
    } else if operator == mir::MUL && (loops::is_number(&*code, left.step, 0) || loops::is_number(&*code, right.step, 0)) {
        vessel mut factor = right.base;
        vessel mut base = left.base;
        vessel mut step = left.step;
        if !loops::is_number(&*code, right.step, 0) {
            factor = left.base;
            base = right.base;
            step = right.step;
        }
        base = loops::binary(&mut *code, &mut *known, mir::MUL, base, factor);
        step = loops::binary(&mut *code, &mut *known, mir::MUL, step, factor);
        return Some(Index { base: base, step: step, counter: counter, });
    }
    return None;
}

/// The greatest number that an index can be because the loop masks its bits, which also keeps
/// it from being less than zero. -1 if no mask says that.
rite mask(code: &Vec[int], counted: &Vec[int], value: int) -> int {
    vessel row = loops::made(code, counted, value);
    if row == mir::NONE || code[row + mir::OPERATION] != mir::BINARY || code[row + mir::FIRST] != mir::AND {
        return -1;
    }
    for i in 0..2 {
        vessel operand = code[row + mir::VALUES + i];
        if loops::is_constant(code, operand) && code[operand + mir::NUMBER] >= 0 && !loops::is_large(code, operand) {
            return code[operand + mir::NUMBER];
        }
    }
    return -1;
}

/// Go on to a new block if the comparison holds, and to the loop with its checks if not.
/// False if it never holds.
rite require(code: &mut Vec[int], known: &mut Vec[int], header: int, operator: int, left: int, right: int) -> bool {
    if loops::is_constant(&*code, left) && loops::is_constant(&*code, right) {
        vessel first = code[left + mir::NUMBER];
        vessel second = code[right + mir::NUMBER];
        if operator == mir::LT {
            return first < second;
        } else if operator == mir::LE {
            return first <= second;
        }
        return first >= second;
    }
    if loops::recall(&*code, &*known, mir::BINARY, operator, left, right) == mir::NONE {
        vessel holds = loops::compute(&mut *code, &mut *known, mir::BINARY, operator, left, right, tissues::BOOL);
        vessel next = mir::add_block(&mut *code);
        mir::finish(&mut *code, mir::BRANCH, holds, next, header);
        code[mir::CURRENT] = next;
    }
    return true;
}

/// How to have the vector of an access before the loop.
rite origin(code: &mut Vec[int], known: &mut Vec[int], counted: &Vec[int], vector: int) -> Option[Origin] {
    vessel row = loops::made(&*code, counted, vector);
    if row == mir::NONE {
        return Some(Origin { operation: mir::NONE, from: vector, });
    }
    vessel first = code[row + mir::FIRST];
    if code[row + mir::OPERATION] == mir::LOAD && !loops::is_changed(&*code, counted, first) {
        return Some(Origin { operation: mir::LOAD, from: first, });
    } else if code[row + mir::OPERATION] == mir::LOAD_REF && counted[loops::CHANGES_BORROWED] == 0 {
        vessel reference = loops::fixed(&mut *code, &mut *known, counted, first);
        if reference != mir::NONE {
            return Some(Origin { operation: mir::LOAD_REF, from: reference, });
        }
    }
    return None;
}

/// What a vector has at a distance. It is read again in each block that needs it, because a
/// counted temporary of two blocks lives too long.
rite part(code: &mut Vec[int], known: &mut Vec[int], vector: int, origin: &Origin, distance: int) -> int {
    vessel place = loops::number(&mut *code, distance);
    // The place of a value in `known` has no number that is an operation.
    vessel operation = -1 - origin.operation;
    vessel mut result = loops::recall(&*code, &*known, operation, origin.from, place, mir::NONE);
    if result == mir::NONE {
        vessel mut from = origin.from;
        if origin.operation != mir::NONE {
            vessel tissue_kind = code[vector + mir::TISSUE];
            from = loops::emit(&mut *code, origin.operation, from, mir::NONE, mir::NONE, tissue_kind);
        }
        result = loops::emit(&mut *code, mir::MEMORY, mir::READ, from, place, tissues::INT);
        loops::remember(&mut *known, operation, origin.from, place, mir::NONE, result);
    }
    return result;
}

/// Test the first and the last index of an access. False if it has to keep its check.
rite check(code: &mut Vec[int], known: &mut Vec[int], header: int, vector: int, origin: &Origin, index: &Index, first: int, last: int) -> bool {
    if loops::is_large(&*code, index.base) || loops::is_large(&*code, index.step) {
        return false;
    }
    vessel least = loops::number(&mut *code, -loops::LIMIT);
    vessel most = loops::number(&mut *code, loops::LIMIT);
    require(&mut *code, &mut *known, header, mir::GE, index.base, least);
    require(&mut *code, &mut *known, header, mir::LE, index.base, most);
    require(&mut *code, &mut *known, header, mir::GE, index.step, least);
    require(&mut *code, &mut *known, header, mir::LE, index.step, most);
    vessel zero = loops::number(&mut *code, 0);
    vessel far = loops::binary(&mut *code, &mut *known, mir::MUL, last, index.step);
    vessel near = loops::binary(&mut *code, &mut *known, mir::MUL, first, index.step);
    vessel at_last = loops::binary(&mut *code, &mut *known, mir::ADD, index.base, far);
    vessel at_first = loops::binary(&mut *code, &mut *known, mir::ADD, index.base, near);
    vessel is_known = loops::is_constant(&*code, index.step);
    vessel goes_down = is_known && code[index.step + mir::NUMBER] < 0;
    if !goes_down && !require(&mut *code, &mut *known, header, mir::GE, at_first, zero) {
        return false;
    }
    if (goes_down || !is_known) && !require(&mut *code, &mut *known, header, mir::GE, at_last, zero) {
        return false;
    }
    vessel length = part(&mut *code, &mut *known, vector, origin, VECTOR_LENGTH);
    if !goes_down {
        require(&mut *code, &mut *known, header, mir::LT, at_last, length);
    }
    if goes_down || !is_known {
        require(&mut *code, &mut *known, header, mir::LT, at_first, length);
    }
    return true;
}

/// The index of an access, where one with a mask is a counter itself.
rite item_index(code: &mut Vec[int], known: &mut Vec[int], counted: &Vec[int], item: int, masked: int) -> Option[Index] {
    if masked >= 0 {
        return Some(Index { base: loops::number(&mut *code, 0), step: loops::number(&mut *code, 1), counter: item, });
    }
    return index(&mut *code, &mut *known, counted, item);
}

/// Whether an instruction checks an index to read or write an item that is not counted.
rite is_access(code: &Vec[int], row: int) -> bool {
    vessel number = lifetimes::direct(code, row);
    if number != mir::RT_INDEX && number != mir::RT_VEC_SET {
        return false;
    }
    vessel element = tissues::element(code[code[row + mir::VALUES] + mir::TISSUE]);
    return element == tissues::INT || element == tissues::FLOAT || element == tissues::BOOL || element == tissues::CHAR;
}

/// Write the blocks before the copy, and give the accesses that lose their check. The last
/// block is the current one then, and has no end.
rite test(code: &mut Vec[int], known: &mut Vec[int], counted: &Vec[int], blocks: &Vec[int], members: &Vec[int]) -> Vec[int] {
    vessel mut trusted = Vec::new();
    vessel header = counted[loops::HEADER];
    code[mir::CURRENT] = mir::add_block(&mut *code);
    vessel end = loops::fixed(&mut *code, &mut *known, counted, counted[loops::END]);
    vessel limit = loops::number(&mut *code, loops::LIMIT);
    if end == mir::NONE || !require(&mut *code, &mut *known, header, mir::LE, end, limit) {
        return trusted;
    }
    vessel first = loops::compute(&mut *code, &mut *known, mir::LOAD, counted[loops::COUNTER], mir::NONE, mir::NONE, tissues::INT);
    vessel least = loops::number(&mut *code, -loops::LIMIT);
    vessel shortest = loops::number(&mut *code, SHORTEST);
    require(&mut *code, &mut *known, header, mir::GE, first, least);
    require(&mut *code, &mut *known, header, mir::LT, first, end);
    vessel turns = loops::binary(&mut *code, &mut *known, mir::SUB, end, first);
    require(&mut *code, &mut *known, header, mir::GE, turns, shortest);
    vessel one = loops::number(&mut *code, 1);
    vessel last = loops::binary(&mut *code, &mut *known, mir::SUB, end, one);

    vessel mut rows = Vec::new();
    vessel mut origins = Vec::new();
    vessel mut indexes = Vec::new();
    for at in 0..members.len() {
        // The header also runs with the counter at the end.
        vessel mut row = mir::NONE;
        if blocks[members[at]] != header {
            row = code[blocks[members[at]] + mir::INSTRUCTIONS];
        }
        while row != mir::NONE {
            if is_access(&*code, row) {
                vessel vector = code[row + mir::VALUES];
                vessel item = code[row + mir::VALUES + 1];
                // What a mask gives counts like a counter from zero to the mask.
                vessel masked = mask(&*code, counted, item);
                vessel mut first_item = first;
                vessel mut last_item = last;
                if masked >= 0 {
                    first_item = loops::number(&mut *code, 0);
                    last_item = loops::number(&mut *code, masked);
                }
                match origin(&mut *code, &mut *known, counted, vector) {
                    Some(from) => match item_index(&mut *code, &mut *known, counted, item, masked) {
                        Some(place) => {
                            if check(&mut *code, &mut *known, header, vector, &from, &place, first_item, last_item) {
                                rows.push(row);
                                origins.push(from);
                                indexes.push(place);
                            }
                        },
                        None => {},
                    },
                    None => {},
                }
            }
            row = code[row + mir::NEXT];
        }
    }

    vessel size = loops::number(&mut *code, ITEM);
    for i in 0..rows.len() {
        vessel vector = code[rows[i] + mir::VALUES];
        vessel items = part(&mut *code, &mut *known, vector, &origins[i], VECTOR_VALUES);
        vessel distance = loops::binary(&mut *code, &mut *known, mir::MUL, indexes[i].base, size);
        trusted.push(rows[i]);
        trusted.push(loops::binary(&mut *code, &mut *known, mir::ADD, items, distance));
        trusted.push(indexes[i].step);
        trusted.push(indexes[i].counter);
    }
    return trusted;
}

/* ---------------------------------------------------------------- the copy */

/// Read or write an item at an address, without a check.
rite trust(code: &mut Vec[int], temporaries: &Vec[int], trusted: &Vec[int], at: int) {
    vessel row = trusted[at];
    vessel step = trusted[at + 2];
    vessel counter = inline::moved(&*code, temporaries, trusted[at + 3]);
    vessel out = inline::moved(&*code, temporaries, code[row + mir::OUT]);
    vessel writes = lifetimes::direct(&*code, row) == mir::RT_VEC_SET;
    vessel mut operation = mir::READ_ITEM;
    vessel mut place = counter;
    if loops::is_number(&*code, step, 0) {
        operation = mir::READ;
        place = step;
    } else if !loops::is_number(&*code, step, 1) {
        place = loops::emit(&mut *code, mir::BINARY, mir::MUL, counter, step, tissues::INT);
    }
    if writes {
        operation = if operation == mir::READ {
            mir::WRITE
        } else {
            mir::WRITE_ITEM
        };
    }
    vessel value = inline::moved(&*code, temporaries, code[row + mir::VALUES + code[row + mir::COUNT] - 1]);
    vessel span = code[row + mir::SPAN];
    vessel copy = mir::emit(&mut *code, span, mir::MEMORY, out, operation, mir::NONE);
    mir::add_value(&mut *code, copy, trusted[at + 1]);
    mir::add_value(&mut *code, copy, place);
    if writes {
        mir::add_value(&mut *code, copy, value);
    }
}

/// Append the copy of the loop. The current block goes to it. `targets`, `temporaries` and
/// `locals` have each block, temporary and local of the rite at its number, before and after
/// this.
rite copy(code: &mut Vec[int], counted: &Vec[int], blocks: &Vec[int], members: &Vec[int], trusted: &Vec[int], targets: &mut Vec[int], temporaries: &mut Vec[int], locals: &Vec[int]) {
    // The numbers of the first and the last temporary that the loop makes.
    vessel mut lowest = temporaries.len();
    vessel mut highest = -1;
    for at in 0..members.len() {
        targets[members[at]] = mir::add_block(&mut *code);
        vessel mut row = code[blocks[members[at]] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            vessel out = code[row + mir::OUT];
            if out != mir::NONE && code[out + mir::NUMBER] < lowest {
                lowest = code[out + mir::NUMBER];
            }
            if out != mir::NONE && code[out + mir::NUMBER] > highest {
                highest = code[out + mir::NUMBER];
            }
            row = code[row + mir::NEXT];
        }
    }
    vessel mut replaced = Vec::new();
    for number in lowest..highest + 1 {
        vessel slot = temporaries[number];
        if loops::made(&*code, counted, slot) != mir::NONE {
            vessel tissue_kind = code[slot + mir::TISSUE];
            temporaries[number] = mir::add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissue_kind);
            replaced.push(slot);
        }
    }
    vessel top = code[counted[loops::HEADER] + mir::BLOCK_NUMBER];
    mir::jump(&mut *code, targets[top]);
    vessel mut done = 0;
    for at in 0..members.len() {
        vessel block = blocks[members[at]];
        code[mir::CURRENT] = targets[members[at]];
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if done < trusted.len() && trusted[done] == row {
                trust(&mut *code, &*temporaries, trusted, done);
                done = done + loops::TRUSTED;
            } else {
                inline::copy_row(&mut *code, locals, &*temporaries, row);
            }
            row = code[row + mir::NEXT];
        }
        inline::copy_end(&mut *code, &*targets, &*temporaries, block);
    }
    for at in 0..members.len() {
        targets[members[at]] = blocks[members[at]];
    }
    for i in 0..replaced.len() {
        temporaries[code[replaced[i] + mir::NUMBER]] = replaced[i];
    }
}

/// Whether nothing notices if an instruction is gone whose result has no use.
rite is_pure(code: &Vec[int], row: int) -> bool {
    vessel operation = code[row + mir::OPERATION];
    if operation == mir::BINARY {
        return code[row + mir::FIRST] != mir::DIV && code[row + mir::FIRST] != mir::REM;
    }
    return operation == mir::LOAD || operation == mir::LOAD_REF || operation == mir::UNARY || operation == mir::MEMORY && code[row + mir::OUT] != mir::NONE;
}

/// Drop what the new blocks calculate for no use, such as the indexes of the checks that are
/// gone. The new blocks are those in the header of the code. `uses` has how many uses each
/// temporary has in the other blocks, and gets those in the new ones.
expose rite drop_unused(code: &mut Vec[int], uses: &mut Vec[int]) {
    for _ in uses.len()..code[mir::TEMP_COUNT] {
        uses.push(0);
    }
    vessel mut block = code[mir::BLOCKS];
    while block != mir::NONE {
        loops::count_block(&*code, block, 1, &mut *uses);
        block = code[block + mir::NEXT];
    }
    vessel mut again = true;
    while again {
        again = false;
        block = code[mir::BLOCKS];
        while block != mir::NONE {
            vessel mut row = code[block + mir::INSTRUCTIONS];
            code[block + mir::INSTRUCTIONS] = mir::NONE;
            code[block + mir::INSTRUCTIONS + 1] = mir::NONE;
            while row != mir::NONE {
                vessel next = code[row + mir::NEXT];
                vessel out = code[row + mir::OUT];
                if is_pure(&*code, row) && uses[code[out + mir::NUMBER]] == 0 {
                    loops::count_uses(&*code, row, -1, &mut *uses);
                    again = true;
                } else {
                    code[row + mir::NEXT] = mir::NONE;
                    mir::append(&mut *code, block + mir::INSTRUCTIONS, row);
                }
                row = next;
            }
            block = code[block + mir::NEXT];
        }
    }
}

/// Let what goes to a header from outside of its loop go to the tests. `entries` has the first
/// block of the tests for each header that has some. `homes` has the number of the header for
/// each block of such a loop, of its tests and of its copy.
rite enter(code: &mut Vec[int], function: int, entries: &Vec[int], homes: &Vec[int]) {
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        for i in 0..lifetimes::successor_count(&*code, block) {
            vessel to = lifetimes::successor(&*code, block, i);
            if to != mir::NONE {
                vessel header = code[to + mir::BLOCK_NUMBER];
                if entries[header] != mir::NONE && homes[code[block + mir::BLOCK_NUMBER]] != header {
                    vessel mut place = block + mir::YES + i;
                    if i >= 2 {
                        place = code[block + mir::CASES] + 2 + (i - 2) * 2;
                    }
                    code[place] = entries[header];
                }
            }
        }
        block = code[block + mir::NEXT];
    }
}

/// The numbers of the blocks that may be the header of a loop that counts. The first block of
/// a rite has none in front of it.
rite find_headers(code: &Vec[int], blocks: &Vec[int]) -> Vec[int] {
    vessel mut headers = Vec::new();
    for number in 1..blocks.len() {
        if loops::condition(code, blocks[number]) != mir::NONE {
            headers.push(number);
        }
    }
    return headers;
}

/// Put tests and a copy between the header of each loop that allows it and the block before.
///
/// All loops are looked up in the rite as it was. What one of them gets changes nothing for
/// the others: no two innermost loops share a block, and a copy makes temporaries of its own.
/// It uses others only where the loop does too.
rite check_loops(code: &mut Vec[int], function: int, blocks: &Vec[int], headers: &Vec[int]) {
    vessel ways = loops::find_ways(&*code, blocks);
    vessel mut uses = loops::find_uses(&*code, function, blocks);
    vessel borrowed = loops::find_borrowed(&*code, function);
    vessel mut counted = loops::make_room(&uses, &borrowed);
    vessel mut inside = Vec::new();
    vessel mut targets = loops::list(&*code, code[function + mir::FIRST_BLOCK]);
    vessel mut temporaries = loops::list(&*code, code[function + mir::FIRST_TEMP]);
    vessel locals = loops::list(&*code, code[function + mir::FIRST_LOCAL]);
    vessel mut entries = Vec::new();
    vessel mut homes = Vec::new();
    for _ in 0..blocks.len() {
        entries.push(mir::NONE);
        homes.push(-1);
    }
    vessel first_temp = code[function + mir::FIRST_TEMP];
    inline::open_list(&mut *code, mir::TEMPS, mir::TEMP_COUNT, first_temp);
    // The new blocks get the numbers behind the old ones, as places in `homes`.
    code[mir::BLOCK_COUNT] = blocks.len();
    for i in 0..headers.len() {
        vessel header = blocks[headers[i]];
        vessel members = loops::find(&*code, header, blocks, &ways, &mut uses, &borrowed, &mut inside, &mut counted);
        if members.len() == 0 {
            continue;
        }
        vessel last_temp = code[mir::TEMPS + 1];
        vessel temp_count = code[mir::TEMP_COUNT];
        code[mir::BLOCKS] = mir::NONE;
        code[mir::BLOCKS + 1] = mir::NONE;
        vessel mut known = Vec::new();
        vessel trusted = test(&mut *code, &mut known, &counted, blocks, &members);
        if trusted.len() == 0 {
            code[last_temp + mir::NEXT] = mir::NONE;
            code[mir::TEMPS + 1] = last_temp;
            code[mir::TEMP_COUNT] = temp_count;
            code[mir::BLOCK_COUNT] = homes.len();
        } else {
            lanes::add_pairs(&mut *code, &mut known, &counted, &trusted);
            copy(&mut *code, &counted, blocks, &members, &trusted, &mut targets, &mut temporaries, &locals);
            drop_unused(&mut *code, &mut uses);
            vessel last = code[mir::BLOCKS + 1];
            entries[headers[i]] = code[mir::BLOCKS];
            code[blocks[headers[i] - 1] + mir::NEXT] = entries[headers[i]];
            code[last + mir::NEXT] = header;
            for at in 0..members.len() {
                homes[members[at]] = headers[i];
            }
            for _ in homes.len()..code[mir::BLOCK_COUNT] {
                entries.push(mir::NONE);
                homes.push(headers[i]);
            }
        }
        loops::forget(&*code, blocks, &members, &mut inside, &mut counted);
    }
    code[mir::CURRENT] = mir::NONE;
    if homes.len() > blocks.len() {
        enter(&mut *code, function, &entries, &homes);
        inline::number_blocks(&mut *code, function);
    }
}

/// Give each innermost loop that only changes items a copy without checks.
expose rite check_before_loops(code: &mut Vec[int]) {
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        vessel blocks = loops::list_blocks(&*code, function);
        vessel headers = find_headers(&*code, &blocks);
        if headers.len() > 0 {
            check_loops(&mut *code, function, &blocks, &headers);
        }
        function = code[function + mir::NEXT];
    }
}
