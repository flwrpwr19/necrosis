// What is known before a program runs, and what it would calculate twice.
//
// A local that only ever has one constant is that constant. The rest of a division by a
// constant comes from its quotient, which the program often needs too. A calculation that
// was already done with the same values is not done again, and a test with a known answer
// goes straight on.
//
// All that is known of a block comes from the blocks that every way to it goes through, one
// after another. Where ways meet, only the locals that no way changes are still known. The
// first block of a loop starts with nothing: no value of one turn is taken for one of the
// next.

graft std::collections::Vec;
graft inline;
graft lifetimes;
graft loops;
graft mir;
graft supply;
graft tissues;

// A fact is a row of these numbers. The first four are what a value is known by, and the
// last one is the fact before it.
fossil WHAT: int = 0;
fossil OPERATOR: int = 1;
fossil LEFT: int = 2;
fossil RIGHT: int = 3;
fossil VALUE: int = 4;
fossil BEFORE: int = 5;
fossil FACT: int = 6;
fossil NOTHING: int = -1;

/// How many facts to look through for one, so that a large rite does not take too long. What
/// was calculated further back is calculated again.
fossil STEPS: int = 200;
/// How often to look at a rite again after tests are gone from it.
fossil ROUNDS: int = 10;

// What a fact can be, besides an operation with its result. Operations are above zero.
/// The value that a local has, or `mir::NONE` if that is not known.
fossil HOLDS: int = -1;
/// Which constant the tested value is.
fossil ANSWER: int = -2;

/* ------------------------------------------------------------------ values */

expose rite is_plain(tissue_kind: int) -> bool {
    return tissue_kind == tissues::INT || tissue_kind == tissues::FLOAT || tissue_kind == tissues::BOOL || tissue_kind == tissues::CHAR;
}

rite is_constant(code: &Vec[int], value: int) -> bool {
    return value != mir::NONE && code[value + mir::KIND] != mir::TEMP && code[value + mir::KIND] != mir::LOCAL;
}

/// Whether two values are the same constant, with the same bits, or the same temporary.
rite is_same(code: &Vec[int], first: int, second: int) -> bool {
    if first == second {
        return true;
    }
    return is_constant(code, first) && is_constant(code, second) && code[first + mir::KIND] == code[second + mir::KIND] && code[first + mir::NUMBER] == code[second + mir::NUMBER];
}

rite nothing_for(total: int) -> Vec[int] {
    vessel mut list = Vec::new();
    for _ in 0..total {
        list.push(mir::NONE);
    }
    return list;
}

/// What stands for a value: the one that `others` has for a temporary, or itself.
rite of(code: &Vec[int], others: &Vec[int], value: int) -> int {
    if value != mir::NONE && code[value + mir::KIND] == mir::TEMP && others[code[value + mir::NUMBER]] != mir::NONE {
        return others[code[value + mir::NUMBER]];
    }
    return value;
}

/// Let all of a rite use the values that `others` has for its temporaries.
rite use_others(code: &mut Vec[int], function: int, others: &Vec[int]) {
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            for i in 0..lifetimes::operand_count(&*code, row) {
                vessel old = lifetimes::operand(&*code, row, i);
                vessel new = of(&*code, others, old);
                if new != old {
                    inline::rename(&mut *code, row, old, new);
                }
            }
            row = code[row + mir::NEXT];
        }
        vessel value = of(&*code, others, code[block + mir::VALUE]);
        code[block + mir::VALUE] = value;
        block = code[block + mir::NEXT];
    }
}

/// Take an instruction out of a block. `previous` is the one before it there, or `mir::NONE`.
expose rite cut(code: &mut Vec[int], block: int, previous: int, row: int) {
    vessel next = code[row + mir::NEXT];
    if previous == mir::NONE {
        code[block + mir::INSTRUCTIONS] = next;
    } else {
        code[previous + mir::NEXT] = next;
    }
    if next == mir::NONE {
        code[block + mir::INSTRUCTIONS + 1] = previous;
    }
}

/* --------------------------------------------------------------- constants */

