// Maps and sets.
//
// A map has the number of its keys, the number of its entries, the address of the first
// one, the tags of keys and values, and the region of its owner, or zero. A set is a map
// whose values are zero. What goes into a map gives its reference away.
//
// The hash of a key gives the entry where the search starts, and the search goes on from
// there one by one. At most half of the entries have a key, so that it always ends.

graft blocks;
graft buffers;
graft counts;
graft memory;
graft texts;
graft values;

fossil MAP_KIND: int = 6;

// The places in a map.
fossil LENGTH: int = 0;
fossil CAPACITY: int = 8;
fossil ENTRIES: int = 16;
fossil KEY_TAG: int = 24;
fossil VALUE_TAG: int = 32;
fossil REGION: int = 40;
fossil SIZE: int = 48;

// The places in an entry. The last one has four bytes for a mark, which is zero without a
// key. The mark of a number is 1, and that of a text is odd and has 30 bits of its hash, so
// that a search reads few other texts and a map can grow without reading any.
fossil KEY: int = 0;
fossil VALUE: int = 8;
fossil MARK: int = 16;
fossil NUMBER_MARK: int = 1;
fossil ENTRY: int = 24;

fossil FIRST_CAPACITY: int = 8;
// Twice as many entries are more bytes than a number without a sign can count.
fossil MOST: int = 384307168202282325;

// The products with these move the 30 bits of a hash to a mark, and back to the top.
fossil TO_MARK: int = 1073741824;
fossil FROM_MARK: int = 8589934592;

// The fraction of the golden ratio in 64 bits, which spreads keys that are close.
fossil SPREAD: int = -7046029254386353131;

expose extern "C" rite necrosis_rt_map_new(key_tag: int, value_tag: int) -> int {
    vessel map = blocks::necrosis_rt_object_new(SIZE, MAP_KIND);
    memory::store(map, LENGTH, 0);
    memory::store(map, CAPACITY, 0);
    memory::store(map, ENTRIES, 0);
    memory::store(map, KEY_TAG, key_tag);
    memory::store(map, VALUE_TAG, value_tag);
    memory::store(map, REGION, 0);
    return map;
}

/* ------------------------------------------------------------------ search */

// The entry with this number, or the one where it can go.
//
// One product alone lets some keys crowd that are evenly far apart. The upper half of a
// square depends on all bits, and not in proportion to the key. This is no rite of its
// own, because a search without calls keeps nothing on the stack.
rite find_number(entries: int, capacity: int, key: int) -> int {
    vessel spread = key * SPREAD;
    vessel hash = (spread + memory::high(spread, spread)) * SPREAD;
    vessel mut entry = entries + memory::high(hash, capacity) * ENTRY;
    while memory::load_four(entry, MARK) != 0 {
        if memory::load(entry, KEY) == key {
            return entry;
        }
        entry = entry + ENTRY;
        if entry == entries + capacity * ENTRY {
            entry = entries;
        }
    }
    return entry;
}

// The mark of a text is above zero, so that its four bytes have no sign.
//
// The last eight bytes of a text overlap those before them, or its length.
rite mark_of_text(text: int) -> int {
    vessel mut hash = memory::load(text, 0);
    vessel last = text + hash;
    vessel mut at = text + 8;
    while at < last {
        vessel mixed = hash + memory::load(at, 0);
        hash = mixed * SPREAD + memory::high(mixed, SPREAD);
        at = at + 8;
    }
    vessel mixed = hash + memory::load(last, 0);
    return memory::high(mixed * SPREAD + memory::high(mixed, SPREAD), TO_MARK) * 2 + 1;
}

rite find_text(entries: int, capacity: int, key: int, mark: int) -> int {
    vessel mut entry = entries + memory::high(mark * FROM_MARK, capacity) * ENTRY;
    vessel mut found = memory::load_four(entry, MARK);
    while found != 0 {
        if found == mark {
            vessel text = memory::load(entry, KEY);
            if text == key || texts::necrosis_rt_str_equal(text, key) != 0 {
                return entry;
            }
        }
        entry = entry + ENTRY;
        if entry == entries + capacity * ENTRY {
            entry = entries;
        }
        found = memory::load_four(entry, MARK);
    }
    return entry;
}

// The mark of a key in this map.
rite mark_of(map: int, key: int) -> int {
    if memory::load(map, KEY_TAG) == values::TEXT {
        return mark_of_text(key);
    }
    return NUMBER_MARK;
}

// The entry with a key, or the one where it can go. The map has entries.
rite find(map: int, key: int, mark: int) -> int {
    if memory::load(map, KEY_TAG) == values::TEXT {
        return find_text(memory::load(map, ENTRIES), memory::load(map, CAPACITY), key, mark);
    }
    return find_number(memory::load(map, ENTRIES), memory::load(map, CAPACITY), key);
}

