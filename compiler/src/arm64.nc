// ARM64 machine code, one word for each instruction.
//
// The fields of an instruction do not overlap, so that adding them sets them. An
// instruction is written here as the word that has zeros in its fields.

graft std::collections::Vec;

/// The stack pointer in an address, and zero as an operand.
expose fossil SP: int = 31;
expose fossil ZERO: int = 31;
/// Calls do not keep this register, and no argument is in it.
expose fossil SCRATCH: int = 16;

expose fossil IS_EQ: int = 0;
expose fossil IS_NE: int = 1;
expose fossil NO_OVERFLOW: int = 7;
expose fossil IS_GE: int = 10;
expose fossil IS_LT: int = 11;
expose fossil IS_GT: int = 12;
expose fossil IS_LE: int = 13;

// Instructions with a target, second operand and first operand.
expose fossil ADD: int = 2332033024; // 8b000000
expose fossil SUB: int = 3405774848; // cb000000
expose fossil ADDS: int = 2868903936; // ab000000
expose fossil SUBS: int = 3942645760; // eb000000
expose fossil MUL: int = 2600500224; // 9b007c00
expose fossil MUL_HIGH: int = 2604694528; // 9b407c00
/// Compare with the sign of the second operand, as a target that is dropped.
expose fossil SUBS_SIGN: int = 3951098880; // eb80fc00

// Instructions with a target, a base and a place in units of eight bytes.
expose fossil LOAD: int = 4181721088; // f9400000
expose fossil STORE: int = 4177526784; // f9000000
/// The same for one byte.
expose fossil LOAD_BYTE: int = 960495616; // 39400000

// Instructions with a target, a base and an amount of twelve bits.
expose fossil ADD_AMOUNT: int = 2432696320; // 91000000
expose fossil SUB_AMOUNT: int = 3506438144; // d1000000
/// Added to one of these, it counts in pages.
expose fossil IN_PAGES: int = 4194304; // 00400000

/// The address of a page, which the linker fills.
expose fossil PAGE: int = 2415919104; // 90000000
expose fossil JUMP: int = 335544320; // 14000000
expose fossil CALL: int = 2483027968; // 94000000
fossil JUMP_IF: int = 1409286144; // 54000000
fossil JUMP_IF_ZERO: int = 3019898880; // b4000000
fossil SET_UNLESS: int = 2594113504; // 9a9f07e0
fossil MOVE_ZERO: int = 3531603968; // d2800000
fossil MOVE_ONES: int = 2457862144; // 92800000
fossil MOVE_KEEP: int = 4068474880; // f2800000
fossil MOVE_REGISTER: int = 2852127712; // aa0003e0

/// End a program that must not go on.
expose fossil STOP: int = 3558866976; // d4200020
// stp x29, x30, [sp, #-16]!
expose fossil SAVE_FRAME: int = 2847898621; // a9bf7bfd
// mov x29, sp
expose fossil START_FRAME: int = 2432697341; // 910003fd
// mov sp, x29
expose fossil END_FRAME: int = 2432697279; // 910003bf
// ldp x29, x30, [sp], #16
expose fossil RESTORE_FRAME: int = 2831252477; // a8c17bfd
expose fossil RETURN: int = 3596551104; // d65f03c0

fossil HALF: int = 65536;

expose rite registers(words: &mut Vec[int], instruction: int, target: int, first: int, second: int) {
    words.push(instruction + second * 65536 + first * 32 + target);
}

/// An instruction with a base register and a number of twelve bits.
expose rite based(words: &mut Vec[int], instruction: int, target: int, base: int, amount: int) {
    words.push(instruction + amount * 1024 + base * 32 + target);
}

expose rite move(words: &mut Vec[int], target: int, from: int) {
    words.push(MOVE_REGISTER + from * 65536 + target);
}

/// Set a register to 1 if this holds, or else to 0.
expose rite set_if(words: &mut Vec[int], target: int, condition: int) {
    // The lowest bit inverts a condition.
    vessel inverse = condition + 1 - condition % 2 * 2;
    words.push(SET_UNLESS + inverse * 4096 + target);
}

/// Skip this many instructions if this holds.
expose rite skip_if(words: &mut Vec[int], condition: int, count: int) {
    words.push(JUMP_IF + (count + 1) * 32 + condition);
}

expose rite skip_if_zero(words: &mut Vec[int], register: int, count: int) {
    words.push(JUMP_IF_ZERO + (count + 1) * 32 + register);
}

/// Point the jump or call at one place to another.
expose rite aim(words: &mut Vec[int], at: int, to: int) {
    vessel mut distance = to - at;
    if distance < 0 {
        distance = distance + 67108864;
    }
    words[at] = words[at] + distance;
}

/// Set a register to a number, half a word at a time. The halves that are all zeros,
/// or all ones in a negative number, need no instruction after the first.
expose rite constant(words: &mut Vec[int], target: int, number: int) {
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
