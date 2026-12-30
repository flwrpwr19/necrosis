// Tests with several parts that go straight to where they lead.
//
// `a && b` stores its result, and the block after it loads that and branches on it. A block
// that stores a constant and goes there knows where this ends, so it goes to that side at
// once. One that stores what it has calculated branches on it itself. Nothing needs the
// stored value any more then, unless something else reads it.
//
// No way goes around a block that a later one comes back to. That would be a second way into
// a loop, and the other passes take the first block of a loop for the only one.

graft std::collections::Vec;
graft equals;
graft inline;
graft lifetimes;
graft loops;
graft mir;
graft tissues;

/// How often to look at a rite again, as one test can lead to another one.
fossil ROUNDS: int = 10;
/// How many instructions a block with a test can have, as each way around it copies its stores.
fossil MOST_STEPS: int = 6;
/// How many empty blocks to follow at most.
fossil MOST_JUMPS: int = 8;
/// How many blocks to look at for something that loads a stored value.
fossil MOST_BLOCKS: int = 16;

// What some instructions do first with a local.
fossil NEITHER: int = 0;
fossil LOADED: int = 1;
fossil STORED: int = 2;

// What a value is where a block goes on: the value, and 1 if it is the opposite of that one.
fossil NAMED: int = 0;
fossil VALUE: int = 1;
fossil OPPOSITE: int = 2;
fossil MEANING: int = 3;

/* ------------------------------------------------------------ what is known */

rite is_constant(code: &Vec[int], value: int) -> bool {
    return code[value + mir::KIND] == mir::BOOL;
}

rite is_temporary(code: &Vec[int], value: int) -> bool {
    return value != mir::NONE && code[value + mir::KIND] == mir::TEMP;
}

rite is_truth(code: &Vec[int], local: int, borrowed: &Vec[int]) -> bool {
    return code[local + mir::TISSUE] == tissues::BOOL && borrowed[code[local + mir::NUMBER]] == 0;
}

/// For each block, 1 if a way out of it comes back to it, so that it is the first one of a
/// loop. The order of the blocks does not tell that: the blocks of a test within a test come
/// after the one where both go on.
rite find_returns(code: &Vec[int], blocks: &Vec[int]) -> Vec[int] {
    vessel mut returns = Vec::new();
    // How many ways out of each block were followed, or -1 if it was not reached yet.
    vessel mut followed = Vec::new();
    vessel mut is_open = Vec::new();
    for _ in 0..blocks.len() {
        returns.push(0);
        followed.push(-1);
        is_open.push(false);
    }
    vessel mut path = Vec::new();
    path.push(0);
    followed[0] = 0;
    is_open[0] = true;
    while path.len() > 0 {
        vessel number = path[path.len() - 1];
        vessel way = followed[number];
        if way == lifetimes::successor_count(code, blocks[number]) {
            is_open[number] = false;
            path.pop();
            continue;
        }
        followed[number] = way + 1;
        vessel to = lifetimes::successor(code, blocks[number], way);
        if to != mir::NONE {
            vessel target = code[to + mir::BLOCK_NUMBER];
            if is_open[target] {
                returns[target] = 1;
            } else if followed[target] < 0 {
                followed[target] = 0;
                is_open[target] = true;
                path.push(target);
            }
        }
    }
    return returns;
}

/// How often a rite uses each temporary.
rite count_uses(code: &Vec[int], function: int, blocks: &Vec[int]) -> Vec[int] {
    vessel mut uses = Vec::new();
    for _ in 0..inline::count(code, code[function + mir::FIRST_TEMP]) {
        uses.push(0);
    }
    for number in 0..blocks.len() {
        vessel mut row = code[blocks[number] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            for i in 0..lifetimes::operand_count(code, row) {
                vessel value = lifetimes::operand(code, row, i);
                if value != mir::NONE {
                    uses[code[value + mir::NUMBER]] = uses[code[value + mir::NUMBER]] + 1;
                }
            }
            row = code[row + mir::NEXT];
        }
        vessel value = code[blocks[number] + mir::VALUE];
        if is_temporary(code, value) {
            uses[code[value + mir::NUMBER]] = uses[code[value + mir::NUMBER]] + 1;
        }
    }
    return uses;
}

