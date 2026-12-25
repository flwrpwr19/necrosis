// Where a rite keeps its values.
//
// A value that needs no address and no clearing is in a register for as long as it is in
// use, if there is one. The others have places on the stack. The ones that hold a
// reference or an owner until the rite returns are next to each other, as the runtime
// clears them. One with a reference can be in a register too, which is only for reading.

graft std::collections::Vec;
graft lifetimes;
graft machine;
graft mir;
graft tissues;

/// The places above the arguments that a rite passes on the stack.
expose tissue Frame {
    held: int,
    counted: int,
    owned: int,
    spare: int,
    locals: int,
    size: int,
    // How many of the registers that calls keep are in use.
    saved: int,
    // How many arguments are in registers.
    arguments: int,
    checked: bool,
}

fossil HIGHEST: int = 9223372036854775807;
/// What saving and loading a register costs.
fossil SAVING: int = 2;

/* ---------------------------------------------------------------- registers */

// Find a register for a slot from the first to the last of these, or `GONE`. One that
// calls keep has to be saved first, so that a new one must be worth it. `holders` has the
// last slot of each register.
rite find_register(slots: &Vec[int], holders: &Vec[int], slot: int, first: int, last: int, used: int, processor: int) -> int {
    vessel start = slots[slot + lifetimes::START];
    vessel weight = slots[slot + lifetimes::WEIGHT];
    vessel mut lightest = lifetimes::GONE;
    vessel mut least = weight;
    vessel last_changed = machine::last_changed(processor);
    // ARM64 saves registers in pairs, so that the second one of a pair costs nothing.
    vessel mut saved = used;
    if processor == machine::ARM64_MACOS {
        saved = (used + 1) / 2 * 2;
    }
    vessel mut register = first;
    while register <= last {
        vessel holder = holders[register];
        if register < machine::KEPT + saved || weight > SAVING || machine::is_float_register(register) {
            if holder == lifetimes::GONE || slots[holder + lifetimes::STOP] < start {
                return register;
            }
            if slots[holder + lifetimes::WEIGHT] < least {
                least = slots[holder + lifetimes::WEIGHT];
                lightest = register;
            }
        }
        register = register + 1;
        if register == last_changed + 1 {
            register = machine::KEPT;
        }
    }
    return lightest;
}

// How many calls there are while a slot is in use.
rite passed_calls(calls: &Vec[int], start: int, stop: int) -> int {
    vessel mut passed = 0;
    if stop > 0 {
        passed = calls[stop - 1];
    }
    if start > 0 {
        passed = passed - calls[start - 1];
    }
    return passed;
}

// Give registers to slots in the order in which they start. A number with a fraction gets
// one for those if no call happens while it is in use. When there is none left, the slot
// with the least use goes to the stack. The result is how many have to be saved.
rite assign(slots: &mut Vec[int], calls: &Vec[int], lasting: &Vec[int], processor: int) -> int {
    vessel mut starts = Vec::new();
    vessel mut others = Vec::new();
    vessel mut holders = Vec::new();
    vessel mut used = 0;
    for _ in 0..calls.len() {
        starts.push(lifetimes::GONE);
    }
    for _ in 0..machine::LAST_FLOAT + 1 {
        holders.push(lifetimes::GONE);
    }
    for i in 0..slots.len() / lifetimes::SLOT {
        vessel start = slots[i * lifetimes::SLOT + lifetimes::START];
        others.push(lifetimes::GONE);
        if start != lifetimes::GONE {
            others[i] = starts[start];
            starts[start] = i;
        }
    }
    for start in 0..starts.len() {
        vessel mut i = starts[start];
        while i != lifetimes::GONE {
            vessel slot = i * lifetimes::SLOT;
            vessel stop = slots[slot + lifetimes::STOP];
            vessel mut passed = passed_calls(lasting, start, stop);
            if slots[slot + lifetimes::IS_LATE] == 1 {
                passed = passed_calls(calls, start, stop);
            }
            vessel mut first = machine::FREE;
            vessel mut last = machine::last_register(processor);
            if passed > 0 {
                first = machine::KEPT;
            } else if slots[slot + lifetimes::TISSUE] == tissues::FLOAT || slots[slot + lifetimes::TISSUE] == tissues::PAIR {
                first = machine::FREE_FLOAT;
                last = machine::LAST_FLOAT;
            }
            vessel register = find_register(&*slots, &holders, slot, first, last, used, processor);
            if register != lifetimes::GONE {
                vessel holder = holders[register];
                if holder != lifetimes::GONE && slots[holder + lifetimes::STOP] >= start {
                    slots[holder + lifetimes::PLACE] = lifetimes::GONE;
                }
                holders[register] = slot;
                // The negative number is never `GONE`, as no value is in the first registers.
                slots[slot + lifetimes::PLACE] = -register;
                if !machine::is_float_register(register) && register - machine::KEPT >= used {
                    used = register - machine::KEPT + 1;
                }
            }
            i = others[i];
        }
    }
    return used;
}

