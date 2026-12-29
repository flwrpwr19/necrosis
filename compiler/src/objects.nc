// Options and records, which the code reads and makes itself.
//
// The runtime says how they look in memory. An option of a text, a record or a result is
// that value itself, except in an owner. Every other option is an object with a tag and what
// it holds, and a record has the number of its fields, and then each as a tag and what it
// holds. The tissues are checked long before, so that only a payload with another tag needs
// the runtime, which ends the program.

graft std::collections::Map;
graft std::collections::Vec;
graft frames;
graft lifetimes;
graft machine;
graft mir;
graft names;
graft supply;
graft tissues;

/// Without rows for its fields right after it, the runtime makes a record.
expose fossil UNKNOWN: int = -1;

// The kinds of objects, and the place of the kind in the header before the value.
fossil RECORD_KIND: int = 2;
fossil OPTION_KIND: int = 3;
fossil KIND: int = -12;
// The places in an option and in a field.
fossil TAG: int = 0;
fossil BITS: int = 8;
fossil PAIR: int = 16;
// The places in a record.
fossil LENGTH: int = 0;
fossil FIELDS: int = 8;
// The option without anything is in the state of the runtime: its header, and the value.
fossil NONE_HEADER: int = 176;
fossil NONE: int = 192;
fossil NONE_START: int = 15032385536;

/* -------------------------------------------------------- calls and references */

/// Call a function of the runtime.
expose rite call(steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], name: str) {
    vessel target = names::intern(&mut *ids, &mut *others, "necrosis_rt_" ++ name);
    machine::step(&mut *steps, machine::CALL_OTHER, target, 0, 0);
}

/// Make sure that there is a reference to give with this value. The last use of a
/// temporary gives the one that it has.
expose rite acquire(code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int, value: int) {
    if !tissues::is_counted(lifetimes::tissue_of(code, value)) || frames::holds(code, frame, &*slots, value) == lifetimes::NOTHING {
        return;
    }
    vessel mut uses = 0;
    for i in 0..lifetimes::operand_count(code, row) {
        vessel used = lifetimes::operand(code, row, i);
        if used != mir::NONE && code[used + mir::NUMBER] == code[value + mir::NUMBER] {
            uses = uses + 1;
        }
    }
    if uses == 1 && frames::ends(code, frame, &mut *slots, row, value) {
        return;
    }
    frames::load(code, frame, &*slots, &mut *steps, 0, value);
    call(&mut *steps, &mut *ids, &mut *others, "retain");
}

/// The result of a call may be a part of a value that is still in use. It needs a
/// reference of its own then.
expose rite share(frame: &frames::Frame, steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], tissue_kind: int) {
    if tissues::is_counted(tissue_kind) {
        machine::step(&mut *steps, machine::STORE, machine::RESULT, machine::SP, frame.spare);
        machine::move(&mut *steps, 0, machine::RESULT);
        call(&mut *steps, &mut *ids, &mut *others, "retain");
        machine::step(&mut *steps, machine::LOAD, machine::RESULT, machine::SP, frame.spare);
    }
}

/* --------------------------------------------------------------------- reads */

/// Whether an operation reads an option or a record in the code itself.
expose rite is_read(code: &Vec[int], row: int) -> bool {
    vessel number = code[row + mir::FIRST];
    if number == mir::RT_RECORD_GET {
        return code[code[row + mir::VALUES + 1] + mir::KIND] == mir::INT;
    }
    return number == mir::RT_OPTION_IS_SOME || number == mir::RT_OPTION_INT || number == mir::RT_OPTION_PAYLOAD;
}

// Whether an option of what has this tag is that value itself.
rite is_direct(tag: int) -> bool {
    return tag == supply::tag(tissues::STR) || tag == supply::tag(tissues::RECORD) || tag == supply::tag(tissues::RESULT);
}

// Find out whether an option holds something. Only the one without anything is an option
// with the tag zero, as a text or a record can start with a zero too.
rite is_some(steps: &mut Vec[int], option: int, target: int) {
    machine::step(&mut *steps, machine::LOAD_BYTE, 1, option, KIND);
    machine::step(&mut *steps, machine::LOAD, 2, option, TAG);
    // The result can have the register of the option, which nothing reads from here on.
    machine::step(&mut *steps, machine::CONSTANT, target, 1, 0);
    machine::step(&mut *steps, machine::SUBTRACT_AMOUNT, machine::ZERO, 1, OPTION_KIND);
    vessel is_value = machine::jump(&mut *steps, machine::JUMP_IF, machine::IS_NE, 0);
    vessel has_tag = machine::jump(&mut *steps, machine::JUMP_UNLESS_ZERO, 2, 0);
    machine::step(&mut *steps, machine::CONSTANT, target, 0, 0);
    vessel after = machine::here(&*steps);
    machine::aim(&mut *steps, is_value, after);
    machine::aim(&mut *steps, has_tag, after);
}

