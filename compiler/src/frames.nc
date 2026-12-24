// Where a rite keeps its values, and which of them hold something to give up.
//
// Every slot and temporary has a place on the stack. The ones that hold a reference or
// an owner until the rite returns are next to each other, as the runtime clears them.

graft std::collections::Vec;
graft arm64;
graft mir;
graft tissues;

/// The places above the arguments that a rite passes on the stack. A slot is numbered
/// by its local, and a temporary after all of those.
expose tissue Frame {
    held: int,
    counted: int,
    owned: int,
    spare: int,
    locals: int,
    size: int,
    checked: bool,
}

// What is known of each slot: its place, what it holds, and for a temporary the block
// that makes it and the instruction or block that uses it last.
fossil PLACE: int = 0;
fossil HOLDS: int = 1;
fossil BLOCK: int = 2;
fossil LAST: int = 3;
fossil SLOT: int = 4;
fossil GONE: int = -1;

/// Nothing to give up: a scalar, a mutable reference, or a text of the program itself.
expose fossil NOTHING: int = 0;
/// A reference that the slot gives up when it changes or the rite returns.
expose fossil COUNTED: int = 1;
/// An owner that is dropped at the same time.
expose fossil OWNED: int = 2;
/// A reference that ends with the last use, in the block that makes it.
expose fossil BRIEF: int = 3;

fossil STACK_PAGE: int = 4096;
fossil REGISTER_ARGUMENTS: int = 8;
fossil HIGHEST: int = 9223372036854775807;

/* ----------------------------------------------------------------- operands */

expose rite tissue_of(code: &Vec[int], value: int) -> int {
    // A constant has the number of its tissue as its kind.
    if code[value + mir::KIND] == mir::TEMP || code[value + mir::KIND] == mir::LOCAL {
        return code[value + mir::TISSUE];
    }
    return code[value + mir::KIND];
}

/// How many operands an instruction may have. `operand` gives `NONE` for some of them.
expose rite operand_count(code: &Vec[int], row: int) -> int {
    if code[row + mir::OPERATION] == mir::STRING {
        return 0;
    }
    return code[row + mir::COUNT] + 2;
}

/// The temporary that an instruction uses here, or `NONE`.
expose rite operand(code: &Vec[int], row: int, index: int) -> int {
    vessel operation = code[row + mir::OPERATION];
    vessel mut value = mir::NONE;
    if index >= 2 {
        value = code[row + mir::VALUES + index - 2];
    } else if index == 0 && operation < mir::UNARY {
        value = code[row + mir::FIRST];
        // An owner in the slot that a temporary points at.
        if value < 0 {
            value = -value;
        }
    } else if index == 1 && (operation == mir::STORE || operation == mir::STORE_REF || operation == mir::UNARY) {
        value = code[row + mir::SECOND];
    }
    if value != mir::NONE && code[value + mir::KIND] == mir::TEMP {
        return value;
    }
    return mir::NONE;
}

/* ------------------------------------------------------------------- layout */

rite index_of(code: &Vec[int], frame: &Frame, slot: int) -> int {
    if code[slot + mir::KIND] == mir::LOCAL {
        return code[slot + mir::NUMBER] * SLOT;
    }
    return (frame.locals + code[slot + mir::NUMBER]) * SLOT;
}

rite add_slots(code: &Vec[int], first: int, counted: int, slots: &mut Vec[int]) {
    vessel mut row = first;
    while row != mir::NONE {
        vessel mut holds = NOTHING;
        if tissues::is_counted(code[row + mir::TISSUE]) {
            holds = counted;
        } else if tissues::is_owner(code[row + mir::TISSUE]) {
            holds = OWNED;
        }
        slots.push(0);
        slots.push(holds);
        slots.push(GONE);
        slots.push(GONE);
        row = code[row + mir::NEXT];
    }
}

// A temporary that another block uses holds its reference for longer.
rite use(code: &Vec[int], locals: int, value: int, block: int, row: int, slots: &mut Vec[int]) {
    if value == mir::NONE || code[value + mir::KIND] != mir::TEMP {
        return;
    }
    vessel slot = (locals + code[value + mir::NUMBER]) * SLOT;
    if slots[slot + BLOCK] != block && slots[slot + HOLDS] == BRIEF {
        slots[slot + HOLDS] = COUNTED;
    }
    slots[slot + LAST] = row;
}

