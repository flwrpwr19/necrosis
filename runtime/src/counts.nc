// The references to values, and the release of a value without any.
//
// A value whose count is below zero lives as long as the program, and nothing writes to
// it: it can be in memory that is only for reading. A count that gets so high that it is
// below zero makes its value stay.

graft blocks;
graft memory;

// What a value is, as its header says. A text has no references.
fossil RECORD: int = 2;
fossil OPTION: int = 3;
fossil RESULT: int = 4;
fossil VECTOR: int = 5;
fossil MAP: int = 6;
fossil QUEUE: int = 7;

// The bytes of a field, which are a tag and what the field has.
fossil FIELD: int = 16;

// The bytes of an entry of a map, and its places. The key is at the start.
fossil ENTRY: int = 24;
fossil ENTRY_VALUE: int = 8;
fossil ENTRY_USED: int = 16;

// The place of the count from the value.
fossil COUNT: int = -16;

/// Add a reference. The value can be zero, which is none.
expose extern "C" rite necrosis_rt_retain(value: int) {
    if value != 0 {
        vessel count = memory::load_four(value, COUNT);
        if count >= 0 {
            memory::store_four(value, COUNT, count + 1);
        }
    }
}

/// Whether what has this tag is a value with a count. The most frequent tags are below
/// three, so that the places with most of the values look for those first.
expose rite is_counted(tag: int) -> bool {
    return tag == -1 || tag >= 3 && tag <= 6;
}

// Remove a reference. A value without any goes before the others that wait, and this gives
// the first header of them all.
rite drop(value: int, waiting: int) -> int {
    if value == 0 {
        return waiting;
    }
    vessel count = memory::load_four(value, COUNT);
    if count < 0 {
        return waiting;
    }
    memory::store_four(value, COUNT, count - 1);
    if count != 1 {
        return waiting;
    }
    vessel header = value - blocks::HEADER;
    memory::store(header, blocks::NEXT, waiting);
    return header;
}

rite drop_field(field: int, waiting: int) -> int {
    if is_counted(memory::load(field, 0)) {
        return drop(memory::load(field, 8), waiting);
    }
    return waiting;
}

rite drop_record(record: int, first_waiting: int) -> int {
    vessel mut waiting = first_waiting;
    vessel mut field = record + 8;
    vessel end = field + memory::load(record, 0) * FIELD;
    while field < end {
        // As in `is_counted`, without a call for each field.
        vessel tag = memory::load(field, 0);
        if tag > 2 || tag == -1 {
            if tag <= 6 {
                waiting = drop(memory::load(field, 8), waiting);
            }
        }
        field = field + FIELD;
    }
    return waiting;
}

rite drop_vector(vector: int, first_waiting: int) -> int {
    vessel mut waiting = first_waiting;
    if is_counted(memory::load(vector, 24)) {
        vessel mut at = memory::load(vector, 16);
        vessel end = at + memory::load(vector, 0) * 8;
        while at < end {
            waiting = drop(memory::load(at, 0), waiting);
            at = at + 8;
        }
    }
    return waiting;
}

rite drop_map(map: int, first_waiting: int) -> int {
    vessel mut waiting = first_waiting;
    vessel has_keys = is_counted(memory::load(map, 24));
    vessel has_values = is_counted(memory::load(map, 32));
    if has_keys || has_values {
        vessel mut entry = memory::load(map, 16);
        vessel end = entry + memory::load(map, 8) * ENTRY;
        while entry < end {
            if memory::load_four(entry, ENTRY_USED) != 0 {
                if has_keys {
                    waiting = drop(memory::load(entry, 0), waiting);
                }
                if has_values {
                    waiting = drop(memory::load(entry, ENTRY_VALUE), waiting);
                }
            }
            entry = entry + ENTRY;
        }
    }
    return waiting;
}