/// Read an option or a record, and give the register with the result.
expose rite read(code: &Vec[int], frame: &frames::Frame, slots: &Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int, number: int) -> int {
    vessel out = code[row + mir::OUT];
    vessel tissue_kind = code[out + mir::TISSUE];
    vessel from = frames::find(code, frame, slots, &mut *steps, 0, code[row + mir::VALUES]);
    vessel mut target = frames::target(code, frame, slots, 0, out);
    if number == mir::RT_OPTION_IS_SOME {
        is_some(&mut *steps, from, target);
        return target;
    }
    // What an argument keeps alive needs no reference.
    vessel is_shared = tissues::is_counted(tissue_kind) && frames::holds(code, frame, slots, out) != lifetimes::LENT;
    if is_shared {
        target = machine::RESULT;
    }
    vessel tag = supply::tag(tissue_kind);
    if number == mir::RT_RECORD_GET {
        vessel index = code[code[row + mir::VALUES + 1] + mir::NUMBER];
        machine::step(&mut *steps, machine::LOAD, target, from, FIELDS + index * PAIR + BITS);
    } else if is_direct(tag) {
        machine::move(&mut *steps, target, from);
    } else {
        machine::step(&mut *steps, machine::LOAD, 2, from, TAG);
        machine::step(&mut *steps, machine::SUBTRACT_AMOUNT, machine::ZERO, 2, tag);
        vessel is_right = machine::jump(&mut *steps, machine::JUMP_IF, machine::IS_EQ, 0);
        machine::move(&mut *steps, 0, from);
        machine::step(&mut *steps, machine::CONSTANT, 1, tag, 0);
        call(&mut *steps, &mut *ids, &mut *others, "option_payload");
        vessel after = machine::here(&*steps);
        machine::aim(&mut *steps, is_right, after);
        machine::step(&mut *steps, machine::LOAD, target, from, BITS);
    }
    if is_shared {
        share(frame, &mut *steps, &mut *ids, &mut *others, tissue_kind);
    }
    return target;
}

/// Read the option of the owner in the first register. There, one of a text, a record or a
/// result has an object too, so that what this holds is the option outside of the owner.
expose rite read_owned(frame: &frames::Frame, steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str]) {
    machine::step(&mut *steps, machine::STORE, 0, machine::SP, frame.spare);
    call(&mut *steps, &mut *ids, &mut *others, "owner_payload");
    machine::step(&mut *steps, machine::LOAD, 2, machine::RESULT, TAG);
    vessel mut direct = Vec::new();
    for tissue_kind in tissues::STR..tissues::RESULT + 1 {
        vessel tag = supply::tag(tissue_kind);
        if is_direct(tag) {
            machine::step(&mut *steps, machine::SUBTRACT_AMOUNT, machine::ZERO, 2, tag);
            direct.push(machine::jump(&mut *steps, machine::JUMP_IF, machine::IS_EQ, 0));
        }
    }
    machine::step(&mut *steps, machine::LOAD, 0, machine::SP, frame.spare);
    call(&mut *steps, &mut *ids, &mut *others, supply::reader(tissues::OPTION));
    vessel done = machine::jump(&mut *steps, machine::JUMP, 0, 0);
    vessel is_value = machine::here(&*steps);
    for i in 0..direct.len() {
        machine::aim(&mut *steps, direct[i], is_value);
    }
    machine::step(&mut *steps, machine::LOAD, machine::RESULT, machine::RESULT, BITS);
    share(frame, &mut *steps, &mut *ids, &mut *others, tissues::OPTION);
    vessel after = machine::here(&*steps);
    machine::aim(&mut *steps, done, after);
}

/* ---------------------------------------------------------------- new objects */

/// How many fields a new record gets from the rows right after it, or `UNKNOWN`. Nothing is
/// between them, so that nothing can see the record before it has all of its fields.
expose rite field_count(code: &Vec[int], row: int) -> int {
    if code[row + mir::OPERATION] != mir::CALL || code[row + mir::FIRST] != mir::RT_RECORD_NEW {
        return UNKNOWN;
    }
    vessel count = code[row + mir::VALUES];
    if code[count + mir::KIND] != mir::INT {
        return UNKNOWN;
    }
    vessel mut field = row;
    for i in 0..code[count + mir::NUMBER] {
        field = code[field + mir::NEXT];
        if field == mir::NONE || code[field + mir::OPERATION] != mir::CALL || code[field + mir::FIRST] != mir::RT_RECORD_SET {
            return UNKNOWN;
        }
        vessel index = code[field + mir::VALUES + 1];
        if code[field + mir::VALUES] != code[row + mir::OUT] || code[index + mir::KIND] != mir::INT || code[index + mir::NUMBER] != i {
            return UNKNOWN;
        }
    }
    return code[count + mir::NUMBER];
}