/// Whether a block only loads and stores truth values that no other block needs, and then
/// tests one.
rite only_tests(code: &Vec[int], block: int, borrowed: &Vec[int], shared: &Vec[int]) -> bool {
    if code[block + mir::END] != mir::BRANCH {
        return false;
    }
    vessel mut steps = 0;
    vessel mut row = code[block + mir::INSTRUCTIONS];
    while row != mir::NONE {
        vessel operation = code[row + mir::OPERATION];
        vessel out = code[row + mir::OUT];
        steps = steps + 1;
        if steps > MOST_STEPS || out != mir::NONE && shared[code[out + mir::NUMBER]] == 1 {
            return false;
        } else if operation == mir::LOAD || operation == mir::STORE {
            if !is_truth(code, code[row + mir::FIRST], borrowed) {
                return false;
            }
        } else if operation != mir::UNARY || code[row + mir::FIRST] != mir::NOT {
            return false;
        }
        row = code[row + mir::NEXT];
    }
    return true;
}

/// Where `known` has the last meaning of a temporary or a local, or -1.
rite find(known: &Vec[int], name: int) -> int {
    vessel mut at = known.len() - MEANING;
    while at >= 0 && known[at + NAMED] != name {
        at = at - MEANING;
    }
    return at;
}

/// The value that a block stores last in a local, or `mir::NONE`.
rite last_stored(code: &Vec[int], block: int, local: int) -> int {
    vessel mut value = mir::NONE;
    vessel mut row = code[block + mir::INSTRUCTIONS];
    while row != mir::NONE {
        if code[row + mir::OPERATION] == mir::STORE && code[row + mir::FIRST] == local {
            value = code[row + mir::SECOND];
        }
        row = code[row + mir::NEXT];
    }
    return value;
}

rite learn(known: &mut Vec[int], name: int, value: int, is_opposite: int) {
    known.push(name);
    known.push(value);
    known.push(is_opposite);
}

/// Learn what the values of a block with a test are if `from` goes there. One that `from` does
/// not know is left out. The result is false if a store needs such a value.
rite follow(code: &mut Vec[int], from: int, test: int, known: &mut Vec[int]) -> bool {
    vessel mut row = code[test + mir::INSTRUCTIONS];
    while row != mir::NONE {
        vessel operation = code[row + mir::OPERATION];
        if operation == mir::LOAD {
            vessel local = code[row + mir::FIRST];
            vessel at = find(&*known, local);
            if at >= 0 {
                vessel value = known[at + VALUE];
                learn(&mut *known, code[row + mir::OUT], value, 0);
            } else {
                vessel value = last_stored(&*code, from, local);
                if value != mir::NONE {
                    learn(&mut *known, code[row + mir::OUT], value, 0);
                }
            }
        } else {
            vessel mut value = code[row + mir::SECOND];
            vessel mut is_opposite = 0;
            if !is_constant(&*code, value) {
                vessel at = find(&*known, value);
                if at >= 0 {
                    value = known[at + VALUE];
                    is_opposite = known[at + OPPOSITE];
                } else {
                    value = mir::NONE;
                }
            }
            if operation == mir::UNARY && value != mir::NONE {
                if is_constant(&*code, value) {
                    vessel other = 1 - code[value + mir::NUMBER];
                    value = mir::constant(&mut *code, mir::BOOL, other);
                } else {
                    is_opposite = 1 - is_opposite;
                }
                learn(&mut *known, code[row + mir::OUT], value, is_opposite);
            } else if operation == mir::STORE {
                if value == mir::NONE || is_opposite == 1 {
                    return false;
                }
                learn(&mut *known, code[row + mir::FIRST], value, 0);
            }
        }
        row = code[row + mir::NEXT];
    }
    return true;
}

/// The local that a block with a test loads and tests, or `mir::NONE`.
rite tested_local(code: &Vec[int], test: int) -> int {
    vessel mut row = code[test + mir::INSTRUCTIONS];
    while row != mir::NONE {
        if code[row + mir::OPERATION] == mir::LOAD && code[row + mir::OUT] == code[test + mir::VALUE] {
            return code[row + mir::FIRST];
        }
        row = code[row + mir::NEXT];
    }
    return mir::NONE;
}

/// For each block, how many ways lead to it if they can go around it, or 0.
rite find_tests(code: &Vec[int], function: int, blocks: &Vec[int], borrowed: &Vec[int]) -> Vec[int] {
    vessel returns = find_returns(code, blocks);
    vessel shared = inline::find_shared(code, function);
    vessel mut tests = Vec::new();
    for _ in 0..blocks.len() {
        tests.push(0);
    }
    for number in 0..blocks.len() {
        for i in 0..lifetimes::successor_count(code, blocks[number]) {
            vessel to = lifetimes::successor(code, blocks[number], i);
            if to != mir::NONE {
                vessel target = code[to + mir::BLOCK_NUMBER];
                tests[target] = tests[target] + 1;
            }
        }
    }
    for number in 0..blocks.len() {
        if returns[number] == 1 || !only_tests(code, blocks[number], borrowed, &shared) {
            tests[number] = 0;
        }
    }
    return tests;
}

