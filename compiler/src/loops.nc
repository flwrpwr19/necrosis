// Loops that count, and what is the same on each of their turns.
//
// An innermost loop that counts from a start to an end by one, and changes the length of no
// vector, can get faster copies. The blocks before those calculate what the loop would
// calculate on each turn, once for each value. Before that, a loop with several ways back to
// its header gets one block that all of them go through.

graft std::collections::Vec;
graft inline;
graft lifetimes;
graft mir;
graft supply;
graft tissues;

/// The largest start, end, base and step. An index made of them cannot wrap.
expose fossil LIMIT: int = 1073741824;

// A loop whose counter grows by one on each turn, in its last block. The numbers of the
// temporaries and locals of the rite are places in the lists behind.
expose fossil HEADER: int = 0;
expose fossil COUNTER: int = 1;
expose fossil END: int = 2;
/// 1 if the loop may change what a reference points at.
expose fossil CHANGES_BORROWED: int = 3;
/// Where the temporaries and the locals start.
expose fossil TEMPORARIES: int = 4;
expose fossil CHANGED: int = 5;
fossil ROOM: int = 6;

// What `find_ways` has for each block.
/// The place of the first way into it, or -1.
fossil INTO: int = 0;
/// 1 if the entry reaches it through blocks with ever higher numbers. Such a way misses all
/// blocks that come after it in the list.
fossil AHEAD: int = 1;
fossil TARGET: int = 2;

/// What the blocks before a loop have calculated: an operation, what it works on in three
/// places, and the temporary with the result.
fossil KNOWN: int = 5;

/// An access that loses its check: its instruction, the address, the step, and the
/// temporary with the counter.
expose fossil TRUSTED: int = 4;

/* --------------------------------------------------------------- the loops */

/// The instruction of a block that makes a temporary, or `mir::NONE`.
rite maker(code: &Vec[int], block: int, value: int) -> int {
    if value == mir::NONE || code[value + mir::KIND] != mir::TEMP {
        return mir::NONE;
    }
    vessel mut row = code[block + mir::INSTRUCTIONS];
    while row != mir::NONE && code[row + mir::OUT] != value {
        row = code[row + mir::NEXT];
    }
    return row;
}

/// The comparison of a counter with an end that a block ends with, or `mir::NONE`.
expose rite condition(code: &Vec[int], header: int) -> int {
    if code[header + mir::END] != mir::BRANCH {
        return mir::NONE;
    }
    vessel row = maker(code, header, code[header + mir::VALUE]);
    if row == mir::NONE || code[row + mir::OPERATION] != mir::BINARY || code[row + mir::FIRST] != mir::LT {
        return mir::NONE;
    }
    vessel left = maker(code, header, code[row + mir::VALUES]);
    if left == mir::NONE || code[left + mir::OPERATION] != mir::LOAD || code[code[left + mir::FIRST] + mir::TISSUE] != tissues::INT {
        return mir::NONE;
    }
    return row;
}

/// The blocks, the temporaries or the locals of a rite from the first one on, by their numbers.
expose rite list(code: &Vec[int], first: int) -> Vec[int] {
    vessel mut places = Vec::new();
    vessel mut place = first;
    while place != mir::NONE {
        places.push(place);
        place = code[place + mir::NEXT];
    }
    return places;
}

expose rite list_blocks(code: &Vec[int], function: int) -> Vec[int] {
    return list(code, code[function + mir::FIRST_BLOCK]);
}

