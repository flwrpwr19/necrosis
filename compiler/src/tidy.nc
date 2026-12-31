// Fewer steps for a rite, before they become code.
//
// Jumps go to where they end. Steps that nothing reaches are left out, and so are moves of
// a result that change nothing, and the frame of a rite that keeps nothing on the stack.
// A value that is only moved on is made where it goes, or read where it was. If the two
// registers of a move never have different values that are both needed, they become one.

graft machine;
graft std::collections::Vec;

/// A jump follows so many others at most, as a loop without steps has no end.
fossil MOST_JUMPS: int = 8;
/// How many steps to look at for a use of a register, or of the flags.
fossil MOST_STEPS: int = 64;
/// How many steps to look at for all that makes or reads a value.
fossil MOST_SEEN: int = 256;
/// How many steps can be between one that makes a value and one that moves it.
fossil MOST_BETWEEN: int = 8;

rite is_jump(what: int) -> bool {
    return what >= machine::JUMP && what <= machine::JUMP_IF_FITS;
}

rite is_call(what: int) -> bool {
    return what == machine::CALL_RITE || what == machine::CALL_OTHER;
}

/// Whether the next step is reached from this one.
expose rite goes_on(what: int) -> bool {
    return what != machine::JUMP && what != machine::JUMP_OTHER && what != machine::LEAVE && what != machine::STOP && what != machine::RETURN && what != machine::JUMP_RITE;
}

// Whether the second operand is a base or another register, which can be the stack pointer.
rite has_base(what: int) -> bool {
    if what == machine::MOVE || what == machine::LOAD || what == machine::STORE || what == machine::ADDRESS {
        return true;
    }
    return what == machine::LOAD_BYTE || what == machine::STORE_BYTE || what == machine::LOAD_FOUR || what == machine::STORE_FOUR || what == machine::LOAD_PAIR || what == machine::STORE_PAIR;
}

// The row that a jump to this one ends at.
rite end_of(steps: &Vec[int], to: int) -> int {
    vessel mut row = to;
    for _ in 0..MOST_JUMPS {
        if row >= machine::here(steps) || steps[row * machine::STEP] != machine::JUMP {
            return row;
        }
        row = steps[row * machine::STEP + 1];
    }
    return row;
}

rite is_leave(steps: &Vec[int], row: int) -> bool {
    return row < machine::here(steps) && steps[row * machine::STEP] == machine::LEAVE;
}

// For each row, whether the rite can get there.
rite find_reached(steps: &Vec[int]) -> Vec[bool] {
    vessel count = machine::here(steps);
    vessel mut reached = Vec::new();
    for _ in 0..count {
        reached.push(false);
    }
    vessel mut starts = Vec::new();
    starts.push(0);
    vessel mut next = 0;
    while next < starts.len() {
        vessel mut row = starts[next];
        next = next + 1;
        while row < count && !reached[row] {
            reached[row] = true;
            vessel what = steps[row * machine::STEP];
            if is_jump(what) {
                starts.push(end_of(steps, steps[row * machine::STEP + 1]));
            }
            if !goes_on(what) {
                break;
            }
            row = row + 1;
        }
    }
    return reached;
}

// The first of these rows that stays.
rite next_kept(kept: &Vec[bool], from: int) -> int {
    vessel mut row = from;
    while row < kept.len() && !kept[row] {
        row = row + 1;
    }
    return row;
}

// Whether two steps take the result to another register and back right before the end.
rite is_detour(steps: &Vec[int], row: int) -> bool {
    if row + 2 >= machine::here(steps) {
        return false;
    }
    vessel at = row * machine::STEP;
    vessel back = at + machine::STEP;
    if steps[at] != machine::MOVE || steps[back] != machine::MOVE {
        return false;
    }
    if steps[at + 2] != machine::RESULT || steps[back + 1] != machine::RESULT || steps[at + 1] != steps[back + 2] {
        return false;
    }
    return is_leave(steps, end_of(steps, row + 2));
}

