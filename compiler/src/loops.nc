// Loops that count, and what is the same on each of their turns.
//
// An innermost loop that counts from a start to an end by one, and changes the length of no
// vector, can get faster copies. The blocks before those calculate what the loop would
// calculate on each turn, once for each value.

graft std::collections::Vec;
graft lifetimes;
graft mir;
graft supply;
graft tissues;

/// The largest start, end, base and step. An index made of them cannot wrap.
expose fossil LIMIT: int = 1073741824;

// A loop whose counter grows by one on each turn, in its last block. The numbers of its
// blocks, temporaries and locals are places in the lists behind.
expose fossil HEADER: int = 0;
expose fossil COUNTER: int = 1;
expose fossil END: int = 2;
/// 1 if the loop may change what a reference points at.
expose fossil CHANGES_BORROWED: int = 3;
/// Where the temporaries and the locals start.
expose fossil TEMPORARIES: int = 4;
expose fossil CHANGED: int = 5;
/// 1 for each block of the loop, and 0 for the others.
fossil INSIDE: int = 6;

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

/// The blocks of a rite, by their numbers.
expose rite list_blocks(code: &Vec[int], function: int) -> Vec[int] {
    vessel mut blocks = Vec::new();
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        blocks.push(block);
        block = code[block + mir::NEXT];
    }
    return blocks;
}

/// The blocks from which `from` can be reached without `header`, and both. `ways` has a
/// block and the next place for each way into a block, and `into` the first place.
rite reaching(into: &Vec[int], ways: &Vec[int], from: int, header: int) -> Vec[int] {
    vessel mut found = Vec::new();
    for _ in 0..into.len() {
        found.push(0);
    }
    found[header] = 1;
    vessel mut pending = Vec::new();
    pending.push(from);
    while pending.len() > 0 {
        vessel block = match pending.pop() {
            Some(next) => next,
            None => header,
        };
        if found[block] == 0 {
            found[block] = 1;
            vessel mut way = into[block];
            while way >= 0 {
                pending.push(ways[way]);
                way = ways[way + 1];
            }
        }
    }
    return found;
}

/// The blocks of the loop with this header, by their numbers, if one block goes back to it.
/// The number of that block comes last.
expose rite find_loop(code: &Vec[int], blocks: &Vec[int], header: int, inside: &mut Vec[int]) -> int {
    vessel mut into = Vec::new();
    vessel mut ways = Vec::new();
    for _ in 0..blocks.len() {
        into.push(-1);
    }
    for number in 0..blocks.len() {
        for i in 0..lifetimes::successor_count(code, blocks[number]) {
            vessel to = lifetimes::successor(code, blocks[number], i);
            if to != mir::NONE {
                vessel target = code[to + mir::BLOCK_NUMBER];
                ways.push(number);
                ways.push(into[target]);
                into[target] = ways.len() - 2;
            }
        }
    }
    vessel mut last = -1;
    vessel mut way = into[header];
    while way >= 0 {
        // Without the header, only a block of the loop is out of reach of the entry.
        vessel before = reaching(&into, &ways, ways[way], header);
        if before[0] == 0 {
            if last >= 0 {
                return -1;
            }
            last = ways[way];
            for number in 0..blocks.len() {
                inside.push(before[number]);
            }
        }
        way = ways[way + 1];
    }
    return last;
}

/// Whether a block goes to one of its own loop that is not the header.
rite goes_on(code: &Vec[int], inside: &Vec[int], header: int, to: int) -> bool {
    return to != mir::NONE && to != header && inside[code[to + mir::BLOCK_NUMBER]] == 1;
}

/// Whether the way out of a loop that counts is the one at the end, and no other loop is in it.
rite is_innermost(code: &Vec[int], blocks: &Vec[int], inside: &Vec[int], header: int) -> bool {
    if inside[code[code[header + mir::YES] + mir::BLOCK_NUMBER]] == 0 || inside[code[code[header + mir::NO] + mir::BLOCK_NUMBER]] == 1 {
        return false;
    }
    return has_no_loop(code, blocks, inside, header);
}