/// Find the ways into all blocks of a rite, once for all of its loops. They are right for as
/// long as no block and no end of one changes. The numbers for each block come first, and then,
/// for each way, the block that it comes from and the place of the next way into the same one.
expose rite find_ways(code: &Vec[int], blocks: &Vec[int]) -> Vec[int] {
    vessel mut ways = Vec::new();
    for _ in 0..blocks.len() {
        ways.push(-1);
        ways.push(0);
    }
    ways[AHEAD] = 1;
    for number in 0..blocks.len() {
        for i in 0..lifetimes::successor_count(code, blocks[number]) {
            vessel to = lifetimes::successor(code, blocks[number], i);
            if to != mir::NONE {
                vessel target = code[to + mir::BLOCK_NUMBER];
                ways.push(number);
                ways.push(ways[target * TARGET + INTO]);
                ways[target * TARGET + INTO] = ways.len() - 2;
                if target > number && ways[number * TARGET + AHEAD] == 1 {
                    ways[target * TARGET + AHEAD] = 1;
                }
            }
        }
    }
    return ways;
}

/// Whether the entry reaches a block without `header`, as its number alone shows.
rite is_before(ways: &Vec[int], block: int, header: int) -> bool {
    return block < header && ways[block * TARGET + AHEAD] == 1;
}

/// The blocks from which `from` can be reached without `header`, and both. The header comes
/// first, and then `from`. Empty if the entry is one of them. The search ends at the first
/// block that shows this, so what comes before the header costs nothing. The blocks get `mark`
/// in `inside`. One that has it already is left out, with all that leads to it: either
/// nothing has it before, or only blocks of the same loop.
rite reaching(ways: &Vec[int], from: int, header: int, mark: int, inside: &mut Vec[int]) -> Vec[int] {
    vessel mut found = Vec::new();
    if is_before(ways, from, header) {
        return found;
    }
    found.push(header);
    inside[header] = mark;
    if from != header {
        found.push(from);
        inside[from] = mark;
    }
    vessel mut is_loop = true;
    vessel mut at = 1;
    while is_loop && at < found.len() {
        is_loop = !is_before(ways, found[at], header);
        vessel mut way = ways[found[at] * TARGET + INTO];
        while way >= 0 {
            vessel before = ways[way];
            if inside[before] != mark {
                inside[before] = mark;
                found.push(before);
            }
            way = ways[way + 1];
        }
        at = at + 1;
    }
    if !is_loop {
        leave(&found, &mut *inside);
        return Vec::new();
    }
    return found;
}

/// Give the blocks of a loop their 0 in `inside` back, for the next loop.
expose rite leave(members: &Vec[int], inside: &mut Vec[int]) {
    for i in 0..members.len() {
        inside[members[i]] = 0;
    }
}

/// Mark the blocks of the loop with this header with 1 in `inside`, by their numbers, if one
/// block goes back to it. The result is the number of that block, or -1. `inside` is empty or
/// has a 0 for each block, so that many loops can share it.
expose rite find_loop(code: &Vec[int], blocks: &Vec[int], ways: &Vec[int], header: int, inside: &mut Vec[int]) -> int {
    if inside.len() == 0 {
        for _ in 0..blocks.len() {
            inside.push(0);
        }
    }
    vessel mut last = -1;
    vessel mut members = Vec::new();
    vessel mut way = ways[header * TARGET + INTO];
    // Every way to the entry is one from the entry.
    while way >= 0 && header != 0 {
        // Without the header, only a block of the loop is out of reach of the entry.
        vessel found = reaching(ways, ways[way], header, 1, &mut *inside);
        if found.len() > 0 {
            leave(&found, &mut *inside);
            if last >= 0 {
                return -1;
            }
            last = ways[way];
            members = found;
        }
        way = ways[way + 1];
    }
    for i in 0..members.len() {
        inside[members[i]] = 1;
    }
    return last;
}

/// The numbers of the blocks that `find_loop` has marked, in their order. This looks only at
/// the numbers from the lowest to the highest.
expose rite list_members(ways: &Vec[int], header: int, last: int, inside: &mut Vec[int]) -> Vec[int] {
    vessel found = reaching(ways, last, header, 0, &mut *inside);
    vessel mut lowest = header;
    vessel mut highest = header;
    for i in 0..found.len() {
        inside[found[i]] = 1;
        if found[i] < lowest {
            lowest = found[i];
        } else if found[i] > highest {
            highest = found[i];
        }
    }
    vessel mut members = Vec::new();
    for number in lowest..highest + 1 {
        if inside[number] == 1 {
            members.push(number);
        }
    }
    return members;
}

