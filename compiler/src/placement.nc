// Options and records of numbers that stay in one rite, as plain values.
//
// A number that a collection gives needs no option either. The runtime then tells whether
// there is one, and puts it in the spare place of the frame.
//
// Locals and temporaries that a load, a store or a wrapping connects are a group. A group
// needs no objects if all of its options and records are made in the rite, hold only
// numbers, and are only looked into. Each local of it then becomes a local for each number,
// and each temporary only stands for the values that it is made of. A record is never
// changed once it is built, so a copy of its fields is as good as the record.

//
// Before small rites are copied to their callers, the same look tells what would need an
// object if they were. The values that such a call takes and gives then need none for it.

graft std::collections::Vec;
graft lifetimes;
graft mir;
graft supply;
graft tissues;

// What is known of each local, and then of each temporary.
/// The way to the first member of its group.
fossil PARENT: int = 0;
fossil IS_REFUSED: int = 1;
/// For the first member of a group, what the group holds.
fossil SHAPE: int = 2;
/// For a record that is being built in this block, the fields that it has so far, and how
/// many it needs.
fossil BUILT: int = 3;
fossil NEEDS: int = 4;
/// Where its values are, or `mir::NONE`: whether there is one, and then the numbers.
fossil PARTS: int = 5;
fossil MEMBER: int = 6;

/// The most fields of a record that needs no object.
fossil FIELDS: int = 8;

// A shape is `UNKNOWN`, less than zero for a number, or has a digit for each field of a
// record, below a one. A digit is the tissue of a field.
fossil UNKNOWN: int = 0;
fossil BASE: int = 8;

rite is_number(tissue_kind: int) -> bool {
    return tissue_kind >= tissues::INT && tissue_kind <= tissues::BOOL;
}

/// What a field adds to a shape for each step of its tissue.
rite weight(field: int) -> int {
    vessel mut found = 1;
    for _ in 0..field {
        found = found * BASE;
    }
    return found;
}

/// The tissue of a number of a group, or `tissues::NOTHING` if it has no such number.
rite part(shape: int, index: int) -> int {
    if shape < 0 {
        if index == 0 {
            return -shape;
        }
        return tissues::NOTHING;
    }
    if index < 0 || index >= FIELDS {
        return tissues::NOTHING;
    }
    vessel rest = shape / weight(index);
    if rest < BASE {
        return tissues::NOTHING;
    }
    return rest % BASE;
}

rite member(code: &Vec[int], locals: int, slot: int) -> int {
    if code[slot + mir::KIND] == mir::LOCAL {
        return code[slot + mir::NUMBER] * MEMBER;
    }
    return (locals + code[slot + mir::NUMBER]) * MEMBER;
}

/// The intrinsic that an instruction calls, or `mir::NONE`.
rite called(code: &Vec[int], row: int) -> int {
    if code[row + mir::OPERATION] == mir::CALL {
        return code[row + mir::FIRST];
    }
    return mir::NONE;
}

/// The small rite that an instruction calls, or `mir::NONE`. No rite is small if there are
/// no numbers of them.
expose rite callee(code: &Vec[int], small: &Vec[int], row: int) -> int {
    if small.len() > 0 && code[row + mir::OPERATION] == mir::CALL_RITE {
        return small[code[row + mir::FIRST]];
    }
    return mir::NONE;
}

/// The operation of the runtime that finds what this one gives as an option, or
/// `mir::NONE`. An owned vector has its own numbers for both.
rite finder(code: &Vec[int], row: int) -> int {
    vessel operation = code[row + mir::OPERATION];
    if operation == mir::OWNED_VECTOR {
        return match code[row + mir::SECOND] {
            3 => mir::VEC_OP_FIND,
            5 => mir::VEC_OP_TAKE,
            _ => mir::NONE,
        };
    }
    vessel number = if operation == mir::OWNED_COLLECTION {
        code[row + mir::SECOND]
    } else {
        called(code, row)
    };
    return match supply::plain(number) {
        52 => mir::RT_VEC_FIND,
        53 => mir::RT_VEC_TAKE,
        57 => mir::RT_MAP_FIND,
        65 => mir::RT_QUEUE_TAKE,
        66 => mir::RT_QUEUE_FIRST,
        _ => mir::NONE,
    };
}

