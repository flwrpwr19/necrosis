// Maps and sets.
//
// A map has the number of its keys, the number of its entries, the address of the first
// one, the tags of keys and values, the region of its owner, or zero, and whether its keys
// have crowded. A set is a map whose values are zero. What goes into a map gives its
// reference away.
//
// The hash of a key gives the entry where the search starts, and the search goes on from
// there one by one. At most half of the entries have a key, so that it always ends.
//
// Numbers have a fast hash. A map whose keys crowd with it changes once to a stronger one,
// which it then keeps. Texts always have the same hash.

graft blocks;
graft buffers;
graft counts;
graft lesions;
graft memory;
graft texts;
graft values;

/// The kind of a map.
expose fossil MAP_KIND: int = 6;

// The places in a map.
fossil LENGTH: int = 0;
fossil CAPACITY: int = 8;
fossil ENTRIES: int = 16;
fossil KEY_TAG: int = 24;
fossil VALUE_TAG: int = 32;
fossil REGION: int = 40;
// Zero, or one once the keys have crowded, which changes the hash of numbers.
fossil IS_CROWDED: int = 48;
/// The bytes of a map.
expose fossil SIZE: int = 56;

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

// Keys crowd if a new one is this many entries from where its search starts, or if after a
// growth the keys are this many bytes for each from theirs, and `FAR` entries besides.
fossil FAR: int = 64;
fossil TOGETHER: int = 12;

expose extern "C" rite necrosis_rt_map_new(key_tag: int, value_tag: int) -> int {
    vessel map = blocks::necrosis_rt_object_new(SIZE, MAP_KIND);
    start(map, key_tag, value_tag, 0);
    return map;
}

/// Make these bytes a map without keys. The region is zero for a map without an owner.
expose rite start(map: int, key_tag: int, value_tag: int, region: int) {
    memory::store(map, LENGTH, 0);
    memory::store(map, CAPACITY, 0);
    memory::store(map, ENTRIES, 0);
    memory::store(map, KEY_TAG, key_tag);
    memory::store(map, VALUE_TAG, value_tag);
    memory::store(map, REGION, region);
    memory::store(map, IS_CROWDED, 0);
}

/// Make these bytes a map with the same keys and values as another. The region is zero for a
/// map without an owner. As the hash stays the same, so does the place of each entry.
expose rite copy(to: int, from: int, region: int) {
    vessel key_tag = memory::load(from, KEY_TAG);
    vessel value_tag = memory::load(from, VALUE_TAG);
    vessel capacity = memory::load(from, CAPACITY);
    start(to, key_tag, value_tag, region);
    memory::store(to, IS_CROWDED, memory::load(from, IS_CROWDED));
    if capacity == 0 {
        return;
    }
    vessel mut entry = buffers::take(region, capacity * ENTRY);
    memory::store(to, LENGTH, memory::load(from, LENGTH));
    memory::store(to, CAPACITY, capacity);
    memory::store(to, ENTRIES, entry);
    memory::memcpy(entry, memory::load(from, ENTRIES), capacity * ENTRY);
    if counts::is_counted(key_tag) || counts::is_counted(value_tag) {
        vessel end = entry + capacity * ENTRY;
        while entry < end {
            if memory::load_four(entry, MARK) != 0 {
                counts::necrosis_rt_retain_tagged(key_tag, memory::load(entry, KEY));
                counts::necrosis_rt_retain_tagged(value_tag, memory::load(entry, VALUE));
            }
            entry = entry + ENTRY;
        }
    }
}

/* ------------------------------------------------------------------ search */

// The bytes from the first entry to the one where the search for a number starts.
//
// One product is fast, and spreads most keys well, but lets some crowd that are evenly far
// apart. The upper half of a square depends on all bits, and not in proportion to the key.
//
// A call costs much of the time of a search, so those that need speed most have the hash
// written out: `necrosis_rt_map_insert`, `necrosis_rt_set_insert`, `necrosis_rt_map_find`,
// `rebuild` and, for the first product, `put_new`. Each of them must change with this one.
rite start_of_number(capacity: int, key: int, is_crowded: int) -> int {
    vessel mut hash = key * SPREAD;
    if is_crowded != 0 {
        hash = (hash + memory::high(hash, hash)) * SPREAD;
    }
    return memory::high(hash, capacity) * ENTRY;
}

// The entry with this number, or the one where it can go.
rite find_number(entries: int, capacity: int, key: int, is_crowded: int) -> int {
    vessel mut entry = entries + start_of_number(capacity, key, is_crowded);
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
    vessel is_crowded = memory::load(map, IS_CROWDED);
    return find_number(memory::load(map, ENTRIES), memory::load(map, CAPACITY), key, is_crowded);
}

/* ------------------------------------------------------------------ insert */

rite fill(entry: int, key: int, value: int, mark: int) {
    memory::store(entry, KEY, key);
    memory::store(entry, VALUE, value);
    memory::store_four(entry, MARK, mark);
}

// Move all keys to this many new entries. The result is the sum of the bytes between each
// number and where its search starts, and 0 for texts. No key is compared, as all differ.
rite rebuild(map: int, next: int) -> int {
    vessel capacity = memory::load(map, CAPACITY);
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
    vessel is_crowded = memory::load(map, IS_CROWDED);
    vessel mut away = 0;
    entry = previous;
    while entry < previous + capacity * ENTRY {
        vessel mark = memory::load_four(entry, MARK);
        if mark != 0 {
            vessel key = memory::load(entry, KEY);
            vessel mut hash = mark * FROM_MARK;
            if !has_texts {
                hash = key * SPREAD;
                if is_crowded != 0 {
                    hash = (hash + memory::high(hash, hash)) * SPREAD;
                }
            }
            vessel start = entries + memory::high(hash, next) * ENTRY;
            vessel mut free = start;
            while memory::load_four(free, MARK) != 0 {
                free = free + ENTRY;
                if free == entries + next * ENTRY {
                    free = entries;
                }
            }
            if !has_texts {
                vessel mut past = free - start;
                if past < 0 {
                    past = past + next * ENTRY;
                }
                away = away + past;
            }
            fill(free, key, memory::load(entry, VALUE), mark);
        }
        entry = entry + ENTRY;
    }
    buffers::give(region, previous, capacity * ENTRY);
    return away;
}

