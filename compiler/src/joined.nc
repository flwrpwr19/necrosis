// One check for several indexes around one value.
//
// A loop that has its lengths in locals checks each index on its own, and those of one turn
// are often one value plus constants. After that value is made, one comparison without signs
// then shows that all of them fit. The rest of the turn is there twice: without these
// checks, and as it was. Nothing is lost if the comparison fails, as each access has its own
// check there.
//
// Only `fields` makes the checks that this looks for, and only in loops that take no items
// out of a vector. A vector therefore has at least as many items on each turn as before
// the loop. One that the loop pushes to keeps its checks: most turns need its new items, and
// would make the comparison for nothing.

graft std::collections::Vec;
graft equals;
graft fields;
graft inline;
graft lifetimes;
graft loops;
graft mir;
graft ranges;
graft tissues;

/// The most instructions that the rest of a turn may have without the checks.
fossil LARGEST: int = 200;
/// A check is the load of a length and the comparison.
fossil CHECK_ROWS: int = 2;
/// The fewest indexes that are worth a copy, and how many are if no turn is without them.
fossil FEWEST: int = 3;
fossil ON_ALL_WAYS: int = 2;
/// The bits that a shift goes down by to have only the sign.
fossil SIGN: int = 63;

/// An index is a value plus a constant. The instruction that makes the value is `row`, or the
/// one that stores it in a local which gets nothing else in the loop. `read` is the instruction
/// that loads that local, or `mir::NONE`, and `start` the one after which both are there.
tissue Index {
    row: int,
    constant: int,
    start: int,
    read: int,
}

// A check: the number of its block, the local with the length, and the parts of its index.
fossil BLOCK: int = 0;
fossil LENGTH: int = 1;
fossil ROW: int = 2;
fossil CONSTANT: int = 3;
fossil START: int = 4;
fossil READ: int = 5;
fossil CHECK: int = 6;

/// What stores into each local in a loop: the instruction and the number of its block. `MADE` has
/// a store of something else than what was read from memory. For a length that is a push. After
/// one, `fields` reads the lengths of the other vectors again, as they could be the same.
fossil STORED: int = 0;
fossil HOME: int = 1;
fossil MADE: int = 2;
fossil STORE: int = 3;

fossil NOTHING: int = -1;
/// More than one instruction stores into a local.
fossil MANY: int = -1;

/* ------------------------------------------------------------- the indexes */

/// The check that a block ends with, if a block of `fields` for an index without an item
/// follows, or `mir::NONE`.
rite check_of(code: &Vec[int], block: int) -> int {
    if code[block + mir::END] != mir::BRANCH || code[code[block + mir::NO] + mir::END] != mir::NEVER {
        return mir::NONE;
    }
    vessel row = code[block + mir::INSTRUCTIONS + 1];
    if row == mir::NONE || code[row + mir::OPERATION] != mir::MEMORY || code[row + mir::FIRST] != mir::BELOW || code[row + mir::OUT] != code[block + mir::VALUE] {
        return mir::NONE;
    }
    return row;
}

/// The instruction that makes a temporary, if no other one does, or `mir::NONE`.
rite maker(code: &Vec[int], makers: &Vec[int], value: int) -> int {
    if value == mir::NONE || code[value + mir::KIND] != mir::TEMP {
        return mir::NONE;
    }
    vessel row = makers[code[value + mir::NUMBER] * fields::TEMPORARY + fields::MAKER];
    if row == fields::MANY {
        return mir::NONE;
    }
    return row;
}

/// The number of the block that makes a temporary.
rite home(code: &Vec[int], makers: &Vec[int], value: int) -> int {
    return makers[code[value + mir::NUMBER] * fields::TEMPORARY + fields::HOME];
}

/// Take the constants off a value. The instruction that makes the rest is `row`.
rite without_constants(code: &Vec[int], makers: &Vec[int], value: int) -> Index {
    vessel mut constant = 0;
    vessel mut row = maker(code, makers, value);
    while row != mir::NONE && code[row + mir::OPERATION] == mir::BINARY {
        vessel operator = code[row + mir::FIRST];
        vessel mut left = code[row + mir::VALUES];
        vessel mut right = code[row + mir::VALUES + 1];
        if operator == mir::ADD && loops::is_constant(code, left) {
            left = right;
            right = code[row + mir::VALUES];
        }
        if operator != mir::ADD && operator != mir::SUB || !loops::is_constant(code, right) || loops::is_large(code, right) {
            break;
        }
        vessel number = code[right + mir::NUMBER];
        vessel sum = if operator == mir::ADD {
            constant + number
        } else {
            constant - number
        };
        vessel next = maker(code, makers, left);
        if next == mir::NONE || sum > loops::LIMIT || sum < -loops::LIMIT {
            break;
        }
        constant = sum;
        row = next;
    }
    return Index { row: row, constant: constant, start: row, read: mir::NONE, };
}