/// For each block, 1 if the rite can get there without going through the block `around`,
/// which is itself out of reach then.
rite reach(code: &Vec[int], blocks: &Vec[int], around: int) -> Vec[int] {
    vessel mut found = Vec::new();
    for _ in 0..blocks.len() {
        found.push(0);
    }
    vessel mut pending = Vec::new();
    pending.push(blocks[0]);
    while pending.len() > 0 {
        vessel block = match pending.pop() {
            Some(next) => next,
            None => blocks[0],
        };
        vessel number = code[block + mir::BLOCK_NUMBER];
        if found[number] == 0 && block != around {
            found[number] = 1;
            for i in 0..lifetimes::successor_count(code, block) {
                vessel to = lifetimes::successor(code, block, i);
                if to != mir::NONE {
                    pending.push(to);
                }
            }
        }
    }
    return found;
}

/// Whether a block reads a local before the instruction `until`.
rite loads(code: &Vec[int], block: int, local: int, until: int) -> bool {
    vessel mut row = code[block + mir::INSTRUCTIONS];
    while row != mir::NONE && row != until {
        if code[row + mir::OPERATION] == mir::LOAD && code[row + mir::FIRST] == local {
            return true;
        }
        row = code[row + mir::NEXT];
    }
    return false;
}

/// Whether every way to a use of a local goes through the instruction that stores it.
rite is_stored_first(code: &Vec[int], blocks: &Vec[int], local: int, home: int, store: int) -> bool {
    if loads(code, home, local, store) {
        return false;
    }
    vessel early = reach(code, blocks, home);
    for number in 0..blocks.len() {
        if early[number] == 1 && loads(code, blocks[number], local, mir::NONE) {
            return false;
        }
    }
    return true;
}

/// For each local, the constant that it always has where the rite uses it, or `mir::NONE`.
rite find_constants(code: &Vec[int], function: int, blocks: &Vec[int]) -> Vec[int] {
    vessel borrowed = loops::find_borrowed(code, function);
    vessel mut stores = nothing_for(borrowed.len());
    vessel mut homes = nothing_for(borrowed.len());
    vessel mut constants = nothing_for(borrowed.len());
    for number in 0..blocks.len() {
        vessel mut row = code[blocks[number] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            if code[row + mir::OPERATION] == mir::STORE {
                vessel local = code[code[row + mir::FIRST] + mir::NUMBER];
                if stores[local] == mir::NONE && is_constant(code, code[row + mir::SECOND]) {
                    constants[local] = code[row + mir::SECOND];
                } else {
                    constants[local] = mir::NONE;
                }
                stores[local] = row;
                homes[local] = blocks[number];
            }
            row = code[row + mir::NEXT];
        }
    }
    vessel mut local = code[function + mir::FIRST_LOCAL];
    for i in 0..borrowed.len() {
        // A parameter has a value before the first store.
        vessel may_be = i >= code[function + mir::PARAMETERS] && borrowed[i] != 1 && is_plain(code[local + mir::TISSUE]);
        if constants[i] != mir::NONE && (!may_be || !is_stored_first(code, blocks, local, homes[i], stores[i])) {
            constants[i] = mir::NONE;
        }
        local = code[local + mir::NEXT];
    }
    return constants;
}

/// Use the constant of a local instead of the local.
rite spread_constants(code: &mut Vec[int], function: int) {
    vessel blocks = loops::list_blocks(&*code, function);
    vessel constants = find_constants(&*code, function, &blocks);
    vessel mut others = nothing_for(inline::count(&*code, code[function + mir::FIRST_TEMP]));
    for number in 0..blocks.len() {
        vessel mut previous = mir::NONE;
        vessel mut row = code[blocks[number] + mir::INSTRUCTIONS];
        while row != mir::NONE {
            vessel operation = code[row + mir::OPERATION];
            vessel mut constant = mir::NONE;
            if operation == mir::LOAD || operation == mir::STORE {
                constant = constants[code[code[row + mir::FIRST] + mir::NUMBER]];
            }
            if constant == mir::NONE {
                previous = row;
            } else {
                if operation == mir::LOAD {
                    others[code[code[row + mir::OUT] + mir::NUMBER]] = constant;
                }
                cut(&mut *code, blocks[number], previous, row);
            }
            row = code[row + mir::NEXT];
        }
    }
    use_others(&mut *code, function, &others);
}