rite grow(map: int) {
    vessel capacity = memory::load(map, CAPACITY);
    if capacity > MOST {
        lesions::necrosis_rt_memory_lesion(lesions::MAP_TOO_LARGE);
    }
    vessel mut next = FIRST_CAPACITY;
    if capacity != 0 {
        next = capacity * 2;
    }
    vessel away = rebuild(map, next);
    if away > memory::load(map, LENGTH) * TOGETHER + FAR * ENTRY {
        if memory::load(map, IS_CROWDED) == 0 {
            memory::store(map, IS_CROWDED, 1);
            rebuild(map, next);
        }
    }
}

// Give the key of this entry another value. The map keeps the key that it has.
// `put` has this written out, and must change with it.
rite replace(map: int, entry: int, key: int, value: int) {
    vessel replaced = memory::load(entry, VALUE);
    memory::store(entry, VALUE, value);
    counts::necrosis_rt_release_tagged(memory::load(map, KEY_TAG), key);
    counts::necrosis_rt_release_tagged(memory::load(map, VALUE_TAG), replaced);
}

// Add a key that the map does not have, at the entry where its search ended.
// `put` has this written out, and must change with it.
rite put_new(map: int, key: int, value: int, mark: int, place: int) {
    vessel length = memory::load(map, LENGTH);
    vessel mut entry = place;
    if length * 2 == memory::load(map, CAPACITY) {
        grow(map);
        entry = find(map, key, mark);
    }
    fill(entry, key, value, mark);
    memory::store(map, LENGTH, length + 1);
    // Keys that crowd may arrive long after the last growth. A map that has not changed its
    // hash starts a search at the first product.
    if memory::load(map, KEY_TAG) != values::TEXT {
        if memory::load(map, IS_CROWDED) == 0 {
            vessel capacity = memory::load(map, CAPACITY);
            vessel mut past = entry - memory::load(map, ENTRIES) - memory::high(key * SPREAD, capacity) * ENTRY;
            if past < 0 {
                past = past + capacity * ENTRY;
            }
            if past > FAR * ENTRY {
                memory::store(map, IS_CROWDED, 1);
                rebuild(map, capacity);
            }
        }
    }
}

// Give a key this value, in any map. The result is 1 if the key is new, and otherwise 0.
//
// `replace` and `put_new` are written out here, because a call costs text keys their saved
// registers (`words` took 1.78 times as long as in C with the calls, about 1.7 without).
// `put_new` must change with this one. Its check for crowded keys is not needed here: only
// texts and a map without entries come here.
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
    vessel capacity = memory::load(map, CAPACITY);
    if capacity != 0 && memory::load(map, KEY_TAG) != values::TEXT {
        vessel entries = memory::load(map, ENTRIES);
        vessel mut hash = key * SPREAD;
        if memory::load(map, IS_CROWDED) != 0 {
            hash = (hash + memory::high(hash, hash)) * SPREAD;
        }
        vessel mut entry = entries + memory::high(hash, capacity) * ENTRY;
        while memory::load_four(entry, MARK) != 0 {
            if memory::load(entry, KEY) == key {
                replace(map, entry, key, value);
                return;
            }
            entry = entry + ENTRY;
            if entry == entries + capacity * ENTRY {
                entry = entries;
            }
        }
        put_new(map, key, value, NUMBER_MARK, entry);
        return;
    }
    put(map, key, value);
}

expose extern "C" rite necrosis_rt_set_insert(map: int, key: int) -> int {
    vessel capacity = memory::load(map, CAPACITY);
    if capacity != 0 && memory::load(map, KEY_TAG) != values::TEXT {
        vessel entries = memory::load(map, ENTRIES);
        vessel mut hash = key * SPREAD;
        if memory::load(map, IS_CROWDED) != 0 {
            hash = (hash + memory::high(hash, hash)) * SPREAD;
        }
        vessel mut entry = entries + memory::high(hash, capacity) * ENTRY;
        while memory::load_four(entry, MARK) != 0 {
            if memory::load(entry, KEY) == key {
                replace(map, entry, key, 0);
                return 0;
            }
            entry = entry + ENTRY;
            if entry == entries + capacity * ENTRY {
                entry = entries;
            }
        }
        put_new(map, key, 0, NUMBER_MARK, entry);
        return 1;
    }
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
    vessel capacity = memory::load(map, CAPACITY);
    if capacity != 0 && memory::load(map, KEY_TAG) != values::TEXT {
        vessel entries = memory::load(map, ENTRIES);
        vessel mut hash = key * SPREAD;
        if memory::load(map, IS_CROWDED) != 0 {
            hash = (hash + memory::high(hash, hash)) * SPREAD;
        }
        vessel mut entry = entries + memory::high(hash, capacity) * ENTRY;
        while memory::load_four(entry, MARK) != 0 {
            if memory::load(entry, KEY) == key {
                memory::store(bits, 0, memory::load(entry, VALUE));
                return 1;
            }
            entry = entry + ENTRY;
            if entry == entries + capacity * ENTRY {
                entry = entries;
            }
        }
        return 0;
    }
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