/// The blocks that go back to a header, each once. A block from which one of them can be reached
/// is in the loop too, and shows so by its mark, so that many ways back cost no more than one.
rite find_ways_back(ways: &Vec[int], header: int, inside: &mut Vec[int]) -> Vec[int] {
    vessel mut found = Vec::new();
    vessel mut members = Vec::new();
    vessel mut way = ways[header * TARGET + INTO];
    while way >= 0 {
        vessel from = ways[way];
        way = ways[way + 1];
        // A block with several ways to the header has them one after another.
        if found.len() > 0 && found[found.len() - 1] == from {
            continue;
        }
        if inside[from] == 0 {
            vessel more = reaching(ways, from, header, 1, &mut *inside);
            if more.len() == 0 {
                continue;
            }
            for i in 0..more.len() {
                members.push(more[i]);
            }
        }
        found.push(from);
    }
    leave(&members, &mut *inside);
    return found;
}

rite join_in(code: &mut Vec[int], function: int) {
    vessel blocks = list_blocks(&*code, function);
    vessel ways = find_ways(&*code, &blocks);
    vessel mut inside = Vec::new();
    for _ in 0..blocks.len() {
        inside.push(0);
    }
    for header in 1..blocks.len() {
        vessel back = find_ways_back(&ways, header, &mut inside);
        if back.len() < 2 {
            continue;
        }
        vessel joined = mir::add(&mut *code, mir::CASES + 1);
        mir::end_block(&mut *code, joined, mir::JUMP, mir::NONE, blocks[header], mir::NONE);
        vessel mut last = back[0];
        for i in 0..back.len() {
            mir::redirect(&mut *code, blocks[back[i]], blocks[header], joined);
            if back[i] > last {
                last = back[i];
            }
        }
        code[joined + mir::NEXT] = code[blocks[last] + mir::NEXT];
        code[blocks[last] + mir::NEXT] = joined;
    }
    inline::number_blocks(&mut *code, function);
}

/// Let all ways back to the header of a loop go through one block, as only a loop with a
/// single last block is found. Otherwise a loop with `continue` would lose what others get.
expose rite join_ways_back(code: &mut Vec[int]) {
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if code[code[function + mir::FIRST_BLOCK] + mir::END] != mir::EXTERN {
            join_in(&mut *code, function);
        }
        function = code[function + mir::NEXT];
    }
}

/// Whether a block goes to one of its own loop that is not the header.
rite goes_on(code: &Vec[int], inside: &Vec[int], header: int, to: int) -> bool {
    return to != mir::NONE && to != header && inside[code[to + mir::BLOCK_NUMBER]] == 1;
}

/// Whether the way out of a loop that counts is the one at the end, and no other loop is in it.
rite is_innermost(code: &Vec[int], blocks: &Vec[int], members: &Vec[int], inside: &Vec[int], header: int) -> bool {
    if inside[code[code[header + mir::YES] + mir::BLOCK_NUMBER]] == 0 || inside[code[code[header + mir::NO] + mir::BLOCK_NUMBER]] == 1 {
        return false;
    }
    return has_no_loop(code, blocks, members, inside, header);
}

