// ARM64 machine code, one word for each instruction.
//
// The fields of an instruction do not overlap, so that adding them sets them. An
// instruction is written here as the word that has zeros in its fields.

graft std::collections::Vec;
graft machine;
graft tidy;

/// The stack pointer in an address, and zero as an operand.
fossil SP: int = 31;
fossil ZERO: int = 31;
fossil FRAME: int = 29;
/// Calls do not keep this register, and no value is in it.
fossil SCRATCH: int = 16;
/// The register for the quotient of a rest, and for the upper half of a product.
fossil QUOTIENT: int = 2;
fossil UPPER: int = 3;

fossil IS_EQ: int = 0;
fossil NO_OVERFLOW: int = 7;
// After a comparison of numbers with a fraction, these are false for what is no number.
fossil IS_MINUS: int = 4;
fossil IS_LOW_OR_SAME: int = 9;
fossil STACK_PAGE: int = 4096;
/// So many steps make less code than a jump with a condition can pass.
fossil NEAR_STEPS: int = 40000;

// Instructions with a target, second operand and first operand.
fossil ADDS: int = 2868903936; // ab000000
fossil SUBS: int = 3942645760; // eb000000
fossil MUL: int = 2600500224; // 9b007c00
fossil MUL_HIGH: int = 2604694528; // 9b407c00
/// The upper half of a product without signs.
fossil UPPER_HALF: int = 2613083136; // 9bc07c00
fossil DIVIDE: int = 2596277248; // 9ac00c00
/// Move up by nothing. Each place more takes one from both of its amounts.
fossil SHIFT: int = 3544251392; // d340fc00
fossil SHIFT_DOWN: int = 2470509568; // 9340fc00
fossil AND: int = 2315255808; // 8a000000
fossil OR: int = 2852126720; // aa000000
fossil XOR: int = 3388997632; // ca000000
/// These use the lowest six bits of the second operand.
fossil SHIFT_BY: int = 2596282368; // 9ac02000
fossil SHIFT_DOWN_BY: int = 2596284416; // 9ac02800
/// Compare with the sign of the second operand, as a target that is dropped.
fossil SUBS_SIGN: int = 3951098880; // eb80fc00

// The same for registers for numbers with a fraction, and moves between those, to them and
// from them.
fossil FLOAT_ADD: int = 509618176; // 1e602800
fossil FLOAT_SUBTRACT: int = 509622272; // 1e603800
fossil FLOAT_MULTIPLY: int = 509609984; // 1e600800
fossil FLOAT_DIVIDE: int = 509614080; // 1e601800
fossil FLOAT_COMPARE: int = 509616128; // 1e602000
fossil MOVE_FLOAT: int = 509624320; // 1e604000
fossil TO_FLOAT: int = 2657550336; // 9e670000
fossil FROM_FLOAT: int = 2657484800; // 9e660000
/// These change the number and not only its register. The second one rounds towards zero,
/// and gives the nearest integer there is, or zero for what is no number.
fossil CONVERT_TO_FLOAT: int = 2657222656; // 9e620000
fossil CONVERT_TO_INT: int = 2658664448; // 9e780000

// Instructions with a target, a base, and an index in units of eight bytes.
fossil LOAD_ITEM: int = 4167071744; // f8607800
fossil STORE_ITEM: int = 4162877440; // f8207800
// Two numbers in one register. The distance is in units of both.
fossil LOAD_TWO: int = 1035993088; // 3dc00000
fossil STORE_TWO: int = 1031798784; // 3d800000
fossil TWICE: int = 1309148160; // 4e080400
fossil ADD_TWO: int = 1314968576; // 4e60d400
fossil SUBTRACT_TWO: int = 1323357184; // 4ee0d400
fossil MULTIPLY_TWO: int = 1851841536; // 6e60dc00
fossil DIVIDE_TWO: int = 1851849728; // 6e60fc00
/// Added to an instruction that loads or stores eight bytes, its target is a register for
/// a fraction.
fossil OF_FLOAT: int = 67108864; // 04000000

