// The steps of a rite between MIR and the code of a processor.
//
// A step is a row of four numbers: what to do, and three operands. `native` writes them
// for every processor, and `arm64` or `x64` makes code of them. A jump has the row that
// it goes to as its first operand.

graft std::collections::Vec;

expose fossil STEP: int = 4;

/// The processors, which come with a system each.
expose fossil ARM64_MACOS: int = 0;
expose fossil X64_LINUX: int = 1;

/// What to make: a program whose arithmetic ends it when it overflows, one whose
/// arithmetic wraps, or the runtime of such programs, which also wraps.
expose fossil CHECKED: int = 0;
expose fossil RELEASE: int = 1;
expose fossil RUNTIME: int = 2;

// Registers. The first ones have arguments and what a step needs.
/// The register for what does not fit in those of arguments.
expose fossil EXTRA: int = 8;
/// The register with the result of a call. It is the first argument on ARM64.
expose fossil RESULT: int = 16;
/// The stack pointer, as a base.
expose fossil SP: int = 30;
/// Zero as an operand, or no target.
expose fossil ZERO: int = 31;
/// The first register for values, and the first of those that calls keep.
expose fossil FREE: int = 9;
expose fossil KEPT: int = 19;
/// The first two registers for numbers with a fraction, which have what a step needs, and
/// the first and last ones for values. Calls change all of them.
expose fossil FLOATS: int = 32;
expose fossil FREE_FLOAT: int = 34;
expose fossil LAST_FLOAT: int = 47;

expose fossil IS_EQ: int = 0;
expose fossil IS_NE: int = 1;
/// Less, for numbers without a sign.
expose fossil IS_BELOW: int = 3;
expose fossil NO_OVERFLOW: int = 7;
expose fossil IS_GE: int = 10;
expose fossil IS_LT: int = 11;
expose fossil IS_GT: int = 12;
expose fossil IS_LE: int = 13;
/// After `MULTIPLY_CHECKED`, that the product fits.
expose fossil PRODUCT_FITS: int = 14;

// A target and a register, a number, or a base and a distance in bytes. The registers to
// move, and those that `LOAD` and `STORE` name first, can be ones for a fraction.
expose fossil MOVE: int = 1;
expose fossil CONSTANT: int = 2;
expose fossil LOAD: int = 3;
expose fossil STORE: int = 4;
expose fossil LOAD_BYTE: int = 5;
expose fossil ADDRESS: int = 6;
/// The address of a text of the program.
expose fossil TEXT: int = 7;
/// An argument that the caller has put on the stack.
expose fossil LOAD_PASSED: int = 8;

// A target and two registers, or a register and an amount. These set the flags.
expose fossil ADD: int = 9;
expose fossil SUBTRACT: int = 10;
expose fossil ADD_AMOUNT: int = 11;
expose fossil SUBTRACT_AMOUNT: int = 12;
expose fossil NEGATE: int = 13;
expose fossil MULTIPLY_CHECKED: int = 14;

// The same without flags.
expose fossil MULTIPLY: int = 15;
expose fossil DIVIDE: int = 16;
expose fossil REMAINDER: int = 17;
/// Set a register to 1 if a condition holds, or else to 0.
expose fossil SET: int = 18;

// Jumps: always, with a condition, or by a register.
expose fossil JUMP: int = 19;
expose fossil JUMP_IF: int = 20;
expose fossil JUMP_IF_ZERO: int = 21;
expose fossil JUMP_UNLESS_ZERO: int = 22;
/// Jump unless the least number is divided by minus one.
expose fossil JUMP_IF_FITS: int = 23;

// Calls of a rite, or of what another object has, and a jump to the latter.
expose fossil CALL_RITE: int = 24;
expose fossil CALL_OTHER: int = 25;
expose fossil JUMP_OTHER: int = 26;

/// Start or leave a rite with this many bytes on the stack and registers to keep.
expose fossil START: int = 27;
expose fossil LEAVE: int = 28;
/// End a program that must not go on.
expose fossil STOP: int = 29;

/// Store the lowest byte of a register, like `STORE`.
expose fossil STORE_BYTE: int = 30;
/// Load four bytes with their sign, or store the lowest ones of a register.
expose fossil LOAD_FOUR: int = 31;
expose fossil STORE_FOUR: int = 32;
/// The address of the memory that the runtime has of its own.
expose fossil STATE: int = 33;

/// Jump to a rite, or return to the caller, in a rite without a frame.
expose fossil JUMP_RITE: int = 34;
expose fossil RETURN: int = 35;

/// The upper half of the product of two registers without signs. This sets no flags that
/// anything reads.
expose fossil HIGH: int = 36;

/// Move the bits of a register up by an amount, which multiplies by a power of two. This
/// sets no flags that anything reads.
expose fossil SHIFT: int = 37;

// A target and two registers with numbers with a fraction, or with their bits. The
// comparisons give 1 or 0, never in a register for a fraction. These set no flags that
// anything reads.
expose fossil FLOAT_ADD: int = 38;
expose fossil FLOAT_SUBTRACT: int = 39;
expose fossil FLOAT_MULTIPLY: int = 40;
expose fossil FLOAT_DIVIDE: int = 41;
expose fossil FLOAT_EQ: int = 42;
expose fossil FLOAT_NE: int = 43;
expose fossil FLOAT_LT: int = 44;
expose fossil FLOAT_LE: int = 45;
expose fossil FLOAT_GT: int = 46;
expose fossil FLOAT_GE: int = 47;