// Find the uses of every temporary. The result is how many arguments of a call are on
// the stack at most.
rite scan(code: &Vec[int], function: int, locals: int, slots: &mut Vec[int]) -> int {
    vessel mut passed = 0;
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            for i in 0..operand_count(code, row) {
                use(code, locals, operand(code, row, i), block, row, &mut *slots);
            }
            vessel operation = code[row + mir::OPERATION];
            if code[row + mir::OUT] != mir::NONE {
                vessel slot = (locals + code[code[row + mir::OUT] + mir::NUMBER]) * SLOT;
                slots[slot + BLOCK] = block;
                slots[slot + LAST] = row;
                if operation == mir::STRING {
                    slots[slot + HOLDS] = NOTHING;
                }
            }
            if operation == mir::CALL_RITE && code[row + mir::COUNT] - REGISTER_ARGUMENTS > passed {
                passed = code[row + mir::COUNT] - REGISTER_ARGUMENTS;
            }
            row = code[row + mir::NEXT];
        }
        use(code, locals, code[block + mir::VALUE], block, block, &mut *slots);
        block = code[block + mir::NEXT];
    }
    return passed;
}

// Give the next places to the slots that hold this. The result is how many do.
rite place_all(holds: int, first: int, slots: &mut Vec[int]) -> int {
    vessel mut found = 0;
    for i in 0..slots.len() / SLOT {
        vessel mut kept = slots[i * SLOT + HOLDS];
        if kept == BRIEF {
            kept = NOTHING;
        }
        if kept == holds {
            slots[i * SLOT + PLACE] = (first + found) * 8;
            found = found + 1;
        }
    }
    return found;
}

expose rite layout(code: &Vec[int], function: int, checked: bool, slots: &mut Vec[int]) -> Frame {
    add_slots(code, code[function + mir::FIRST_LOCAL], COUNTED, &mut *slots);
    vessel locals = slots.len() / SLOT;
    add_slots(code, code[function + mir::FIRST_TEMP], BRIEF, &mut *slots);
    vessel passed = scan(code, function, locals, &mut *slots);
    vessel counted = place_all(COUNTED, passed, &mut *slots);
    vessel owned = place_all(OWNED, passed + counted, &mut *slots);
    vessel spare = passed + counted + owned + place_all(NOTHING, passed + counted + owned, &mut *slots);
    return Frame { held: passed * 8, counted: counted, owned: owned, spare: spare * 8, locals: locals,
    // The stack pointer is a multiple of sixteen.
    size: (spare + 2) / 2 * 16, checked: checked, };
}

expose rite place_of(code: &Vec[int], frame: &Frame, slots: &Vec[int], slot: int) -> int {
    return slots[index_of(code, frame, slot) + PLACE];
}

expose rite holds(code: &Vec[int], frame: &Frame, slots: &Vec[int], slot: int) -> int {
    return slots[index_of(code, frame, slot) + HOLDS];
}

/// Whether this is where a temporary has to give up its reference. It does so once.
expose rite ends(code: &Vec[int], frame: &Frame, slots: &mut Vec[int], row: int, value: int) -> bool {
    vessel slot = index_of(code, frame, value);
    if slots[slot + HOLDS] != BRIEF || slots[slot + LAST] != row {
        return false;
    }
    slots[slot + LAST] = GONE;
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

expose rite load(code: &Vec[int], frame: &Frame, slots: &Vec[int], words: &mut Vec[int], register: int, value: int) {
    vessel kind = code[value + mir::KIND];
    if kind == mir::TEMP || kind == mir::LOCAL {
        access(&mut *words, arm64::LOAD, register, arm64::SP, place_of(code, frame, slots, value));
    } else if kind == mir::FLOAT && code[value + mir::NUMBER] < 0 {
        // MIR has one less than the negative of the magnitude. The sign is the highest bit.
        arm64::constant(&mut *words, register, -1 - code[value + mir::NUMBER] - HIGHEST - 1);
    } else {
        arm64::constant(&mut *words, register, code[value + mir::NUMBER]);
    }
}

expose rite store(code: &Vec[int], frame: &Frame, slots: &Vec[int], words: &mut Vec[int], register: int, slot: int) {
    access(&mut *words, arm64::STORE, register, arm64::SP, place_of(code, frame, slots, slot));
}