/// Whether only the header of a loop can come after itself. `members` has the numbers of its
/// blocks in their order.
expose rite has_no_loop(code: &Vec[int], blocks: &Vec[int], members: &Vec[int], inside: &Vec[int], header: int) -> bool {
    // How many ways into each block are left, from the first block of the loop to the last.
    vessel lowest = members[0];
    vessel mut waiting = Vec::new();
    for _ in lowest..members[members.len() - 1] + 1 {
        waiting.push(0);
    }
    for at in 0..members.len() {
        vessel block = blocks[members[at]];
        for i in 0..lifetimes::successor_count(code, block) {
            vessel to = lifetimes::successor(code, block, i);
            if goes_on(code, inside, header, to) {
                vessel target = code[to + mir::BLOCK_NUMBER] - lowest;
                waiting[target] = waiting[target] + 1;
            }
        }
    }
    vessel mut left = members.len();
    vessel mut pending = Vec::new();
    pending.push(header);
    while pending.len() > 0 {
        vessel block = match pending.pop() {
            Some(next) => next,
            None => header,
        };
        left = left - 1;
        for i in 0..lifetimes::successor_count(code, block) {
            vessel to = lifetimes::successor(code, block, i);
            if goes_on(code, inside, header, to) {
                vessel target = code[to + mir::BLOCK_NUMBER] - lowest;
                waiting[target] = waiting[target] - 1;
                if waiting[target] == 0 {
                    pending.push(to);
                }
            }
        }
    }
    return left == 0;
}

/// Whether an instruction changes no length of a vector, and nothing that a reference
/// points at.
rite keeps_lengths(code: &Vec[int], row: int) -> bool {
    vessel operation = code[row + mir::OPERATION];
    if operation == mir::CALL {
        vessel number = supply::plain(code[row + mir::FIRST]);
        return number != mir::RT_VEC_PUSH && number != mir::RT_VEC_POP && number != mir::RT_VEC_TAKE && number != mir::RT_READ_BYTES;
    }
    return operation == mir::STRING || operation == mir::LOAD || operation == mir::LOAD_REF || operation == mir::UNARY || operation == mir::BINARY || operation == mir::SPARE;
}

expose rite is_changed(code: &Vec[int], counted: &Vec[int], local: int) -> bool {
    return counted[counted[CHANGED] + code[local + mir::NUMBER]] == 1;
}

/// The instruction of the loop that makes a temporary, or `mir::NONE`.
expose rite made(code: &Vec[int], counted: &Vec[int], value: int) -> int {
    if value == mir::NONE || code[value + mir::KIND] != mir::TEMP {
        return mir::NONE;
    }
    return counted[counted[TEMPORARIES] + 2 * code[value + mir::NUMBER]];
}

/// Whether the counter has its next value when the loop makes a temporary.
expose rite is_late(code: &Vec[int], counted: &Vec[int], value: int) -> bool {
    return counted[counted[TEMPORARIES] + 2 * code[value + mir::NUMBER] + 1] == 1;
}

/// Count the uses of the temporaries of an instruction, or take them back.
expose rite count_uses(code: &Vec[int], row: int, by: int, uses: &mut Vec[int]) {
    for i in 0..lifetimes::operand_count(code, row) {
        vessel value = lifetimes::operand(code, row, i);
        if value != mir::NONE {
            vessel slot = code[value + mir::NUMBER];
            uses[slot] = uses[slot] + by;
        }
    }
}

/// The same for all instructions of a block, and for the value that it ends with.
expose rite count_block(code: &Vec[int], block: int, by: int, uses: &mut Vec[int]) {
    vessel mut row = code[block + mir::INSTRUCTIONS];
    while row != mir::NONE {
        count_uses(code, row, by, &mut *uses);
        row = code[row + mir::NEXT];
    }
    vessel value = code[block + mir::VALUE];
    if value != mir::NONE && code[value + mir::KIND] == mir::TEMP {
        vessel slot = code[value + mir::NUMBER];
        uses[slot] = uses[slot] + by;
    }
}

/// How many uses each temporary of a rite has.
expose rite find_uses(code: &Vec[int], function: int, blocks: &Vec[int]) -> Vec[int] {
    vessel mut uses = Vec::new();
    for _ in 0..inline::count(code, code[function + mir::FIRST_TEMP]) {
        uses.push(0);
    }
    for number in 0..blocks.len() {
        count_block(code, blocks[number], 1, &mut uses);
    }
    return uses;
}

