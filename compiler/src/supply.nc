// The calls of the runtime that do the operations of MIR.
//
// A form is the name of a function and its arguments:
//   N   the argument N of the operation; the receiver of an owned operation is 0
//   @N  the same, with a reference of its own
//   #N  the tag of its tissue; #r of the result, and #k and #v of a key and a value
//   ^   the owner itself
//   &   the address of the spare place of the frame, for a second result

graft std::fmt;
graft mir;
graft tissues;

/// How the runtime tells the tissues of values apart.
expose rite tag(tissue_kind: int) -> int {
    if tissues::is_reference(tissue_kind) {
        return match tissues::referent(tissue_kind) {
            1 => 7,
            2 => 12,
            3 => 14,
            4 => 8,
            5 => 9,
            6 => 10,
            _ => 15,
        };
    }
    if tissues::is_collection(tissue_kind) || tissue_kind == tissues::COLLECTION {
        // The runtime counts every handle in the same way, by the kind in its header.
        return tag(tissues::RECORD);
    }
    return match tissue_kind {
        2 => 11,
        3 => 13,
        4 => 2,
        5 => 3,
        6 => 4,
        7 => 5,
        8 => 6,
        _ => 1,
    };
}

rite word(tissue_kind: int) -> str {
    if tissues::is_vector(tissue_kind) {
        return "vector";
    } else if tissues::is_queue(tissue_kind) {
        return "queue";
    } else if tissues::is_set(tissue_kind) || tissues::is_map(tissue_kind) {
        // The runtime keeps a set as a map.
        return "map";
    }
    return tissues::name(tissue_kind);
}

/// The function that reads the value of an owner.
expose rite reader(tissue_kind: int) -> str {
    if tissue_kind < tissues::STR {
        return "read_owned_bits";
    }
    return "read_owned_" ++ word(tissue_kind);
}

/// The operations on vectors have a name for each kind of element. This is the common one.
expose rite plain(intrinsic: int) -> int {
    vessel mut found = intrinsic;
    if found >= mir::RT_STR_VEC_NEW && found <= mir::RT_STR_VEC_SET {
        found = found + mir::RT_TYPED_VEC_NEW - mir::RT_STR_VEC_NEW;
    }
    return match found {
        41 => mir::RT_VEC_NEW,
        42 => mir::RT_VEC_PUSH,
        43 => mir::RT_VEC_GET,
        44 => mir::RT_VEC_POP,
        45 => mir::RT_LEN,
        46 => mir::RT_INDEX,
        47 => mir::RT_VEC_SET,
        other => other,
    };
}

/// Whether the result of an operation is a part of an argument, so that it needs a
/// reference of its own.
expose rite is_lent(intrinsic: int) -> bool {
    vessel found = plain(intrinsic);
    return found == mir::RT_INDEX || found == mir::RT_RECORD_GET || found == mir::RT_OPTION_PAYLOAD || found >= mir::RT_RESULT_PAYLOAD && found <= mir::RT_RESULT_ERROR;
}

/// Whether the result is an element of a vector, which may lose it later.
expose rite is_element(intrinsic: int) -> bool {
    return plain(intrinsic) == mir::RT_INDEX;
}

/// The operation with the same form as one on an owned vector.
expose rite owned_operation(operation: int) -> int {
    return match operation {
        1 => mir::RT_LEN,
        2 => mir::RT_INDEX,
        3 => mir::RT_VEC_GET,
        5 => mir::RT_VEC_POP,
        7 => mir::RT_VEC_FIND,
        8 => mir::RT_VEC_TAKE,
        _ => mir::RT_VEC_SET,
    };
}

/// The form of an owner without a value to start with.
expose rite new_owner(tissue_kind: int) -> str {
    if tissues::is_vector(tissue_kind) {
        return "new_owned_vector #v";
    } else if tissues::is_queue(tissue_kind) {
        return "new_owned_queue #v";
    }
    return "new_owned_map #k #v";
}

/// The form of an operation on a receiver of this tissue.
expose rite form(intrinsic: int, receiver: int) -> str {
    return match plain(intrinsic) {
        1 => fmt::format("print_{} 0", word(receiver)),
        2 => "eprint_str 0",
        3 => "print 0",
        4 => "str_concat 0 1",
        5 => "str_uppercase 0",
        6 => "str_len 0",
        7 => "str_trim 0",
        8 => "str_slice 0 1 2",
        9 => "str_parse 0",
        10 => "str_split 0 1",
        11 => "str_byte_at 0 1",
        12 => fmt::format("display_{} 0", word(receiver)),
        13 => "format_join 0",
        14 => "result_wrap #0 @0",
        15 => "result_wrap #0 @0",
        16 => "result_err @0",
        17 => "result_is_ok 0",
        18 => "result_payload 0 #r",
        19 => "result_payload 0 #r",
        20 => "result_payload 0 #r",
        21 => "result_error 0",
        22 => "read_to_string 0",
        23 => "read_line",
        24 => "read_all",
        25 => "args",
        30 => "own_bits 0",
        31 => "write 0 1",
        32 => equality(receiver),
        33 => "vec_new #v",
        48 => "record_new 0",
        49 => "record_set 0 1 #2 @2",
        50 => "record_get 0 1 #r",
        51 => "vec_push_bits 0 @1",
        52 => "vec_get_tagged 0 1 #v",
        53 => "vec_pop_tagged 0 #v",
        54 => "vec_set 0 1 @2",
        55 => "map_new #k #v",
        56 => "map_insert 0 @1 @2",
        57 => "map_get 0 1 #v",
        58 => "map_len 0",
        59 => "map_new #k #v",
        60 => "set_insert 0 @1",
        61 => "set_contains 0 1",
        62 => "map_len 0",
        63 => "queue_new #v",
        64 => "queue_push 0 @1",
        65 => "queue_pop_tagged 0 #v",
        66 => "queue_peek_tagged 0 #v",
        67 => "queue_len 0",
        68 => "option_wrap #0 @0",
        69 => "option_none",
        70 => "option_is_some 0",
        71 => "option_payload 0 #r",
        72 => "option_payload 0 #r",
        73 => "vec_len 0",
        74 => "vec_index_bits 0 1",
        75 => "write_bytes 0 1",
        76 => "vec_find 0 1 &",
        77 => "vec_take 0 &",
        78 => "map_find 0 1 &",
        79 => "queue_first 0 &",
        80 => "queue_take 0 &",
        81 => "read_bytes 0 1",
        82 => "str_from_bytes 0",
        // What is left makes an owner of a text, a collection or an aggregate.
        _ => fmt::format("own_{} 0", word(receiver)),
    };
}

rite equality(receiver: int) -> str {
    if receiver == tissues::FLOAT || receiver == tissues::STR {
        return fmt::format("assert_eq_{} 0 1", word(receiver));
    }
    return "assert_eq 0 1";
}