/// Whether an instruction comes after another one of its block.
rite is_after(code: &Vec[int], first: int, second: int) -> bool {
    vessel mut row = code[first + mir::NEXT];
    while row != mir::NONE && row != second {
        row = code[row + mir::NEXT];
    }
    return row == second;
}

/// Take an index apart. If the rest is what the loop has stored in a local before, two loads of
/// it have the same value, and so has what was stored.
rite take_apart(code: &Vec[int], makers: &Vec[int], stores: &Vec[int], value: int) -> Index {
    vessel index = without_constants(code, makers, value);
    if index.row == mir::NONE || code[index.row + mir::OPERATION] != mir::LOAD {
        return index;
    }
    vessel at = code[code[index.row + mir::FIRST] + mir::NUMBER] * STORE;
    vessel stored = stores[at + STORED];
    if stored == mir::NONE || stored == MANY {
        return index;
    }
    // A load of the value from the turn before comes first. The numbers of the blocks only
    // show where that is likely: `look_ahead` has to find the load behind the start.
    vessel from = home(code, makers, code[index.row + mir::OUT]);
    if from < stores[at + HOME] || from == stores[at + HOME] && !is_after(code, stored, index.row) {
        return index;
    }
    vessel source = without_constants(code, makers, code[stored + mir::SECOND]);
    vessel sum = index.constant + source.constant;
    if source.row != mir::NONE && home(code, makers, code[source.row + mir::OUT]) == stores[at + HOME] && sum <= loops::LIMIT && sum >= -loops::LIMIT {
        return Index { row: source.row, constant: sum, start: stored, read: index.row, };
    }
    return Index { row: stored, constant: index.constant, start: stored, read: index.row, };
}

/// Note what stores into the locals in a loop, or take that back.
rite find_stores(code: &Vec[int], blocks: &Vec[int], makers: &Vec[int], members: &Vec[int], is_back: bool, stores: &mut Vec[int]) {
    for i in 0..members.len() {
        vessel mut row = code[blocks[members[i]] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if code[row + mir::OPERATION] == mir::STORE {
                vessel at = code[code[row + mir::FIRST] + mir::NUMBER] * STORE;
                vessel source = maker(code, makers, code[row + mir::SECOND]);
                if source == mir::NONE || code[source + mir::OPERATION] != mir::MEMORY || code[source + mir::FIRST] != mir::READ {
                    stores[at + MADE] = if is_back {
                        mir::NONE
                    } else {
                        row
                    };
                }
                if is_back {
                    stores[at + STORED] = mir::NONE;
                } else if stores[at + STORED] == mir::NONE {
                    stores[at + STORED] = row;
                    stores[at + HOME] = members[i];
                } else {
                    stores[at + STORED] = MANY;
                }
            }
            row = code[row + mir::NEXT];
        }
    }
}

/// The checks of a loop whose index has a part that the loop makes.
rite find_checks(code: &Vec[int], blocks: &Vec[int], makers: &Vec[int], stores: &Vec[int], members: &Vec[int], inside: &Vec[int]) -> Vec[int] {
    vessel mut checks = Vec::new();
    for i in 0..members.len() {
        vessel check = check_of(code, blocks[members[i]]);
        if check == mir::NONE {
            continue;
        }
        vessel length = maker(code, makers, code[check + mir::VALUES + 1]);
        vessel index = take_apart(code, makers, stores, code[check + mir::VALUES]);
        if index.row == mir::NONE || length == mir::NONE || code[length + mir::OPERATION] != mir::LOAD {
            continue;
        }
        if stores[code[code[length + mir::FIRST] + mir::NUMBER] * STORE + MADE] != mir::NONE {
            continue;
        }
        if code[index.row + mir::OPERATION] != mir::STORE && inside[home(code, makers, code[index.row + mir::OUT])] == 0 {
            continue;
        }
        checks.push(members[i]);
        checks.push(code[length + mir::FIRST]);
        checks.push(index.row);
        checks.push(index.constant);
        checks.push(index.start);
        checks.push(index.read);
    }
    return checks;
}

/* ---------------------------------------------------- the rest of the turn */