// Instructions with a target, a base and a place in units of eight bytes.
fossil LOAD: int = 4181721088; // f9400000
fossil STORE: int = 4177526784; // f9000000
/// The same for one byte.
fossil LOAD_BYTE: int = 960495616; // 39400000
fossil STORE_BYTE: int = 956301312; // 39000000
/// The same for four bytes, which are loaded with their sign.
fossil LOAD_FOUR: int = 3112173568; // b9800000
fossil STORE_FOUR: int = 3103784960; // b9000000

// Instructions with a target, a base and an amount of twelve bits.
fossil ADD_AMOUNT: int = 2432696320; // 91000000
fossil SUB_AMOUNT: int = 3506438144; // d1000000
/// The same with flags, where the target may be `ZERO`.
fossil ADDS_AMOUNT: int = 2969567232; // b1000000
fossil SUBS_AMOUNT: int = 4043309056; // f1000000
/// Taken from an addition or a subtraction, it sets no flags.
fossil WITH_FLAGS: int = 536870912; // 20000000
/// Added to one of these, it counts in pages.
fossil IN_PAGES: int = 4194304; // 00400000

/// Taken from an instruction that loads or stores, its place is a number of bytes, which
/// can be negative.
fossil IN_UNITS: int = 16777216; // 01000000

/// The address of a page, which the linker fills.
fossil PAGE: int = 2415919104; // 90000000
fossil JUMP: int = 335544320; // 14000000
fossil CALL: int = 2483027968; // 94000000
/// Added to a condition, or to a register, it is a jump without its distance.
fossil JUMP_IF: int = 1409286144; // 54000000
fossil JUMP_IF_ZERO: int = 3019898880; // b4000000
fossil UNLESS_ZERO: int = 16777216; // 01000000
fossil TAKE_PRODUCT: int = 2600501248; // 9b008000
fossil STORE_PAIR: int = 2835349504; // a9000000
fossil LOAD_PAIR: int = 2839543808; // a9400000
/// If the flags say equal, compare a register with one, or else clear the flags.
fossil COMPARE_ONE_IF_EQ: int = 4198565888; // fa410800
fossil SET_UNLESS: int = 2594113504; // 9a9f07e0
fossil MOVE_ZERO: int = 3531603968; // d2800000
fossil MOVE_ONES: int = 2457862144; // 92800000
fossil MOVE_KEEP: int = 4068474880; // f2800000
fossil MOVE_REGISTER: int = 2852127712; // aa0003e0

/// End a program that must not go on.
fossil STOP: int = 3558866976; // d4200020
// stp x29, x30, [sp, #-16]!
fossil SAVE_FRAME: int = 2847898621; // a9bf7bfd
// mov x29, sp
fossil START_FRAME: int = 2432697341; // 910003fd
// mov sp, x29
fossil END_FRAME: int = 2432697279; // 910003bf
// ldp x29, x30, [sp], #16
fossil RESTORE_FRAME: int = 2831252477; // a8c17bfd
fossil RETURN: int = 3596551104; // d65f03c0

fossil HALF: int = 65536;

rite registers(words: &mut Vec[int], instruction: int, target: int, first: int, second: int) {
    words.push(instruction + second * 65536 + first * 32 + target);
}

/// An instruction with a base register and a number of twelve bits.
rite based(words: &mut Vec[int], instruction: int, target: int, base: int, amount: int) {
    words.push(instruction + amount * 1024 + base * 32 + target);
}

rite move(words: &mut Vec[int], target: int, from: int) {
    if target != from {
        words.push(MOVE_REGISTER + from * 65536 + target);
    }
}

/// Subtract the product of two registers from a third.
rite take_product(words: &mut Vec[int], target: int, from: int, first: int, second: int) {
    words.push(TAKE_PRODUCT + second * 65536 + from * 1024 + first * 32 + target);
}

/// Save two registers, or load them again. The first two are right below the frame.
rite save_pair(words: &mut Vec[int], first: int, index: int) {
    words.push(STORE_PAIR + (126 - index * 2) * 32768 + (first + 1) * 1024 + FRAME * 32 + first);
}

rite restore_pair(words: &mut Vec[int], first: int, index: int) {
    words.push(LOAD_PAIR + (126 - index * 2) * 32768 + (first + 1) * 1024 + FRAME * 32 + first);
}

