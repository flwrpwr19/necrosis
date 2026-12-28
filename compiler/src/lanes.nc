// Loops over floats that calculate two of them at a time.
//
// The copy of a loop without checks reads and writes its items one by one. If its body only
// calculates with floats, another loop goes in front of that copy. It does eight turns at
// once: four times the body with two floats in each register. The copy does what is left.
//
// Each half of a register gets the same operations on the same numbers in the same order as
// before, so that each result has the same bits. Only reads and writes change their order:
// those of two turns happen together. That matters if one turn uses an item that the turn
// before it writes, or the other way around, which is tested before the loop.
//
// The header of the loop runs only once for eight turns, so that it must do nothing else than
// calculate its condition.

graft std::collections::Vec;
graft loops;
graft mir;
graft tissues;

/// How many turns one turn of the loop does, and how many bytes their items have.
fossil TURNS: int = 8;
fossil BYTES: int = 64;
/// The bytes of two floats, and of one.
fossil BOTH: int = 16;
fossil ONE: int = 8;
/// The most pairs in use at once. This is how many registers they can have.
fossil MOST_PAIRS: int = 14;
// A test before a loop: two addresses, and how far the second one must not be from the first.
fossil TEST: int = 3;
/// One item ahead.
fossil NEXT_ITEM: int = 0;
/// Any item ahead that the same turn of the loop gets to.
fossil SAME_TURN: int = 1;
/// The most tests before a loop, and the most steps of its body.
fossil MOST_TESTS: int = 16;
fossil MOST_STEPS: int = 64;

// A step of the body: `mir::READ_PAIR` or `mir::WRITE_PAIR` with an address, or
// `mir::BINARY` with an operator, then up to two values, and the temporary for the result.
//
// A value is a temporary that a step makes, or something that is the same on each turn: a
// constant, a temporary from before the loop, or a local.
fossil STEP: int = 5;
fossil WHAT: int = 0;
fossil DETAIL: int = 1;
fossil LEFT: int = 2;
fossil RIGHT: int = 3;
fossil OUT: int = 4;

/* ---------------------------------------------------------------- the body */

/// Whether the header of a loop does nothing that somebody notices.
rite has_plain_header(code: &Vec[int], counted: &Vec[int]) -> bool {
    vessel mut row = code[counted[loops::HEADER] + mir::INSTRUCTIONS];
    while row != mir::NONE {
        vessel operation = code[row + mir::OPERATION];
        vessel operator = code[row + mir::FIRST];
        // An integer that is divided by zero ends the program.
        vessel is_safe = operation == mir::BINARY && operator <= mir::GE && operator != mir::DIV && operator != mir::REM;
        if !is_safe && operation != mir::LOAD && operation != mir::LOAD_REF {
            return false;
        }
        row = code[row + mir::NEXT];
    }
    return true;
}

/// The instructions of a loop after its header, in their order. There are none if the way
/// through the loop is not always the same.
rite list_rows(code: &Vec[int], counted: &Vec[int]) -> Vec[int] {
    vessel mut rows = Vec::new();
    vessel header = counted[loops::HEADER];
    vessel mut block = code[header + mir::YES];
    while block != header {
        if code[block + mir::END] != mir::JUMP {
            return Vec::new();
        }
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            rows.push(row);
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::YES];
    }
    return rows;
}

/// The place of the first of these rows in a list of rows with this size, or -1.
rite place_in(list: &Vec[int], size: int, first: int) -> int {
    vessel mut at = 0;
    while at < list.len() {
        if list[at] == first {
            return at;
        }
        at = at + size;
    }
    return -1;
}

/// What a value of the body is, or `mir::NONE` if the body has not made it yet. `made` has
/// each temporary and what it is.
rite source(code: &Vec[int], counted: &Vec[int], made: &Vec[int], value: int) -> int {
    if loops::made(code, counted, value) == mir::NONE {
        return value;
    }
    vessel at = place_in(made, 2, value);
    if at < 0 {
        return mir::NONE;
    }
    return made[at + 1];
}

rite add_step(steps: &mut Vec[int], what: int, detail: int, left: int, right: int, out: int) {
    steps.push(what);
    steps.push(detail);
    steps.push(left);
    steps.push(right);
    steps.push(out);
}

