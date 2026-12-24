// The characters of texts, which are always valid UTF-8.

graft memory;

/// How many bytes a character has, from its first one.
expose rite width(first: int) -> int {
    if first < 128 {
        return 1;
    } else if first < 224 {
        return 2;
    } else if first < 240 {
        return 3;
    }
    return 4;
}

/// The character whose first byte is at this address.
expose rite read(at: int) -> int {
    vessel first = memory::load_byte(at, 0);
    if first < 128 {
        return first;
    }
    vessel second = memory::load_byte(at, 1) - 128;
    if first < 224 {
        return (first - 192) * 64 + second;
    }
    vessel third = memory::load_byte(at, 2) - 128;
    if first < 240 {
        return ((first - 224) * 64 + second) * 64 + third;
    }
    return (((first - 240) * 64 + second) * 64 + third) * 64 + memory::load_byte(at, 3) - 128;
}

/// How many bytes this character needs.
expose rite size(scalar: int) -> int {
    if scalar < 128 {
        return 1;
    } else if scalar < 2048 {
        return 2;
    } else if scalar < 65536 {
        return 3;
    }
    return 4;
}

/// Write a character, and give the address after it.
expose rite write(at: int, scalar: int) -> int {
    vessel count = size(scalar);
    if count == 1 {
        memory::store_byte(at, 0, scalar);
        return at + 1;
    }
    vessel mut rest = scalar;
    vessel mut place = count - 1;
    while place > 0 {
        memory::store_byte(at, place, 128 + rest % 64);
        rest = rest / 64;
        place = place - 1;
    }
    vessel mut mark = 192;
    if count == 3 {
        mark = 224;
    } else if count == 4 {
        mark = 240;
    }
    memory::store_byte(at, 0, mark + rest);
    return at + count;
}
