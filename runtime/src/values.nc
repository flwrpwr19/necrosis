// Options, results and records.
//
// An option and a result have a tag, and what they hold. A record has the number of its
// fields, and then each as a tag and what it holds. What goes into one of these gives its
// reference away.
//
// An option of a text, a record, a result or a collection is that value itself, without an
// object of its own. The kind in the header tells which it is.

graft blocks;
graft counts;
graft lesions;
graft memory;

/// The tags of what a value holds. An option without anything has zero, and a field that
/// is not set yet too.
expose fossil INT: int = 1;
expose fossil TEXT: int = 3;
/// The tag of a collection too: what counts and drops a value goes by its kind.
fossil RECORD: int = 4;
fossil RESULT: int = 6;
fossil ERROR: int = -1;

/// The kinds of these values, and that of a text.
expose fossil TEXT_KIND: int = 1;
expose fossil RECORD_KIND: int = 2;
expose fossil OPTION_KIND: int = 3;
expose fossil RESULT_KIND: int = 4;
/// Vectors have the first of the kinds of collections, and queues the last.
fossil FIRST_COLLECTION: int = 5;
fossil LAST_COLLECTION: int = 7;

// The places in an option, a result and a field.
fossil TAG: int = 0;
fossil BITS: int = 8;
/// The bytes of an option, a result or a field.
expose fossil PAIR: int = 16;
/// The place of the kind, which is in the header before the value.
fossil KIND: int = -12;

// The places in a record.
fossil LENGTH: int = 0;
fossil FIELDS: int = 8;
/// As many fields as a number of bytes can count, with those of the header.
fossil MOST_FIELDS: int = 576460752303423486;

// The option without anything is in the runtime's own memory: its header, which has a
// count that never changes, and the value, which stays zero.
fossil NONE_HEADER: int = 176;
fossil NONE: int = 192;
fossil NONE_START: int = 15032385536;

// End the program. There is a result so that this can be the last step of a rite, which
// then needs nothing on the stack.
rite refuse(lesion: int) -> int {
    lesions::necrosis_rt_memory_lesion(lesion);
    return 0;
}

rite pair(kind: int, tag: int, bits: int) -> int {
    vessel value = blocks::necrosis_rt_object_new(PAIR, kind);
    memory::store(value, TAG, tag);
    memory::store(value, BITS, bits);
    return value;
}

expose extern "C" rite necrosis_rt_option_none() -> int {
    vessel state = memory::state();
    memory::store(state, NONE_HEADER, NONE_START);
    return state + NONE;
}

expose extern "C" rite necrosis_rt_option_wrap(tag: int, bits: int) -> int {
    if tag == TEXT || tag == RECORD || tag == RESULT {
        return bits;
    }
    return pair(OPTION_KIND, tag, bits);
}

/// An option with what a collection keeps, which gets a reference more.
expose rite option_copy(tag: int, bits: int) -> int {
    if tag == INT {
        return pair(OPTION_KIND, tag, bits);
    }
    counts::necrosis_rt_retain_tagged(tag, bits);
    return necrosis_rt_option_wrap(tag, bits);
}

expose extern "C" rite necrosis_rt_option_is_some(option: int) -> int {
    if memory::load_byte(option, KIND) == OPTION_KIND && memory::load(option, TAG) == 0 {
        return 0;
    }
    return 1;
}

// The tag of a value that is an option without an object of its own, or zero.
rite direct_tag(kind: int) -> int {
    if kind == TEXT_KIND {
        return TEXT;
    } else if kind == RECORD_KIND || kind >= FIRST_COLLECTION && kind <= LAST_COLLECTION {
        return RECORD;
    } else if kind == RESULT_KIND {
        return RESULT;
    }
    return 0;
}

// The payload of an option that has no object of its own.
rite direct_payload(value: int, kind: int, tag: int) -> int {
    if direct_tag(kind) == tag {
        return value;
    }
    return refuse(lesions::OPTION_TAG);
}

expose extern "C" rite necrosis_rt_option_payload(option: int, tag: int) -> int {
    vessel kind = memory::load_byte(option, KIND);
    if kind != OPTION_KIND {
        return direct_payload(option, kind, tag);
    }
    vessel found = memory::load(option, TAG);
    if found == 0 {
        return refuse(lesions::OPTION_IS_NONE);
    }
    if found == tag {
        return memory::load(option, BITS);
    }
    return refuse(lesions::OPTION_TAG);
}

expose extern "C" rite necrosis_rt_option_int(option: int) -> int {
    return necrosis_rt_option_payload(option, INT);
}