/// Whether an operation makes an option or a record in the code itself.
expose rite is_made(code: &Vec[int], row: int) -> bool {
    vessel number = code[row + mir::FIRST];
    if number == mir::RT_OPTION_SOME {
        return !tissues::is_owner(lifetimes::tissue_of(code, code[row + mir::VALUES]));
    }
    return number == mir::RT_OPTION_NONE || field_count(code, row) != UNKNOWN;
}

// Call the runtime for a new object with room for this many bytes.
rite object(steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], size: int, kind: int) {
    machine::step(&mut *steps, machine::CONSTANT, 0, size, 0);
    machine::step(&mut *steps, machine::CONSTANT, 1, kind, 0);
    call(&mut *steps, &mut *ids, &mut *others, "object_new");
}

// Store a tag and what it tells about in the new object.
rite store_pair(steps: &mut Vec[int], at: int, tag: int, bits: int) {
    machine::step(&mut *steps, machine::CONSTANT, 2, tag, 0);
    machine::step(&mut *steps, machine::STORE, 2, machine::RESULT, at + TAG);
    machine::step(&mut *steps, machine::STORE, bits, machine::RESULT, at + BITS);
}

// Put a value in an option.
rite wrap(code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int) -> int {
    vessel value = code[row + mir::VALUES];
    vessel tissue_kind = lifetimes::tissue_of(code, value);
    vessel tag = supply::tag(tissue_kind);
    acquire(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row, value);
    if is_direct(tag) {
        return frames::find(code, frame, &*slots, &mut *steps, frames::target(code, frame, &*slots, 0, code[row + mir::OUT]), value);
    }
    // The register of a value without references may not last over the call.
    vessel is_kept = tissues::is_counted(tissue_kind) || !frames::is_slot(code, value);
    if !is_kept {
        vessel from = frames::find(code, frame, &*slots, &mut *steps, 0, value);
        machine::step(&mut *steps, machine::STORE, from, machine::SP, frame.spare);
    }
    object(&mut *steps, &mut *ids, &mut *others, PAIR, OPTION_KIND);
    vessel mut bits = 1;
    if is_kept {
        bits = frames::find(code, frame, &*slots, &mut *steps, 1, value);
    } else {
        machine::step(&mut *steps, machine::LOAD, 1, machine::SP, frame.spare);
    }
    store_pair(&mut *steps, 0, tag, bits);
    return machine::RESULT;
}

/// Make an option, or a record with all of its fields, and give the register that has it.
/// The rows that set the fields need no steps of their own then.
expose rite make(code: &Vec[int], frame: &frames::Frame, slots: &mut Vec[int], steps: &mut Vec[int], ids: &mut Map[str, int], others: &mut Vec[str], row: int, number: int) -> int {
    if number == mir::RT_OPTION_SOME {
        return wrap(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, row);
    } else if number == mir::RT_OPTION_NONE {
        vessel target = frames::target(code, frame, &*slots, 0, code[row + mir::OUT]);
        machine::step(&mut *steps, machine::STATE, 0, 0, 0);
        machine::step(&mut *steps, machine::CONSTANT, 1, NONE_START, 0);
        machine::step(&mut *steps, machine::STORE, 1, 0, NONE_HEADER);
        machine::step(&mut *steps, machine::ADDRESS, target, 0, NONE);
        return target;
    }
    vessel count = field_count(code, row);
    // Every value is in use until the row that sets its field, so that it lasts over calls.
    vessel mut field = row;
    for _ in 0..count {
        field = code[field + mir::NEXT];
        acquire(code, frame, &mut *slots, &mut *steps, &mut *ids, &mut *others, field, code[field + mir::VALUES + 2]);
    }
    object(&mut *steps, &mut *ids, &mut *others, FIELDS + count * PAIR, RECORD_KIND);
    machine::step(&mut *steps, machine::CONSTANT, 1, count, 0);
    machine::step(&mut *steps, machine::STORE, 1, machine::RESULT, LENGTH);
    field = row;
    for i in 0..count {
        field = code[field + mir::NEXT];
        vessel value = code[field + mir::VALUES + 2];
        vessel bits = frames::find(code, frame, &*slots, &mut *steps, 1, value);
        store_pair(&mut *steps, FIELDS + i * PAIR, supply::tag(lifetimes::tissue_of(code, value)), bits);
    }
    return machine::RESULT;
}