// The values of a queue start at its head, and go on at the start of its memory.
rite drop_queue(queue: int, first_waiting: int) -> int {
    vessel mut waiting = first_waiting;
    if is_counted(memory::load(queue, 32)) {
        vessel capacity = memory::load(queue, 16);
        vessel values = memory::load(queue, 24);
        vessel mut place = memory::load(queue, 0);
        for _ in 0..memory::load(queue, 8) {
            waiting = drop(memory::load(values, place * 8), waiting);
            place = place + 1;
            if place == capacity {
                place = 0;
            }
        }
    }
    return waiting;
}

// Remove the references that a value has.
rite drop_inside(value: int, kind: int, waiting: int) -> int {
    if kind == OPTION || kind == RESULT {
        return drop_field(value, waiting);
    } else if kind == RECORD {
        return drop_record(value, waiting);
    } else if kind == VECTOR {
        return drop_vector(value, waiting);
    } else if kind == MAP {
        return drop_map(value, waiting);
    } else if kind == QUEUE {
        return drop_queue(value, waiting);
    }
    return waiting;
}

// The memory that a collection has besides its value.
rite give_buffer(value: int, kind: int) {
    if kind == VECTOR {
        blocks::necrosis_rt_block_give(memory::load(value, 16), memory::load(value, 8) * 8);
    } else if kind == MAP {
        blocks::necrosis_rt_block_give(memory::load(value, 16), memory::load(value, 8) * ENTRY);
    } else if kind == QUEUE {
        blocks::necrosis_rt_block_give(memory::load(value, 24), memory::load(value, 16) * 8);
    }
}

// The values wait in a list, so that a long chain of them needs no more of the stack.
rite release_all(first_waiting: int) {
    vessel mut waiting = first_waiting;
    while waiting != 0 {
        vessel header = waiting;
        vessel value = header + blocks::HEADER;
        vessel kind = memory::load_byte(header, blocks::KIND);
        waiting = memory::load(header, blocks::NEXT);
        if kind == OPTION || kind == RESULT {
            // As in `is_counted`, since these are most of the values.
            vessel tag = memory::load(value, 0);
            if tag > 2 || tag == -1 {
                if tag <= 6 {
                    waiting = drop(memory::load(value, 8), waiting);
                }
            }
        } else if kind >= RECORD {
            waiting = drop_inside(value, kind, waiting);
            if kind >= VECTOR {
                give_buffer(value, kind);
            }
        }
        vessel state = memory::state();
        memory::store(state, blocks::LIVE, memory::load(state, blocks::LIVE) - 1);
        blocks::give(header, memory::load_byte(header, blocks::CLASS));
    }
}

/// Remove a reference. The value can be zero, which is none.
expose extern "C" rite necrosis_rt_release(value: int) {
    if value == 0 {
        return;
    }
    vessel count = memory::load_four(value, COUNT);
    if count > 1 {
        memory::store_four(value, COUNT, count - 1);
        return;
    }
    if count == 1 {
        release_last(value);
    }
}

/// Add a reference to what has this tag, if it is a value with a count.
expose extern "C" rite necrosis_rt_retain_tagged(tag: int, bits: int) {
    // As in `is_counted`, so that nothing goes on the stack.
    if tag > 2 || tag == -1 {
        if tag <= 6 {
            necrosis_rt_retain(bits);
        }
    }
}

/// Remove a reference of what has this tag, if it is a value with a count.
expose extern "C" rite necrosis_rt_release_tagged(tag: int, bits: int) {
    if tag > 2 || tag == -1 {
        if tag <= 6 {
            necrosis_rt_release(bits);
        }
    }
}

// This is a rite of its own so that `necrosis_rt_release` keeps nothing on the stack.
rite release_last(value: int) {
    memory::store(value, blocks::NEXT - blocks::HEADER, 0);
    release_all(value - blocks::HEADER);
}

/// Remove the references that a value has, but not the value, which has no header.
expose extern "C" rite necrosis_rt_release_inside(value: int, kind: int) {
    release_all(drop_inside(value, kind, 0));
}