expose extern "C" rite necrosis_rt_result_wrap(tag: int, bits: int) -> int {
    return pair(RESULT_KIND, tag, bits);
}

expose extern "C" rite necrosis_rt_result_ok(value: int) -> int {
    return pair(RESULT_KIND, INT, value);
}

expose extern "C" rite necrosis_rt_result_ok_str(text: int) -> int {
    return pair(RESULT_KIND, TEXT, text);
}

expose extern "C" rite necrosis_rt_result_err(text: int) -> int {
    return pair(RESULT_KIND, ERROR, text);
}

expose extern "C" rite necrosis_rt_result_is_ok(result: int) -> int {
    if memory::load(result, TAG) == ERROR {
        return 0;
    }
    return 1;
}

expose extern "C" rite necrosis_rt_result_payload(result: int, tag: int) -> int {
    if memory::load(result, TAG) == tag {
        return memory::load(result, BITS);
    }
    return refuse(lesions::RESULT_TAG);
}

expose extern "C" rite necrosis_rt_result_int(result: int) -> int {
    return necrosis_rt_result_payload(result, INT);
}

expose extern "C" rite necrosis_rt_result_str(result: int) -> int {
    return necrosis_rt_result_payload(result, TEXT);
}

expose extern "C" rite necrosis_rt_result_error(result: int) -> int {
    return necrosis_rt_result_payload(result, ERROR);
}

/// A record with this many fields, which are not set yet.
expose extern "C" rite necrosis_rt_record_new(count: int) -> int {
    if count < 0 || count > MOST_FIELDS {
        return refuse(lesions::RECORD_SIZE);
    }
    vessel record = blocks::necrosis_rt_object_new(FIELDS + count * PAIR, RECORD_KIND);
    memory::store(record, LENGTH, count);
    vessel mut field = record + FIELDS;
    vessel end = field + count * PAIR;
    while field < end {
        memory::store(field, TAG, 0);
        memory::store(field, BITS, 0);
        field = field + PAIR;
    }
    return record;
}

expose extern "C" rite necrosis_rt_record_set(record: int, index: int, tag: int, bits: int) {
    if index >= 0 && index < memory::load(record, LENGTH) {
        vessel field = record + index * PAIR + FIELDS;
        if memory::load(field, TAG) == 0 {
            memory::store(field, TAG, tag);
            memory::store(field, BITS, bits);
            return;
        }
        lesions::necrosis_rt_memory_lesion(lesions::FIELD_IS_SET);
        return;
    }
    lesions::necrosis_rt_memory_lesion(lesions::FIELD_INDEX);
}

expose extern "C" rite necrosis_rt_record_get(record: int, index: int, tag: int) -> int {
    if index >= 0 && index < memory::load(record, LENGTH) {
        vessel field = record + index * PAIR + FIELDS;
        if memory::load(field, TAG) == tag {
            return memory::load(field, BITS);
        }
        return refuse(lesions::FIELD_TAG);
    }
    return refuse(lesions::FIELD_INDEX);
}

/* ------------------------------------------------------------------ copies */

// Copy fields, or the pair of an option or a result. What they hold gets a reference more.
rite copy_pairs(to: int, from: int, count: int) {
    vessel mut at = 0;
    while at < count * PAIR {
        vessel tag = memory::load(from + at, TAG);
        vessel bits = memory::load(from + at, BITS);
        memory::store(to + at, TAG, tag);
        memory::store(to + at, BITS, bits);
        // Most fields are numbers, and need no call.
        if tag > 2 || tag == ERROR {
            counts::necrosis_rt_retain_tagged(tag, bits);
        }
        at = at + PAIR;
    }
}

/// Make these bytes the same result as another, or the same option if that is an object of
/// its own.
expose rite copy_pair(to: int, from: int) {
    copy_pairs(to, from, 1);
}

/// Make these bytes an option with an object of its own.
expose rite copy_option(to: int, option: int) {
    vessel kind = memory::load_byte(option, KIND);
    if kind == OPTION_KIND {
        copy_pairs(to, option, 1);
        return;
    }
    memory::store(to, TAG, direct_tag(kind));
    memory::store(to, BITS, option);
    counts::necrosis_rt_retain(option);
}

/// The bytes of a record.
expose rite record_size(record: int) -> int {
    return FIELDS + memory::load(record, LENGTH) * PAIR;
}

/// Make these bytes a record with the same fields as another.
expose rite copy_record(to: int, from: int) {
    vessel count = memory::load(from, LENGTH);
    memory::store(to, LENGTH, count);
    copy_pairs(to + FIELDS, from + FIELDS, count);
}
