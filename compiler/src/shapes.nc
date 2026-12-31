// The types of the rite that is being lowered, and the tissue that MIR gives them.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft bounds;
graft facts;
graft mir;
graft solver;
graft tissues;
graft tree;
graft types;
graft unsupported;
graft values;

// An instance of a rite: the symbol or the method it comes from, its number, the tome
// whose implementations it prefers, how many callbacks and types it has, the instance
// of the same rite before it, and then the callbacks and the swaps of the types.
expose fossil SOURCE: int = 1;
expose fossil NUMBER: int = 2;
expose fossil WITNESS: int = 3;
expose fossil CALLBACK_COUNT: int = 4;
expose fossil SWAP_COUNT: int = 5;
expose fossil EARLIER: int = 6;
expose fossil DETAILS: int = 7;

/* ---------------------------------------------------------------- concrete types */

// What the instance has in place of a parameter.
rite argument_of(code: &Vec[int], parameter: int) -> int {
    vessel instance = code[mir::INSTANCE];
    vessel first = instance + DETAILS + code[instance + CALLBACK_COUNT];
    for i in 0..code[instance + SWAP_COUNT] {
        if code[first + i * 2] == parameter {
            return code[first + i * 2 + 1];
        }
    }
    return parameter;
}

/// The tome whose implementations count first at a place.
expose rite home(rows: &Vec[int], code: &Vec[int], span: int) -> int {
    vessel witness = code[code[mir::INSTANCE] + WITNESS];
    if witness != arena::NONE {
        return witness;
    }
    return rows[span + arena::PLACE];
}

/// The one implementation of a graft for exactly this receiver, or `NONE`.
expose rite witness(rows: &Vec[int], links: &Map[int, int], bound: int, receiver: int, tome: int) -> int {
    vessel graft_symbol = rows[bound + types::DETAIL];
    vessel mut found = arena::NONE;
    vessel mut count = 0;
    vessel mut near = arena::NONE;
    vessel mut near_count = 0;
    vessel mut row = arena::find(links, graft_symbol + arena::IMPLS_OF, 1);
    while row != arena::NONE {
        if rows[row + bounds::IMPL_RECEIVER] == receiver && rows[row + bounds::IMPL_BOUND] == bound {
            found = row;
            count = count + 1;
            if rows[row + arena::PLACE] == tome {
                near = row;
                near_count = near_count + 1;
            }
        }
        row = rows[row + bounds::IMPL_EARLIER];
    }
    if near_count == 1 {
        return near;
    } else if near_count == 0 && count == 1 {
        return found;
    }
    return arena::NONE;
}

/// A type with what the instance has for each parameter and projection.
expose rite apply(rows: &mut Vec[int], links: &mut Map[int, int], code: &Vec[int], ty: int, tome: int) -> int {
    if rows[ty + types::GENERIC] == 0 {
        return ty;
    } else if rows[ty] == types::PARAMETER {
        return argument_of(code, ty);
    }
    vessel mut parts = facts::parts_of(&*rows, ty);
    for i in 0..parts.len() {
        parts[i] = apply(&mut *rows, &mut *links, code, parts[i], tome);
    }
    vessel made = types::rebuild(&mut *rows, &mut *links, ty, &parts);
    if rows[made] != types::PROJECTION {
        return made;
    }
    vessel mut arguments = Vec::new();
    for i in 1..parts.len() {
        arguments.push(parts[i]);
    }
    vessel graft_symbol = rows[made + types::DETAIL];
    vessel bound = types::make(&mut *rows, &mut *links, types::GRAFT_BOUND, graft_symbol, 0, &arguments);
    vessel implementation = witness(&*rows, &*links, bound, parts[0], tome);
    if implementation == arena::NONE {
        return made;
    }
    vessel associated = arena::find(&*links, implementation + bounds::ASSOCIATED_OF, rows[made + types::NAME]);
    if associated == types::NONE {
        return made;
    }
    return associated;
}