/* ------------------------------------------------------------------- layout */

// Give the next places to the slots that hold this. One with a reference to give up needs
// a place beside its register. The result is how many get one.
rite place_all(holds: int, first: int, slots: &mut Vec[int]) -> int {
    vessel mut found = 0;
    for i in 0..slots.len() / lifetimes::SLOT {
        vessel slot = i * lifetimes::SLOT;
        vessel mut kept = slots[slot + lifetimes::HOLDS];
        if kept == lifetimes::BRIEF || kept == lifetimes::LENT {
            kept = lifetimes::NOTHING;
        }
        vessel is_counted = kept == lifetimes::COUNTED;
        vessel is_used = is_counted || slots[slot + lifetimes::START] != lifetimes::GONE || !lifetimes::is_free(&*slots, slot);
        vessel has_register = slots[slot + lifetimes::PLACE] != lifetimes::GONE;
        if kept == holds && is_used && slots[slot + lifetimes::SAME] == lifetimes::GONE && (is_counted || !has_register) {
            slots[slot + lifetimes::HOME] = (first + found) * 8;
            if !has_register {
                slots[slot + lifetimes::PLACE] = slots[slot + lifetimes::HOME];
            }
            found = found + 1;
        }
    }
    return found;
}

expose rite layout(code: &Vec[int], function: int, checked: bool, processor: int, slots: &mut Vec[int]) -> Frame {
    vessel mut calls = Vec::new();
    vessel mut lasting = Vec::new();
    vessel mut passed = lifetimes::measure(code, function, &mut *slots, &mut calls, &mut lasting) - machine::arguments(processor);
    if passed < 0 {
        passed = 0;
    }
    vessel saved = assign(&mut *slots, &calls, &lasting, processor);
    vessel counted = place_all(lifetimes::COUNTED, passed, &mut *slots);
    vessel owned = place_all(lifetimes::OWNED, passed + counted, &mut *slots);
    vessel spare = passed + counted + owned + place_all(lifetimes::NOTHING, passed + counted + owned, &mut *slots);
    vessel mut locals = 0;
    vessel mut local = code[function + mir::FIRST_LOCAL];
    while local != mir::NONE {
        locals = locals + 1;
        local = code[local + mir::NEXT];
    }
    return Frame { held: passed * 8, counted: counted, owned: owned, spare: spare * 8, locals: locals, size: spare * 8 + 8, saved: saved, arguments: machine::arguments(processor), checked: checked, };
}

expose rite place_of(code: &Vec[int], frame: &Frame, slots: &Vec[int], slot: int) -> int {
    return slots[lifetimes::index_of(code, frame.locals, slots, slot) + lifetimes::PLACE];
}