/// For each local, 1 if something takes a reference to it.
expose rite find_borrowed(code: &Vec[int], function: int) -> Vec[int] {
    vessel mut borrowed = Vec::new();
    for _ in 0..inline::count(code, code[function + mir::FIRST_LOCAL]) {
        borrowed.push(0);
    }
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if code[row + mir::OPERATION] == mir::BORROW_LOCAL {
                borrowed[code[code[row + mir::FIRST] + mir::NUMBER]] = 1;
            }
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    return borrowed;
}

/// Whether a block outside of the loop uses a temporary that the loop makes. `uses` has how
/// many uses each one has in the rite, before and after this.
rite is_used_outside(code: &Vec[int], blocks: &Vec[int], members: &Vec[int], uses: &mut Vec[int]) -> bool {
    for i in 0..members.len() {
        count_block(code, blocks[members[i]], -1, &mut *uses);
    }
    vessel mut is_used = false;
    for i in 0..members.len() {
        vessel mut row = code[blocks[members[i]] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            vessel out = code[row + mir::OUT];
            if out != mir::NONE && uses[code[out + mir::NUMBER]] != 0 {
                is_used = true;
            }
            row = code[row + mir::NEXT];
        }
    }
    for i in 0..members.len() {
        count_block(code, blocks[members[i]], 1, &mut *uses);
    }
    return is_used;
}

/// Whether a value is the counter plus one.
rite is_next(code: &Vec[int], counted: &Vec[int], value: int) -> bool {
    vessel sum = made(code, counted, value);
    if sum == mir::NONE || code[sum + mir::OPERATION] != mir::BINARY || code[sum + mir::FIRST] != mir::ADD {
        return false;
    }
    vessel read = made(code, counted, code[sum + mir::VALUES]);
    vessel one = code[sum + mir::VALUES + 1];
    if read == mir::NONE || code[one + mir::KIND] != mir::INT || code[one + mir::NUMBER] != 1 {
        return false;
    }
    return code[read + mir::OPERATION] == mir::LOAD && code[read + mir::FIRST] == counted[COUNTER];
}

/// Mark what the blocks of the loop make and change. False if a vector may change its
/// length, or if something else than the last block changes the counter.
rite mark(code: &Vec[int], blocks: &Vec[int], members: &Vec[int], last: int, borrowed: &Vec[int], counted: &mut Vec[int]) -> bool {
    vessel counter = counted[COUNTER];
    vessel temporaries = counted[TEMPORARIES];
    vessel changed = counted[CHANGED];
    vessel mut next = mir::NONE;
    for at in 0..members.len() {
        vessel number = members[at];
        vessel mut row = code[blocks[number] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            vessel operation = code[row + mir::OPERATION];
            vessel out = code[row + mir::OUT];
            if operation == mir::STORE || operation == mir::RELEASE {
                vessel local = code[row + mir::FIRST];
                counted[changed + code[local + mir::NUMBER]] = 1;
                if borrowed[code[local + mir::NUMBER]] == 1 {
                    counted[CHANGES_BORROWED] = 1;
                }
                if local == counter {
                    if next != mir::NONE || number != last || operation == mir::RELEASE {
                        return false;
                    }
                    next = code[row + mir::SECOND];
                }
            } else if !keeps_lengths(code, row) {
                return false;
            }
            if out != mir::NONE {
                vessel place = temporaries + 2 * code[out + mir::NUMBER];
                counted[place] = row;
                if number == last && next != mir::NONE {
                    counted[place + 1] = 1;
                }
            }
            row = code[row + mir::NEXT];
        }
    }
    return is_next(code, &*counted, next);
}

/// Where `find` writes what it finds out about a loop. All loops of a rite share it.
expose rite make_room(uses: &Vec[int], borrowed: &Vec[int]) -> Vec[int] {
    vessel mut counted = Vec::new();
    for _ in 0..ROOM + 2 * uses.len() + borrowed.len() {
        counted.push(0);
    }
    counted[TEMPORARIES] = ROOM;
    counted[CHANGED] = ROOM + 2 * uses.len();
    return counted;
}

