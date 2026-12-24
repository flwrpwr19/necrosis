// The operations on memory of the runtime, for `native-memory-rites.c` to check.

extern "C" rite load_four(address: int, distance: int) -> int;
extern "C" rite store_four(address: int, distance: int, value: int);
extern "C" rite state() -> int;
extern "C" rite high(left: int, right: int) -> int;

extern "C" rite test_load_at(address: int, distance: int) -> int {
    return load_four(address, distance);
}

extern "C" rite test_load(address: int, which: int) -> int {
    if which == 0 {
        return load_four(address, 0);
    } else if which == 4 {
        return load_four(address, 4);
    } else if which == 6 {
        return load_four(address, 6);
    } else if which == 4092 {
        return load_four(address, 4092);
    }
    return load_four(address, -16);
}

extern "C" rite test_store_at(address: int, distance: int, value: int) {
    store_four(address, distance, value);
}

extern "C" rite test_store(address: int, which: int, value: int) {
    if which == 0 {
        store_four(address, 0, value);
    } else if which == 4 {
        store_four(address, 4, value);
    } else if which == 6 {
        store_four(address, 6, value);
    } else if which == 4092 {
        store_four(address, 4092, value);
    } else {
        store_four(address, -16, value);
    }
}

extern "C" rite test_store_zero(address: int) {
    store_four(address, 4, 0);
}

extern "C" rite test_state() -> int {
    return state();
}

/// The address goes to a register that calls keep, and to one that they change.
extern "C" rite test_state_twice(distance: int) -> int {
    vessel first = state();
    vessel same = test_state();
    vessel second = state();
    if first != second || same != first {
        return 0;
    }
    return first + distance;
}

extern "C" rite test_high(left: int, right: int) -> int {
    return high(left, right);
}

extern "C" rite test_high_same(value: int) -> int {
    return high(value, value);
}

/// The multiply changes registers of its own on x64, and none of these.
extern "C" rite test_high_busy(left: int, right: int) -> int {
    vessel other = left * 3 + right;
    vessel first = high(left, right);
    vessel second = high(other, left);
    return first + second * 11 + left * 5 + right * 7 + other;
}

/// Multiply by powers of two, which are moves of bits, and by numbers close to them.
extern "C" rite test_times(value: int, which: int) -> int {
    if which == 0 {
        return value * 2;
    } else if which == 1 {
        return value * 8;
    } else if which == 2 {
        return value * 4294967296;
    } else if which == 3 {
        return value * 4611686018427387904;
    } else if which == 4 {
        return value * 1;
    } else if which == 5 {
        return value * 0;
    } else if which == 6 {
        return value * 6;
    }
    return value * -8;
}

/// The value and the first product are still needed after the second one.
extern "C" rite test_times_busy(value: int) -> int {
    vessel first = value * 16;
    vessel second = first * 4;
    return value + first * 3 + second * 5;
}