// The reached steps without the detours of a result. A jump can go to the start of one,
// but not between its steps.
rite without_detours(steps: &Vec[int], reached: &Vec[bool]) -> Vec[bool] {
    vessel mut is_aim = Vec::new();
    for _ in reached {
        is_aim.push(false);
    }
    for i in 0..reached.len() {
        vessel what = steps[i * machine::STEP];
        if reached[i] && is_jump(what) {
            vessel to = end_of(steps, steps[i * machine::STEP + 1]);
            if to < reached.len() {
                is_aim[to] = true;
            }
        }
    }
    vessel mut kept = Vec::new();
    for i in 0..reached.len() {
        vessel is_first = is_detour(steps, i) && !is_aim[i + 1];
        vessel is_second = i > 0 && is_detour(steps, i - 1) && !is_aim[i];
        kept.push(reached[i] && !is_first && !is_second);
    }
    return kept;
}

// Whether the rite needs a frame. A call right before the end needs none if it can become
// a jump.
rite needs_frame(steps: &Vec[int], kept: &Vec[bool], can_end_with_jump: bool) -> bool {
    for i in 0..machine::here(steps) {
        if kept[i] {
            vessel what = steps[i * machine::STEP];
            vessel second = steps[i * machine::STEP + 2];
            if what == machine::START && second != 0 || what == machine::LOAD_PASSED {
                return true;
            }
            if has_base(what) && second == machine::SP {
                return true;
            }
            if is_call(what) && !(can_end_with_jump && is_leave(steps, end_of(steps, next_kept(kept, i + 1)))) {
                return true;
            }
        }
    }
    return false;
}

/* ------------------------------------------------------------------- copies */

// Whether a register is one for values, which only the steps of a rite read.
rite is_value(register: int) -> bool {
    if machine::is_float_register(register) {
        return register >= machine::FREE_FLOAT;
    }
    return register >= machine::FREE && register < machine::RESULT || register >= machine::KEPT && register < machine::SP;
}

// The first registers that are the same one on some processor get one number.
rite same_register(register: int) -> int {
    if register == 0 || register >= 6 && register <= machine::EXTRA {
        return machine::RESULT;
    }
    return register;
}

// Whether a step works on two numbers in one register. A move copies only one of them on
// ARM64, so that no such step is plain: none gets another register here.
rite is_pair(what: int) -> bool {
    return what >= machine::LOAD_PAIR && what <= machine::PAIR_DIVIDE;
}

rite is_float(what: int) -> bool {
    return what >= machine::FLOAT_ADD && what <= machine::FLOAT_GE;
}

// Whether an operand of a step, from the first to the third, can be a register for a
// fraction. The comparisons have no such target.
rite takes_float(what: int, place: int) -> bool {
    if what == machine::MOVE {
        return place < 3;
    }
    if is_float(what) {
        return place > 1 || what < machine::FLOAT_EQ;
    }
    if is_conversion(what) {
        return place == 1 && what == machine::TO_FLOAT || place == 2 && what == machine::TO_INT;
    }
    return place == 1 && (what == machine::LOAD || what == machine::STORE || what == machine::LOAD_ITEM || what == machine::STORE_ITEM);
}

rite is_conversion(what: int) -> bool {
    return what == machine::TO_FLOAT || what == machine::TO_INT;
}

rite is_bits(what: int) -> bool {
    return what >= machine::BIT_AND && what <= machine::BIT_XOR;
}

// Whether a step shifts by a register. On x64 it takes the fourth register for that.
rite is_shift_by(what: int) -> bool {
    return what == machine::SHIFT_BY || what == machine::SHIFT_DOWN_BY;
}

rite is_store(what: int) -> bool {
    return what == machine::STORE || what == machine::STORE_BYTE || what == machine::STORE_FOUR || what == machine::STORE_ITEM;
}