/// The side that a way from `from` to a block takes there, or `mir::NONE` if that is not known
/// or the block stores something. `known` has what holds after `from` besides its own stores.
rite side_of(code: &Vec[int], tests: &Vec[int], from: int, known: &Vec[int], to: int) -> int {
    if tests[code[to + mir::BLOCK_NUMBER]] == 0 {
        return mir::NONE;
    }
    vessel mut row = code[to + mir::INSTRUCTIONS];
    while row != mir::NONE {
        if code[row + mir::OPERATION] != mir::LOAD {
            return mir::NONE;
        }
        row = code[row + mir::NEXT];
    }
    vessel local = tested_local(code, to);
    if local == mir::NONE {
        return mir::NONE;
    }
    vessel mut value = mir::NONE;
    vessel at = find(known, local);
    if at >= 0 {
        value = known[at + VALUE];
    } else {
        value = last_stored(code, from, local);
    }
    if value == mir::NONE || !is_constant(code, value) {
        return mir::NONE;
    } else if code[value + mir::NUMBER] == 1 {
        return code[to + mir::YES];
    }
    return code[to + mir::NO];
}

/// Store at the end of a block what the test after it stores.
rite copy_stores(code: &mut Vec[int], block: int, test: int, known: &Vec[int]) {
    vessel mut at = 0;
    vessel mut row = code[test + mir::INSTRUCTIONS];
    code[mir::CURRENT] = block;
    while row != mir::NONE {
        vessel local = code[row + mir::FIRST];
        if code[row + mir::OPERATION] == mir::STORE {
            // The stores are known in the same order.
            while known[at + NAMED] != local {
                at = at + MEANING;
            }
            vessel span = code[row + mir::SPAN];
            mir::emit(&mut *code, span, mir::STORE, mir::NONE, local, known[at + VALUE]);
            at = at + MEANING;
        }
        row = code[row + mir::NEXT];
    }
}

/// Let a block go around the test after it if it knows the tested value. It does the test
/// itself if it only knows what the next one will find, or if no other way leads there. The
/// result is whether it goes around.
rite go_around(code: &mut Vec[int], tests: &Vec[int], block: int, test: int) -> bool {
    vessel mut known = Vec::new();
    if !follow(&mut *code, block, test, &mut known) {
        return false;
    }
    vessel yes = code[test + mir::YES];
    vessel no = code[test + mir::NO];
    vessel tested = code[test + mir::VALUE];
    vessel at = find(&known, tested);
    if at < 0 {
        vessel local = tested_local(&*code, test);
        // The test may store to this local, but only after it has loaded it.
        if local == mir::NONE || find(&known, local) >= 0 {
            return false;
        }
        vessel is_only = tests[code[test + mir::BLOCK_NUMBER]] == 1;
        if !is_only && side_of(&*code, tests, block, &known, yes) == mir::NONE && side_of(&*code, tests, block, &known, no) == mir::NONE {
            return false;
        }
        copy_stores(&mut *code, block, test, &known);
        vessel value = mir::add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissues::BOOL);
        vessel span = code[code[test + mir::INSTRUCTIONS] + mir::SPAN];
        mir::emit(&mut *code, span, mir::LOAD, value, local, mir::NONE);
        mir::finish(&mut *code, mir::BRANCH, value, yes, no);
        return true;
    }
    copy_stores(&mut *code, block, test, &known);
    vessel value = known[at + VALUE];
    if !is_constant(&*code, value) {
        if known[at + OPPOSITE] == 1 {
            mir::finish(&mut *code, mir::BRANCH, value, no, yes);
        } else {
            mir::finish(&mut *code, mir::BRANCH, value, yes, no);
        }
    } else if code[value + mir::NUMBER] == 1 {
        mir::jump(&mut *code, yes);
    } else {
        mir::jump(&mut *code, no);
    }
    return true;
}

