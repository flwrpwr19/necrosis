// Where a rite keeps its values.
//
// A value that needs no address and no clearing is in a register for as long as it is in
// use, if there is one. The others have places on the stack. The ones that hold a
// reference or an owner until the rite returns are next to each other, as the runtime
// clears them.

graft std::collections::Vec;
graft arm64;
graft lifetimes;
graft mir;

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
    // Whether a jump with a condition reaches all of the rite.
    is_near: bool,
    checked: bool,
}

fossil STACK_PAGE: int = 4096;
fossil REGISTER_ARGUMENTS: int = 8;
fossil HIGHEST: int = 9223372036854775807;

/// The registers for values. Calls keep the ones from `KEPT` on. The ones before 9 have
/// arguments and what an instruction needs, and the ones between have uses of their own.
fossil FIRST_REGISTER: int = 9;
fossil LAST_CHANGED: int = 15;
expose fossil KEPT: int = 19;
fossil LAST_REGISTER: int = 28;
/// What saving and loading a register costs.
fossil SAVING: int = 2;
/// So many cells of MIR make less code than a jump with a condition can pass.
fossil NEAR_CELLS: int = 20000;

/* ---------------------------------------------------------------- registers */

// Find a register for a slot, or `GONE`. One that calls keep has to be saved first, so
// that a new one must be worth it. `holders` has the last slot of each register.
rite find_register(slots: &Vec[int], holders: &Vec[int], slot: int, is_kept: bool, used: int) -> int {
    vessel start = slots[slot + lifetimes::START];
    vessel weight = slots[slot + lifetimes::WEIGHT];
    vessel mut lightest = lifetimes::GONE;
    vessel mut least = weight;
    vessel mut register = FIRST_REGISTER;
    if is_kept {
        register = KEPT;
    }
    while register <= LAST_REGISTER {
        vessel holder = holders[register];
        if register < KEPT + used || weight > SAVING {
            if holder == lifetimes::GONE || slots[holder + lifetimes::STOP] < start {
                return register;
            }
            if slots[holder + lifetimes::WEIGHT] < least {
                least = slots[holder + lifetimes::WEIGHT];
                lightest = register;
            }
        }
        register = register + 1;
        if register == LAST_CHANGED + 1 {
            register = KEPT;
        }
    }
    return lightest;
}

// Give registers to slots in the order in which they start. When there is none left, the
// slot with the least use goes to the stack. The result is how many have to be saved.
rite assign(slots: &mut Vec[int], calls: &Vec[int]) -> int {
    vessel mut starts = Vec::new();
    vessel mut others = Vec::new();
    vessel mut holders = Vec::new();
    vessel mut used = 0;
    for _ in 0..calls.len() {
        starts.push(lifetimes::GONE);
    }
    for _ in 0..LAST_REGISTER + 1 {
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
            vessel mut passed = 0;
            if slots[slot + lifetimes::STOP] > 0 {
                passed = calls[slots[slot + lifetimes::STOP] - 1];
            }
            if start > 0 {
                passed = passed - calls[start - 1];
            }
            vessel register = find_register(&*slots, &holders, slot, passed > 0, used);
            if register != lifetimes::GONE {
                vessel holder = holders[register];
                if holder != lifetimes::GONE && slots[holder + lifetimes::STOP] >= start {
                    slots[holder + lifetimes::PLACE] = lifetimes::GONE;
                }
                holders[register] = slot;
                // The negative number is never `GONE`, as no value is in the first registers.
                slots[slot + lifetimes::PLACE] = -register;
                if register - KEPT >= used {
                    used = register - KEPT + 1;
                }
            }
            i = others[i];
        }
    }
    return used;
}

/* ------------------------------------------------------------------- layout */

// Give the next places to the slots that hold this. The result is how many do.
rite place_all(holds: int, first: int, slots: &mut Vec[int]) -> int {
    vessel mut found = 0;
    for i in 0..slots.len() / lifetimes::SLOT {
        vessel slot = i * lifetimes::SLOT;
        vessel mut kept = slots[slot + lifetimes::HOLDS];
        if kept == lifetimes::BRIEF || kept == lifetimes::LENT {
            kept = lifetimes::NOTHING;
        }
        vessel is_used = slots[slot + lifetimes::START] != lifetimes::GONE || !lifetimes::is_free(&*slots, slot);
        if kept == holds && is_used && slots[slot + lifetimes::SAME] == lifetimes::GONE && slots[slot + lifetimes::PLACE] == lifetimes::GONE {
            slots[slot + lifetimes::PLACE] = (first + found) * 8;
            found = found + 1;
        }
    }
    return found;
}

