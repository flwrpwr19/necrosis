// Options, results and records.
//
// An option and a result have a tag, and what they hold. A record has the number of its
// fields, and then each as a tag and what it holds. What goes into one of these gives its
// reference away.
//
// An option of a text, a record or a result is that value itself, without an object of its
// own. The kind in the header tells which it is.

graft blocks;
graft counts;
graft memory;

/// The tags of what a value holds. An option without anything has zero, and a field that
/// is not set yet too.
expose fossil INT: int = 1;
expose fossil TEXT: int = 3;
fossil RECORD: int = 4;
fossil RESULT: int = 6;
fossil ERROR: int = -1;

fossil TEXT_KIND: int = 1;
fossil RECORD_KIND: int = 2;
fossil OPTION_KIND: int = 3;
fossil RESULT_KIND: int = 4;

// The places in an option, a result and a field.
fossil TAG: int = 0;
fossil BITS: int = 8;
fossil PAIR: int = 16;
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

// The lesions, as the C part of the runtime counts them.
fossil RECORD_SIZE: int = 2;
fossil FIELD_INDEX: int = 3;
fossil FIELD_IS_SET: int = 4;
fossil FIELD_TAG: int = 5;
fossil OPTION_IS_NONE: int = 6;
fossil OPTION_TAG: int = 7;
fossil RESULT_TAG: int = 8;

// End the program. There is a result so that this can be the last step of a rite, which
// then needs nothing on the stack.
rite refuse(lesion: int) -> int {
    blocks::necrosis_rt_memory_lesion(lesion);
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

// The payload of an option that has no object of its own.
rite direct_payload(value: int, kind: int, tag: int) -> int {
    if kind == TEXT_KIND && tag == TEXT || kind == RECORD_KIND && tag == RECORD || kind == RESULT_KIND && tag == RESULT {
        return value;
    }
    return refuse(OPTION_TAG);
}

expose extern "C" rite necrosis_rt_option_payload(option: int, tag: int) -> int {
    vessel kind = memory::load_byte(option, KIND);
    if kind != OPTION_KIND {
        return direct_payload(option, kind, tag);
    }
    vessel found = memory::load(option, TAG);
    if found == 0 {
        return refuse(OPTION_IS_NONE);
    }
    if found == tag {
        return memory::load(option, BITS);
    }
    return refuse(OPTION_TAG);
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
    return refuse(RESULT_TAG);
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
        return refuse(RECORD_SIZE);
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
        blocks::necrosis_rt_memory_lesion(FIELD_IS_SET);
        return;
    }
    blocks::necrosis_rt_memory_lesion(FIELD_INDEX);
}

expose extern "C" rite necrosis_rt_record_get(record: int, index: int, tag: int) -> int {
    if index >= 0 && index < memory::load(record, LENGTH) {
        vessel field = record + index * PAIR + FIELDS;
        if memory::load(field, TAG) == tag {
            return memory::load(field, BITS);
        }
        return refuse(FIELD_TAG);
    }
    return refuse(FIELD_INDEX);
}
