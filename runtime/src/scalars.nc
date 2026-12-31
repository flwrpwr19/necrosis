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

// The first byte that is no character of its own, and the last one that goes on with one.
fossil WIDE: int = 128;
fossil LAST_TAIL: int = 191;

/// Where the first character starts that is not valid UTF-8, counted from the first byte, or
/// -1 if there is none. UTF-8 has one way to write each character.
expose rite first_broken(address: int, count: int) -> int {
    vessel end = address + count;
    vessel mut at = address;
    // Where the bytes start that are known to be characters of their own.
    vessel mut start = address;
    while at < end {
        vessel first = memory::load_byte(at, 0);
        if first < WIDE {
            at = at + 1;
            // Many of these after each other are often followed by more.
            if at - start >= 8 {
                while end - at >= 8 && memory::load_byte(at, 0) < WIDE && memory::load_byte(at, 1) < WIDE && memory::load_byte(at, 2) < WIDE && memory::load_byte(at, 3) < WIDE && memory::load_byte(at, 4) < WIDE && memory::load_byte(at, 5) < WIDE && memory::load_byte(at, 6) < WIDE && memory::load_byte(at, 7) < WIDE {
                    at = at + 8;
                }
                start = at;
            }
        } else if first < 224 {
            // 192 and 193 would start characters that need one byte.
            if first < 194 || end - at < 2 {
                return at - address;
            }
            vessel second = memory::load_byte(at, 1);
            if second < WIDE || second > LAST_TAIL {
                return at - address;
            }
            at = at + 2;
            start = at;
        } else if first < 240 {
            if end - at < 3 {
                return at - address;
            }
            vessel second = memory::load_byte(at, 1);
            vessel third = memory::load_byte(at, 2);
            if second < WIDE || second > LAST_TAIL || third < WIDE || third > LAST_TAIL {
                return at - address;
            }
            // Characters that need two bytes, and those that UTF-16 has for pairs.
            if first == 224 && second < 160 || first == 237 && second >= 160 {
                return at - address;
            }
            at = at + 3;
            start = at;
        } else {
            // What starts with 245 or more is past the last character.
            if first > 244 || end - at < 4 {
                return at - address;
            }
            vessel second = memory::load_byte(at, 1);
            vessel third = memory::load_byte(at, 2);
            vessel fourth = memory::load_byte(at, 3);
            if second < WIDE || second > LAST_TAIL || third < WIDE || third > LAST_TAIL || fourth < WIDE || fourth > LAST_TAIL {
                return at - address;
            }
            // Characters that need three bytes, and those past the last one.
            if first == 240 && second < 144 || first == 244 && second >= 144 {
                return at - address;
            }
            at = at + 4;
            start = at;
        }
    }
    return -1;
}
