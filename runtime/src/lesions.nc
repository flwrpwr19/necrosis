// Lesions, which end the program, and the rites that find some.
//
// Only code that ends the program has texts here, as a new one takes memory.

graft memory;
graft output;
graft std::fmt;
graft std::io;

/// The numbers of the lesions of memory and values.
expose fossil FAILED: int = 0;
expose fossil TOO_LARGE: int = 1;
expose fossil RECORD_SIZE: int = 2;
expose fossil FIELD_INDEX: int = 3;
expose fossil FIELD_IS_SET: int = 4;
expose fossil FIELD_TAG: int = 5;
expose fossil OPTION_IS_NONE: int = 6;
expose fossil OPTION_TAG: int = 7;
expose fossil RESULT_TAG: int = 8;
expose fossil INDEX_OUT_OF_BOUNDS: int = 9;
expose fossil VECTOR_TOO_LARGE: int = 10;
expose fossil MAP_TOO_LARGE: int = 11;
expose fossil QUEUE_TOO_LARGE: int = 12;
expose fossil TEXT_TOO_LARGE: int = 13;
expose fossil OWNED_TEXT_TOO_LARGE: int = 14;

fossil LEAST: int = -9223372036854775808;

fossil BYTES: int = 8;
// "lesion: " as a number, and its bytes.
fossil START: int = 2322289982652507500;
fossil START_SIZE: int = 8;

// Zero if these bytes are the same. The rite for that in `texts` needs this tome itself.
extern "C" rite memcmp(left: int, right: int, count: int) -> int;

/// End the program with this message.
expose rite stop(message: str) {
    io::eprintln(message);
    output::necrosis_rt_exit(1);
}

rite message_of(number: int) -> str {
    if number == FAILED {
        return "lesion: native allocation failed";
    } else if number == TOO_LARGE {
        return "lesion: native allocation is too large";
    } else if number == RECORD_SIZE {
        return "lesion: invalid record size";
    } else if number == FIELD_INDEX {
        return "lesion: record field index is out of bounds";
    } else if number == FIELD_IS_SET {
        return "lesion: record field is already initialized";
    } else if number == FIELD_TAG {
        return "lesion: record field tissue does not match";
    } else if number == OPTION_IS_NONE {
        return "lesion: accessed an absent Option payload";
    } else if number == OPTION_TAG {
        return "lesion: invalid native Option payload";
    } else if number == RESULT_TAG {
        return "lesion: invalid native Result payload";
    } else if number == INDEX_OUT_OF_BOUNDS {
        return "lesion: index out of bounds";
    } else if number == VECTOR_TOO_LARGE {
        return "lesion: vector is too large";
    } else if number == MAP_TOO_LARGE {
        return "lesion: map is too large";
    } else if number == QUEUE_TOO_LARGE {
        return "lesion: queue is too large";
    } else if number == TEXT_TOO_LARGE {
        return "lesion: string is too large";
    }
    return "lesion: owned string is too large";
}

/// End the program with one of the lesions of memory and values.
expose extern "C" rite necrosis_rt_memory_lesion(number: int) {
    stop(message_of(number));
}

/// End the program with a message of its own, which is the address of a text.
expose extern "C" rite necrosis_rt_panic(message: int) {
    vessel start = memory::state() + memory::SCRATCH;
    memory::store(start, 0, START);
    output::complain(start, START_SIZE, message);
    output::necrosis_rt_exit(1);
}

/* --------------------------------------------------------------- arithmetic */

// Arithmetic wraps in the runtime, so these see from the result whether it fits.

rite overflow() {
    stop("lesion E299: arithmetic overflow");
}

rite check_divisor(number: int) {
    if number == 0 {
        stop("lesion: division by zero");
    }
}

extern "C" rite necrosis_rt_add(left: int, right: int) -> int {
    vessel sum = left + right;
    if (right >= 0) != (sum >= left) {
        overflow();
    }
    return sum;
}

extern "C" rite necrosis_rt_sub(left: int, right: int) -> int {
    vessel difference = left - right;
    if (right >= 0) != (difference <= left) {
        overflow();
    }
    return difference;
}

extern "C" rite necrosis_rt_mul(left: int, right: int) -> int {
    vessel product = left * right;
    // The least number divided by -1 is itself, so that the division would not see this pair.
    if left == -1 && right == LEAST {
        overflow();
    }
    if left != 0 && product / left != right {
        overflow();
    }
    return product;
}

extern "C" rite necrosis_rt_div(left: int, right: int) -> int {
    check_divisor(right);
    if left == LEAST && right == -1 {
        overflow();
    }
    return left / right;
}

extern "C" rite necrosis_rt_div_wrapping(left: int, right: int) -> int {
    check_divisor(right);
    return left / right;
}

extern "C" rite necrosis_rt_rem(left: int, right: int) -> int {
    check_divisor(right);
    return left % right;
}

/* ------------------------------------------------------------------ asserts */

extern "C" rite necrosis_rt_assert_eq(actual: int, expected: int) {
    if actual != expected {
        stop(fmt::format("lesion: assert_eq failed (got {}, expected {})", actual, expected));
    }
}

extern "C" rite necrosis_rt_assert_eq_str(actual: int, expected: int) {
    vessel length = memory::load(actual, 0);
    if length != memory::load(expected, 0) || memory::signed(memcmp(actual + BYTES, expected + BYTES, length)) != 0 {
        stop("lesion: assert_eq failed (strings differ)");
    }
}