// Marks of the blocks in the rest, besides 1: a search was there, or the copy leaves out the
// check of the block, or all of it.
fossil SEEN: int = 2;
fossil TRUSTED: int = 3;
fossil LEFT_OUT: int = 4;

/// What belongs together: the first check of it, the number of the block that makes the value,
/// the instruction after which the rest of the turn starts, and the least and the greatest
/// constant.
tissue Group {
    check: int,
    home: int,
    start: int,
    least: int,
    most: int,
}

rite belongs(checks: &Vec[int], at: int, group: int) -> bool {
    return checks[at + ROW] == checks[group + ROW] && checks[at + LENGTH] == checks[group + LENGTH];
}

/// The number of the block that makes the value of a check, or stores it.
rite home_of(code: &Vec[int], makers: &Vec[int], stores: &Vec[int], row: int) -> int {
    if code[row + mir::OPERATION] == mir::STORE {
        return stores[code[code[row + mir::FIRST] + mir::NUMBER] * STORE + HOME];
    }
    return home(code, makers, code[row + mir::OUT]);
}

/// Whether a turn goes on in a block. A block of a check that ends the program belongs to it.
rite goes_on(code: &Vec[int], inside: &Vec[int], header: int, to: int) -> bool {
    return to != mir::NONE && code[to + mir::BLOCK_NUMBER] != header && (inside[code[to + mir::BLOCK_NUMBER]] == 1 || code[to + mir::END] == mir::NEVER);
}

rite forget(numbers: &Vec[int], marks: &mut Vec[int]) {
    for i in 0..numbers.len() {
        marks[numbers[i]] = 0;
    }
}

/// The numbers of the blocks where a turn can go after a block. They get a 1 in `marks`. Only
/// the block itself is in the result if the rest of the turn has more than `most` instructions.
rite look_ahead(code: &Vec[int], blocks: &Vec[int], inside: &Vec[int], header: int, from: int, start: int, most: int, marks: &mut Vec[int]) -> Vec[int] {
    vessel mut found = Vec::new();
    found.push(from);
    vessel mut size = inline::count(code, code[start + mir::NEXT]);
    vessel mut at = 0;
    while at < found.len() && size <= most {
        vessel block = blocks[found[at]];
        for i in 0..lifetimes::successor_count(code, block) {
            vessel to = lifetimes::successor(code, block, i);
            if goes_on(code, inside, header, to) && marks[code[to + mir::BLOCK_NUMBER]] == 0 {
                marks[code[to + mir::BLOCK_NUMBER]] = 1;
                found.push(code[to + mir::BLOCK_NUMBER]);
                if code[to + mir::END] != mir::NEVER {
                    size = size + inline::count(code, code[to + mir::INSTRUCTIONS]);
                }
            }
        }
        at = at + 1;
    }
    marks[from] = 1;
    if size > most {
        forget(&found, &mut *marks);
        found = Vec::new();
        found.push(from);
    }
    return found;
}

/// How many instructions the rest of a turn may have with the checks of a group, which the copy
/// leaves out.
rite most_of(checks: &Vec[int], group: int) -> int {
    vessel mut most = LARGEST;
    vessel mut at = group;
    while at < checks.len() {
        if belongs(checks, at, group) {
            most = most + CHECK_ROWS;
        }
        at = at + CHECK;
    }
    return most;
}

/// Whether a check of a group is in the rest of the turn, and loads its value there.
rite is_ahead(code: &Vec[int], makers: &Vec[int], checks: &Vec[int], at: int, marks: &Vec[int]) -> bool {
    vessel read = checks[at + READ];
    return marks[checks[at + BLOCK]] == 1 && (read == mir::NONE || marks[home(code, makers, code[read + mir::OUT])] == 1);
}