/* ------------------------------------------------------------------- rests */

/// Whether an instruction gives the rest of a division by a constant that cannot fail. The
/// rest by minus one is always zero, but the quotient may not fit.
rite is_rest(code: &Vec[int], row: int) -> bool {
    if code[row + mir::OPERATION] != mir::BINARY || code[row + mir::FIRST] != mir::REM {
        return false;
    }
    vessel divisor = code[row + mir::VALUES + 1];
    return code[divisor + mir::KIND] == mir::INT && code[divisor + mir::NUMBER] != 0 && code[divisor + mir::NUMBER] != -1;
}

/// Calculate `x % d` as `x - x / d * d`. Here `x` is one value, so that nothing happens twice.
rite take_rests_apart(code: &mut Vec[int], function: int) {
    vessel first_temp = code[function + mir::FIRST_TEMP];
    inline::open_list(&mut *code, mir::TEMPS, mir::TEMP_COUNT, first_temp);
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        code[block + mir::INSTRUCTIONS] = mir::NONE;
        code[block + mir::INSTRUCTIONS + 1] = mir::NONE;
        code[mir::CURRENT] = block;
        while row != mir::NONE {
            vessel next = code[row + mir::NEXT];
            if is_rest(&*code, row) {
                vessel span = code[row + mir::SPAN];
                vessel left = code[row + mir::VALUES];
                vessel divisor = code[row + mir::VALUES + 1];
                vessel quotient = combine(&mut *code, span, mir::DIV, left, divisor);
                vessel product = combine(&mut *code, span, mir::MUL, quotient, divisor);
                code[row + mir::FIRST] = mir::SUB;
                code[row + mir::VALUES + 1] = product;
            }
            code[row + mir::NEXT] = mir::NONE;
            mir::append(&mut *code, block + mir::INSTRUCTIONS, row);
            row = next;
        }
        block = code[block + mir::NEXT];
    }
    code[mir::CURRENT] = mir::NONE;
    code[function + mir::FIRST_TEMP] = code[mir::TEMPS];
}

rite combine(code: &mut Vec[int], span: int, operator: int, left: int, right: int) -> int {
    vessel out = mir::add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissues::INT);
    vessel row = mir::emit(&mut *code, span, mir::BINARY, out, operator, mir::NONE);
    mir::add_value(&mut *code, row, left);
    mir::add_value(&mut *code, row, right);
    return out;
}

/* ------------------------------------------------------------------- facts */

/// Add a fact to those before it, and give its place.
rite learn(facts: &mut Vec[int], before: int, what: int, operator: int, left: int, right: int, value: int) -> int {
    facts.push(what);
    facts.push(operator);
    facts.push(left);
    facts.push(right);
    facts.push(value);
    facts.push(before);
    return facts.len() - FACT;
}

/// The value of the last fact of this kind, or `mir::NONE` if there is none near.
rite recall(code: &Vec[int], facts: &Vec[int], last: int, what: int, operator: int, left: int, right: int) -> int {
    vessel mut fact = last;
    vessel mut steps = 0;
    while fact != NOTHING && steps < STEPS {
        if facts[fact + WHAT] == what && facts[fact + OPERATOR] == operator && is_same(code, facts[fact + LEFT], left) && is_same(code, facts[fact + RIGHT], right) {
            return facts[fact + VALUE];
        }
        fact = facts[fact + BEFORE];
        steps = steps + 1;
    }
    return mir::NONE;
}

/// The constant that a value is known to be, or `mir::NONE`.
rite answer(code: &Vec[int], facts: &Vec[int], last: int, value: int) -> int {
    if is_constant(code, value) {
        return value;
    }
    return recall(code, facts, last, ANSWER, 0, value, mir::NONE);
}