/// The place of a slot on the stack, or `GONE` if it is only in a register.
expose rite home_of(code: &Vec[int], frame: &Frame, slots: &Vec[int], slot: int) -> int {
    return slots[lifetimes::index_of(code, frame.locals, slots, slot) + lifetimes::HOME];
}

expose rite holds(code: &Vec[int], frame: &Frame, slots: &Vec[int], slot: int) -> int {
    return slots[lifetimes::index_of(code, frame.locals, slots, slot) + lifetimes::HOLDS];
}

/// Whether two slots are the same place, so that a move does nothing.
expose rite is_same(code: &Vec[int], frame: &Frame, slots: &Vec[int], slot: int, value: int) -> bool {
    return is_slot(code, value) && lifetimes::index_of(code, frame.locals, slots, slot) == lifetimes::index_of(code, frame.locals, slots, value);
}

expose rite is_slot(code: &Vec[int], value: int) -> bool {
    return code[value + mir::KIND] == mir::TEMP || code[value + mir::KIND] == mir::LOCAL;
}

/// Whether this is where a temporary has to give up its reference. It does so once.
expose rite ends(code: &Vec[int], frame: &Frame, slots: &mut Vec[int], row: int, value: int) -> bool {
    vessel slot = lifetimes::index_of(code, frame.locals, &*slots, value);
    if slots[slot + lifetimes::HOLDS] != lifetimes::BRIEF || slots[slot + lifetimes::LAST] != row {
        return false;
    }
    slots[slot + lifetimes::LAST] = lifetimes::GONE;
    return true;
}

/* ------------------------------------------------------------------- values */

/// Copy a value to a register. A constant gets to one for a fraction through the first
/// register.
expose rite load(code: &Vec[int], frame: &Frame, slots: &Vec[int], steps: &mut Vec[int], register: int, value: int) {
    if is_slot(code, value) {
        vessel place = place_of(code, frame, slots, value);
        if place < 0 {
            machine::move(&mut *steps, register, -place);
        } else {
            machine::step(&mut *steps, machine::LOAD, register, machine::SP, place);
        }
    } else if machine::is_float_register(register) {
        if code[value + mir::NUMBER] == 0 {
            machine::move(&mut *steps, register, machine::ZERO);
        } else {
            load(code, frame, slots, &mut *steps, 0, value);
            machine::move(&mut *steps, register, 0);
        }
    } else if code[value + mir::KIND] == mir::FLOAT && code[value + mir::NUMBER] < 0 {
        // MIR has one less than the negative of the magnitude. The sign is the highest bit.
        machine::step(&mut *steps, machine::CONSTANT, register, -1 - code[value + mir::NUMBER] - HIGHEST - 1, 0);
    } else {
        machine::step(&mut *steps, machine::CONSTANT, register, code[value + mir::NUMBER], 0);
    }
}

/// The register that has a value, which is this one if it has none of its own.
expose rite find(code: &Vec[int], frame: &Frame, slots: &Vec[int], steps: &mut Vec[int], register: int, value: int) -> int {
    if is_slot(code, value) && place_of(code, frame, slots, value) < 0 {
        return -place_of(code, frame, slots, value);
    }
    load(code, frame, slots, &mut *steps, register, value);
    return register;
}

/// The register to make the value of a slot in, before `store`.
expose rite target(code: &Vec[int], frame: &Frame, slots: &Vec[int], register: int, slot: int) -> int {
    vessel place = place_of(code, frame, slots, slot);
    if place < 0 {
        return -place;
    }
    return register;
}

/// Put a register in a slot, which means in its register and in its place on the stack.
expose rite store(code: &Vec[int], frame: &Frame, slots: &Vec[int], steps: &mut Vec[int], register: int, slot: int) {
    vessel place = place_of(code, frame, slots, slot);
    if place < 0 {
        machine::move(&mut *steps, -place, register);
    }
    vessel home = home_of(code, frame, slots, slot);
    if home != lifetimes::GONE {
        machine::step(&mut *steps, machine::STORE, register, machine::SP, home);
    }
}