/// Put a swap in the order of its parameters. A later one replaces it.
rite add_swap(swaps: &mut Vec[int], parameter: int, ty: int) {
    vessel mut at = 0;
    while at < swaps.len() && swaps[at] < parameter {
        at = at + 2;
    }
    if at < swaps.len() && swaps[at] == parameter {
        swaps[at + 1] = ty;
        return;
    }
    swaps.push(parameter);
    swaps.push(ty);
    vessel mut last = swaps.len() - 2;
    while last > at {
        vessel moved = swaps[last - 2];
        vessel moved_type = swaps[last - 1];
        swaps[last] = moved;
        swaps[last + 1] = moved_type;
        last = last - 2;
    }
    swaps[at] = parameter;
    swaps[at + 1] = ty;
}

/// Find what stands in an actual type where a template has its parameters.
expose rite collect(rows: &Vec[int], template: int, actual: int, swaps: &mut Vec[int]) {
    if rows[template + types::GENERIC] == 0 {
        return;
    } else if rows[template] == types::PARAMETER {
        add_swap(&mut *swaps, template, actual);
        return;
    }
    for i in 0..rows[template + types::COUNT] {
        if i < rows[actual + types::COUNT] {
            collect(rows, rows[template + types::PARTS + i], rows[actual + types::PARTS + i], &mut *swaps);
        }
    }
}

/// Take the parts of a type from the ones left. What is left after it is below zero
/// when there were too few.
expose rite spend(rows: &Vec[int], ty: int, left: int) -> int {
    vessel mut rest = left - 1;
    for i in 0..rows[ty + types::COUNT] {
        if rest < 0 {
            return rest;
        }
        rest = spend(rows, rows[ty + types::PARTS + i], rest);
    }
    return rest;
}

/* ----------------------------------------------------------------------- tissues */

expose rite is_shared(rows: &Vec[int], ty: int) -> bool {
    return rows[ty] == types::REF && rows[ty + types::DETAIL] == 0;
}

expose rite is_exclusive(rows: &Vec[int], ty: int) -> bool {
    return rows[ty] == types::REF && rows[ty + types::DETAIL] == 1;
}

expose rite is_integer(rows: &Vec[int], ty: int) -> bool {
    return rows[ty] == types::INT || rows[ty] == types::PARAMETER;
}

rite leaf(sort: int) -> int {
    if sort == types::INT || sort == types::PARAMETER {
        return tissues::INT;
    } else if sort == types::FLOAT {
        return tissues::FLOAT;
    } else if sort == types::CHAR {
        return tissues::CHAR;
    } else if sort == types::BOOL {
        return tissues::BOOL;
    } else if sort == types::STR {
        return tissues::STR;
    } else if sort == types::NAMED {
        return tissues::RECORD;
    }
    return tissues::NOTHING;
}

/// How MIR holds a value of a type.
expose rite scalar(rows: &Vec[int], code: &mut Vec[int], ty: int, span: int) -> Option[int] {
    vessel sort = rows[ty];
    vessel simple = leaf(sort);
    if simple != tissues::NOTHING {
        return Some(simple);
    } else if sort == types::VOID {
        return Some(tissues::INT);
    } else if sort == types::RESULT {
        return Some(tissues::RESULT);
    } else if sort == types::OWNED {
        vessel owner = tissues::owner_of(scalar(rows, &mut *code, rows[ty + types::PARTS], span)?);
        return known(&mut *code, owner, unsupported::OWNED, ty, span);
    } else if sort == types::OPTION {
        vessel item = rows[ty + types::PARTS];
        if rows[item] == types::VAR || is_payload(rows, &mut *code, item, span) {
            return Some(tissues::OPTION);
        }
    } else if sort == types::MAP || sort == types::SET || sort == types::QUEUE {
        return collection(rows, &mut *code, ty, span);
    } else if sort == types::ARRAY || sort == types::SLICE || sort == types::VEC {
        vessel item = rows[ty + types::PARTS];
        if sort == types::ARRAY && is_exclusive(rows, item) {
            scalar(rows, &mut *code, item, span)?;
            return Some(tissues::LOCAL_RECORD);
        }
        return vector(rows, &mut *code, ty, span);
    } else if sort == types::TUPLE {
        return tuple(rows, &mut *code, ty, span);
    } else if sort == types::REF {
        vessel inner = scalar(rows, &mut *code, rows[ty + types::PARTS], span)?;
        if is_exclusive(rows, ty) {
            return known(&mut *code, tissues::reference_to(inner), unsupported::MUTABLE, ty, span);
        } else if tissues::is_owner(inner) {
            return Some(tissues::owned_value(inner));
        } else if inner == tissues::LOCAL_RECORD || tissues::is_reference(inner) {
            return mir::fail(&mut *code, span, unsupported::BORROWED, ty);
        }
        return Some(inner);
    }
    return mir::fail(&mut *code, span, unsupported::TISSUE, ty);
}