/// Set a register to 1 if this holds, or else to 0.
rite set_if(words: &mut Vec[int], target: int, condition: int) {
    words.push(SET_UNLESS + opposite(condition) * 4096 + target);
}

/// The condition that holds when this does not.
rite opposite(condition: int) -> int {
    // The lowest bit inverts a condition.
    return condition + 1 - condition % 2 * 2;
}

/// Point a jump with a condition at one place to another, which is not too far.
rite aim_near(words: &mut Vec[int], at: int, to: int) {
    vessel mut distance = to - at;
    if distance < 0 {
        distance = distance + 524288;
    }
    words[at] = words[at] + distance * 32;
}

/// Point a jump at one place to another in the same rite.
rite aim(words: &mut Vec[int], at: int, to: int) {
    vessel mut distance = to - at;
    if distance < 0 {
        distance = distance + 67108864;
    }
    words[at] = words[at] + distance;
}

/// Set a register to a number, half a word at a time. The halves that are all zeros,
/// or all ones in a negative number, need no instruction after the first.
rite constant(words: &mut Vec[int], target: int, number: int) {
    vessel mut blank = 0;
    vessel mut rest = number;
    if number < 0 {
        blank = HALF - 1;
    }
    for place in 0..4 {
        vessel half = (rest % HALF + HALF) % HALF;
        rest = (rest - half) / HALF;
        if place == 0 && blank == 0 {
            words.push(MOVE_ZERO + half * 32 + target);
        } else if place == 0 {
            words.push(MOVE_ONES + (blank - half) * 32 + target);
        } else if half != blank {
            words.push(MOVE_KEEP + place * 2097152 + half * 32 + target);
        }
    }
}

rite address(words: &mut Vec[int], register: int, base: int, amount: int) {
    if amount < STACK_PAGE {
        based(&mut *words, ADD_AMOUNT, register, base, amount);
        return;
    }
    based(&mut *words, ADD_AMOUNT + IN_PAGES, register, base, amount / STACK_PAGE);
    based(&mut *words, ADD_AMOUNT, register, register, amount % STACK_PAGE);
}

// Load or store a register of so many bytes, close to a base.
rite near(words: &mut Vec[int], instruction: int, register: int, base: int, at: int, unit: int) {
    if at < 0 {
        words.push(instruction - IN_UNITS + (at + 512) * 4096 + base * 32 + register);
        return;
    }
    based(&mut *words, instruction, register, base, at / unit);
}

// Load or store a register at a distance from a base.
rite access(words: &mut Vec[int], instruction: int, register: int, base: int, at: int) {
    if at / 8 < STACK_PAGE {
        near(&mut *words, instruction, register, base, at, 8);
        return;
    }
    address(&mut *words, SCRATCH, base, at);
    based(&mut *words, instruction, register, SCRATCH, 0);
}

/* ------------------------------------------------------------------- steps */

rite register_of(register: int) -> int {
    return match register {
        16 => 0,
        30 => SP,
        32 => 0,
        33 => 1,
        other => if other > 33 {
            other - 18
        } else {
            other
        },
    };
}

rite condition_of(condition: int) -> int {
    if condition == machine::PRODUCT_FITS {
        return IS_EQ;
    }
    return condition;
}

// Copy a register to another. Each of them can be one for a fraction.
rite move_any(words: &mut Vec[int], to: int, from: int) {
    vessel target = register_of(to);
    vessel source = register_of(from);
    if machine::is_float_register(to) && machine::is_float_register(from) {
        registers(&mut *words, MOVE_FLOAT, target, source, 0);
    } else if machine::is_float_register(to) {
        registers(&mut *words, TO_FLOAT, target, source, 0);
    } else if machine::is_float_register(from) {
        registers(&mut *words, FROM_FLOAT, target, source, 0);
    } else {
        move(&mut *words, target, source);
    }
}

// The register for a fraction with this number, which is a copy if only its bits are in
// another register.
rite as_float(words: &mut Vec[int], register: int, copy: int) -> int {
    if machine::is_float_register(register) {
        return register_of(register);
    }
    move_any(&mut *words, copy, register);
    return register_of(copy);
}