/// The tissue of what the collection of an instruction holds.
rite element(code: &Vec[int], row: int) -> int {
    if code[row + mir::OPERATION] == mir::CALL {
        return tissues::value(lifetimes::tissue_of(code, code[row + mir::VALUES]));
    }
    return tissues::value(lifetimes::owned_tissue(code, code[row + mir::FIRST]));
}

/* ------------------------------------------------------------------- groups */

rite add_members(code: &Vec[int], list: int, parameters: int, groups: &mut Vec[int]) -> bool {
    vessel mut is_any = false;
    vessel mut row = list;
    while row != mir::NONE {
        vessel index = groups.len();
        for _ in 0..MEMBER {
            groups.push(mir::NONE);
        }
        groups[index + PARENT] = index;
        vessel tissue_kind = code[row + mir::TISSUE];
        if tissue_kind != tissues::OPTION && tissue_kind != tissues::RECORD || index < parameters * MEMBER {
            groups[index + IS_REFUSED] = 1;
        } else {
            is_any = true;
        }
        row = code[row + mir::NEXT];
    }
    return is_any;
}

rite first(groups: &Vec[int], index: int) -> int {
    vessel mut at = index;
    while groups[at + PARENT] != at {
        at = groups[at + PARENT];
    }
    return at;
}

/// Whether a slot needs its object. The slot is a local or a temporary.
expose rite is_refused(code: &Vec[int], locals: int, slot: int, groups: &Vec[int]) -> bool {
    return groups[first(groups, member(code, locals, slot)) + IS_REFUSED] == 1;
}

expose rite refuse(code: &Vec[int], locals: int, slot: int, groups: &mut Vec[int]) {
    vessel at = first(&*groups, member(code, locals, slot));
    groups[at + IS_REFUSED] = 1;
}

rite connect(groups: &mut Vec[int], one: int, other: int) {
    vessel left = first(&*groups, one);
    vessel right = first(&*groups, other);
    if left < right {
        groups[right + PARENT] = left;
    } else {
        groups[left + PARENT] = right;
    }
}

rite hold(shapes: &mut Vec[int], index: int, shape: int) {
    shapes.push(index);
    shapes.push(shape);
}

/// A record without a value in each field cannot do without its object.
rite finish_record(groups: &mut Vec[int], shapes: &mut Vec[int], index: int) {
    vessel built = groups[index + BUILT];
    if built == UNKNOWN {
        return;
    }
    groups[index + BUILT] = UNKNOWN;
    for i in 0..groups[index + NEEDS] {
        if part(built, i) == tissues::NOTHING {
            groups[index + IS_REFUSED] = 1;
            return;
        }
    }
    hold(&mut *shapes, index, built);
}

/// The records that are being built here get no more fields.
rite finish_open(groups: &mut Vec[int], shapes: &mut Vec[int], open: &mut Vec[int]) {
    while open.len() > 0 {
        match open.pop() {
            Some(index) => finish_record(&mut *groups, &mut *shapes, index),
            None => {},
        }
    }
}

/// Whether an instruction gives a new record a field that it does not have yet.
rite set_field(code: &Vec[int], locals: int, row: int, groups: &mut Vec[int]) -> bool {
    vessel record = code[row + mir::VALUES];
    vessel field = code[row + mir::VALUES + 1];
    vessel tissue_kind = lifetimes::tissue_of(code, code[row + mir::VALUES + 2]);
    if code[record + mir::KIND] != mir::TEMP || code[field + mir::KIND] != mir::INT || !is_number(tissue_kind) {
        return false;
    }
    vessel index = member(code, locals, record);
    vessel number = code[field + mir::NUMBER];
    vessel built = groups[index + BUILT];
    if built == UNKNOWN || number < 0 || number >= groups[index + NEEDS] || part(built, number) != tissues::NOTHING {
        return false;
    }
    groups[index + BUILT] = built + tissue_kind * weight(number);
    return true;
}