/// Add what an operation of the body does. False if it has no form for pairs.
rite add_binary(code: &Vec[int], counted: &Vec[int], row: int, made: &mut Vec[int], steps: &mut Vec[int]) -> bool {
    vessel operator = code[row + mir::FIRST];
    vessel out = code[row + mir::OUT];
    vessel left = source(code, counted, &*made, code[row + mir::VALUES]);
    vessel right = source(code, counted, &*made, code[row + mir::VALUES + 1]);
    if left == mir::NONE || right == mir::NONE {
        return false;
    }
    made.push(out);
    made.push(out);
    if code[out + mir::TISSUE] == tissues::FLOAT && operator <= mir::DIV {
        add_step(&mut *steps, mir::BINARY, operator, left, right, out);
        return true;
    }
    // An integer is only for the indexes, which the addresses replace.
    return code[out + mir::TISSUE] == tissues::INT && operator <= mir::MUL;
}

/// The steps of the body, or none if it does something else too. `set` gets the locals that
/// the body sets, except the counter, and what they are at the end of a turn.
rite list_steps(code: &Vec[int], counted: &Vec[int], trusted: &Vec[int], set: &mut Vec[int]) -> Vec[int] {
    vessel rows = list_rows(code, counted);
    vessel mut steps = Vec::new();
    vessel mut made = Vec::new();
    vessel mut writes = false;
    for i in 0..rows.len() {
        vessel row = rows[i];
        vessel operation = code[row + mir::OPERATION];
        vessel first = code[row + mir::FIRST];
        vessel out = code[row + mir::OUT];
        vessel mut is_fit = steps.len() < MOST_STEPS * STEP;
        if operation == mir::CALL {
            vessel at = place_in(trusted, loops::TRUSTED, row);
            is_fit = is_fit && at >= 0;
            if is_fit {
                vessel address = trusted[at + 1];
                is_fit = loops::is_number(code, trusted[at + 2], 1) && tissues::element(code[code[row + mir::VALUES] + mir::TISSUE]) == tissues::FLOAT;
                if out != mir::NONE {
                    made.push(out);
                    made.push(out);
                    add_step(&mut steps, mir::READ_PAIR, address, mir::NONE, mir::NONE, out);
                } else {
                    vessel value = source(code, counted, &made, code[row + mir::VALUES + 2]);
                    is_fit = is_fit && value != mir::NONE;
                    writes = true;
                    add_step(&mut steps, mir::WRITE_PAIR, address, value, mir::NONE, mir::NONE);
                }
            }
        } else if operation == mir::LOAD {
            // What a turn gets from the one before it does not go by twos.
            vessel mut value = first;
            if first == counted[loops::COUNTER] {
                value = out;
            } else if loops::is_changed(code, counted, first) {
                vessel at = place_in(&*set, 2, first);
                is_fit = is_fit && at >= 0;
                if at >= 0 {
                    value = set[at + 1];
                }
            }
            made.push(out);
            made.push(value);
        } else if operation == mir::LOAD_REF {
            // A write to an item may change a float that a reference points at.
            is_fit = is_fit && tissues::is_vector(code[out + mir::TISSUE]) && source(code, counted, &made, first) != mir::NONE;
            made.push(out);
            made.push(out);
        } else if operation == mir::STORE {
            vessel tissue_kind = code[first + mir::TISSUE];
            vessel value = source(code, counted, &made, code[row + mir::SECOND]);
            is_fit = is_fit && value != mir::NONE && (tissue_kind == tissues::INT || tissue_kind == tissues::FLOAT);
            if first != counted[loops::COUNTER] {
                vessel at = place_in(&*set, 2, first);
                if at >= 0 {
                    set[at + 1] = value;
                } else {
                    set.push(first);
                    set.push(value);
                }
            }
        } else if operation == mir::BINARY {
            is_fit = is_fit && add_binary(code, counted, row, &mut made, &mut steps);
        } else {
            is_fit = false;
        }
        if !is_fit {
            return Vec::new();
        }
    }
    if !writes {
        return Vec::new();
    }
    return steps;
}

/// Whether two values are the same number on each turn.
rite is_same(code: &Vec[int], one: int, other: int) -> bool {
    return one == other || code[one + mir::KIND] == mir::FLOAT && code[other + mir::KIND] == mir::FLOAT && code[one + mir::NUMBER] == code[other + mir::NUMBER];
}

/// Let the steps have one name for each value that is the same on all turns, and list them.
rite list_fixed(code: &Vec[int], counted: &Vec[int], steps: &mut Vec[int]) -> Vec[int] {
    vessel mut fixed = Vec::new();
    for at in 0..steps.len() {
        vessel value = steps[at];
        vessel is_value = at % STEP == LEFT || at % STEP == RIGHT;
        if is_value && value != mir::NONE && loops::made(code, counted, value) == mir::NONE {
            vessel mut is_new = true;
            for i in 0..fixed.len() {
                if is_new && is_same(code, fixed[i], value) {
                    steps[at] = fixed[i];
                    is_new = false;
                }
            }
            if is_new {
                fixed.push(value);
            }
        }
    }
    return fixed;
}