rite known(code: &mut Vec[int], found: int, fault: int, ty: int, span: int) -> Option[int] {
    if found == tissues::NOTHING {
        return mir::fail(&mut *code, span, fault, ty);
    }
    return Some(found);
}

rite collection(rows: &Vec[int], code: &mut Vec[int], ty: int, span: int) -> Option[int] {
    vessel sort = rows[ty];
    vessel first = rows[ty + types::PARTS];
    if rows[first] == types::REF || sort == types::MAP && rows[rows[ty + types::PARTS + 1]] == types::REF {
        return mir::fail(&mut *code, span, unsupported::TISSUE, ty);
    }
    vessel key = scalar(rows, &mut *code, first, span)?;
    if sort == types::MAP {
        vessel value = scalar(rows, &mut *code, rows[ty + types::PARTS + 1], span)?;
        return known(&mut *code, tissues::map(key, value), unsupported::MAP, ty, span);
    } else if sort == types::SET {
        return known(&mut *code, tissues::set(key), unsupported::SET, ty, span);
    } else if !tissues::is_payload(key) {
        return mir::fail(&mut *code, span, unsupported::QUEUE, ty);
    }
    return Some(tissues::QUEUE + tissues::held_in(key));
}

rite vector(rows: &Vec[int], code: &mut Vec[int], ty: int, span: int) -> Option[int] {
    vessel mut item = rows[ty + types::PARTS];
    if rows[ty] != types::VEC && is_shared(rows, item) {
        vessel sort = rows[rows[item + types::PARTS]];
        if sort == types::INT || sort == types::FLOAT || sort == types::CHAR || sort == types::BOOL || sort == types::STR {
            item = rows[item + types::PARTS];
        }
    }
    if rows[item] == types::REF || !is_payload(rows, &mut *code, item, span) {
        return mir::fail(&mut *code, span, unsupported::COLLECTION, ty);
    }
    return Some(tissues::VECTOR + tissues::held_in(scalar(rows, &mut *code, item, span)?));
}

/// What an element of a vector is when it comes out. An element that is a collection has
/// the tissue of that one, which only the type of the vector tells.
expose rite element(rows: &Vec[int], code: &mut Vec[int], ty: int, held_as: int, span: int) -> Option[int] {
    vessel item = tissues::element(held_as);
    if item != tissues::COLLECTION {
        return Some(item);
    }
    vessel mut inner = ty;
    while rows[inner] == types::REF || rows[inner] == types::OWNED {
        inner = rows[inner + types::PARTS];
    }
    return scalar(rows, &mut *code, rows[inner + types::PARTS], span);
}

rite tuple(rows: &Vec[int], code: &mut Vec[int], ty: int, span: int) -> Option[int] {
    vessel mut made = tissues::RECORD;
    for i in 0..rows[ty + types::COUNT] {
        vessel item = rows[ty + types::PARTS + i];
        if is_exclusive(rows, item) {
            made = tissues::LOCAL_RECORD;
        }
        part(rows, &mut *code, item, span)?;
    }
    return Some(made);
}

/// How a record holds an element of a tuple.
expose rite part(rows: &Vec[int], code: &mut Vec[int], ty: int, span: int) -> Option[int] {
    if is_exclusive(rows, ty) {
        return scalar(rows, &mut *code, ty, span);
    }
    return payload(rows, &mut *code, ty, span);
}