/// Note the record or the option that an instruction makes.
rite note_result(code: &Vec[int], row: int, index: int, groups: &mut Vec[int], shapes: &mut Vec[int], open: &mut Vec[int]) {
    vessel number = called(code, row);
    if number == mir::RT_OPTION_NONE {
        return;
    } else if number == mir::RT_OPTION_SOME {
        vessel tissue_kind = lifetimes::tissue_of(code, code[row + mir::VALUES]);
        if is_number(tissue_kind) {
            hold(&mut *shapes, index, -tissue_kind);
            return;
        }
    } else if number == mir::RT_RECORD_NEW {
        vessel count = code[row + mir::VALUES];
        if code[count + mir::KIND] == mir::INT && code[count + mir::NUMBER] >= 0 && code[count + mir::NUMBER] <= FIELDS {
            groups[index + NEEDS] = code[count + mir::NUMBER];
            groups[index + BUILT] = weight(code[count + mir::NUMBER]);
            open.push(index);
            return;
        }
    } else if finder(code, row) != mir::NONE && is_number(element(code, row)) {
        hold(&mut *shapes, index, -element(code, row));
        return;
    }
    groups[index + IS_REFUSED] = 1;
}

/// Note what an instruction does with an option or a record that it takes.
rite note_use(code: &Vec[int], row: int, index: int, groups: &mut Vec[int], shapes: &mut Vec[int], reads: &mut Vec[int]) {
    vessel number = called(code, row);
    vessel out = code[row + mir::OUT];
    if out != mir::NONE {
        vessel tissue_kind = code[out + mir::TISSUE];
        if number == mir::RT_OPTION_IS_SOME {
            return;
        } else if (number == mir::RT_OPTION_INT || number == mir::RT_OPTION_PAYLOAD) && is_number(tissue_kind) {
            hold(&mut *shapes, index, -tissue_kind);
            return;
        } else if number == mir::RT_RECORD_GET && is_number(tissue_kind) {
            vessel field = code[row + mir::VALUES + 1];
            if code[field + mir::KIND] == mir::INT {
                reads.push(index);
                reads.push(code[field + mir::NUMBER]);
                reads.push(tissue_kind);
                return;
            }
        }
    }
    groups[index + IS_REFUSED] = 1;
}

/// Whether an instruction puts a record in an option, or takes it out.
rite wraps_record(code: &Vec[int], row: int) -> bool {
    vessel number = called(code, row);
    vessel out = code[row + mir::OUT];
    if out == mir::NONE {
        return false;
    } else if number == mir::RT_OPTION_SOME {
        return lifetimes::tissue_of(code, code[row + mir::VALUES]) == tissues::RECORD;
    }
    return number == mir::RT_OPTION_PAYLOAD && code[out + mir::TISSUE] == tissues::RECORD;
}

rite note(code: &Vec[int], small: &Vec[int], locals: int, row: int, groups: &mut Vec[int], shapes: &mut Vec[int], reads: &mut Vec[int], open: &mut Vec[int]) {
    if called(code, row) == mir::RT_RECORD_SET && set_field(code, locals, row, &mut *groups) {
        return;
    }
    vessel operands = lifetimes::operand_count(code, row);
    for i in 0..operands {
        vessel value = lifetimes::operand(code, row, i);
        if value != mir::NONE {
            finish_record(&mut *groups, &mut *shapes, member(code, locals, value));
        }
    }
    if callee(code, small, row) != mir::NONE {
        // The copy begins a new block.
        finish_open(&mut *groups, &mut *shapes, &mut *open);
        return;
    }
    vessel operation = code[row + mir::OPERATION];
    vessel out = code[row + mir::OUT];
    if operation == mir::LOAD {
        connect(&mut *groups, member(code, locals, code[row + mir::FIRST]), member(code, locals, out));
        return;
    } else if operation == mir::STORE {
        vessel value = code[row + mir::SECOND];
        if code[value + mir::KIND] == mir::TEMP {
            connect(&mut *groups, member(code, locals, code[row + mir::FIRST]), member(code, locals, value));
        }
        return;
    } else if operation == mir::BORROW_LOCAL {
        groups[member(code, locals, code[row + mir::FIRST]) + IS_REFUSED] = 1;
    }
    if wraps_record(code, row) {
        connect(&mut *groups, member(code, locals, code[row + mir::VALUES]), member(code, locals, out));
        return;
    }
    if out != mir::NONE {
        note_result(code, row, member(code, locals, out), &mut *groups, &mut *shapes, &mut *open);
    }
    for i in 0..operands {
        vessel value = lifetimes::operand(code, row, i);
        if value != mir::NONE {
            note_use(code, row, member(code, locals, value), &mut *groups, &mut *shapes, &mut *reads);
        }
    }
}