/// The most results of steps that are in use at once.
rite most_in_use(steps: &Vec[int]) -> int {
    vessel count = steps.len() / STEP;
    vessel mut most = 0;
    for now in 0..count {
        vessel mut in_use = 0;
        for maker in 0..now + 1 {
            vessel out = steps[maker * STEP + OUT];
            vessel mut is_used = out != mir::NONE && maker == now;
            for user in now..count {
                if out != mir::NONE && (steps[user * STEP + LEFT] == out || steps[user * STEP + RIGHT] == out) {
                    is_used = true;
                }
            }
            if is_used {
                in_use = in_use + 1;
            }
        }
        if in_use > most {
            most = in_use;
        }
    }
    return most;
}

rite add_test(tests: &mut Vec[int], first: int, second: int, what: int) {
    for i in 0..tests.len() / TEST {
        if tests[i * TEST] == first && tests[i * TEST + 1] == second && tests[i * TEST + 2] == what {
            return;
        }
    }
    tests.push(first);
    tests.push(second);
    tests.push(what);
}

/// The tests of the addresses that the steps use.
///
/// A result is only wrong if the later access of a turn is one item ahead of the earlier one.
/// But if a write is a few items ahead of a read, the read has to wait for two writes that
/// are not done, which takes longer than one item at a time.
rite list_tests(steps: &Vec[int]) -> Vec[int] {
    vessel mut tests = Vec::new();
    vessel count = steps.len() / STEP;
    for later in 0..count {
        for earlier in 0..later {
            vessel one = steps[earlier * STEP + WHAT];
            vessel other = steps[later * STEP + WHAT];
            vessel first = steps[earlier * STEP + DETAIL];
            vessel second = steps[later * STEP + DETAIL];
            vessel are_accesses = one != mir::BINARY && other != mir::BINARY && first != second;
            if are_accesses && one == mir::READ_PAIR && other == mir::WRITE_PAIR {
                add_test(&mut tests, first, second, SAME_TURN);
            } else if are_accesses && one == mir::WRITE_PAIR {
                add_test(&mut tests, first, second, NEXT_ITEM);
                if other == mir::READ_PAIR {
                    add_test(&mut tests, second, first, SAME_TURN);
                }
            }
        }
    }
    return tests;
}

/* ---------------------------------------------------------------- the loop */

/// What a value of the body is in this copy of it.
rite pair_of(names: &Vec[int], value: int) -> int {
    // The last pair with this name is the one of this copy.
    vessel mut at = names.len() - 2;
    while at > 0 && names[at] != value {
        at = at - 2;
    }
    return names[at + 1];
}

/// Append the body once, for the two items at this distance from those of the first turn.
rite copy_steps(code: &mut Vec[int], steps: &Vec[int], places: &Vec[int], distance: int, names: &mut Vec[int]) {
    vessel at = loops::number(&mut *code, distance);
    for i in 0..steps.len() / STEP {
        vessel what = steps[i * STEP + WHAT];
        vessel detail = steps[i * STEP + DETAIL];
        vessel left = steps[i * STEP + LEFT];
        if what == mir::BINARY {
            vessel one = pair_of(&*names, left);
            vessel other = pair_of(&*names, steps[i * STEP + RIGHT]);
            names.push(steps[i * STEP + OUT]);
            names.push(loops::emit(&mut *code, mir::BINARY, detail, one, other, tissues::PAIR));
        } else if what == mir::READ_PAIR {
            names.push(steps[i * STEP + OUT]);
            names.push(loops::emit(&mut *code, mir::MEMORY, mir::READ_PAIR, pair_of(places, detail), at, tissues::PAIR));
        } else {
            vessel place = pair_of(places, detail);
            vessel value = pair_of(&*names, left);
            vessel row = mir::emit(&mut *code, mir::NONE, mir::MEMORY, mir::NONE, mir::WRITE_PAIR, mir::NONE);
            mir::add_value(&mut *code, row, place);
            mir::add_value(&mut *code, row, at);
            mir::add_value(&mut *code, row, value);
        }
    }
}

/// End the current block with a condition, and go on in a new one if it holds. The way for
/// when it does not is still open.
rite go_on_if(code: &mut Vec[int], ends: &mut Vec[int], operator: int, left: int, right: int) {
    vessel holds = loops::emit(&mut *code, mir::BINARY, operator, left, right, tissues::BOOL);
    vessel next = mir::add_block(&mut *code);
    ends.push(code[mir::CURRENT]);
    mir::finish(&mut *code, mir::BRANCH, holds, next, mir::NONE);
    code[mir::CURRENT] = next;
}