/// Take what `find` has written about the blocks of a loop back.
expose rite forget(code: &Vec[int], blocks: &Vec[int], members: &Vec[int], inside: &mut Vec[int], counted: &mut Vec[int]) {
    leave(members, &mut *inside);
    counted[CHANGES_BORROWED] = 0;
    for i in 0..members.len() {
        vessel mut row = code[blocks[members[i]] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            vessel out = code[row + mir::OUT];
            if out != mir::NONE {
                vessel place = counted[TEMPORARIES] + 2 * code[out + mir::NUMBER];
                counted[place] = mir::NONE;
                counted[place + 1] = 0;
            }
            if code[row + mir::OPERATION] == mir::STORE || code[row + mir::OPERATION] == mir::RELEASE {
                vessel place = counted[CHANGED] + code[code[row + mir::FIRST] + mir::NUMBER];
                counted[place] = 0;
            }
            row = code[row + mir::NEXT];
        }
    }
}

/// Take the loop with this header apart. The result has the numbers of its blocks in their
/// order, or nothing if the loop has to stay as it is. `uses` has how many uses each temporary
/// has in the rite, and `borrowed` a 1 for each local that something takes a reference to.
/// `forget` has to follow before the next loop.
expose rite find(code: &Vec[int], header: int, blocks: &Vec[int], ways: &Vec[int], uses: &mut Vec[int], borrowed: &Vec[int], inside: &mut Vec[int], counted: &mut Vec[int]) -> Vec[int] {
    vessel number = code[header + mir::BLOCK_NUMBER];
    vessel last = find_loop(code, blocks, ways, number, &mut *inside);
    if last < 0 {
        return Vec::new();
    }
    vessel members = list_members(ways, number, last, &mut *inside);
    vessel compared = condition(code, header);
    counted[HEADER] = header;
    counted[COUNTER] = code[maker(code, header, code[compared + mir::VALUES]) + mir::FIRST];
    counted[END] = code[compared + mir::VALUES + 1];
    if !is_innermost(code, blocks, &members, &*inside, header) || !mark(code, blocks, &members, last, borrowed, &mut *counted) || is_used_outside(code, blocks, &members, &mut *uses) {
        forget(code, blocks, &members, &mut *inside, &mut *counted);
        return Vec::new();
    }
    return members;
}

/* ---------------------------------------------------------- before the loop */

expose rite is_constant(code: &Vec[int], value: int) -> bool {
    return value != mir::NONE && code[value + mir::KIND] == mir::INT;
}

expose rite is_number(code: &Vec[int], value: int, number: int) -> bool {
    return is_constant(code, value) && code[value + mir::NUMBER] == number;
}

/// Whether a value is a constant that is too large to calculate with here.
expose rite is_large(code: &Vec[int], value: int) -> bool {
    return is_constant(code, value) && (code[value + mir::NUMBER] > LIMIT || code[value + mir::NUMBER] < -LIMIT);
}

expose rite number(code: &mut Vec[int], value: int) -> int {
    return mir::constant(&mut *code, mir::INT, value);
}

rite is_same(code: &Vec[int], left: int, right: int) -> bool {
    return left == right || is_constant(code, right) && is_number(code, left, code[right + mir::NUMBER]);
}

/// The result of something that is calculated already, or `mir::NONE`.
expose rite recall(code: &Vec[int], known: &Vec[int], operation: int, first: int, left: int, right: int) -> int {
    vessel mut at = 0;
    while at < known.len() {
        if known[at] == operation && known[at + 1] == first && is_same(code, known[at + 2], left) && is_same(code, known[at + 3], right) {
            return known[at + 4];
        }
        at = at + KNOWN;
    }
    return mir::NONE;
}