/// Whether every way from a block back to the header has a check with this constant.
rite is_on_all_ways(code: &Vec[int], blocks: &Vec[int], inside: &Vec[int], header: int, checks: &Vec[int], group: &Group, constant: int, marks: &mut Vec[int]) -> bool {
    vessel mut seen = Vec::new();
    vessel mut at = 0;
    while at < checks.len() {
        // These blocks end the search, as if it had been there.
        if belongs(checks, at, group.check) && checks[at + CONSTANT] == constant && marks[checks[at + BLOCK]] == 1 {
            marks[checks[at + BLOCK]] = SEEN;
            seen.push(checks[at + BLOCK]);
        }
        at = at + CHECK;
    }
    vessel mut is_reached = false;
    vessel mut pending = Vec::new();
    if marks[group.home] == 1 {
        marks[group.home] = SEEN;
        seen.push(group.home);
        pending.push(group.home);
    }
    vessel mut next = 0;
    while next < pending.len() && !is_reached {
        vessel block = blocks[pending[next]];
        for i in 0..lifetimes::successor_count(code, block) {
            vessel to = lifetimes::successor(code, block, i);
            if to == blocks[header] {
                is_reached = true;
            } else if goes_on(code, inside, header, to) && marks[code[to + mir::BLOCK_NUMBER]] == 1 {
                marks[code[to + mir::BLOCK_NUMBER]] = SEEN;
                seen.push(code[to + mir::BLOCK_NUMBER]);
                pending.push(code[to + mir::BLOCK_NUMBER]);
            }
        }
        next = next + 1;
    }
    for i in 0..seen.len() {
        marks[seen[i]] = 1;
    }
    return !is_reached;
}

rite has(numbers: &Vec[int], number: int) -> bool {
    for i in 0..numbers.len() {
        if numbers[i] == number {
            return true;
        }
    }
    return false;
}

/// The different constants of a group. With `marks`, only the checks in the rest of the turn
/// count, and without any all of them.
rite constants_of(code: &Vec[int], makers: &Vec[int], checks: &Vec[int], group: int, marks: &Vec[int]) -> Vec[int] {
    vessel mut constants = Vec::new();
    vessel mut at = group;
    // More than these cannot be in a rest that is small enough.
    while at < checks.len() && constants.len() <= LARGEST {
        if belongs(checks, at, group) && (marks.len() == 0 || is_ahead(code, makers, checks, at, marks)) && !has(&constants, checks[at + CONSTANT]) {
            constants.push(checks[at + CONSTANT]);
        }
        at = at + CHECK;
    }
    return constants;
}

/// The instruction of a group after which its value is there, in each local as well.
rite start_of(code: &Vec[int], checks: &Vec[int], group: int) -> int {
    vessel mut start = checks[group + START];
    vessel mut at = group + CHECK;
    while at < checks.len() {
        if belongs(checks, at, group) && checks[at + START] != start && is_after(code, start, checks[at + START]) {
            start = checks[at + START];
        }
        at = at + CHECK;
    }
    return start;
}

/// The group of a loop with the most constants, if one is worth a copy.
rite find_group(code: &Vec[int], blocks: &Vec[int], makers: &Vec[int], stores: &Vec[int], inside: &Vec[int], header: int, checks: &Vec[int], marks: &mut Vec[int]) -> Option[Group] {
    vessel mut best = None;
    vessel mut most = 0;
    vessel all = Vec::new();
    vessel mut at = 0;
    while at < checks.len() {
        vessel mut first = 0;
        while !belongs(checks, first, at) {
            first = first + CHECK;
        }
        if first == at && constants_of(code, makers, checks, at, &all).len() >= ON_ALL_WAYS {
            vessel start = start_of(code, checks, at);
            vessel home = home_of(code, makers, stores, checks[at + ROW]);
            vessel rest = look_ahead(code, blocks, inside, header, home, start, most_of(checks, at), &mut *marks);
            vessel constants = constants_of(code, makers, checks, at, &*marks);
            vessel mut group = Group { check: at, home: home, start: start, least: loops::LIMIT, most: -loops::LIMIT, };
            vessel mut is_worth = constants.len() >= FEWEST || constants.len() == ON_ALL_WAYS;
            for i in 0..constants.len() {
                if constants[i] < group.least {
                    group.least = constants[i];
                }
                if constants[i] > group.most {
                    group.most = constants[i];
                }
                if constants.len() < FEWEST && is_worth {
                    is_worth = is_on_all_ways(code, blocks, inside, header, checks, &group, constants[i], &mut *marks);
                }
            }
            if is_worth && constants.len() > most {
                most = constants.len();
                best = Some(group);
            }
            forget(&rest, &mut *marks);
        }
        at = at + CHECK;
    }
    return best;
}

/// Count the uses of the rest of a turn, or take them back.
rite count_rest(code: &Vec[int], blocks: &Vec[int], start: int, rest: &Vec[int], by: int, uses: &mut Vec[int]) {
    vessel mut row = code[start + mir::NEXT];
    while row != mir::NONE {
        loops::count_uses(code, row, by, &mut *uses);
        row = code[row + mir::NEXT];
    }
    vessel value = code[blocks[rest[0]] + mir::VALUE];
    if value != mir::NONE && code[value + mir::KIND] == mir::TEMP {
        vessel slot = code[value + mir::NUMBER];
        uses[slot] = uses[slot] + by;
    }
    for i in 1..rest.len() {
        loops::count_block(code, blocks[rest[i]], by, &mut *uses);
    }
}