// Whether an operand of a step, from the first to the third, is a register that it reads.
rite reads_operand(what: int, place: int) -> bool {
    vessel is_item = what == machine::LOAD_ITEM || what == machine::STORE_ITEM;
    if place == 1 {
        return is_store(what) || what == machine::STORE_PAIR;
    }
    if what == machine::ADD || what == machine::SUBTRACT || is_float(what) || is_item || what == machine::HIGH || what == machine::HIGH_SIGNED || what == machine::JUMP_IF_FITS {
        return true;
    }
    if what == machine::MULTIPLY || what == machine::MULTIPLY_CHECKED || what == machine::DIVIDE || what == machine::REMAINDER {
        return true;
    }
    if what >= machine::PAIR_ADD && what <= machine::PAIR_DIVIDE || is_bits(what) || is_shift_by(what) {
        return true;
    }
    if place == 3 {
        return false;
    }
    if what == machine::ADD_AMOUNT || what == machine::SUBTRACT_AMOUNT || what == machine::NEGATE || what == machine::SHIFT || what == machine::SHIFT_DOWN || is_conversion(what) {
        return true;
    }
    return has_base(what) || what == machine::BOTH || what == machine::JUMP_IF_ZERO || what == machine::JUMP_UNLESS_ZERO;
}

rite reads(steps: &Vec[int], row: int, register: int) -> bool {
    vessel at = row * machine::STEP;
    for place in 1..machine::STEP {
        if reads_operand(steps[at], place) && same_register(steps[at + place]) == same_register(register) {
            return true;
        }
    }
    return false;
}

// Whether a step has a target and changes no other register. The other ones, such as
// a division, use some of the first registers for themselves.
rite is_plain(what: int) -> bool {
    if what == machine::MOVE || what == machine::CONSTANT || what == machine::LOAD || what == machine::LOAD_BYTE || what == machine::LOAD_FOUR {
        return true;
    }
    if what == machine::ADDRESS || what == machine::TEXT || what == machine::STATE || what == machine::VARIABLE || what == machine::LOAD_ITEM || what == machine::SET {
        return true;
    }
    return what >= machine::ADD && what <= machine::NEGATE || what == machine::MULTIPLY || what == machine::SHIFT || what == machine::SHIFT_DOWN || is_bits(what) || is_float(what) || is_conversion(what);
}

rite has_target(what: int) -> bool {
    if is_plain(what) || what == machine::LOAD_PASSED || what == machine::HIGH || what == machine::HIGH_SIGNED || what == machine::MULTIPLY_CHECKED {
        return true;
    }
    return what == machine::DIVIDE || what == machine::REMAINDER || is_shift_by(what) || is_pair(what) && what != machine::STORE_PAIR;
}

rite writes(steps: &Vec[int], row: int, register: int) -> bool {
    vessel at = row * machine::STEP;
    return has_target(steps[at]) && same_register(steps[at + 1]) == same_register(register);
}

// Whether x64 makes the flags of a step like ARM64. It subtracts from the target, so that
// this must not be the register to subtract.
rite is_sound(what: int, target: int, first: int, second: int) -> bool {
    return what != machine::SUBTRACT || same_register(target) != same_register(second) || same_register(target) == same_register(first);
}

// Whether nothing reads a register for values from this row on. If that takes too long to
// find out, something may.
rite is_unread(steps: &Vec[int], kept: &Vec[bool], from: int, register: int) -> bool {
    vessel mut starts = Vec::new();
    starts.push(from);
    vessel mut next = 0;
    vessel mut left = MOST_STEPS;
    while next < starts.len() {
        vessel mut row = next_kept(kept, starts[next]);
        next = next + 1;
        while row < kept.len() {
            vessel what = steps[row * machine::STEP];
            left = left - 1;
            if left == 0 || what == machine::START || reads(steps, row, register) {
                return false;
            }
            // Calls do not keep the registers before the first one of those, or for a fraction.
            if writes(steps, row, register) || is_call(what) && (register < machine::KEPT || machine::is_float_register(register)) {
                break;
            }
            if is_jump(what) {
                starts.push(steps[row * machine::STEP + 1]);
            }
            if !goes_on(what) {
                break;
            }
            row = next_kept(kept, row + 1);
        }
    }
    return true;
}