expose rite remember(known: &mut Vec[int], operation: int, first: int, left: int, right: int, result: int) {
    known.push(operation);
    known.push(first);
    known.push(left);
    known.push(right);
    known.push(result);
}

/// Emit an operation on `first` and up to two values, with a new temporary for its result.
expose rite emit(code: &mut Vec[int], operation: int, first: int, left: int, right: int, tissue_kind: int) -> int {
    vessel out = mir::add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissue_kind);
    vessel row = mir::emit(&mut *code, mir::NONE, operation, out, first, mir::NONE);
    if left != mir::NONE {
        mir::add_value(&mut *code, row, left);
    }
    if right != mir::NONE {
        mir::add_value(&mut *code, row, right);
    }
    return out;
}

/// The same, unless the result is there already.
expose rite compute(code: &mut Vec[int], known: &mut Vec[int], operation: int, first: int, left: int, right: int, tissue_kind: int) -> int {
    vessel mut result = recall(&*code, &*known, operation, first, left, right);
    if result == mir::NONE {
        result = emit(&mut *code, operation, first, left, right, tissue_kind);
        remember(&mut *known, operation, first, left, right, result);
    }
    return result;
}

expose rite binary(code: &mut Vec[int], known: &mut Vec[int], operator: int, left: int, right: int) -> int {
    if is_constant(&*code, left) && is_constant(&*code, right) && !is_large(&*code, left) && !is_large(&*code, right) {
        vessel first = code[left + mir::NUMBER];
        vessel second = code[right + mir::NUMBER];
        vessel result = if operator == mir::ADD {
            first + second
        } else if operator == mir::SUB {
            first - second
        } else {
            first * second
        };
        return number(&mut *code, result);
    } else if operator == mir::MUL && (is_number(&*code, left, 0) || is_number(&*code, right, 0)) {
        return number(&mut *code, 0);
    } else if operator == mir::MUL && is_number(&*code, right, 1) || operator != mir::MUL && is_number(&*code, right, 0) {
        return left;
    } else if operator == mir::MUL && is_number(&*code, left, 1) || operator == mir::ADD && is_number(&*code, left, 0) {
        return right;
    }
    return compute(&mut *code, &mut *known, mir::BINARY, operator, left, right, tissues::INT);
}

/// A value that is the same on each turn, for use before the loop, or `mir::NONE`.
expose rite fixed(code: &mut Vec[int], known: &mut Vec[int], counted: &Vec[int], value: int) -> int {
    vessel row = made(&*code, counted, value);
    if row == mir::NONE {
        return value;
    }
    vessel operation = code[row + mir::OPERATION];
    vessel first = code[row + mir::FIRST];
    vessel tissue_kind = code[value + mir::TISSUE];
    if operation == mir::BINARY && tissue_kind == tissues::INT && (first == mir::ADD || first == mir::SUB || first == mir::MUL) {
        vessel one = code[row + mir::VALUES];
        vessel other = code[row + mir::VALUES + 1];
        vessel left = fixed(&mut *code, &mut *known, counted, one);
        vessel right = fixed(&mut *code, &mut *known, counted, other);
        if left == mir::NONE || right == mir::NONE {
            return mir::NONE;
        }
        return binary(&mut *code, &mut *known, first, left, right);
    } else if tissues::is_counted(tissue_kind) {
        // One of two blocks would live too long.
        return mir::NONE;
    } else if operation == mir::LOAD && !is_changed(&*code, counted, first) {
        return compute(&mut *code, &mut *known, mir::LOAD, first, mir::NONE, mir::NONE, tissue_kind);
    } else if operation == mir::LOAD_REF && counted[CHANGES_BORROWED] == 0 {
        vessel reference = fixed(&mut *code, &mut *known, counted, first);
        if reference != mir::NONE {
            return compute(&mut *code, &mut *known, mir::LOAD_REF, reference, mir::NONE, mir::NONE, tissue_kind);
        }
    }
    return mir::NONE;
}
