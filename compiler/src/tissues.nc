// The kinds of values that MIR tells apart, as integers.
//
// Simple values are 1 to 8. Collections come after them, by what they hold, and then
// owners and mutable references, by what they own or refer to.

graft std::fmt;

/// The result of a rite that returns nothing.
expose fossil NOTHING: int = 0;
expose fossil INT: int = 1;
expose fossil FLOAT: int = 2;
expose fossil CHAR: int = 3;
expose fossil BOOL: int = 4;
expose fossil STR: int = 5;
expose fossil RECORD: int = 6;
expose fossil OPTION: int = 7;
expose fossil RESULT: int = 8;
/// A record that holds mutable references, so it cannot leave its rite.
expose fossil LOCAL_RECORD: int = 9;
/// Two floats that one register has. Only `lanes` makes these.
expose fossil PAIR: int = 10;
/// Any collection, as what another one holds. Only such an element has this tissue: the
/// value that comes out of it has the tissue of its own collection.
expose fossil COLLECTION: int = 11;

expose fossil VECTOR: int = 16;
expose fossil SET: int = 32;
expose fossil QUEUE: int = 48;
expose fossil MAP: int = 64;
fossil OWNER: int = 256;
fossil REFERENCE: int = 512;

/// Whether a record, an `Option` or a collection can hold a value.
expose rite is_payload(tissue_kind: int) -> bool {
    return tissue_kind >= INT && tissue_kind <= RESULT || is_collection(tissue_kind);
}

rite is_key(tissue_kind: int) -> bool {
    return tissue_kind == INT || tissue_kind == BOOL || tissue_kind == CHAR || tissue_kind == STR;
}

expose rite is_vector(tissue_kind: int) -> bool {
    return tissue_kind > VECTOR && tissue_kind < SET;
}

expose rite is_set(tissue_kind: int) -> bool {
    return tissue_kind > SET && tissue_kind < QUEUE;
}

expose rite is_queue(tissue_kind: int) -> bool {
    return tissue_kind > QUEUE && tissue_kind < MAP;
}

expose rite is_map(tissue_kind: int) -> bool {
    return tissue_kind > MAP && tissue_kind < OWNER;
}

/// Whether this is a vector, a map, a set or a queue that no `~` owns.
expose rite is_collection(tissue_kind: int) -> bool {
    return tissue_kind > VECTOR && tissue_kind < OWNER;
}

/// What a collection of values of this tissue has as its element.
expose rite held_in(tissue_kind: int) -> int {
    if is_collection(tissue_kind) {
        return COLLECTION;
    }
    return tissue_kind;
}

/// What a vector holds.
expose rite element(tissue_kind: int) -> int {
    return tissue_kind - VECTOR;
}

/// What a collection finds its values by.
expose rite key(tissue_kind: int) -> int {
    if is_set(tissue_kind) {
        return tissue_kind - SET;
    }
    return (tissue_kind - MAP) / 16;
}

/// What a collection holds, which is an integer for each value of a set.
expose rite value(tissue_kind: int) -> int {
    if is_vector(tissue_kind) {
        return element(tissue_kind);
    } else if is_queue(tissue_kind) {
        return tissue_kind - QUEUE;
    } else if is_map(tissue_kind) {
        return (tissue_kind - MAP) % 16;
    }
    return INT;
}

/// The tissue of a set or a map, or `NOTHING` when its parts do not fit one.
expose rite set(key: int) -> int {
    if is_key(key) {
        return SET + key;
    }
    return NOTHING;
}

expose rite map(key: int, value: int) -> int {
    if is_key(key) && is_payload(value) {
        return MAP + key * 16 + held_in(value);
    }
    return NOTHING;
}

expose rite is_owner(tissue_kind: int) -> bool {
    return tissue_kind > OWNER && tissue_kind < REFERENCE;
}

/// What an owner owns.
expose rite owned_value(tissue_kind: int) -> int {
    return tissue_kind - OWNER;
}

/// The owner of a value, or `NOTHING`.
expose rite owner_of(tissue_kind: int) -> int {
    if is_payload(tissue_kind) {
        return tissue_kind + OWNER;
    }
    return NOTHING;
}

expose rite is_reference(tissue_kind: int) -> bool {
    return tissue_kind > REFERENCE;
}

/// What a mutable reference refers to.
expose rite referent(tissue_kind: int) -> int {
    return tissue_kind - REFERENCE;
}

/// The mutable reference to a value or to the owner of a collection, or `NOTHING`.
expose rite reference_to(tissue_kind: int) -> int {
    if tissue_kind >= INT && tissue_kind <= RECORD || is_collection(tissue_kind) || is_owner(tissue_kind) && is_collection(owned_value(tissue_kind)) {
        return tissue_kind + REFERENCE;
    }
    return NOTHING;
}

/// Whether a value is a handle whose uses are counted.
expose rite is_counted(tissue_kind: int) -> bool {
    return tissue_kind >= STR && tissue_kind < OWNER && tissue_kind != PAIR;
}

rite payload_name(tissue_kind: int) -> str {
    return match tissue_kind {
        0 => "void",
        1 => "int",
        2 => "float",
        3 => "char",
        4 => "bool",
        5 => "str",
        6 => "record",
        7 => "option",
        8 => "result",
        11 => "collection",
        _ => "local_record",
    };
}

rite collection_name(tissue_kind: int) -> str {
    if is_vector(tissue_kind) {
        if element(tissue_kind) == INT {
            return "handle";
        }
        return payload_name(element(tissue_kind)) ++ "_vec";
    } else if is_set(tissue_kind) {
        if tissue_kind - SET == INT {
            return "set";
        }
        return "set:" ++ payload_name(tissue_kind - SET);
    } else if is_queue(tissue_kind) {
        if tissue_kind - QUEUE == INT {
            return "queue";
        }
        return "queue:" ++ payload_name(tissue_kind - QUEUE);
    }
    if key(tissue_kind) == STR && value(tissue_kind) == INT {
        return "map";
    }
    return fmt::format("map:{}:{}", payload_name(key(tissue_kind)), payload_name(value(tissue_kind)));
}

/// The text of a tissue in MIR.
expose rite name(tissue_kind: int) -> str {
    if is_reference(tissue_kind) {
        vessel inner = referent(tissue_kind);
        if inner <= RECORD {
            return fmt::format("mut_{}_ref", payload_name(inner));
        }
        return "mut_ref:" ++ name(inner);
    } else if is_owner(tissue_kind) {
        vessel inner = owned_value(tissue_kind);
        if inner == VECTOR + INT {
            return "owned_vec";
        } else if inner < SET {
            return "owned_" ++ name(inner);
        }
        return "owned:" ++ name(inner);
    } else if tissue_kind > VECTOR {
        return collection_name(tissue_kind);
    }
    return payload_name(tissue_kind);
}