/// End the current block with a test, and go on in a new one if the addresses pass it.
rite go_on_if_apart(code: &mut Vec[int], ends: &mut Vec[int], apart: int, what: int) {
    vessel one = loops::number(&mut *code, ONE);
    if what == NEXT_ITEM {
        go_on_if(&mut *code, &mut *ends, mir::NE, apart, one);
        return;
    }
    vessel is_behind = loops::emit(&mut *code, mir::BINARY, mir::LT, apart, one, tissues::BOOL);
    vessel before = code[mir::CURRENT];
    vessel ahead = mir::add_block(&mut *code);
    code[mir::CURRENT] = ahead;
    vessel turn = loops::number(&mut *code, BYTES);
    go_on_if(&mut *code, &mut *ends, mir::GE, apart, turn);
    vessel next = code[mir::CURRENT];
    code[mir::CURRENT] = before;
    mir::finish(&mut *code, mir::BRANCH, is_behind, next, ahead);
    code[mir::CURRENT] = next;
}

/// Put a loop that does eight turns at once behind the current block, if the loop allows it.
/// The block after it is the current one then. `known` has what the blocks before know, and
/// `trusted` the accesses that need no check.
expose rite add_pairs(code: &mut Vec[int], known: &mut Vec[int], counted: &Vec[int], trusted: &Vec[int]) {
    if !has_plain_header(&*code, counted) {
        return;
    }
    vessel mut set = Vec::new();
    vessel mut steps = list_steps(&*code, counted, trusted, &mut set);
    if steps.len() == 0 {
        return;
    }
    vessel fixed = list_fixed(&*code, counted, &mut steps);
    vessel tests = list_tests(&steps);
    if fixed.len() + most_in_use(&steps) > MOST_PAIRS || tests.len() > MOST_TESTS * TEST {
        return;
    }

    vessel mut ends = Vec::new();
    vessel one = loops::number(&mut *code, ONE);
    for i in 0..tests.len() / TEST {
        vessel apart = loops::binary(&mut *code, &mut *known, mir::SUB, tests[i * TEST + 1], tests[i * TEST]);
        go_on_if_apart(&mut *code, &mut ends, apart, tests[i * TEST + 2]);
    }
    vessel mut names = Vec::new();
    for i in 0..fixed.len() {
        vessel mut value = fixed[i];
        if code[value + mir::KIND] == mir::LOCAL {
            value = loops::compute(&mut *code, &mut *known, mir::LOAD, value, mir::NONE, mir::NONE, tissues::FLOAT);
        }
        names.push(fixed[i]);
        names.push(loops::emit(&mut *code, mir::MEMORY, mir::BOTH, value, mir::NONE, tissues::PAIR));
    }
    // The loop behind this one has to set the locals, so that it needs a turn.
    vessel mut kept = TURNS - 1;
    if set.len() > 0 {
        kept = TURNS;
    }
    vessel less = loops::number(&mut *code, kept);
    vessel end = loops::fixed(&mut *code, &mut *known, counted, counted[loops::END]);
    vessel limit = loops::binary(&mut *code, &mut *known, mir::SUB, end, less);

    vessel top = mir::add_block(&mut *code);
    mir::jump(&mut *code, top);
    code[mir::CURRENT] = top;
    vessel counter = loops::emit(&mut *code, mir::LOAD, counted[loops::COUNTER], mir::NONE, mir::NONE, tissues::INT);
    go_on_if(&mut *code, &mut ends, mir::LT, counter, limit);
    vessel distance = loops::emit(&mut *code, mir::BINARY, mir::MUL, counter, one, tissues::INT);
    vessel mut places = Vec::new();
    for i in 0..steps.len() / STEP {
        vessel address = steps[i * STEP + DETAIL];
        if steps[i * STEP + WHAT] != mir::BINARY && place_in(&places, 2, address) < 0 {
            places.push(address);
            places.push(loops::emit(&mut *code, mir::BINARY, mir::ADD, address, distance, tissues::INT));
        }
    }
    vessel mut done = 0;
    while done < BYTES {
        copy_steps(&mut *code, &steps, &places, done, &mut names);
        done = done + BOTH;
    }
    vessel turns = loops::number(&mut *code, TURNS);
    vessel next = loops::emit(&mut *code, mir::BINARY, mir::ADD, counter, turns, tissues::INT);
    mir::emit(&mut *code, mir::NONE, mir::STORE, mir::NONE, counted[loops::COUNTER], next);
    mir::jump(&mut *code, top);

    vessel after = mir::add_block(&mut *code);
    for i in 0..ends.len() {
        code[ends[i] + mir::NO] = after;
    }
    code[mir::CURRENT] = after;
}
