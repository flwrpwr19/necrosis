// The operations on memory of the runtime, for `native-memory-rites.c` to check.

extern "C" rite load_four(address: int, distance: int) -> int;
extern "C" rite store_four(address: int, distance: int, value: int);
extern "C" rite state() -> int;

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