/// The first instruction of a block of the rest. The first block of the rest has `start`.
rite first_of(code: &Vec[int], blocks: &Vec[int], start: int, rest: &Vec[int], at: int) -> int {
    if at == 0 {
        return code[start + mir::NEXT];
    }
    return code[blocks[rest[at]] + mir::INSTRUCTIONS];
}

/// The temporaries that the rest of a turn makes, if it can be there twice. For that, nothing
/// else may use them. An object with a count also has to stay in one block. Empty if not.
rite find_made(code: &Vec[int], blocks: &Vec[int], makers: &Vec[int], start: int, rest: &Vec[int], uses: &mut Vec[int]) -> Vec[int] {
    vessel mut made = Vec::new();
    vessel mut is_free = true;
    count_rest(code, blocks, start, rest, -1, &mut *uses);
    for i in 0..rest.len() {
        vessel mut row = first_of(code, blocks, start, rest, i);
        while row != mir::NONE {
            vessel out = code[row + mir::OUT];
            if out != mir::NONE {
                made.push(out);
                if maker(code, makers, out) == mir::NONE || uses[code[out + mir::NUMBER]] != 0 {
                    is_free = false;
                }
            }
            for k in 0..lifetimes::operand_count(code, row) {
                vessel value = lifetimes::operand(code, row, k);
                if value != mir::NONE && tissues::is_counted(code[value + mir::TISSUE]) && home(code, makers, value) == rest[0] {
                    vessel source = maker(code, makers, value);
                    if source == mir::NONE || !is_after(code, start, source) {
                        is_free = false;
                    }
                }
            }
            row = code[row + mir::NEXT];
        }
    }
    count_rest(code, blocks, start, rest, 1, &mut *uses);
    if !is_free {
        return Vec::new();
    }
    return made;
}

/// Whether an instruction loads or stores a local that has no count, or takes a reference to it.
rite mentions(code: &Vec[int], row: int) -> bool {
    vessel operation = code[row + mir::OPERATION];
    return operation == mir::LOAD || operation == mir::STORE || operation == mir::BORROW_LOCAL;
}

/// The locals that only the rest of a turn uses. The copy gets its own ones: a register is taken
/// from the first use to the last one, and that would be both copies. None of them has a value
/// from the turn before: the first turn has to set it before it reads it, as the checker
/// refuses a vessel without a value. A parameter has one from the start, and only
/// `recursion::repeat_last_calls` stores into parameters. Its `are_reusable` leaves out every rite
/// with a local that is not a number, a float or a bool, so such a rite has no vector to check.
/// `counts` has how many instructions of the rite mention each local. One with a reference to it
/// stays as it is, as the copy of a row does not change which local that is.
rite find_own(code: &Vec[int], blocks: &Vec[int], start: int, rest: &Vec[int], counts: &mut Vec[int]) -> Vec[int] {
    vessel mut locals = Vec::new();
    vessel mut all = Vec::new();
    for i in 0..rest.len() {
        vessel mut row = first_of(code, blocks, start, rest, i);
        while row != mir::NONE {
            if mentions(code, row) && code[row + mir::OPERATION] != mir::BORROW_LOCAL {
                vessel local = code[row + mir::FIRST];
                all.push(local);
                counts[code[local + mir::NUMBER]] = counts[code[local + mir::NUMBER]] - 1;
                if code[row + mir::OPERATION] == mir::STORE && !has(&locals, local) {
                    locals.push(local);
                }
            }
            row = code[row + mir::NEXT];
        }
    }
    vessel mut own = Vec::new();
    for i in 0..locals.len() {
        if counts[code[locals[i] + mir::NUMBER]] == 0 && equals::is_plain(code[locals[i] + mir::TISSUE]) {
            own.push(locals[i]);
        }
    }
    for i in 0..all.len() {
        counts[code[all[i] + mir::NUMBER]] = counts[code[all[i] + mir::NUMBER]] + 1;
    }
    return own;
}

/* ---------------------------------------------------------------- the copy */