/// Let the sides of a block go around tests of what it has stored before.
rite move_sides(code: &mut Vec[int], tests: &Vec[int], block: int) -> bool {
    vessel nothing = Vec::new();
    vessel yes = side_of(&*code, tests, block, &nothing, code[block + mir::YES]);
    vessel no = side_of(&*code, tests, block, &nothing, code[block + mir::NO]);
    if yes != mir::NONE {
        code[block + mir::YES] = yes;
    }
    if no != mir::NONE {
        code[block + mir::NO] = no;
    }
    return yes != mir::NONE || no != mir::NONE;
}

/// Test a value instead of its opposite, which the block makes only for that.
rite swap_opposite(code: &mut Vec[int], block: int, uses: &Vec[int]) -> bool {
    vessel tested = code[block + mir::VALUE];
    if !is_temporary(&*code, tested) || uses[code[tested + mir::NUMBER]] != 1 {
        return false;
    }
    vessel mut previous = mir::NONE;
    vessel mut row = code[block + mir::INSTRUCTIONS];
    while row != mir::NONE && code[row + mir::OUT] != tested {
        previous = row;
        row = code[row + mir::NEXT];
    }
    if row == mir::NONE || code[row + mir::OPERATION] != mir::UNARY || code[row + mir::FIRST] != mir::NOT || !is_temporary(&*code, code[row + mir::SECOND]) {
        return false;
    }
    equals::cut(&mut *code, block, previous, row);
    vessel yes = code[block + mir::YES];
    vessel no = code[block + mir::NO];
    vessel value = code[row + mir::SECOND];
    mir::end_block(&mut *code, block, mir::BRANCH, value, no, yes);
    return true;
}

/// End a block with a jump if both sides of its test are the same, and do not load the value.
rite drop_test(code: &mut Vec[int], block: int, uses: &Vec[int]) -> bool {
    vessel to = code[block + mir::YES];
    if to != code[block + mir::NO] {
        return false;
    }
    vessel tested = code[block + mir::VALUE];
    mir::end_block(&mut *code, block, mir::JUMP, mir::NONE, to, mir::NONE);
    // A temporary that is not counted was made in this round, for this test only.
    if !is_temporary(&*code, tested) || code[tested + mir::NUMBER] < uses.len() && uses[code[tested + mir::NUMBER]] != 1 {
        return true;
    }
    vessel mut previous = mir::NONE;
    vessel mut row = code[block + mir::INSTRUCTIONS];
    while row != mir::NONE {
        if code[row + mir::OPERATION] == mir::LOAD && code[row + mir::OUT] == tested {
            equals::cut(&mut *code, block, previous, row);
            return true;
        }
        previous = row;
        row = code[row + mir::NEXT];
    }
    return true;
}

/// Look once at each block. The result is whether something changed.
rite straighten_once(code: &mut Vec[int], function: int, borrowed: &Vec[int]) -> bool {
    vessel blocks = loops::list_blocks(&*code, function);
    vessel tests = find_tests(&*code, function, &blocks, borrowed);
    vessel uses = count_uses(&*code, function, &blocks);
    vessel first_temp = code[function + mir::FIRST_TEMP];
    inline::open_list(&mut *code, mir::TEMPS, mir::TEMP_COUNT, first_temp);
    vessel mut is_changed = false;
    for number in 0..blocks.len() {
        vessel block = blocks[number];
        vessel to = code[block + mir::YES];
        if code[block + mir::END] == mir::JUMP && tests[code[to + mir::BLOCK_NUMBER]] > 0 {
            is_changed = go_around(&mut *code, &tests, block, to) || is_changed;
        } else if code[block + mir::END] == mir::BRANCH {
            is_changed = move_sides(&mut *code, &tests, block) || is_changed;
            is_changed = swap_opposite(&mut *code, block, &uses) || is_changed;
            is_changed = drop_test(&mut *code, block, &uses) || is_changed;
        }
    }
    code[function + mir::FIRST_TEMP] = code[mir::TEMPS];
    return is_changed;
}

/* --------------------------------------------------------- what is left over */

/// Where a way to this block ends if it follows empty blocks. The one before a loop stays, as
/// later passes put there what the loop needs only once.
rite end_of(code: &Vec[int], returns: &Vec[int], block: int) -> int {
    vessel mut end = block;
    for _ in 0..MOST_JUMPS {
        vessel to = code[end + mir::YES];
        if code[end + mir::END] != mir::JUMP || code[end + mir::INSTRUCTIONS] != mir::NONE {
            return end;
        } else if returns[code[end + mir::BLOCK_NUMBER]] == 1 || returns[code[to + mir::BLOCK_NUMBER]] == 1 {
            return end;
        }
        end = to;
    }
    return end;
}