// Make the value of a move where the move takes it, if it is made right before. The result
// is whether the move can go.
rite make_there(steps: &mut Vec[int], kept: &Vec[bool], is_aim: &Vec[bool], move: int) -> bool {
    vessel target = steps[move * machine::STEP + 1];
    vessel from = steps[move * machine::STEP + 2];
    if !is_value(from) || target == machine::ZERO || target == machine::SP {
        return false;
    }
    vessel mut row = move;
    for _ in 0..MOST_BETWEEN {
        // A jump to a step after the one that makes the value would miss it.
        if is_aim[row] {
            return false;
        }
        row = row - 1;
        while row >= 0 && !kept[row] {
            row = row - 1;
        }
        if row < 0 || !is_plain(steps[row * machine::STEP]) {
            return false;
        }
        if writes(&*steps, row, from) {
            vessel at = row * machine::STEP;
            if machine::is_float_register(target) && !takes_float(steps[at], 1) {
                return false;
            }
            if !is_sound(steps[at], target, steps[at + 2], steps[at + 3]) || !is_unread(&*steps, kept, move + 1, from) {
                return false;
            }
            steps[at + 1] = target;
            return true;
        }
        if reads(&*steps, row, from) || reads(&*steps, row, target) || writes(&*steps, row, target) {
            return false;
        }
    }
    return false;
}

// Let the step after a move read what the move copies. The result is whether the move can
// go.
rite read_there(steps: &mut Vec[int], kept: &Vec[bool], is_aim: &Vec[bool], move: int) -> bool {
    vessel copy = steps[move * machine::STEP + 1];
    vessel from = steps[move * machine::STEP + 2];
    vessel row = next_kept(kept, move + 1);
    if !is_value(copy) || from == machine::ZERO || from == machine::SP || row >= kept.len() || is_aim[row] {
        return false;
    }
    vessel at = row * machine::STEP;
    vessel what = steps[at];
    vessel is_test = what == machine::JUMP_IF_ZERO || what == machine::JUMP_UNLESS_ZERO;
    if !is_plain(what) && !is_store(what) && !is_test || !reads(&*steps, row, copy) {
        return false;
    }
    if machine::is_float_register(from) {
        for place in 1..machine::STEP {
            if reads_operand(what, place) && steps[at + place] == copy && !takes_float(what, place) {
                return false;
            }
        }
    }
    vessel mut second = steps[at + 3];
    if reads_operand(what, 3) && second == copy {
        second = from;
    }
    if !is_sound(what, steps[at + 1], steps[at + 2], second) {
        return false;
    }
    if !writes(&*steps, row, copy) {
        if !is_unread(&*steps, kept, row + 1, copy) || is_test && !is_unread(&*steps, kept, steps[at + 1], copy) {
            return false;
        }
    }
    for place in 1..machine::STEP {
        if reads_operand(what, place) && steps[at + place] == copy {
            steps[at + place] = from;
        }
    }
    return true;
}

/* --------------------------------------------------------- one register for two */

// For each row, the last jump to it, and before that for each row the jump to the same row
// that comes before this one. Rows without one have -1.
rite list_jumps(steps: &Vec[int]) -> Vec[int] {
    vessel count = machine::here(steps);
    vessel mut jumps = Vec::new();
    for _ in 0..count * 2 {
        jumps.push(-1);
    }
    for i in 0..count {
        if is_jump(steps[i * machine::STEP]) && steps[i * machine::STEP + 1] < count {
            vessel to = steps[i * machine::STEP + 1];
            jumps[i] = jumps[count + to];
            jumps[count + to] = i;
        }
    }
    return jumps;
}

