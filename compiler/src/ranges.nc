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
graft lifetimes;
graft mir;
graft supply;
graft tissues;

/// The largest start, end, base and step. An index made of them cannot wrap.
fossil LIMIT: int = 1073741824;
/// The fewest turns that are worth the tests.
fossil SHORTEST: int = 8;
/// Where a vector has its length and the address of its items, and the size of an item.
fossil VECTOR_LENGTH: int = 0;
fossil VECTOR_VALUES: int = 16;
fossil ITEM: int = 8;

// A loop whose counter grows by one on each turn, in its last block. The numbers of its
// blocks, temporaries and locals are places in the lists behind.
fossil HEADER: int = 0;
fossil COUNTER: int = 1;
fossil END: int = 2;
/// 1 if the loop may change what a reference points at.
fossil CHANGES_BORROWED: int = 3;
/// Where the temporaries and the locals start.
fossil TEMPORARIES: int = 4;
fossil CHANGED: int = 5;
/// 1 for each block of the loop, and 0 for the others.
fossil INSIDE: int = 6;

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

/// What the blocks before a loop have calculated: an operation, what it works on in three
/// places, and the temporary with the result.
fossil KNOWN: int = 5;

/// An access that loses its check: its instruction, the address, the step, and the
/// temporary with the counter.
fossil TRUSTED: int = 4;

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
rite condition(code: &Vec[int], header: int) -> int {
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
rite list_blocks(code: &Vec[int], function: int) -> Vec[int] {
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
rite find_loop(code: &Vec[int], blocks: &Vec[int], header: int, inside: &mut Vec[int]) -> int {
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

/// Whether only the header can come after itself, and the way out of the header is the one
/// at the end.
rite is_innermost(code: &Vec[int], blocks: &Vec[int], inside: &Vec[int], header: int) -> bool {
    if inside[code[code[header + mir::YES] + mir::BLOCK_NUMBER]] == 0 || inside[code[code[header + mir::NO] + mir::BLOCK_NUMBER]] == 1 {
        return false;
    }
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
        return number != mir::RT_VEC_PUSH && number != mir::RT_VEC_POP && number != mir::RT_VEC_TAKE;
    }
    return operation == mir::STRING || operation == mir::LOAD || operation == mir::LOAD_REF || operation == mir::UNARY || operation == mir::BINARY || operation == mir::SPARE;
}

rite is_inside(counted: &Vec[int], block: int) -> bool {
    return counted[INSIDE + block] == 1;
}

rite is_changed(code: &Vec[int], counted: &Vec[int], local: int) -> bool {
    return counted[counted[CHANGED] + code[local + mir::NUMBER]] == 1;
}

/// The instruction of the loop that makes a temporary, or `mir::NONE`.
rite made(code: &Vec[int], counted: &Vec[int], value: int) -> int {
    if value == mir::NONE || code[value + mir::KIND] != mir::TEMP {
        return mir::NONE;
    }
    return counted[counted[TEMPORARIES] + 2 * code[value + mir::NUMBER]];
}

/// Whether the counter has its next value when the loop makes a temporary.
rite is_late(code: &Vec[int], counted: &Vec[int], value: int) -> bool {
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
rite find(code: &Vec[int], function: int, header: int, blocks: &Vec[int]) -> Vec[int] {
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

rite is_constant(code: &Vec[int], value: int) -> bool {
    return value != mir::NONE && code[value + mir::KIND] == mir::INT;
}

rite is_number(code: &Vec[int], value: int, number: int) -> bool {
    return is_constant(code, value) && code[value + mir::NUMBER] == number;
}

/// Whether a value is a constant that is too large to calculate with here.
rite is_large(code: &Vec[int], value: int) -> bool {
    return is_constant(code, value) && (code[value + mir::NUMBER] > LIMIT || code[value + mir::NUMBER] < -LIMIT);
}

rite number(code: &mut Vec[int], value: int) -> int {
    return mir::constant(&mut *code, mir::INT, value);
}

rite is_same(code: &Vec[int], left: int, right: int) -> bool {
    return left == right || is_constant(code, right) && is_number(code, left, code[right + mir::NUMBER]);
}

/// The result of something that is calculated already, or `mir::NONE`.
rite recall(code: &Vec[int], known: &Vec[int], operation: int, first: int, left: int, right: int) -> int {
    vessel mut at = 0;
    while at < known.len() {
        if known[at] == operation && known[at + 1] == first && is_same(code, known[at + 2], left) && is_same(code, known[at + 3], right) {
            return known[at + 4];
        }
        at = at + KNOWN;
    }
    return mir::NONE;
}

rite remember(known: &mut Vec[int], operation: int, first: int, left: int, right: int, result: int) {
    known.push(operation);
    known.push(first);
    known.push(left);
    known.push(right);
    known.push(result);
}

/// Emit an operation on `first` and up to two values, with a new temporary for its result.
rite emit(code: &mut Vec[int], operation: int, first: int, left: int, right: int, tissue_kind: int) -> int {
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
rite compute(code: &mut Vec[int], known: &mut Vec[int], operation: int, first: int, left: int, right: int, tissue_kind: int) -> int {
    vessel mut result = recall(&*code, &*known, operation, first, left, right);
    if result == mir::NONE {
        result = emit(&mut *code, operation, first, left, right, tissue_kind);
        remember(&mut *known, operation, first, left, right, result);
    }
    return result;
}

rite binary(code: &mut Vec[int], known: &mut Vec[int], operator: int, left: int, right: int) -> int {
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
rite fixed(code: &mut Vec[int], known: &mut Vec[int], counted: &Vec[int], value: int) -> int {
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

/// Take an index apart. Its parts may wrap: the sum is still the index in the numbers of 64
/// bits, and the tests keep the sum itself from it.
rite index(code: &mut Vec[int], known: &mut Vec[int], counted: &Vec[int], value: int) -> Option[Index] {
    vessel same = fixed(&mut *code, &mut *known, counted, value);
    if same != mir::NONE {
        return Some(Index { base: same, step: number(&mut *code, 0), counter: mir::NONE, });
    }
    vessel row = made(&*code, counted, value);
    vessel operator = code[row + mir::FIRST];
    if code[row + mir::OPERATION] == mir::LOAD && operator == counted[COUNTER] && !is_late(&*code, counted, value) {
        return Some(Index { base: number(&mut *code, 0), step: number(&mut *code, 1), counter: value, });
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
        vessel base = binary(&mut *code, &mut *known, operator, left.base, right.base);
        vessel step = binary(&mut *code, &mut *known, operator, left.step, right.step);
        return Some(Index { base: base, step: step, counter: counter, });
    } else if operator == mir::MUL && (is_number(&*code, left.step, 0) || is_number(&*code, right.step, 0)) {
        vessel mut factor = right.base;
        vessel mut base = left.base;
        vessel mut step = left.step;
        if !is_number(&*code, right.step, 0) {
            factor = left.base;
            base = right.base;
            step = right.step;
        }
        base = binary(&mut *code, &mut *known, mir::MUL, base, factor);
        step = binary(&mut *code, &mut *known, mir::MUL, step, factor);
        return Some(Index { base: base, step: step, counter: counter, });
    }
    return None;
}

/// Go on to a new block if the comparison holds, and to the loop with its checks if not.
/// False if it never holds.
rite require(code: &mut Vec[int], known: &mut Vec[int], header: int, operator: int, left: int, right: int) -> bool {
    if is_constant(&*code, left) && is_constant(&*code, right) {
        vessel first = code[left + mir::NUMBER];
        vessel second = code[right + mir::NUMBER];
        if operator == mir::LT {
            return first < second;
        } else if operator == mir::LE {
            return first <= second;
        }
        return first >= second;
    }
    if recall(&*code, &*known, mir::BINARY, operator, left, right) == mir::NONE {
        vessel holds = compute(&mut *code, &mut *known, mir::BINARY, operator, left, right, tissues::BOOL);
        vessel next = mir::add_block(&mut *code);
        mir::finish(&mut *code, mir::BRANCH, holds, next, header);
        code[mir::CURRENT] = next;
    }
    return true;
}

/// How to have the vector of an access before the loop.
rite origin(code: &mut Vec[int], known: &mut Vec[int], counted: &Vec[int], vector: int) -> Option[Origin] {
    vessel row = made(&*code, counted, vector);
    if row == mir::NONE {
        return Some(Origin { operation: mir::NONE, from: vector, });
    }
    vessel first = code[row + mir::FIRST];
    if code[row + mir::OPERATION] == mir::LOAD && !is_changed(&*code, counted, first) {
        return Some(Origin { operation: mir::LOAD, from: first, });
    } else if code[row + mir::OPERATION] == mir::LOAD_REF && counted[CHANGES_BORROWED] == 0 {
        vessel reference = fixed(&mut *code, &mut *known, counted, first);
        if reference != mir::NONE {
            return Some(Origin { operation: mir::LOAD_REF, from: reference, });
        }
    }
    return None;
}

/// What a vector has at a distance. It is read again in each block that needs it, because a
/// counted temporary of two blocks lives too long.
rite part(code: &mut Vec[int], known: &mut Vec[int], vector: int, origin: &Origin, distance: int) -> int {
    vessel place = number(&mut *code, distance);
    // The place of a value in `known` has no number that is an operation.
    vessel operation = -1 - origin.operation;
    vessel mut result = recall(&*code, &*known, operation, origin.from, place, mir::NONE);
    if result == mir::NONE {
        vessel mut from = origin.from;
        if origin.operation != mir::NONE {
            vessel tissue_kind = code[vector + mir::TISSUE];
            from = emit(&mut *code, origin.operation, from, mir::NONE, mir::NONE, tissue_kind);
        }
        result = emit(&mut *code, mir::MEMORY, mir::READ, from, place, tissues::INT);
        remember(&mut *known, operation, origin.from, place, mir::NONE, result);
    }
    return result;
}

/// Test the first and the last index of an access. False if it has to keep its check.
rite check(code: &mut Vec[int], known: &mut Vec[int], header: int, vector: int, origin: &Origin, index: &Index, first: int, last: int) -> bool {
    if is_large(&*code, index.base) || is_large(&*code, index.step) {
        return false;
    }
    vessel least = number(&mut *code, -LIMIT);
    vessel most = number(&mut *code, LIMIT);
    require(&mut *code, &mut *known, header, mir::GE, index.base, least);
    require(&mut *code, &mut *known, header, mir::LE, index.base, most);
    require(&mut *code, &mut *known, header, mir::GE, index.step, least);
    require(&mut *code, &mut *known, header, mir::LE, index.step, most);
    vessel zero = number(&mut *code, 0);
    vessel far = binary(&mut *code, &mut *known, mir::MUL, last, index.step);
    vessel near = binary(&mut *code, &mut *known, mir::MUL, first, index.step);
    vessel at_last = binary(&mut *code, &mut *known, mir::ADD, index.base, far);
    vessel at_first = binary(&mut *code, &mut *known, mir::ADD, index.base, near);
    vessel is_known = is_constant(&*code, index.step);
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
rite test(code: &mut Vec[int], counted: &Vec[int], blocks: &Vec[int]) -> Vec[int] {
    vessel mut trusted = Vec::new();
    vessel mut known = Vec::new();
    vessel header = counted[HEADER];
    code[mir::CURRENT] = mir::add_block(&mut *code);
    vessel end = fixed(&mut *code, &mut known, counted, counted[END]);
    vessel limit = number(&mut *code, LIMIT);
    if end == mir::NONE || !require(&mut *code, &mut known, header, mir::LE, end, limit) {
        return trusted;
    }
    vessel first = compute(&mut *code, &mut known, mir::LOAD, counted[COUNTER], mir::NONE, mir::NONE, tissues::INT);
    vessel least = number(&mut *code, -LIMIT);
    vessel shortest = number(&mut *code, SHORTEST);
    require(&mut *code, &mut known, header, mir::GE, first, least);
    require(&mut *code, &mut known, header, mir::LT, first, end);
    vessel turns = binary(&mut *code, &mut known, mir::SUB, end, first);
    require(&mut *code, &mut known, header, mir::GE, turns, shortest);
    vessel one = number(&mut *code, 1);
    vessel last = binary(&mut *code, &mut known, mir::SUB, end, one);

    vessel mut rows = Vec::new();
    vessel mut origins = Vec::new();
    vessel mut indexes = Vec::new();
    for at in 0..blocks.len() {
        // The header also runs with the counter at the end.
        vessel mut row = mir::NONE;
        if is_inside(counted, at) && blocks[at] != header {
            row = code[blocks[at] + mir::INSTRUCTIONS];
        }
        while row != mir::NONE {
            if is_access(&*code, row) {
                vessel vector = code[row + mir::VALUES];
                vessel item = code[row + mir::VALUES + 1];
                match origin(&mut *code, &mut known, counted, vector) {
                    Some(from) => match index(&mut *code, &mut known, counted, item) {
                        Some(place) => {
                            if check(&mut *code, &mut known, header, vector, &from, &place, first, last) {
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

    vessel size = number(&mut *code, ITEM);
    for i in 0..rows.len() {
        vessel vector = code[rows[i] + mir::VALUES];
        vessel items = part(&mut *code, &mut known, vector, &origins[i], VECTOR_VALUES);
        vessel distance = binary(&mut *code, &mut known, mir::MUL, indexes[i].base, size);
        trusted.push(rows[i]);
        trusted.push(binary(&mut *code, &mut known, mir::ADD, items, distance));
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
    if is_number(&*code, step, 0) {
        operation = mir::READ;
        place = step;
    } else if !is_number(&*code, step, 1) {
        place = emit(&mut *code, mir::BINARY, mir::MUL, counter, step, tissues::INT);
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

/// Append the copy of the loop. The current block goes to it.
rite copy(code: &mut Vec[int], function: int, counted: &Vec[int], blocks: &Vec[int], trusted: &Vec[int]) {
    vessel mut targets = Vec::new();
    for at in 0..blocks.len() {
        if is_inside(counted, at) {
            targets.push(mir::add_block(&mut *code));
        } else {
            targets.push(blocks[at]);
        }
    }
    vessel mut temporaries = Vec::new();
    vessel mut slot = code[function + mir::FIRST_TEMP];
    for _ in 0..(counted[CHANGED] - counted[TEMPORARIES]) / 2 {
        if made(&*code, counted, slot) == mir::NONE {
            temporaries.push(slot);
        } else {
            vessel tissue_kind = code[slot + mir::TISSUE];
            temporaries.push(mir::add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissue_kind));
        }
        slot = code[slot + mir::NEXT];
    }
    vessel mut locals = Vec::new();
    slot = code[function + mir::FIRST_LOCAL];
    while slot != mir::NONE {
        locals.push(slot);
        slot = code[slot + mir::NEXT];
    }
    vessel top = code[counted[HEADER] + mir::BLOCK_NUMBER];
    mir::jump(&mut *code, targets[top]);
    vessel mut done = 0;
    for at in 0..blocks.len() {
        if is_inside(counted, at) {
            code[mir::CURRENT] = targets[at];
            vessel mut row = code[blocks[at] + mir::INSTRUCTIONS];
            while row != mir::NONE {
                if done < trusted.len() && trusted[done] == row {
                    trust(&mut *code, &temporaries, trusted, done);
                    done = done + TRUSTED;
                } else {
                    inline::copy_row(&mut *code, &locals, &temporaries, row);
                }
                row = code[row + mir::NEXT];
            }
            inline::copy_end(&mut *code, &targets, &temporaries, blocks[at]);
        }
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

/// Count the uses of the temporaries of an instruction, or take them back.
rite count_uses(code: &Vec[int], row: int, by: int, uses: &mut Vec[int]) {
    for i in 0..lifetimes::operand_count(code, row) {
        vessel value = lifetimes::operand(code, row, i);
        if value != mir::NONE {
            vessel slot = code[value + mir::NUMBER];
            uses[slot] = uses[slot] + by;
        }
    }
}

/// Drop what the new blocks calculate for no use: the indexes of the checks that are gone.
rite drop_unused(code: &mut Vec[int]) {
    vessel mut uses = Vec::new();
    for _ in 0..code[mir::TEMP_COUNT] {
        uses.push(0);
    }
    vessel mut block = code[mir::BLOCKS];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            count_uses(&*code, row, 1, &mut uses);
            row = code[row + mir::NEXT];
        }
        vessel value = code[block + mir::VALUE];
        if value != mir::NONE && code[value + mir::KIND] == mir::TEMP {
            vessel slot = code[value + mir::NUMBER];
            uses[slot] = uses[slot] + 1;
        }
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
                    count_uses(&*code, row, -1, &mut uses);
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

/// Let the blocks outside of the loop go to the tests and not to the header.
rite enter(code: &mut Vec[int], counted: &Vec[int], blocks: &Vec[int], first: int) {
    for at in 0..blocks.len() {
        vessel block = blocks[at];
        if !is_inside(counted, at) {
            if code[block + mir::YES] == counted[HEADER] {
                code[block + mir::YES] = first;
            }
            if code[block + mir::NO] == counted[HEADER] {
                code[block + mir::NO] = first;
            }
            for i in 2..lifetimes::successor_count(&*code, block) {
                if lifetimes::successor(&*code, block, i) == counted[HEADER] {
                    vessel cases = code[block + mir::CASES];
                    code[cases + 2 + (i - 2) * 2] = first;
                }
            }
        }
    }
}

/// Put the tests and the copy between the header of a loop and the block before it.
rite check_loop(code: &mut Vec[int], function: int, previous: int, header: int) {
    vessel blocks = list_blocks(&*code, function);
    vessel counted = find(&*code, function, header, &blocks);
    if counted.len() == 0 {
        return;
    }
    vessel first_temp = code[function + mir::FIRST_TEMP];
    inline::open_list(&mut *code, mir::TEMPS, mir::TEMP_COUNT, first_temp);
    vessel last_temp = code[mir::TEMPS + 1];
    code[mir::BLOCKS] = mir::NONE;
    code[mir::BLOCKS + 1] = mir::NONE;
    vessel trusted = test(&mut *code, &counted, &blocks);
    if trusted.len() == 0 {
        code[last_temp + mir::NEXT] = mir::NONE;
    } else {
        copy(&mut *code, function, &counted, &blocks, &trusted);
        drop_unused(&mut *code);
        vessel first = code[mir::BLOCKS];
        vessel last = code[mir::BLOCKS + 1];
        enter(&mut *code, &counted, &blocks, first);
        code[previous + mir::NEXT] = first;
        code[last + mir::NEXT] = header;
        inline::number_blocks(&mut *code, function);
    }
    code[mir::CURRENT] = mir::NONE;
}

/// Give each innermost loop that only changes items a copy without checks.
expose rite check_before_loops(code: &mut Vec[int]) {
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        vessel mut previous = code[function + mir::FIRST_BLOCK];
        while previous != mir::NONE {
            vessel header = code[previous + mir::NEXT];
            if header != mir::NONE && condition(&*code, header) != mir::NONE {
                check_loop(&mut *code, function, previous, header);
            }
            previous = header;
        }
        function = code[function + mir::NEXT];
    }
}