/// The block in front of a loop, if `fields` made it and it has this length, or `mir::NONE`.
rite entry_of(code: &Vec[int], blocks: &Vec[int], header: int, length: int) -> int {
    if header == 0 {
        return mir::NONE;
    }
    vessel entry = blocks[header - 1];
    if code[entry + mir::END] != mir::JUMP || code[entry + mir::YES] != blocks[header] {
        return mir::NONE;
    }
    vessel mut row = code[entry + mir::INSTRUCTIONS];
    while row != mir::NONE {
        if code[row + mir::OPERATION] == mir::STORE && code[row + mir::FIRST] == length {
            return entry;
        }
        row = code[row + mir::NEXT];
    }
    return mir::NONE;
}

/// The numbers of the rest of a turn in the order of the blocks, but with the first one still
/// at the front.
rite in_order(rest: &Vec[int], marks: &Vec[int]) -> Vec[int] {
    vessel mut lowest = rest[0];
    vessel mut highest = rest[0];
    for i in 0..rest.len() {
        if rest[i] < lowest {
            lowest = rest[i];
        } else if rest[i] > highest {
            highest = rest[i];
        }
    }
    vessel mut sorted = Vec::new();
    sorted.push(rest[0]);
    for number in lowest..highest + 1 {
        if marks[number] == 1 && number != rest[0] {
            sorted.push(number);
        }
    }
    return sorted;
}

rite calculate(code: &mut Vec[int], operator: int, left: int, right: int) -> int {
    return loops::emit(&mut *code, mir::BINARY, operator, left, right, tissues::INT);
}

/// Store how large the least index of a group must not be, so that the others fit too. That is
/// the length without the distance of the greatest one, or 0 if the vector is shorter.
rite store_limit(code: &mut Vec[int], entry: int, length: int, span: int) -> int {
    code[mir::CURRENT] = entry;
    vessel total = loops::emit(&mut *code, mir::LOAD, length, mir::NONE, mir::NONE, tissues::INT);
    vessel distance = loops::number(&mut *code, span);
    vessel left = calculate(&mut *code, mir::SUB, total, distance);
    vessel bits = loops::number(&mut *code, SIGN);
    vessel sign = calculate(&mut *code, mir::SHR, left, bits);
    vessel ones = loops::number(&mut *code, -1);
    vessel mask = calculate(&mut *code, mir::XOR, sign, ones);
    vessel limit = calculate(&mut *code, mir::AND, left, mask);
    vessel local = mir::add_place(&mut *code, mir::LOCAL, mir::LOCALS, mir::LOCAL_COUNT, tissues::INT);
    mir::emit(&mut *code, mir::NONE, mir::STORE, mir::NONE, local, limit);
    return local;
}

/// Copy the rest of a turn without the checks of a group. The new blocks are in the header of
/// the code. `targets`, `temporaries` and `locals` have each block, temporary and local of the
/// rite at its number, before and after this.
rite copy_rest(code: &mut Vec[int], blocks: &Vec[int], start: int, rest: &Vec[int], made: &Vec[int], own: &Vec[int], marks: &Vec[int], targets: &mut Vec[int], temporaries: &mut Vec[int], locals: &mut Vec[int]) {
    code[mir::BLOCKS] = mir::NONE;
    code[mir::BLOCKS + 1] = mir::NONE;
    for i in 0..rest.len() {
        if marks[rest[i]] != LEFT_OUT {
            vessel block = mir::add(&mut *code, mir::CASES + 1);
            mir::append(&mut *code, mir::BLOCKS, block);
            targets[rest[i]] = block;
        }
    }
    for i in 0..made.len() {
        vessel tissue_kind = code[made[i] + mir::TISSUE];
        temporaries[code[made[i] + mir::NUMBER]] = mir::add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissue_kind);
    }
    for i in 0..own.len() {
        vessel tissue_kind = code[own[i] + mir::TISSUE];
        locals[code[own[i] + mir::NUMBER]] = mir::add_place(&mut *code, mir::LOCAL, mir::LOCALS, mir::LOCAL_COUNT, tissue_kind);
    }
    for i in 0..rest.len() {
        if marks[rest[i]] == LEFT_OUT {
            continue;
        }
        vessel block = blocks[rest[i]];
        code[mir::CURRENT] = targets[rest[i]];
        vessel mut row = first_of(&*code, blocks, start, rest, i);
        while row != mir::NONE {
            inline::copy_row(&mut *code, &*locals, &*temporaries, row);
            row = code[row + mir::NEXT];
        }
        if marks[rest[i]] == TRUSTED {
            vessel to = targets[code[code[block + mir::YES] + mir::BLOCK_NUMBER]];
            mir::jump(&mut *code, to);
        } else {
            inline::copy_end(&mut *code, &*targets, &*temporaries, block);
        }
    }
    for i in 0..rest.len() {
        targets[rest[i]] = blocks[rest[i]];
    }
    for i in 0..made.len() {
        temporaries[code[made[i] + mir::NUMBER]] = made[i];
    }
    for i in 0..own.len() {
        locals[code[own[i] + mir::NUMBER]] = own[i];
    }
}