/// Whether only the header of a loop can come after itself.
expose rite has_no_loop(code: &Vec[int], blocks: &Vec[int], inside: &Vec[int], header: int) -> bool {
    vessel mut waiting = Vec::new();
    for _ in 0..blocks.len() {
        waiting.push(0);
    }
    vessel mut left = 0;
    for number in 0..blocks.len() {
        if inside[number] == 1 {
            left = left + 1;
            for i in 0..lifetimes::successor_count(code, blocks[number]) {
                vessel to = lifetimes::successor(code, blocks[number], i);
                if goes_on(code, inside, header, to) {
                    vessel target = code[to + mir::BLOCK_NUMBER];
                    waiting[target] = waiting[target] + 1;
                }
            }
        }
    }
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
                vessel target = code[to + mir::BLOCK_NUMBER];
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

expose rite is_inside(counted: &Vec[int], block: int) -> bool {
    return counted[INSIDE + block] == 1;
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

/// Whether a block uses a temporary of the loop.
rite uses_made(code: &Vec[int], counted: &Vec[int], block: int) -> bool {
    vessel mut row = code[block + mir::INSTRUCTIONS];
    while row != mir::NONE {
        for i in 0..lifetimes::operand_count(code, row) {
            if made(code, counted, lifetimes::operand(code, row, i)) != mir::NONE {
                return true;
            }
        }
        row = code[row + mir::NEXT];
    }
    return made(code, counted, code[block + mir::VALUE]) != mir::NONE;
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
rite mark(code: &Vec[int], blocks: &Vec[int], last: int, counted: &mut Vec[int]) -> bool {
    vessel counter = counted[COUNTER];
    vessel temporaries = counted[TEMPORARIES];
    vessel changed = counted[CHANGED];
    vessel mut next = mir::NONE;
    for number in 0..blocks.len() {
        vessel mut row = mir::NONE;
        if is_inside(&*counted, number) {
            row = code[blocks[number] + mir::INSTRUCTIONS];
        }
        while row != mir::NONE {
            vessel operation = code[row + mir::OPERATION];
            vessel out = code[row + mir::OUT];
            if operation == mir::STORE || operation == mir::RELEASE {
                vessel local = code[row + mir::FIRST];
                counted[changed + code[local + mir::NUMBER]] = 1;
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

/// Take the loop with this header apart. The result is empty if it has to stay as it is.
expose rite find(code: &Vec[int], function: int, header: int, blocks: &Vec[int]) -> Vec[int] {
    vessel mut counted = Vec::new();
    vessel mut inside = Vec::new();
    vessel last = find_loop(code, blocks, code[header + mir::BLOCK_NUMBER], &mut inside);
    if last < 0 || !is_innermost(code, blocks, &inside, header) {
        return counted;
    }
    vessel compared = condition(code, header);
    counted.push(header);
    counted.push(code[maker(code, header, code[compared + mir::VALUES]) + mir::FIRST]);
    counted.push(code[compared + mir::VALUES + 1]);
    counted.push(0);
    counted.push(INSIDE + blocks.len());
    counted.push(0);
    for number in 0..blocks.len() {
        counted.push(inside[number]);
    }
    vessel mut slot = code[function + mir::FIRST_TEMP];
    while slot != mir::NONE {
        counted.push(mir::NONE);
        counted.push(0);
        slot = code[slot + mir::NEXT];
    }
    counted[CHANGED] = counted.len();
    slot = code[function + mir::FIRST_LOCAL];
    while slot != mir::NONE {
        counted.push(0);
        slot = code[slot + mir::NEXT];
    }

    vessel mut is_fit = mark(code, blocks, last, &mut counted);
    for number in 0..blocks.len() {
        if is_fit && inside[number] == 0 && uses_made(code, &counted, blocks[number]) {
            is_fit = false;
        }
        vessel mut row = code[blocks[number] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if code[row + mir::OPERATION] == mir::BORROW_LOCAL && is_changed(code, &counted, code[row + mir::FIRST]) {
                counted[CHANGES_BORROWED] = 1;
            }
            row = code[row + mir::NEXT];
        }
    }
    if !is_fit {
        return Vec::new();
    }
    return counted;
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