// Do an operation on two numbers with a fraction.
rite float(words: &mut Vec[int], what: int, to: int, left: int, right: int) {
    vessel first = as_float(&mut *words, left, machine::FLOATS);
    vessel second = as_float(&mut *words, right, machine::FLOATS + 1);
    if what >= machine::FLOAT_EQ {
        registers(&mut *words, FLOAT_COMPARE, 0, first, second);
        vessel condition = match what {
            42 => machine::IS_EQ,
            43 => machine::IS_NE,
            44 => IS_MINUS,
            45 => IS_LOW_OR_SAME,
            46 => machine::IS_GT,
            _ => machine::IS_GE,
        };
        set_if(&mut *words, register_of(to), condition);
        return;
    }
    vessel instruction = match what {
        38 => FLOAT_ADD,
        39 => FLOAT_SUBTRACT,
        40 => FLOAT_MULTIPLY,
        _ => FLOAT_DIVIDE,
    };
    if machine::is_float_register(to) {
        registers(&mut *words, instruction, register_of(to), first, second);
    } else {
        registers(&mut *words, instruction, 0, first, second);
        move_any(&mut *words, to, machine::FLOATS);
    }
}

// Every page of the stack is touched in order, so that a program without any left stops
// at the page that guards its end.
rite start(words: &mut Vec[int], size: int, saved: int) {
    vessel whole = frame_size(size, saved);
    words.push(SAVE_FRAME);
    words.push(START_FRAME);
    for _ in 0..whole / STACK_PAGE {
        based(&mut *words, SUB_AMOUNT + IN_PAGES, SP, SP, 1);
        based(&mut *words, STORE, ZERO, SP, 0);
    }
    if whole % STACK_PAGE != 0 {
        based(&mut *words, SUB_AMOUNT, SP, SP, whole % STACK_PAGE);
    }
    for i in 0..(saved + 1) / 2 {
        save_pair(&mut *words, machine::KEPT + i * 2, i);
    }
}

// The stack pointer is a multiple of sixteen, and registers are saved in pairs.
rite frame_size(size: int, saved: int) -> int {
    return (size + 15) / 16 * 16 + (saved + 1) / 2 * 16;
}

rite leave(words: &mut Vec[int], saved: int) {
    for i in 0..(saved + 1) / 2 {
        restore_pair(&mut *words, machine::KEPT + i * 2, i);
    }
    words.push(END_FRAME);
    words.push(RESTORE_FRAME);
    words.push(RETURN);
}

// Add a jump with a condition. In a large rite it goes around a long one, which can
// reach every place.
rite jump_if(words: &mut Vec[int], jumps: &mut Vec[int], is_near: bool, instruction: int, inverse: int, to: int) {
    if is_near {
        jumps.push(words.len());
        jumps.push(to);
        words.push(instruction);
        return;
    }
    vessel at = words.len();
    words.push(inverse);
    aim_near(&mut *words, at, at + 2);
    jumps.push(words.len());
    jumps.push(to);
    words.push(JUMP);
}