/* ------------------------------------------------------------------ insert */

rite fill(entry: int, key: int, value: int, mark: int) {
    memory::store(entry, KEY, key);
    memory::store(entry, VALUE, value);
    memory::store_four(entry, MARK, mark);
}

// The entry for a text that the map does not have, without reading any text.
rite free_for_text(entries: int, capacity: int, mark: int) -> int {
    vessel mut entry = entries + memory::high(mark * FROM_MARK, capacity) * ENTRY;
    while memory::load_four(entry, MARK) != 0 {
        entry = entry + ENTRY;
        if entry == entries + capacity * ENTRY {
            entry = entries;
        }
    }
    return entry;
}

rite grow(map: int) {
    vessel capacity = memory::load(map, CAPACITY);
    if capacity > MOST {
        blocks::necrosis_rt_memory_lesion(blocks::MAP_TOO_LARGE);
    }
    vessel mut next = FIRST_CAPACITY;
    if capacity != 0 {
        next = capacity * 2;
    }
    vessel region = memory::load(map, REGION);
    vessel previous = memory::load(map, ENTRIES);
    vessel entries = buffers::take(region, next * ENTRY);
    vessel mut entry = entries;
    while entry < entries + next * ENTRY {
        memory::store_four(entry, MARK, 0);
        entry = entry + ENTRY;
    }
    memory::store(map, ENTRIES, entries);
    memory::store(map, CAPACITY, next);
    vessel has_texts = memory::load(map, KEY_TAG) == values::TEXT;
    entry = previous;
    while entry < previous + capacity * ENTRY {
        vessel mark = memory::load_four(entry, MARK);
        if mark != 0 {
            vessel key = memory::load(entry, KEY);
            vessel mut free = 0;
            if has_texts {
                free = free_for_text(entries, next, mark);
            } else {
                free = find_number(entries, next, key);
            }
            fill(free, key, memory::load(entry, VALUE), mark);
        }
        entry = entry + ENTRY;
    }
    buffers::give(region, previous, capacity * ENTRY);
}

// Give a key this value. The result is 1 if the key is new, and otherwise 0: the map
// keeps the key that it has.
rite put(map: int, key: int, value: int) -> int {
    if memory::load(map, CAPACITY) == 0 {
        grow(map);
    }
    vessel mark = mark_of(map, key);
    vessel mut entry = find(map, key, mark);
    if memory::load_four(entry, MARK) != 0 {
        vessel replaced = memory::load(entry, VALUE);
        memory::store(entry, VALUE, value);
        counts::necrosis_rt_release_tagged(memory::load(map, KEY_TAG), key);
        counts::necrosis_rt_release_tagged(memory::load(map, VALUE_TAG), replaced);
        return 0;
    }
    vessel length = memory::load(map, LENGTH);
    if length * 2 == memory::load(map, CAPACITY) {
        grow(map);
        entry = find(map, key, mark);
    }
    fill(entry, key, value, mark);
    memory::store(map, LENGTH, length + 1);
    return 1;
}

expose extern "C" rite necrosis_rt_map_insert(map: int, key: int, value: int) {
    put(map, key, value);
}

expose extern "C" rite necrosis_rt_set_insert(map: int, key: int) -> int {
    return put(map, key, 0);
}

/* -------------------------------------------------------------------- read */

// The entry of a key, or 0 if the map does not have it.
rite entry_of(map: int, key: int) -> int {
    if memory::load(map, CAPACITY) != 0 {
        vessel entry = find(map, key, mark_of(map, key));
        if memory::load_four(entry, MARK) != 0 {
            return entry;
        }
    }
    return 0;
}

/// An option with the value of a key, or none.
expose extern "C" rite necrosis_rt_map_get(map: int, key: int, value_tag: int) -> int {
    vessel entry = entry_of(map, key);
    if entry == 0 {
        return values::necrosis_rt_option_none();
    }
    return values::option_copy(value_tag, memory::load(entry, VALUE));
}

/// Whether the map has a key. Its value is then at the address `bits`, without an option.
expose extern "C" rite necrosis_rt_map_find(map: int, key: int, bits: int) -> int {
    vessel entry = entry_of(map, key);
    if entry == 0 {
        return 0;
    }
    memory::store(bits, 0, memory::load(entry, VALUE));
    return 1;
}

expose extern "C" rite necrosis_rt_map_len(map: int) -> int {
    return memory::load(map, LENGTH);
}

expose extern "C" rite necrosis_rt_set_contains(map: int, key: int) -> int {
    if entry_of(map, key) == 0 {
        return 0;
    }
    return 1;
}