/// Let no jump or branch go to an empty block.
rite skip_empty(code: &mut Vec[int], function: int) {
    vessel blocks = loops::list_blocks(&*code, function);
    vessel returns = find_returns(&*code, &blocks);
    for number in 0..blocks.len() {
        vessel block = blocks[number];
        vessel kind = code[block + mir::END];
        if kind == mir::JUMP || kind == mir::BRANCH {
            vessel yes = end_of(&*code, &returns, code[block + mir::YES]);
            code[block + mir::YES] = yes;
        }
        if kind == mir::BRANCH {
            vessel no = end_of(&*code, &returns, code[block + mir::NO]);
            code[block + mir::NO] = no;
        }
    }
}

/// What the rows from `first` on do first with a local, or `NEITHER`.
rite loads_first(code: &Vec[int], first: int, local: int) -> int {
    vessel mut row = first;
    while row != mir::NONE {
        if code[row + mir::FIRST] == local {
            if code[row + mir::OPERATION] == mir::LOAD {
                return LOADED;
            } else if code[row + mir::OPERATION] == mir::STORE {
                return STORED;
            }
        }
        row = code[row + mir::NEXT];
    }
    return NEITHER;
}

rite has(blocks: &Vec[int], block: int) -> bool {
    for i in 0..blocks.len() {
        if blocks[i] == block {
            return true;
        }
    }
    return false;
}

/// Whether something may still load the local after the rows from `first` on in this block. It
/// may as well if there are many blocks to look at.
rite is_loaded_after(code: &Vec[int], block: int, first: int, local: int) -> bool {
    vessel found = loads_first(code, first, local);
    if found != NEITHER {
        return found == LOADED;
    }
    vessel mut pending = Vec::new();
    pending.push(block);
    vessel mut done = 0;
    while done < pending.len() {
        for i in 0..lifetimes::successor_count(code, pending[done]) {
            vessel to = lifetimes::successor(code, pending[done], i);
            if to == mir::NONE {
                continue;
            }
            vessel there = loads_first(code, code[to + mir::INSTRUCTIONS], local);
            if there == LOADED {
                return true;
            } else if there == NEITHER && !has(&pending, to) {
                if pending.len() == MOST_BLOCKS {
                    return true;
                }
                pending.push(to);
            }
        }
        done = done + 1;
    }
    return false;
}

/// Remove the stores to truth values that nothing loads after them.
rite drop_unread(code: &mut Vec[int], function: int, borrowed: &Vec[int]) {
    vessel blocks = loops::list_blocks(&*code, function);
    vessel mut is_read = Vec::new();
    for _ in borrowed {
        is_read.push(false);
    }
    for number in 0..blocks.len() {
        vessel mut row = code[blocks[number] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if code[row + mir::OPERATION] == mir::LOAD {
                is_read[code[code[row + mir::FIRST] + mir::NUMBER]] = true;
            }
            row = code[row + mir::NEXT];
        }
    }
    for number in 0..blocks.len() {
        vessel mut previous = mir::NONE;
        vessel mut row = code[blocks[number] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            vessel local = code[row + mir::FIRST];
            if code[row + mir::OPERATION] == mir::STORE && is_truth(&*code, local, borrowed) && (!is_read[code[local + mir::NUMBER]] || !is_loaded_after(&*code, blocks[number], code[row + mir::NEXT], local)) {
                equals::cut(&mut *code, blocks[number], previous, row);
            } else {
                previous = row;
            }
            row = code[row + mir::NEXT];
        }
    }
}

rite drop_unreached(code: &mut Vec[int], function: int) {
    vessel blocks = loops::list_blocks(&*code, function);
    equals::drop_unreached(&mut *code, function, &blocks);
}

/// Let every block that knows the answer of a test go to its side at once.
expose rite straighten(code: &mut Vec[int]) {
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if code[code[function + mir::FIRST_BLOCK] + mir::END] != mir::EXTERN {
            vessel borrowed = loops::find_borrowed(&*code, function);
            for _ in 0..ROUNDS {
                if !straighten_once(&mut *code, function, &borrowed) {
                    break;
                }
                drop_unreached(&mut *code, function);
                drop_unread(&mut *code, function, &borrowed);
                skip_empty(&mut *code, function);
                drop_unreached(&mut *code, function);
            }
        }
        function = code[function + mir::NEXT];
    }
}