// Add the kept steps that this one can come right after. The result is false if the rite
// can start here.
rite add_before(steps: &Vec[int], kept: &Vec[bool], jumps: &Vec[int], row: int, before: &mut Vec[int]) -> bool {
    vessel mut at = row;
    vessel mut is_found = false;
    while !is_found {
        // A jump to a step that was left out goes to this one.
        vessel mut jump = jumps[kept.len() + at];
        while jump >= 0 {
            before.push(jump);
            jump = jumps[jump];
        }
        at = at - 1;
        if at < 0 {
            return false;
        }
        is_found = kept[at];
    }
    if goes_on(steps[at * machine::STEP]) {
        before.push(at);
    }
    return true;
}

rite has(rows: &Vec[int], row: int) -> bool {
    for i in 0..rows.len() {
        if rows[i] == row {
            return true;
        }
    }
    return false;
}

// Whether a step loses what a register has, without a target of its own.
rite is_lost(what: int, register: int) -> bool {
    return is_call(what) && (register < machine::KEPT || machine::is_float_register(register));
}

// Whether another register for values can take the place of one in this step.
rite can_rename(steps: &Vec[int], row: int) -> bool {
    vessel what = steps[row * machine::STEP];
    return is_plain(what) || is_store(what) || what == machine::JUMP_IF_ZERO || what == machine::JUMP_UNLESS_ZERO;
}

// Find the steps that make a value in `from`, and the ones that read it, starting with one
// of either. The value is all that some of these steps make and some of them read. The
// result is false if it cannot be in `target` instead: if that has another value at the same
// time, or if there are too many steps. `marks` has two places for each row: the last search
// that has seen it after a maker, and the last one that needs the value before it.
rite find_value(steps: &Vec[int], kept: &Vec[bool], jumps: &Vec[int], from: int, target: int, marks: &mut Vec[int], makers: &mut Vec[int], readers: &mut Vec[int]) -> bool {
    vessel mut made = 0;
    vessel mut read = 0;
    vessel count = kept.len();
    vessel mut left = MOST_SEEN;
    vessel search = marks[count * 2] + 1;
    marks[count * 2] = search;
    vessel mut starts = Vec::new();
    vessel mut before = Vec::new();
    while made < makers.len() || read < readers.len() {
        if made < makers.len() {
            vessel maker = makers[made];
            made = made + 1;
            vessel at = maker * machine::STEP;
            // A step that copies the value of the target makes nothing else.
            vessel is_same = steps[at] == machine::MOVE && steps[at + 2] == target;
            if !can_rename(steps, maker) || !is_same && !is_unread(steps, kept, maker + 1, target) {
                return false;
            }
            starts.push(maker + 1);
            while starts.len() > 0 {
                vessel mut row = match starts.pop() {
                    Some(start) => next_kept(kept, start),
                    None => count,
                };
                while row < count && marks[row] != search {
                    left = left - 1;
                    if left == 0 {
                        return false;
                    }
                    marks[row] = search;
                    vessel what = steps[row * machine::STEP];
                    if reads(steps, row, from) && !has(&*readers, row) {
                        readers.push(row);
                    }
                    if writes(steps, row, from) || is_lost(what, from) {
                        break;
                    }
                    if is_jump(what) {
                        starts.push(steps[row * machine::STEP + 1]);
                    }
                    if !goes_on(what) {
                        break;
                    }
                    row = next_kept(kept, row + 1);
                }
            }
        } else {
            vessel reader = readers[read];
            read = read + 1;
            if !can_rename(steps, reader) {
                return false;
            }
            starts.push(reader);
            while starts.len() > 0 {
                vessel row = match starts.pop() {
                    Some(start) => start,
                    None => reader,
                };
                if marks[count + row] == search {
                    continue;
                }
                left = left - 1;
                if left == 0 {
                    return false;
                }
                marks[count + row] = search;
                before = Vec::new();
                if !add_before(steps, kept, jumps, row, &mut before) {
                    return false;
                }
                for i in 0..before.len() {
                    vessel last = before[i];
                    vessel at = last * machine::STEP;
                    if writes(steps, last, from) {
                        if !has(&*makers, last) {
                            makers.push(last);
                        }
                    } else if steps[at] == machine::START || is_lost(steps[at], from) || is_lost(steps[at], target) {
                        return false;
                    } else if writes(steps, last, target) && (steps[at] != machine::MOVE || steps[at + 2] != from) {
                        return false;
                    } else {
                        starts.push(last);
                    }
                }
            }
        }
    }
    return true;
}