/// Whether an instruction always gives the same for the same operands, and does nothing else.
/// A second division by zero never comes to be, as the first one ends the program. What has
/// a reference is only ever an operand here, so that nothing changes who gives it up.
rite is_calculation(code: &Vec[int], row: int) -> bool {
    vessel operation = code[row + mir::OPERATION];
    if operation == mir::UNARY {
        return is_plain(lifetimes::tissue_of(code, code[row + mir::SECOND]));
    } else if operation == mir::BINARY {
        return is_plain(lifetimes::tissue_of(code, code[row + mir::VALUES]));
    } else if operation == mir::MEMORY {
        // What memory has may change between two loads. The place of the state does not.
        return code[row + mir::FIRST] == mir::BELOW || code[row + mir::FIRST] == mir::HIGH || code[row + mir::FIRST] == mir::STATE;
    }
    return operation == mir::CALL && supply::plain(code[row + mir::FIRST]) == mir::RT_OPTION_IS_SOME && code[row + mir::OUT] != mir::NONE;
}

/// How many instructions make each temporary.
rite count_makers(code: &Vec[int], function: int) -> Vec[int] {
    vessel mut makers = nothing_for(inline::count(code, code[function + mir::FIRST_TEMP]));
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            vessel out = code[row + mir::OUT];
            if out != mir::NONE {
                makers[code[out + mir::NUMBER]] = makers[code[out + mir::NUMBER]] + 1;
            }
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    return makers;
}

/// Whether a value never changes: a constant, or what one instruction makes.
rite is_fixed(code: &Vec[int], makers: &Vec[int], value: int) -> bool {
    return is_constant(code, value) || value != mir::NONE && makers[code[value + mir::NUMBER]] == 1;
}

/// Learn what one instruction makes or changes, and give the last fact. `equal` gets an equal
/// value that was there before for a temporary. If the instruction calculates what is known,
/// it is no longer needed, and `others` gets that value.
rite visit(code: &Vec[int], row: int, borrowed: &Vec[int], makers: &Vec[int], facts: &mut Vec[int], before: int, equal: &mut Vec[int], others: &mut Vec[int]) -> int {
    vessel operation = code[row + mir::OPERATION];
    vessel first = code[row + mir::FIRST];
    vessel out = code[row + mir::OUT];
    if operation == mir::STORE || operation == mir::RELEASE {
        vessel mut value = mir::NONE;
        if operation == mir::STORE && is_fixed(code, makers, code[row + mir::SECOND]) {
            value = of(code, &*equal, code[row + mir::SECOND]);
        }
        return learn(&mut *facts, before, HOLDS, 0, first, mir::NONE, value);
    }
    if out == mir::NONE || !is_fixed(code, makers, out) {
        return before;
    }
    vessel place = code[out + mir::NUMBER];
    if operation == mir::LOAD {
        if borrowed[code[first + mir::NUMBER]] == 1 {
            return before;
        }
        vessel held = recall(code, &*facts, before, HOLDS, 0, first, mir::NONE);
        if held == mir::NONE {
            return learn(&mut *facts, before, HOLDS, 0, first, mir::NONE, out);
        }
        equal[place] = held;
        return before;
    } else if !is_calculation(code, row) {
        return before;
    }
    vessel mut left = mir::NONE;
    vessel mut right = mir::NONE;
    if operation == mir::UNARY {
        left = code[row + mir::SECOND];
    } else if code[row + mir::COUNT] > 0 {
        left = code[row + mir::VALUES];
    }
    if operation != mir::UNARY && code[row + mir::COUNT] > 1 {
        right = code[row + mir::VALUES + 1];
    }
    if left != mir::NONE && !is_fixed(code, makers, left) || right != mir::NONE && !is_fixed(code, makers, right) {
        return before;
    }
    left = of(code, &*equal, left);
    right = of(code, &*equal, right);
    vessel known = recall(code, &*facts, before, operation, first, left, right);
    if known == mir::NONE {
        return learn(&mut *facts, before, operation, first, left, right, out);
    }
    vessel constant = answer(code, &*facts, before, known);
    if constant != mir::NONE {
        equal[place] = constant;
    } else {
        equal[place] = known;
    }
    others[place] = equal[place];
    return before;
}

/* ------------------------------------------------------------------ blocks */