/// Fill `groups` with the members of a rite, and refuse what needs an object. The result is
/// the number of locals. The calls of rites in `small` count as copied, and so does the rite
/// itself if `is_copied`: what comes from the other side of such a call has no shape here.
expose rite find_places(code: &Vec[int], small: &Vec[int], function: int, is_copied: bool, groups: &mut Vec[int]) -> int {
    vessel parameters = if is_copied {
        0
    } else {
        code[function + mir::PARAMETERS]
    };
    vessel has_locals = add_members(code, code[function + mir::FIRST_LOCAL], parameters, &mut *groups);
    vessel locals = groups.len() / MEMBER;
    if !add_members(code, code[function + mir::FIRST_TEMP], 0, &mut *groups) && !has_locals {
        return locals;
    }
    vessel mut shapes = Vec::new();
    vessel mut reads = Vec::new();
    vessel mut open = Vec::new();
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            note(code, small, locals, row, &mut *groups, &mut shapes, &mut reads, &mut open);
            row = code[row + mir::NEXT];
        }
        finish_open(&mut *groups, &mut shapes, &mut open);
        vessel value = code[block + mir::VALUE];
        if !is_copied && value != mir::NONE && code[value + mir::KIND] == mir::TEMP {
            groups[member(code, locals, value) + IS_REFUSED] = 1;
        }
        block = code[block + mir::NEXT];
    }

    for i in 0..groups.len() / MEMBER {
        if groups[i * MEMBER + IS_REFUSED] == 1 {
            groups[first(&*groups, i * MEMBER) + IS_REFUSED] = 1;
        }
    }
    for i in 0..shapes.len() / 2 {
        vessel at = first(&*groups, shapes[i * 2]);
        if groups[at + SHAPE] == UNKNOWN {
            groups[at + SHAPE] = shapes[i * 2 + 1];
        } else if groups[at + SHAPE] != shapes[i * 2 + 1] {
            groups[at + IS_REFUSED] = 1;
        }
    }
    for i in 0..reads.len() / 3 {
        vessel at = first(&*groups, reads[i * 3]);
        if groups[at + SHAPE] == UNKNOWN && (is_copied || small.len() > 0) {
            // The other side of a call gives it its shape.
        } else if groups[at + SHAPE] <= UNKNOWN || part(groups[at + SHAPE], reads[i * 3 + 1]) != reads[i * 3 + 2] {
            groups[at + IS_REFUSED] = 1;
        }
    }
    return locals;
}

/* -------------------------------------------------------------- replacement */

/// The last row of a list, or `mir::NONE`.
rite last(code: &Vec[int], list: int) -> int {
    vessel mut row = list;
    while row != mir::NONE && code[row + mir::NEXT] != mir::NONE {
        row = code[row + mir::NEXT];
    }
    return row;
}

/// A new slot after the last one of its list, which has one of this kind already.
rite add_slot(code: &mut Vec[int], end: int, tissue_kind: int) -> int {
    vessel kind = code[end + mir::KIND];
    vessel number = code[end + mir::NUMBER] + 1;
    vessel row = mir::constant(&mut *code, kind, number);
    code[row + mir::TISSUE] = tissue_kind;
    code[end + mir::NEXT] = row;
    return row;
}