/// End the block of a group after its value, with the comparison. What came after that is a
/// block of its own then, behind the copy.
rite split(code: &mut Vec[int], block: int, group: &Group, row: int, limit: int) {
    vessel first = code[mir::BLOCKS];
    vessel last = code[mir::BLOCKS + 1];
    vessel slow = mir::add(&mut *code, mir::CASES + 1);
    for field in mir::END..mir::CASES + 1 {
        code[slow + field] = code[block + field];
    }
    vessel tail = code[group.start + mir::NEXT];
    if tail != mir::NONE {
        code[slow + mir::INSTRUCTIONS] = tail;
        code[slow + mir::INSTRUCTIONS + 1] = code[block + mir::INSTRUCTIONS + 1];
        code[group.start + mir::NEXT] = mir::NONE;
        code[block + mir::INSTRUCTIONS + 1] = group.start;
    }
    code[slow + mir::NEXT] = code[block + mir::NEXT];
    code[last + mir::NEXT] = slow;
    code[block + mir::NEXT] = first;

    code[mir::CURRENT] = block;
    vessel mut value = code[row + mir::OUT];
    if code[row + mir::OPERATION] == mir::STORE {
        value = code[row + mir::SECOND];
    }
    // The rest often has an index like this one. It would share the result, which would keep a
    // register through all of the turn, so this calculates it the other way round.
    vessel distance = loops::number(&mut *code, group.least);
    if group.least < 0 {
        value = calculate(&mut *code, mir::ADD, value, distance);
    } else if group.least > 0 {
        code[distance + mir::NUMBER] = -group.least;
        value = calculate(&mut *code, mir::SUB, value, distance);
    }
    vessel most = loops::emit(&mut *code, mir::LOAD, limit, mir::NONE, mir::NONE, tissues::INT);
    vessel fits = loops::emit(&mut *code, mir::MEMORY, mir::BELOW, value, most, tissues::BOOL);
    code[block + mir::CASES] = mir::NONE;
    mir::finish(&mut *code, mir::BRANCH, fits, first, slow);
}

/// Check a group at once, if the rest of the turn can be there twice.
rite join_group(code: &mut Vec[int], blocks: &Vec[int], makers: &Vec[int], inside: &Vec[int], header: int, checks: &Vec[int], group: &Group, uses: &mut Vec[int], marks: &mut Vec[int], targets: &mut Vec[int], temporaries: &mut Vec[int], locals: &mut Vec[int], counts: &mut Vec[int]) -> bool {
    vessel length = checks[group.check + LENGTH];
    vessel entry = entry_of(&*code, blocks, header, length);
    if entry == mir::NONE {
        return false;
    }
    vessel found = look_ahead(&*code, blocks, inside, header, group.home, group.start, most_of(checks, group.check), &mut *marks);
    vessel rest = in_order(&found, &*marks);
    vessel made = find_made(&*code, blocks, makers, group.start, &rest, &mut *uses);
    if made.len() > 0 {
        vessel own = find_own(&*code, blocks, group.start, &rest, &mut *counts);
        vessel mut trusted = Vec::new();
        vessel mut at = 0;
        while at < checks.len() {
            if belongs(checks, at, group.check) && is_ahead(&*code, makers, checks, at, &*marks) {
                trusted.push(checks[at + BLOCK]);
            }
            at = at + CHECK;
        }
        for i in 0..trusted.len() {
            marks[trusted[i]] = TRUSTED;
            marks[code[code[blocks[trusted[i]] + mir::NO] + mir::BLOCK_NUMBER]] = LEFT_OUT;
        }
        vessel limit = store_limit(&mut *code, entry, length, group.most - group.least);
        copy_rest(&mut *code, blocks, group.start, &rest, &made, &own, &*marks, &mut *targets, &mut *temporaries, &mut *locals);
        ranges::drop_unused(&mut *code, &mut *uses);
        split(&mut *code, blocks[group.home], group, checks[group.check + ROW], limit);
    }
    forget(&rest, &mut *marks);
    return made.len() > 0;
}

/* ------------------------------------------------------------------- rites */