/// For each block, 1 if it starts with nothing, no matter how many ways to it are left. That
/// is the first block, and one with a way from a block that comes later in the list. A way out
/// of a loop takes nothing along: a loop that counts can only lose its checks if nothing
/// behind it uses what it makes.
rite find_starts(code: &Vec[int], blocks: &Vec[int]) -> Vec[int] {
    vessel mut starts = nothing_for(blocks.len());
    vessel mut has_loop = false;
    for number in 0..blocks.len() {
        for i in 0..lifetimes::successor_count(code, blocks[number]) {
            vessel to = lifetimes::successor(code, blocks[number], i);
            if to != mir::NONE && code[to + mir::BLOCK_NUMBER] <= number {
                starts[code[to + mir::BLOCK_NUMBER]] = 1;
                has_loop = true;
            }
        }
    }
    if !has_loop {
        starts[0] = 1;
        return starts;
    }
    vessel ways = loops::find_ways(code, blocks);
    vessel mut inside = Vec::new();
    for header in 0..blocks.len() {
        vessel mut last = -1;
        if starts[header] == 1 {
            last = loops::find_loop(code, blocks, &ways, header, &mut inside);
        }
        if last >= 0 {
            vessel members = loops::list_members(&ways, header, last, &mut inside);
            for at in 0..members.len() {
                vessel block = blocks[members[at]];
                for i in 0..lifetimes::successor_count(code, block) {
                    vessel to = lifetimes::successor(code, block, i);
                    if to != mir::NONE && inside[code[to + mir::BLOCK_NUMBER]] == 0 {
                        starts[code[to + mir::BLOCK_NUMBER]] = 1;
                    }
                }
            }
            loops::leave(&members, &mut inside);
        }
    }
    starts[0] = 1;
    return starts;
}

/// The last block that every way to this one goes through, or `NOTHING`. All ways to it come
/// from blocks before it, and `gates` has the answer for those.
rite find_gate(lists: &Vec[int], first: int, gates: &Vec[int]) -> int {
    vessel mut gate = lists[first];
    vessel mut way = lists[first + 1];
    while way != NOTHING && gate != NOTHING {
        vessel mut other = lists[way];
        while other != gate {
            if other > gate {
                other = gates[other];
            } else {
                gate = gates[gate];
            }
        }
        way = lists[way + 1];
    }
    return gate;
}

/// Learn that the locals are not known any more that change between the block `gate` and the
/// one that these ways lead to. The result is the last fact, or `NOTHING` if there are too many
/// blocks between.
rite forget_changed(code: &Vec[int], blocks: &Vec[int], lists: &Vec[int], before: &Vec[int], first: int, gate: int, seen: &mut Vec[int], number: int, facts: &mut Vec[int], known: int) -> int {
    vessel mut last = known;
    vessel mut steps = 0;
    vessel mut pending = Vec::new();
    pending.push(first);
    while pending.len() > 0 {
        vessel mut way = match pending.pop() {
            Some(next) => next,
            None => NOTHING,
        };
        while way != NOTHING {
            vessel from = lists[way];
            way = lists[way + 1];
            if from == gate || seen[from] == number {
                continue;
            }
            seen[from] = number;
            steps = steps + 1;
            if steps > STEPS {
                return NOTHING;
            }
            vessel mut row = code[blocks[from] + mir::INSTRUCTIONS];
            while row != mir::NONE {
                if code[row + mir::OPERATION] == mir::STORE || code[row + mir::OPERATION] == mir::RELEASE {
                    last = learn(&mut *facts, last, HOLDS, 0, code[row + mir::FIRST], mir::NONE, mir::NONE);
                }
                row = code[row + mir::NEXT];
            }
            pending.push(before[from]);
        }
    }
    return last;
}

/// Remove the blocks that nothing leads to any more.
expose rite drop_unreached(code: &mut Vec[int], function: int, blocks: &Vec[int]) {
    vessel reached = reach(&*code, blocks, mir::NONE);
    vessel mut last = blocks[0];
    for number in 1..blocks.len() {
        if reached[number] == 1 {
            code[last + mir::NEXT] = blocks[number];
            last = blocks[number];
        }
    }
    code[last + mir::NEXT] = mir::NONE;
    inline::number_blocks(&mut *code, function);
}