/// Give every member of a list that needs no object a slot for each of its values. What it
/// had before is no longer used, and is no reference.
rite add_parts(code: &mut Vec[int], list: int, from: int, groups: &mut Vec[int], parts: &mut Vec[int]) {
    vessel mut end = last(&*code, list);
    vessel final = end;
    vessel mut row = list;
    vessel mut index = from;
    while row != mir::NONE {
        vessel at = first(&*groups, index);
        if groups[at + IS_REFUSED] == 0 {
            groups[index + PARTS] = parts.len();
            if code[row + mir::TISSUE] == tissues::OPTION {
                end = add_slot(&mut *code, end, tissues::BOOL);
                parts.push(end);
            } else {
                parts.push(mir::NONE);
            }
            for i in 0..FIELDS {
                vessel tissue_kind = part(groups[at + SHAPE], i);
                if tissue_kind == tissues::NOTHING {
                    parts.push(mir::NONE);
                } else {
                    end = add_slot(&mut *code, end, tissue_kind);
                    parts.push(end);
                }
            }
            code[row + mir::TISSUE] = tissues::INT;
        }
        if row == final {
            return;
        }
        index = index + MEMBER;
        row = code[row + mir::NEXT];
    }
}

/// The value that stands for a temporary, if another one does.
rite resolve(code: &Vec[int], instead: &Vec[int], value: int) -> int {
    vessel mut found = value;
    while found != mir::NONE && code[found + mir::KIND] == mir::TEMP && instead[code[found + mir::NUMBER]] != mir::NONE {
        found = instead[code[found + mir::NUMBER]];
    }
    return found;
}

rite stand_for(code: &Vec[int], instead: &mut Vec[int], temporary: int, value: int) {
    if temporary != mir::NONE {
        instead[code[temporary + mir::NUMBER]] = value;
    }
}

/// Put the instructions in the current block that do the same as this one with the values of
/// its options and records, or keep it if it has none.
rite replace_row(code: &mut Vec[int], locals: int, row: int, groups: &Vec[int], parts: &Vec[int], instead: &mut Vec[int]) {
    vessel operation = code[row + mir::OPERATION];
    vessel out = code[row + mir::OUT];
    vessel span = code[row + mir::SPAN];
    vessel mut made = mir::NONE;
    if out != mir::NONE {
        made = groups[member(&*code, locals, out) + PARTS];
    }
    if operation == mir::LOAD || operation == mir::STORE || operation == mir::RELEASE {
        vessel local = groups[member(&*code, locals, code[row + mir::FIRST]) + PARTS];
        if local != mir::NONE {
            if operation == mir::RELEASE {
                return;
            }
            if operation == mir::STORE {
                made = groups[member(&*code, locals, code[row + mir::SECOND]) + PARTS];
            }
            for i in 0..FIELDS + 1 {
                if parts[local + i] == mir::NONE {
                    // A record has no first part.
                } else if operation == mir::LOAD {
                    mir::emit(&mut *code, span, mir::LOAD, parts[made + i], parts[local + i], mir::NONE);
                } else {
                    mir::emit(&mut *code, span, mir::STORE, mir::NONE, parts[local + i], parts[made + i]);
                }
            }
            return;
        }
    }
    vessel number = called(&*code, row);
    vessel mut taken = mir::NONE;
    vessel mut value = mir::NONE;
    if number != mir::NONE && code[row + mir::COUNT] > 0 {
        value = code[row + mir::VALUES];
        if code[value + mir::KIND] == mir::TEMP {
            taken = groups[member(&*code, locals, value) + PARTS];
        }
    }
    vessel found = finder(&*code, row);
    if made == mir::NONE && taken == mir::NONE {
        vessel current = code[mir::CURRENT];
        mir::append(&mut *code, current + mir::INSTRUCTIONS, row);
    } else if found != mir::NONE {
        if operation == mir::CALL {
            code[row + mir::FIRST] = found;
        } else {
            code[row + mir::SECOND] = found;
        }
        code[row + mir::OUT] = parts[made];
        vessel current = code[mir::CURRENT];
        mir::append(&mut *code, current + mir::INSTRUCTIONS, row);
        // Another call would write over the spare place.
        mir::emit(&mut *code, span, mir::SPARE, parts[made + 1], mir::NONE, mir::NONE);
    } else if number == mir::RT_OPTION_NONE || number == mir::RT_OPTION_SOME {
        vessel is_found = mir::constant(&mut *code, mir::BOOL, 0);
        if number == mir::RT_OPTION_SOME {
            code[is_found + mir::NUMBER] = 1;
        }
        stand_for(&*code, &mut *instead, parts[made], is_found);
        for i in 1..FIELDS + 1 {
            vessel own = parts[made + i];
            if own != mir::NONE {
                vessel mut other = value;
                if number == mir::RT_OPTION_NONE {
                    // Nothing reads it, but it must be something.
                    vessel tissue_kind = code[own + mir::TISSUE];
                    other = mir::constant(&mut *code, tissue_kind, 0);
                } else if taken != mir::NONE {
                    other = parts[taken + i];
                }
                stand_for(&*code, &mut *instead, own, other);
            }
        }
    } else if number == mir::RT_OPTION_IS_SOME {
        stand_for(&*code, &mut *instead, out, parts[taken]);
    } else if made != mir::NONE && taken != mir::NONE {
        for i in 1..FIELDS + 1 {
            stand_for(&*code, &mut *instead, parts[made + i], parts[taken + i]);
        }
    } else if number == mir::RT_RECORD_SET {
        vessel field = code[code[row + mir::VALUES + 1] + mir::NUMBER];
        stand_for(&*code, &mut *instead, parts[taken + 1 + field], code[row + mir::VALUES + 2]);
    } else if number == mir::RT_RECORD_GET {
        vessel field = code[code[row + mir::VALUES + 1] + mir::NUMBER];
        stand_for(&*code, &mut *instead, out, parts[taken + 1 + field]);
    } else if number != mir::RT_RECORD_NEW {
        stand_for(&*code, &mut *instead, out, parts[taken + 1]);
    }
}