// Let a value be in `target` instead of `from`. The result is whether it is.
rite join(steps: &mut Vec[int], kept: &Vec[bool], jumps: &Vec[int], from: int, target: int, marks: &mut Vec[int], makers: &mut Vec[int], readers: &mut Vec[int]) -> bool {
    if !find_value(&*steps, kept, jumps, from, target, &mut *marks, &mut *makers, &mut *readers) {
        return false;
    }
    // Look at all steps with their new registers before one changes.
    for i in 0..makers.len() + readers.len() {
        vessel mut row = 0;
        if i < makers.len() {
            row = makers[i];
        } else {
            row = readers[i - makers.len()];
        }
        vessel at = row * machine::STEP;
        vessel mut made = steps[at + 1];
        vessel mut first = steps[at + 2];
        vessel mut second = steps[at + 3];
        if steps[at] == machine::SUBTRACT {
            if has(&*makers, row) {
                made = target;
            }
            if has(&*readers, row) && first == from {
                first = target;
            }
            if has(&*readers, row) && second == from {
                second = target;
            }
            if !is_sound(steps[at], made, first, second) {
                return false;
            }
        }
    }
    for i in 0..readers.len() {
        vessel at = readers[i] * machine::STEP;
        for place in 1..machine::STEP {
            if reads_operand(steps[at], place) && steps[at + place] == from {
                steps[at + place] = target;
            }
        }
    }
    for i in 0..makers.len() {
        steps[makers[i] * machine::STEP + 1] = target;
    }
    return true;
}

// Give both sides of a move one register if they never have different values that are both
// needed. The result is whether the move can go.
rite join_sides(steps: &mut Vec[int], kept: &Vec[bool], jumps: &Vec[int], marks: &mut Vec[int], move: int) -> bool {
    vessel target = steps[move * machine::STEP + 1];
    vessel from = steps[move * machine::STEP + 2];
    if !is_value(target) || !is_value(from) || machine::is_float_register(target) != machine::is_float_register(from) {
        return false;
    }
    vessel mut makers = Vec::new();
    vessel mut readers = Vec::new();
    readers.push(move);
    if join(&mut *steps, kept, jumps, from, target, &mut *marks, &mut makers, &mut readers) {
        return true;
    }
    makers = Vec::new();
    readers = Vec::new();
    makers.push(move);
    return join(&mut *steps, kept, jumps, target, from, &mut *marks, &mut makers, &mut readers);
}

// Leave out a step. The jumps to it go to the next one that stays.
rite leave_out(kept: &mut Vec[bool], is_aim: &mut Vec[bool], row: int) {
    kept[row] = false;
    vessel next = next_kept(&*kept, row + 1);
    if is_aim[row] && next < kept.len() {
        is_aim[next] = true;
    }
}