/// Calculate once what is equal, and go straight on from a test with a known answer. The
/// result is whether there was such a test, as the blocks that are left may then know more.
rite calculate_once(code: &mut Vec[int], function: int) -> bool {
    vessel blocks = loops::list_blocks(&*code, function);
    vessel starts = find_starts(&*code, &blocks);
    vessel borrowed = loops::find_borrowed(&*code, function);
    vessel makers = count_makers(&*code, function);
    vessel mut equal = nothing_for(makers.len());
    vessel mut others = nothing_for(makers.len());
    vessel yes = mir::constant(&mut *code, mir::BOOL, 1);
    vessel no = mir::constant(&mut *code, mir::BOOL, 0);
    vessel mut facts = Vec::new();
    // The ways to each block that are left, as lists in `lists`, and the last fact on one of
    // them. All of them are known when it is the turn of the block, unless it starts with
    // nothing.
    vessel mut lists = Vec::new();
    vessel mut before = Vec::new();
    vessel mut known = nothing_for(blocks.len());
    // The block that every way to each one goes through, and the last fact at its end.
    vessel mut gates = Vec::new();
    vessel mut ends = Vec::new();
    vessel mut seen = Vec::new();
    for _ in 0..blocks.len() {
        before.push(NOTHING);
        gates.push(NOTHING);
        ends.push(NOTHING);
        seen.push(NOTHING);
    }
    vessel mut is_shorter = false;
    vessel mut is_cut_off = false;
    for number in 0..blocks.len() {
        vessel first = before[number];
        if first == NOTHING && starts[number] == 0 {
            is_cut_off = true;
            continue;
        }
        vessel block = blocks[number];
        vessel mut last = NOTHING;
        if starts[number] == 0 {
            gates[number] = find_gate(&lists, first, &gates);
            if lists[first + 1] == NOTHING {
                last = known[number];
            } else if gates[number] != NOTHING {
                last = forget_changed(&*code, &blocks, &lists, &before, first, gates[number], &mut seen, number, &mut facts, ends[gates[number]]);
            }
        }
        vessel mut previous = mir::NONE;
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            last = visit(&*code, row, &borrowed, &makers, &mut facts, last, &mut equal, &mut others);
            vessel out = code[row + mir::OUT];
            if out != mir::NONE && others[code[out + mir::NUMBER]] != mir::NONE {
                cut(&mut *code, block, previous, row);
            } else {
                previous = row;
            }
            row = code[row + mir::NEXT];
        }
        ends[number] = last;
        vessel tested = of(&*code, &equal, code[block + mir::VALUE]);
        vessel is_test = code[block + mir::END] == mir::BRANCH;
        if is_test {
            vessel constant = answer(&*code, &facts, last, tested);
            if constant != mir::NONE {
                vessel mut to = code[block + mir::YES];
                if code[constant + mir::NUMBER] == 0 {
                    to = code[block + mir::NO];
                }
                mir::end_block(&mut *code, block, mir::JUMP, mir::NONE, to, mir::NONE);
                is_shorter = true;
            }
        }
        for i in 0..lifetimes::successor_count(&*code, block) {
            vessel to = lifetimes::successor(&*code, block, i);
            if to != mir::NONE {
                vessel target = code[to + mir::BLOCK_NUMBER];
                lists.push(number);
                lists.push(before[target]);
                before[target] = lists.len() - 2;
                known[target] = last;
                if code[block + mir::END] == mir::BRANCH && is_fixed(&*code, &makers, tested) {
                    vessel mut constant = yes;
                    if i == 1 {
                        constant = no;
                    }
                    known[target] = learn(&mut facts, last, ANSWER, 0, tested, mir::NONE, constant);
                }
            }
        }
    }
    use_others(&mut *code, function, &others);
    if is_shorter || is_cut_off {
        drop_unreached(&mut *code, function, &blocks);
    }
    return is_shorter;
}

/// Spread constants, and calculate and test everything once. This may run more than once.
expose rite simplify(code: &mut Vec[int]) {
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        if code[code[function + mir::FIRST_BLOCK] + mir::END] != mir::EXTERN {
            spread_constants(&mut *code, function);
            take_rests_apart(&mut *code, function);
            vessel mut rounds = 1;
            while calculate_once(&mut *code, function) && rounds < ROUNDS {
                rounds = rounds + 1;
            }
        }
        function = code[function + mir::NEXT];
    }
}