/// How many instructions of a rite mention each local. A parameter has a value without one.
rite count_mentions(code: &Vec[int], blocks: &Vec[int], total: int) -> Vec[int] {
    vessel mut counts = fields::filled(total, 0);
    for number in 0..blocks.len() {
        vessel mut row = code[blocks[number] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if mentions(code, row) {
                vessel local = code[code[row + mir::FIRST] + mir::NUMBER];
                counts[local] = counts[local] + 1;
            }
            row = code[row + mir::NEXT];
        }
    }
    return counts;
}

rite join_in(code: &mut Vec[int], function: int) {
    vessel blocks = loops::list_blocks(&*code, function);
    vessel total = blocks.len();
    // How many checks come before each block, and the last block that goes back to it.
    vessel mut before = fields::filled(total + 1, 0);
    vessel mut last = fields::filled(total, NOTHING);
    for number in 0..total {
        vessel mut found = before[number];
        if check_of(&*code, blocks[number]) != mir::NONE {
            found = found + 1;
        }
        before[number + 1] = found;
        for i in 0..lifetimes::successor_count(&*code, blocks[number]) {
            vessel to = lifetimes::successor(&*code, blocks[number], i);
            if to != mir::NONE && code[to + mir::BLOCK_NUMBER] <= number {
                last[code[to + mir::BLOCK_NUMBER]] = number;
            }
        }
    }
    if before[total] < ON_ALL_WAYS {
        return;
    }
    vessel first_local = code[function + mir::FIRST_LOCAL];
    vessel first_temp = code[function + mir::FIRST_TEMP];
    inline::open_list(&mut *code, mir::LOCALS, mir::LOCAL_COUNT, first_local);
    inline::open_list(&mut *code, mir::TEMPS, mir::TEMP_COUNT, first_temp);
    vessel ways = loops::find_ways(&*code, &blocks);
    vessel mut locals = loops::list(&*code, first_local);
    vessel mut temporaries = loops::list(&*code, first_temp);
    vessel mut makers = fields::filled(temporaries.len() * fields::TEMPORARY, mir::NONE);
    vessel mut uses = fields::filled(temporaries.len(), 0);
    vessel mut borrowed = fields::filled(locals.len(), 0);
    fields::look_at(&*code, &blocks, &mut makers, &mut uses, &mut borrowed);
    vessel mut stores = fields::filled(locals.len() * STORE, mir::NONE);
    vessel mut targets = loops::list_blocks(&*code, function);
    vessel mut counts = count_mentions(&*code, &blocks, locals.len());
    vessel mut marks = fields::filled(total, 0);
    vessel mut inside = Vec::new();
    vessel mut is_changed = false;
    for header in 0..total {
        if last[header] == NOTHING || before[last[header] + 1] - before[header] < ON_ALL_WAYS {
            continue;
        }
        vessel end = loops::find_loop(&*code, &blocks, &ways, header, &mut inside);
        if end < 0 {
            continue;
        }
        vessel members = loops::list_members(&ways, header, end, &mut inside);
        if loops::has_no_loop(&*code, &blocks, &members, &inside, blocks[header]) {
            find_stores(&*code, &blocks, &makers, &members, false, &mut stores);
            vessel checks = find_checks(&*code, &blocks, &makers, &stores, &members, &inside);
            vessel group = find_group(&*code, &blocks, &makers, &stores, &inside, header, &checks, &mut marks);
            // The stores of the loop as it was, as the split block has not all of them.
            find_stores(&*code, &blocks, &makers, &members, true, &mut stores);
            vessel is_joined = match group {
                Some(found) => join_group(&mut *code, &blocks, &makers, &inside, header, &checks, &found, &mut uses, &mut marks, &mut targets, &mut temporaries, &mut locals, &mut counts),
                None => false,
            };
            is_changed = is_changed || is_joined;
        }
        loops::leave(&members, &mut inside);
    }
    code[mir::CURRENT] = mir::NONE;
    if is_changed {
        code[function + mir::FIRST_LOCAL] = code[mir::LOCALS];
        code[function + mir::FIRST_TEMP] = code[mir::TEMPS];
        inline::number_blocks(&mut *code, function);
    }
}

/// Check the indexes around one value at once, in the loops of all rites.
expose rite join_checks(code: &mut Vec[int]) {
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if code[code[function + mir::FIRST_BLOCK] + mir::END] != mir::EXTERN {
            join_in(&mut *code, function);
        }
        function = code[function + mir::NEXT];
    }
}