rite count_cells(code: &Vec[int], function: int) -> int {
    vessel mut found = 0;
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        found = found + mir::VALUES;
        if code[block + mir::END] == mir::SWITCH {
            found = found + code[code[block + mir::CASES]] * 2;
        }
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            found = found + mir::VALUES + code[row + mir::COUNT];
            row = code[row + mir::NEXT];
        }
        block = code[block + mir::NEXT];
    }
    return found;
}

expose rite layout(code: &Vec[int], function: int, checked: bool, slots: &mut Vec[int]) -> Frame {
    vessel mut calls = Vec::new();
    vessel mut passed = lifetimes::measure(code, function, &mut *slots, &mut calls) - REGISTER_ARGUMENTS;
    if passed < 0 {
        passed = 0;
    }
    vessel saved = assign(&mut *slots, &calls);
    vessel counted = place_all(lifetimes::COUNTED, passed, &mut *slots);
    vessel owned = place_all(lifetimes::OWNED, passed + counted, &mut *slots);
    vessel spare = passed + counted + owned + place_all(lifetimes::NOTHING, passed + counted + owned, &mut *slots);
    vessel mut locals = 0;
    vessel mut local = code[function + mir::FIRST_LOCAL];
    while local != mir::NONE {
        locals = locals + 1;
        local = code[local + mir::NEXT];
    }
    return Frame { held: passed * 8, counted: counted, owned: owned, spare: spare * 8, locals: locals,
    // The stack pointer is a multiple of sixteen, and registers are saved in pairs.
    size: (spare + 2) / 2 * 16 + (saved + 1) / 2 * 16, saved: saved, is_near: count_cells(code, function) < NEAR_CELLS, checked: checked, };
}

expose rite place_of(code: &Vec[int], frame: &Frame, slots: &Vec[int], slot: int) -> int {
    return slots[lifetimes::index_of(code, frame.locals, slots, slot) + lifetimes::PLACE];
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

/* -------------------------------------------------------------------- stack */

expose rite address(words: &mut Vec[int], register: int, base: int, amount: int) {
    if amount < STACK_PAGE {
        arm64::based(&mut *words, arm64::ADD_AMOUNT, register, base, amount);
        return;
    }
    arm64::based(&mut *words, arm64::ADD_AMOUNT + arm64::IN_PAGES, register, base, amount / STACK_PAGE);
    arm64::based(&mut *words, arm64::ADD_AMOUNT, register, register, amount % STACK_PAGE);
}

/// Load or store a register at a place on the stack.
expose rite access(words: &mut Vec[int], instruction: int, register: int, base: int, at: int) {
    if at / 8 < STACK_PAGE {
        arm64::based(&mut *words, instruction, register, base, at / 8);
        return;
    }
    address(&mut *words, arm64::SCRATCH, base, at);
    arm64::based(&mut *words, instruction, register, arm64::SCRATCH, 0);
}

/// Copy a value to a register.
expose rite load(code: &Vec[int], frame: &Frame, slots: &Vec[int], words: &mut Vec[int], register: int, value: int) {
    if is_slot(code, value) {
        vessel place = place_of(code, frame, slots, value);
        if place < 0 {
            arm64::move(&mut *words, register, -place);
        } else {
            access(&mut *words, arm64::LOAD, register, arm64::SP, place);
        }
    } else if code[value + mir::KIND] == mir::FLOAT && code[value + mir::NUMBER] < 0 {
        // MIR has one less than the negative of the magnitude. The sign is the highest bit.
        arm64::constant(&mut *words, register, -1 - code[value + mir::NUMBER] - HIGHEST - 1);
    } else {
        arm64::constant(&mut *words, register, code[value + mir::NUMBER]);
    }
}

/// The register that has a value, which is this one if it has none of its own.
expose rite find(code: &Vec[int], frame: &Frame, slots: &Vec[int], words: &mut Vec[int], register: int, value: int) -> int {
    if is_slot(code, value) && place_of(code, frame, slots, value) < 0 {
        return -place_of(code, frame, slots, value);
    }
    load(code, frame, slots, &mut *words, register, value);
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

expose rite store(code: &Vec[int], frame: &Frame, slots: &Vec[int], words: &mut Vec[int], register: int, slot: int) {
    vessel place = place_of(code, frame, slots, slot);
    if place < 0 {
        arm64::move(&mut *words, -place, register);
    } else {
        access(&mut *words, arm64::STORE, register, arm64::SP, place);
    }
}