/// Load or store a register, which is not `ZERO` but can be one for a fraction, at a base
/// and eight times an index.
expose fossil LOAD_ITEM: int = 48;
expose fossil STORE_ITEM: int = 49;

// Two numbers with a fraction in one register. Loading and storing them takes a base and a
// distance that is a multiple of sixteen. `BOTH` puts one number in both halves, and the
// others work on each half. No other step reads or makes such a register.
expose fossil LOAD_PAIR: int = 50;
expose fossil STORE_PAIR: int = 51;
expose fossil BOTH: int = 52;
expose fossil PAIR_ADD: int = 53;
expose fossil PAIR_SUBTRACT: int = 54;
expose fossil PAIR_MULTIPLY: int = 55;
expose fossil PAIR_DIVIDE: int = 56;

/// Like `HIGH`, but of two registers with signs.
expose fossil HIGH_SIGNED: int = 57;

/// Move the bits of a register down by an amount from 0 to 63, and keep the sign. This sets
/// no flags that anything reads.
expose fossil SHIFT_DOWN: int = 58;

// A target and two registers. The shifts use the lowest six bits of the second one, and the
// one down keeps the sign. These set no flags that anything reads.
expose fossil BIT_AND: int = 59;
expose fossil BIT_OR: int = 60;
expose fossil BIT_XOR: int = 61;
expose fossil SHIFT_BY: int = 62;
expose fossil SHIFT_DOWN_BY: int = 63;

/// The address of a variable that another object or a library has.
expose fossil VARIABLE: int = 64;

// A target and a register. The number with a fraction is in a register for one, or its bits
// are in another register. These set no flags that anything reads. The first gives the
// nearest number. The second cuts the fraction off, and gives the nearest integer there is,
// or zero for what is no number.
expose fossil TO_FLOAT: int = 65;
expose fossil TO_INT: int = 66;

/// A place in the code that needs an address: where, how, and of what. An address on
/// ARM64 takes a page and a place there.
expose fossil FIX: int = 3;
expose fossil TO_RITE: int = 1;
expose fossil TO_OTHER: int = 2;
expose fossil TO_TEXT: int = 3;
expose fossil TO_TEXT_PLACE: int = 4;
expose fossil TO_STATE: int = 5;
expose fossil TO_STATE_PLACE: int = 6;
/// Of an entry in the table that has the addresses of what is in libraries.
expose fossil TO_ENTRY: int = 7;
expose fossil TO_ENTRY_PLACE: int = 8;

/// A symbol of an object: what it is, and its place there. Those of the object come
/// first, then what it gives to others, and then what it needs from them.
expose fossil SYMBOL: int = 2;
expose fossil CODE: int = 0;
expose fossil CONSTANT_TEXT: int = 1;
/// Code that other objects can call.
expose fossil EXPOSED: int = 2;
expose fossil MISSING: int = 3;
/// Memory that starts as zeros. It has a size instead of a place, and the linker finds
/// a place for one that all objects share.
expose fossil ZEROED: int = 4;

/// How much memory the runtime has of its own.
expose fossil STATE_SIZE: int = 320;
/// Where the address of C's output stream is there, which is `STREAM` in the runtime. It is 0
/// until the streams are shared.
expose fossil STREAM: int = 280;

/// How many bytes a text has before its value.
expose fossil TEXT_HEADER: int = 16;

/// How many arguments are in registers.
expose rite arguments(processor: int) -> int {
    if processor == X64_LINUX {
        return 6;
    }
    return 8;
}

/// The last register for values that calls change.
expose rite last_changed(processor: int) -> int {
    if processor == X64_LINUX {
        return 10;
    }
    return 15;
}

/// The last register for values.
expose rite last_register(processor: int) -> int {
    if processor == X64_LINUX {
        return 24;
    }
    return 28;
}

expose rite is_float_register(register: int) -> bool {
    return register >= FLOATS;
}

expose rite step(steps: &mut Vec[int], what: int, first: int, second: int, third: int) {
    steps.push(what);
    steps.push(first);
    steps.push(second);
    steps.push(third);
}

expose rite move(steps: &mut Vec[int], target: int, from: int) {
    if target != from {
        step(&mut *steps, MOVE, target, from, 0);
    }
}

/// The row of the next step.
expose rite here(steps: &Vec[int]) -> int {
    return steps.len() / STEP;
}

/// Add a jump whose place `aim` sets later. The result is its row.
expose rite jump(steps: &mut Vec[int], what: int, second: int, third: int) -> int {
    step(&mut *steps, what, -1, second, third);
    return here(&*steps) - 1;
}

expose rite aim(steps: &mut Vec[int], row: int, to: int) {
    steps[row * STEP + 1] = to;
}

/// The condition that holds when this does not.
expose rite opposite(condition: int) -> int {
    // The lowest bit inverts a condition.
    return condition + 1 - condition % 2 * 2;
}

expose rite fix(fixes: &mut Vec[int], at: int, kind: int, target: int) {
    fixes.push(at);
    fixes.push(kind);
    fixes.push(target);
}

expose rite symbol(symbols: &mut Vec[int], kind: int, at: int) {
    symbols.push(kind);
    symbols.push(at);
}