rite is_payload(rows: &Vec[int], code: &mut Vec[int], ty: int, span: int) -> bool {
    return match payload(rows, &mut *code, ty, span) {
        Some(_) => true,
        None => false,
    };
}

/// How an `Option`, a `Result` or an element holds a value.
expose rite payload(rows: &Vec[int], code: &mut Vec[int], ty: int, span: int) -> Option[int] {
    vessel found = scalar(rows, &mut *code, ty, span)?;
    if !tissues::is_payload(found) {
        return mir::fail(&mut *code, span, unsupported::PAYLOAD, ty);
    }
    return Some(found);
}

rite is_collection(sort: int) -> bool {
    return sort == types::VEC || sort == types::MAP || sort == types::SET || sort == types::QUEUE;
}

/// How a record holds a field.
expose rite field(rows: &Vec[int], code: &mut Vec[int], ty: int, span: int) -> Option[int] {
    vessel sort = rows[ty];
    vessel simple = leaf(sort);
    if simple != tissues::NOTHING {
        return Some(simple);
    } else if is_exclusive(rows, ty) {
        return scalar(rows, &mut *code, ty, span);
    } else if sort == types::OPTION || sort == types::RESULT || sort == types::TUPLE || sort == types::REF || is_collection(sort) {
        return payload(rows, &mut *code, ty, span);
    }
    return mir::fail(&mut *code, span, unsupported::FIELD, ty);
}

/* ----------------------------------------------------------------------- records */

/// Add the name and the type of each field of a tissue, in order.
rite fields_of(rows: &mut Vec[int], links: &mut Map[int, int], ty: int, fields: &mut Vec[int]) -> bool {
    if rows[ty] != types::NAMED {
        return false;
    }
    vessel symbol = rows[ty + types::DETAIL];
    if rows[symbol + arena::SORT] != tree::TISSUE || rows[symbol + arena::KNOWN] == 0 {
        return false;
    }
    vessel arguments = facts::parts_of(&*rows, ty);
    vessel swaps = facts::generic_swaps(&mut *rows, &mut *links, symbol, &arguments);
    vessel mut row = rows[symbol + arena::FIELDS];
    while row != arena::NONE {
        fields.push(rows[row + arena::NAME]);
        vessel written = rows[row + values::FIELD_TYPE];
        vessel plain = solver::normalize(&mut *rows, &mut *links, written);
        fields.push(types::substitute(&mut *rows, &mut *links, plain, &swaps));
        row = rows[row + arena::NEXT];
    }
    return true;
}

/// The fields of the record below a type, when MIR can hold them all.
expose rite record_fields(rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], ty: int, span: int, fields: &mut Vec[int]) -> Option[int] {
    vessel inner = facts::beneath(&*rows, ty);
    if !fields_of(&mut *rows, &mut *links, inner, &mut *fields) {
        return mir::fail(&mut *code, span, unsupported::NOT_RECORD, ty);
    }
    for i in 0..fields.len() / 2 {
        field(&*rows, &mut *code, fields[i * 2 + 1], span)?;
    }
    return Some(fields.len() / 2);
}

/// How a slot holds a value of a type. A record with a mutable reference stays local.
rite value(rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], ty: int, span: int) -> Option[int] {
    vessel mut fields = Vec::new();
    if fields_of(&mut *rows, &mut *links, ty, &mut fields) {
        for i in 0..fields.len() / 2 {
            if is_exclusive(&*rows, fields[i * 2 + 1]) {
                return Some(tissues::LOCAL_RECORD);
            }
        }
    }
    return scalar(&*rows, &mut *code, ty, span);
}

/// How a call gives a value of a type, which is `NOTHING` for `void`.
expose rite outcome(rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], ty: int, span: int) -> Option[int] {
    if rows[ty] == types::VOID {
        return Some(tissues::NOTHING);
    }
    return value(&mut *rows, &mut *links, &mut *code, ty, span);
}

/// How a slot holds a local.
expose rite held(rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], ty: int, span: int) -> Option[int] {
    return value(&mut *rows, &mut *links, &mut *code, ty, span);
}
