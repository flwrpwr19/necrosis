// Fewer steps for a rite, before they become code.
//
// Jumps go to where they end, steps that nothing reaches are left out, and so are
// moves of a result that change nothing before the end, and the frame of a rite that keeps nothing on the stack and calls nothing.

graft machine;
graft std::collections::Vec;

/// A jump follows so many others at most, as a loop without steps has no end.
fossil MOST_JUMPS: int = 8;

rite is_jump(what: int) -> bool {
    return what >= machine::JUMP && what <= machine::JUMP_IF_FITS;
}

rite is_call(what: int) -> bool {
    return what == machine::CALL_RITE || what == machine::CALL_OTHER;
}

// Whether the next step is reached from this one.
rite goes_on(what: int) -> bool {
    return what != machine::JUMP && what != machine::JUMP_OTHER && what != machine::LEAVE && what != machine::STOP;
}

// Whether the second operand is a base or another register, which can be the stack pointer.
rite has_base(what: int) -> bool {
    if what == machine::MOVE || what == machine::LOAD || what == machine::STORE || what == machine::ADDRESS {
        return true;
    }
    return what == machine::LOAD_BYTE || what == machine::STORE_BYTE || what == machine::LOAD_FOUR || what == machine::STORE_FOUR;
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
    for i in 0..machine::here(&short) {
        if is_jump(short[i * machine::STEP]) {
            vessel to = short[i * machine::STEP + 1];
            machine::aim(&mut short, i, places[to]);
        }
    }
    return short;
}