/// Let every use of a temporary that is gone take the value that stands for it.
rite resolve_all(code: &mut Vec[int], function: int, instead: &Vec[int]) {
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        while row != mir::NONE {
            vessel operation = code[row + mir::OPERATION];
            if operation == mir::STORE || operation == mir::STORE_REF || operation == mir::UNARY {
                code[row + mir::SECOND] = resolve(&*code, instead, code[row + mir::SECOND]);
            } else if operation != mir::STRING {
                for i in 0..code[row + mir::COUNT] {
                    code[row + mir::VALUES + i] = resolve(&*code, instead, code[row + mir::VALUES + i]);
                }
            }
            row = code[row + mir::NEXT];
        }
        code[block + mir::VALUE] = resolve(&*code, instead, code[block + mir::VALUE]);
        block = code[block + mir::NEXT];
    }
}

rite replace_in(code: &mut Vec[int], function: int) {
    vessel mut groups = Vec::new();
    vessel small = Vec::new();
    vessel locals = find_places(&*code, &small, function, false, &mut groups);
    // Zero is no place of a value.
    vessel mut parts = Vec::new();
    parts.push(mir::NONE);
    vessel first_local = code[function + mir::FIRST_LOCAL];
    vessel first_temp = code[function + mir::FIRST_TEMP];
    add_parts(&mut *code, first_local, 0, &mut groups, &mut parts);
    add_parts(&mut *code, first_temp, locals * MEMBER, &mut groups, &mut parts);
    if parts.len() == 1 {
        return;
    }
    vessel mut instead = Vec::new();
    vessel end = last(&*code, first_temp);
    if end != mir::NONE {
        for _ in 0..code[end + mir::NUMBER] + 1 {
            instead.push(mir::NONE);
        }
    }
    vessel mut block = code[function + mir::FIRST_BLOCK];
    while block != mir::NONE {
        vessel mut row = code[block + mir::INSTRUCTIONS];
        code[block + mir::INSTRUCTIONS] = mir::NONE;
        code[block + mir::INSTRUCTIONS + 1] = mir::NONE;
        code[mir::CURRENT] = block;
        while row != mir::NONE {
            vessel next = code[row + mir::NEXT];
            code[row + mir::NEXT] = mir::NONE;
            replace_row(&mut *code, locals, row, &groups, &parts, &mut instead);
            row = next;
        }
        block = code[block + mir::NEXT];
    }
    code[mir::CURRENT] = mir::NONE;
    resolve_all(&mut *code, function, &instead);
}

/// Keep the options and records of every rite that need no object in plain values.
expose rite replace(code: &mut Vec[int]) {
    vessel mut function = code[mir::FUNCTIONS];
    while function != mir::NONE {
        replace_in(&mut *code, function);
        function = code[function + mir::NEXT];
    }
}