/// Make code of the steps of a rite. What needs an address goes to `fixes`.
expose rite encode(steps: &Vec[int], words: &mut Vec[int], fixes: &mut Vec[int]) {
    vessel count = machine::here(steps);
    vessel is_near = count < NEAR_STEPS;
    vessel mut places = Vec::new();
    vessel mut jumps = Vec::new();
    for i in 0..count {
        places.push(words.len());
        vessel row = i * machine::STEP;
        vessel what = steps[row];
        vessel to = steps[row + 1];
        vessel target = register_of(to);
        vessel first = register_of(steps[row + 2]);
        vessel third = steps[row + 3];
        vessel mut class = 0;
        if machine::is_float_register(to) {
            class = OF_FLOAT;
        }
        vessel mut flags = 0;
        if what >= machine::ADD && what <= machine::SUBTRACT_AMOUNT && to != machine::ZERO && !tidy::needs_flags(steps, i) {
            flags = WITH_FLAGS;
        }
        if what == machine::MOVE {
            move_any(&mut *words, to, steps[row + 2]);
        } else if what == machine::CONSTANT {
            constant(&mut *words, target, steps[row + 2]);
        } else if what == machine::LOAD {
            access(&mut *words, LOAD + class, target, first, third);
        } else if what == machine::STORE {
            access(&mut *words, STORE + class, target, first, third);
        } else if what == machine::LOAD_BYTE {
            near(&mut *words, LOAD_BYTE, target, first, third, 1);
        } else if what == machine::STORE_BYTE {
            near(&mut *words, STORE_BYTE, target, first, third, 1);
        } else if what == machine::LOAD_FOUR {
            near(&mut *words, LOAD_FOUR, target, first, third, 4);
        } else if what == machine::STORE_FOUR {
            near(&mut *words, STORE_FOUR, target, first, third, 4);
        } else if what == machine::ADDRESS {
            address(&mut *words, target, first, third);
        } else if what == machine::TEXT {
            machine::fix(&mut *fixes, words.len(), machine::TO_TEXT, steps[row + 2]);
            words.push(PAGE + target);
            machine::fix(&mut *fixes, words.len(), machine::TO_TEXT_PLACE, steps[row + 2]);
            based(&mut *words, ADD_AMOUNT, target, target, 0);
            based(&mut *words, ADD_AMOUNT, target, target, machine::TEXT_HEADER);
        } else if what == machine::STATE {
            machine::fix(&mut *fixes, words.len(), machine::TO_STATE, 0);
            words.push(PAGE + target);
            machine::fix(&mut *fixes, words.len(), machine::TO_STATE_PLACE, 0);
            based(&mut *words, ADD_AMOUNT, target, target, 0);
        } else if what == machine::VARIABLE {
            machine::fix(&mut *fixes, words.len(), machine::TO_ENTRY, steps[row + 2]);
            words.push(PAGE + target);
            machine::fix(&mut *fixes, words.len(), machine::TO_ENTRY_PLACE, steps[row + 2]);
            access(&mut *words, LOAD, target, target, 0);
        } else if what == machine::LOAD_PASSED {
            // The frame of the caller starts after the two registers that are saved.
            access(&mut *words, LOAD, target, FRAME, 16 + steps[row + 2] * 8);
        } else if what == machine::ADD {
            registers(&mut *words, ADDS - flags, target, first, register_of(third));
        } else if what == machine::SUBTRACT {
            registers(&mut *words, SUBS - flags, target, first, register_of(third));
        } else if what == machine::ADD_AMOUNT {
            based(&mut *words, ADDS_AMOUNT - flags, target, first, third);
        } else if what == machine::SUBTRACT_AMOUNT {
            based(&mut *words, SUBS_AMOUNT - flags, target, first, third);
        } else if what == machine::NEGATE {
            registers(&mut *words, SUBS, target, ZERO, first);
        } else if what == machine::MULTIPLY || what == machine::MULTIPLY_CHECKED {
            registers(&mut *words, MUL, target, first, register_of(third));
            if what == machine::MULTIPLY_CHECKED {
                registers(&mut *words, MUL_HIGH, UPPER, first, register_of(third));
                registers(&mut *words, SUBS_SIGN, ZERO, UPPER, target);
            }
        } else if what == machine::HIGH {
            registers(&mut *words, UPPER_HALF, target, first, register_of(third));
        } else if what == machine::SHIFT {
            words.push(SHIFT + (64 - third) * 65536 - third * 1024 + first * 32 + target);
        } else if what == machine::HIGH_SIGNED {
            registers(&mut *words, MUL_HIGH, target, first, register_of(third));
        } else if what == machine::SHIFT_DOWN {
            words.push(SHIFT_DOWN + third * 65536 + first * 32 + target);
        } else if what == machine::BIT_AND {
            registers(&mut *words, AND, target, first, register_of(third));
        } else if what == machine::BIT_OR {
            registers(&mut *words, OR, target, first, register_of(third));
        } else if what == machine::BIT_XOR {
            registers(&mut *words, XOR, target, first, register_of(third));
        } else if what == machine::SHIFT_BY {
            registers(&mut *words, SHIFT_BY, target, first, register_of(third));
        } else if what == machine::SHIFT_DOWN_BY {
            registers(&mut *words, SHIFT_DOWN_BY, target, first, register_of(third));
        } else if what == machine::DIVIDE {
            registers(&mut *words, DIVIDE, target, first, register_of(third));
        } else if what == machine::REMAINDER {
            registers(&mut *words, DIVIDE, QUOTIENT, first, register_of(third));
            take_product(&mut *words, target, first, QUOTIENT, register_of(third));
        } else if what == machine::SET {
            set_if(&mut *words, target, condition_of(steps[row + 2]));
        } else if what == machine::JUMP {
            jumps.push(words.len());
            jumps.push(to);
            words.push(JUMP);
        } else if what == machine::JUMP_IF {
            vessel condition = condition_of(steps[row + 2]);
            jump_if(&mut *words, &mut jumps, is_near, JUMP_IF + condition, JUMP_IF + opposite(condition), to);
        } else if what == machine::JUMP_IF_ZERO {
            jump_if(&mut *words, &mut jumps, is_near, JUMP_IF_ZERO + first, JUMP_IF_ZERO + UNLESS_ZERO + first, to);
        } else if what == machine::JUMP_UNLESS_ZERO {
            jump_if(&mut *words, &mut jumps, is_near, JUMP_IF_ZERO + UNLESS_ZERO + first, JUMP_IF_ZERO + first, to);
        } else if what == machine::JUMP_IF_FITS {
            based(&mut *words, ADDS_AMOUNT, ZERO, register_of(third), 1);
            words.push(COMPARE_ONE_IF_EQ + first * 32);
            jump_if(&mut *words, &mut jumps, is_near, JUMP_IF + NO_OVERFLOW, JUMP_IF + opposite(NO_OVERFLOW), to);
        } else if what == machine::CALL_RITE {
            machine::fix(&mut *fixes, words.len(), machine::TO_RITE, to);
            words.push(CALL);
        } else if what == machine::CALL_OTHER {
            machine::fix(&mut *fixes, words.len(), machine::TO_OTHER, to);
            words.push(CALL);
        } else if what == machine::JUMP_OTHER {
            machine::fix(&mut *fixes, words.len(), machine::TO_OTHER, to);
            words.push(JUMP);
        } else if what == machine::JUMP_RITE {
            machine::fix(&mut *fixes, words.len(), machine::TO_RITE, to);
            words.push(JUMP);
        } else if what == machine::RETURN {
            words.push(RETURN);
        } else if what == machine::START {
            start(&mut *words, to, steps[row + 2]);
        } else if what == machine::LEAVE {
            leave(&mut *words, steps[row + 2]);
        } else if what >= machine::FLOAT_ADD && what <= machine::FLOAT_GE {
            float(&mut *words, what, to, steps[row + 2], third);
        } else if what == machine::TO_FLOAT {
            if machine::is_float_register(to) {
                registers(&mut *words, CONVERT_TO_FLOAT, target, first, 0);
            } else {
                registers(&mut *words, CONVERT_TO_FLOAT, register_of(machine::FLOATS), first, 0);
                move_any(&mut *words, to, machine::FLOATS);
            }
        } else if what == machine::TO_INT {
            vessel fraction = as_float(&mut *words, steps[row + 2], machine::FLOATS);
            registers(&mut *words, CONVERT_TO_INT, target, fraction, 0);
        } else if what == machine::LOAD_ITEM {
            registers(&mut *words, LOAD_ITEM + class, target, first, register_of(third));
        } else if what == machine::STORE_ITEM {
            registers(&mut *words, STORE_ITEM + class, target, first, register_of(third));
        } else if what == machine::LOAD_PAIR {
            based(&mut *words, LOAD_TWO, target, first, third / 16);
        } else if what == machine::STORE_PAIR {
            based(&mut *words, STORE_TWO, target, first, third / 16);
        } else if what == machine::BOTH {
            registers(&mut *words, TWICE, target, first, 0);
        } else if what >= machine::PAIR_ADD && what <= machine::PAIR_DIVIDE {
            registers(&mut *words, match what {
                53 => ADD_TWO,
                54 => SUBTRACT_TWO,
                55 => MULTIPLY_TWO,
                _ => DIVIDE_TWO,
            }, target, first, register_of(third));
        } else {
            words.push(STOP);
        }
    }
    for i in 0..jumps.len() / 2 {
        vessel at = jumps[i * 2];
        if words[at] == JUMP {
            aim(&mut *words, at, places[jumps[i * 2 + 1]]);
        } else {
            aim_near(&mut *words, at, places[jumps[i * 2 + 1]]);
        }
    }
}