// The steps without moves of values that nothing else needs.
rite without_copies(steps: &mut Vec[int]) -> Vec[int] {
    vessel count = machine::here(&*steps);
    vessel mut kept = Vec::new();
    vessel mut is_aim = Vec::new();
    for _ in 0..count {
        kept.push(true);
        is_aim.push(false);
    }
    for i in 0..count {
        if is_jump(steps[i * machine::STEP]) && steps[i * machine::STEP + 1] < count {
            is_aim[steps[i * machine::STEP + 1]] = true;
        }
    }
    vessel jumps = list_jumps(&*steps);
    vessel mut marks = Vec::new();
    for _ in 0..count * 2 + 1 {
        marks.push(0);
    }
    for i in 0..count {
        if steps[i * machine::STEP] == machine::MOVE {
            if make_there(&mut *steps, &kept, &is_aim, i) || read_there(&mut *steps, &kept, &is_aim, i) || join_sides(&mut *steps, &kept, &jumps, &mut marks, i) {
                leave_out(&mut kept, &mut is_aim, i);
            }
        }
    }
    vessel mut short = Vec::new();
    vessel mut places = Vec::new();
    for i in 0..count {
        places.push(machine::here(&short));
        vessel at = i * machine::STEP;
        // Both sides of a move can be the same register now.
        if kept[i] && (steps[at] != machine::MOVE || steps[at + 1] != steps[at + 2]) {
            machine::step(&mut short, steps[at], steps[at + 1], steps[at + 2], steps[at + 3]);
        }
    }
    places.push(machine::here(&short));
    aim_all(&mut short, &places);
    return short;
}

// Let the jumps go to where their steps are now.
rite aim_all(steps: &mut Vec[int], places: &Vec[int]) {
    for i in 0..machine::here(&*steps) {
        if is_jump(steps[i * machine::STEP]) {
            vessel to = steps[i * machine::STEP + 1];
            machine::aim(&mut *steps, i, places[to]);
        }
    }
}

/// Whether something may read the flags of this step.
expose rite needs_flags(steps: &Vec[int], from: int) -> bool {
    vessel mut row = from + 1;
    for _ in 0..MOST_STEPS {
        if row >= machine::here(steps) {
            return true;
        }
        vessel what = steps[row * machine::STEP];
        if what == machine::JUMP {
            row = steps[row * machine::STEP + 1];
        } else if is_jump(what) || what == machine::SET || what == machine::START {
            return true;
        } else if what >= machine::ADD && what <= machine::MULTIPLY_CHECKED || is_call(what) || !goes_on(what) {
            return false;
        } else {
            row = row + 1;
        }
    }
    return true;
}

/* -------------------------------------------------------------- all of them */

/// Make the steps of a rite shorter. Only the runtime ends rites with jumps to others, as
/// a program that calls itself without an end must run out of stack.
expose rite shorten(steps: &Vec[int], is_runtime: bool) -> Vec[int] {
    vessel count = machine::here(steps);
    vessel kept = without_detours(steps, &find_reached(steps));
    vessel has_frame = needs_frame(steps, &kept, is_runtime);
    vessel mut short = Vec::new();
    vessel mut places = Vec::new();
    for i in 0..count {
        places.push(machine::here(&short));
        if !kept[i] {
            continue;
        }
        vessel what = steps[i * machine::STEP];
        vessel mut first = steps[i * machine::STEP + 1];
        vessel second = steps[i * machine::STEP + 2];
        vessel third = steps[i * machine::STEP + 3];
        if is_jump(what) {
            first = end_of(steps, first);
        }
        if what == machine::JUMP {
            if next_kept(&kept, first) == next_kept(&kept, i + 1) {
                continue;
            }
        }
        if has_frame {
            machine::step(&mut short, what, first, second, third);
        } else if what == machine::CALL_RITE {
            machine::step(&mut short, machine::JUMP_RITE, first, 0, 0);
        } else if what == machine::CALL_OTHER {
            machine::step(&mut short, machine::JUMP_OTHER, first, 0, 0);
        } else if what == machine::LEAVE || what == machine::JUMP && is_leave(steps, first) {
            machine::step(&mut short, machine::RETURN, 0, 0, 0);
        } else if what != machine::START {
            machine::step(&mut short, what, first, second, third);
        }
    }
    places.push(machine::here(&short));
    aim_all(&mut short, &places);
    return without_copies(&mut short);
}
