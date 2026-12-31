// The types of names, fields, elements and builtin methods.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft bounds;
graft facts;
graft faults;
graft names;
graft pairs;
graft solver;
graft tree;
graft types;

/// The type of a field, after its place and name.
expose fossil FIELD_TYPE: int = 6;

rite function(rows: &mut Vec[int], links: &mut Map[int, int], parameter: int, result: int) -> int {
    return types::two(&mut *rows, &mut *links, types::FUNCTION, parameter, result);
}

rite supplier(rows: &mut Vec[int], links: &mut Map[int, int], result: int) -> int {
    return types::one(&mut *rows, &mut *links, types::FUNCTION, result);
}

/// The type of `Some`, `None`, `Ok` or `Err`.
expose rite builtin_variant(rows: &mut Vec[int], links: &mut Map[int, int], name: int) -> int {
    vessel first = solver::fresh(&mut *rows);
    if name == names::NOTHING || name == names::SOME {
        vessel option = types::one(&mut *rows, &mut *links, types::OPTION, first);
        if name == names::NOTHING {
            return option;
        }
        return function(&mut *rows, &mut *links, first, option);
    }
    vessel other = solver::fresh(&mut *rows);
    vessel mut result = types::NONE;
    if name == names::OK {
        result = types::two(&mut *rows, &mut *links, types::RESULT, first, other);
    } else {
        result = types::two(&mut *rows, &mut *links, types::RESULT, other, first);
    }
    return function(&mut *rows, &mut *links, first, result);
}

/// The type of a variant of an enum, or `NONE`.
expose rite variant(rows: &mut Vec[int], links: &mut Map[int, int], row: int, span: int) -> int {
    vessel owner = rows[row + arena::ENUM];
    if rows[owner + arena::KNOWN] == 0 {
        return facts::defer(&mut *rows, span);
    }
    vessel arguments = facts::fresh_arguments(&mut *rows, owner);
    vessel swaps = facts::generic_swaps(&mut *rows, &mut *links, owner, &arguments);
    vessel result = types::make(&mut *rows, &mut *links, types::NAMED, owner, 0, &arguments);
    vessel payload = rows[row + arena::PAYLOAD];
    if rows[payload + types::COUNT] == 0 {
        return result;
    }
    vessel filled = types::substitute(&mut *rows, &mut *links, payload, &swaps);
    vessel mut parts = facts::parts_of(&*rows, filled);
    parts.push(result);
    return types::make(&mut *rows, &mut *links, types::FUNCTION, 0, 0, &parts);
}

rite result_of(rows: &mut Vec[int], links: &mut Map[int, int], value: int) -> int {
    vessel text = types::leaf(&*rows, types::STR);
    return types::two(&mut *rows, &mut *links, types::RESULT, value, text);
}

/// The type of something that the compiler supplies, or `NONE`.
expose rite builtin(rows: &mut Vec[int], links: &mut Map[int, int], name: int, span: int) -> int {
    vessel text = types::leaf(&*rows, types::STR);
    vessel nothing = types::leaf(&*rows, types::VOID);
    if name == names::SOME || name == names::NOTHING || name == names::OK || name == names::ERR {
        return builtin_variant(&mut *rows, &mut *links, name);
    } else if name == names::PANIC {
        vessel never = types::leaf(&*rows, types::NEVER);
        return function(&mut *rows, &mut *links, text, never);
    } else if name == names::FORMAT {
        return facts::refuse(&mut *rows, span, faults::FORMAT_VALUE, 0, 0, arena::NONE);
    } else if name == names::ASSERT_EQ {
        vessel operand = solver::fresh(&mut *rows);
        vessel comparable = bounds::builtin(&mut *rows, &mut *links, names::EQ);
        facts::owe(&mut *rows, arena::OBLIGATIONS, arena::OBLIGATION, span, operand, comparable);
        vessel mut parts = Vec::new();
        parts.push(operand);
        parts.push(operand);
        parts.push(nothing);
        return types::make(&mut *rows, &mut *links, types::FUNCTION, 0, 0, &parts);
    } else if name == names::PRINTLN || name == names::EPRINTLN || name == names::PRINT {
        vessel shown = solver::fresh(&mut *rows);
        return function(&mut *rows, &mut *links, shown, nothing);
    } else if name == names::DISPLAY {
        vessel shown = solver::fresh(&mut *rows);
        return function(&mut *rows, &mut *links, shown, text);
    } else if name == names::READ_LINE || name == names::READ_ALL {
        vessel read = result_of(&mut *rows, &mut *links, text);
        return supplier(&mut *rows, &mut *links, read);
    } else if name == names::READ_TO_STRING {
        vessel read = result_of(&mut *rows, &mut *links, text);
        return function(&mut *rows, &mut *links, text, read);
    } else if name == names::FROM_BYTES {
        vessel number = types::leaf(&*rows, types::INT);
        vessel numbers = types::one(&mut *rows, &mut *links, types::VEC, number);
        vessel bytes = types::reference(&mut *rows, &mut *links, numbers, 0);
        vessel made = result_of(&mut *rows, &mut *links, text);
        return function(&mut *rows, &mut *links, bytes, made);
    } else if name == names::ARGS {
        vessel all = types::one(&mut *rows, &mut *links, types::VEC, text);
        return supplier(&mut *rows, &mut *links, all);
    } else if name == names::WRITE || name == names::WRITE_BYTES || name == names::READ_BYTES {
        vessel mut content = text;
        if name != names::WRITE {
            vessel number = types::leaf(&*rows, types::INT);
            vessel numbers = types::one(&mut *rows, &mut *links, types::VEC, number);
            // Only reading changes the vector.
            vessel is_mutable = if name == names::READ_BYTES {
                1
            } else {
                0
            };
            content = types::reference(&mut *rows, &mut *links, numbers, is_mutable);
        }
        vessel written = result_of(&mut *rows, &mut *links, nothing);
        vessel mut parts = Vec::new();
        parts.push(text);
        parts.push(content);
        parts.push(written);
        return types::make(&mut *rows, &mut *links, types::FUNCTION, 0, 0, &parts);
    } else if name == names::VEC_NEW || name == names::SET_NEW || name == names::QUEUE_NEW {
        vessel item = solver::fresh(&mut *rows);
        vessel mut sort = types::VEC;
        if name == names::SET_NEW {
            sort = types::SET;
        } else if name == names::QUEUE_NEW {
            sort = types::QUEUE;
        }
        vessel collection = types::one(&mut *rows, &mut *links, sort, item);
        return supplier(&mut *rows, &mut *links, collection);
    } else if name == names::MAP_NEW {
        vessel key = solver::fresh(&mut *rows);
        vessel value = solver::fresh(&mut *rows);
        vessel map = types::two(&mut *rows, &mut *links, types::MAP, key, value);
        return supplier(&mut *rows, &mut *links, map);
    } else if name == names::PULSE {
        vessel item = solver::fresh(&mut *rows);
        vessel pulse = types::one(&mut *rows, &mut *links, types::PULSE, item);
        return function(&mut *rows, &mut *links, item, pulse);
    } else if name == names::UI_SPAWN {
        vessel handler = supplier(&mut *rows, &mut *links, nothing);
        return function(&mut *rows, &mut *links, handler, nothing);
    } else if name == names::UI_SHOW {
        vessel shown = types::leaf(&*rows, types::SURFACE);
        return function(&mut *rows, &mut *links, shown, nothing);
    }
    return facts::defer(&mut *rows, span);
}

// Ask for the bounds of the generics that a use replaces, in the order of their names.
rite owe_bounds(rows: &mut Vec[int], links: &mut Map[int, int], symbol: int, swaps: &Vec[int], span: int) {
    vessel count = swaps.len() / 2;
    vessel mut last = -1;
    for _ in 0..count {
        vessel mut next = -1;
        vessel mut next_rank = 0;
        for i in 0..count {
            vessel rank = rows[rows[arena::RANKS] + rows[swaps[i * 2] + types::NAME]];
            if rank > last && (next == -1 || rank <= next_rank) {
                next = i;
                next_rank = rank;
            }
        }
        if next == -1 {
            return;
        }
        last = next_rank;
        vessel bound = bounds::bound_of(&*links, symbol, rows[swaps[next * 2] + types::NAME]);
        if bound != arena::NONE {
            vessel needed = types::substitute(&mut *rows, &mut *links, bound, swaps);
            facts::owe(&mut *rows, arena::OBLIGATIONS, arena::OBLIGATION, span, swaps[next * 2 + 1], needed);
        }
    }
}

/// The type of one use of an item, or `NONE`.
expose rite item(rows: &mut Vec[int], links: &mut Map[int, int], symbol: int, span: int) -> int {
    vessel ty = rows[symbol + arena::TYPE];
    if ty == types::NONE || rows[symbol + arena::SORT] == arena::LOCAL {
        return facts::defer(&mut *rows, span);
    }
    if facts::generic_count(&*rows, symbol) == 0 {
        return ty;
    }
    vessel arguments = facts::fresh_arguments(&mut *rows, symbol);
    vessel swaps = facts::generic_swaps(&mut *rows, &mut *links, symbol, &arguments);
    owe_bounds(&mut *rows, &mut *links, symbol, &swaps, span);
    vessel used = types::substitute(&mut *rows, &mut *links, ty, &swaps);
    return pairs::open_projections(&mut *rows, &mut *links, used, span);
}

/* ---------------------------------------------------------------------- fields */

/// The field of a tissue by its name, or `NONE`.
expose rite field(rows: &mut Vec[int], links: &Map[int, int], symbol: int, name: int, span: int) -> int {
    if rows[symbol + arena::SORT] != tree::TISSUE || rows[symbol + arena::KNOWN] == 0 {
        return facts::defer(&mut *rows, span);
    }
    vessel found = arena::find(links, symbol + arena::FIELDS_OF, name);
    if found == arena::NONE {
        vessel owner = rows[symbol + arena::NAME];
        return facts::refuse(&mut *rows, span, faults::UNKNOWN_FIELD, name, owner, symbol);
    }
    return found;
}

/// The type of a field in a type without solved variables, or `NONE`.
expose rite field_type(rows: &mut Vec[int], links: &mut Map[int, int], base: int, name: int, span: int) -> int {
    vessel kind = rows[base];
    if kind == types::VAR || kind == types::PARAMETER {
        return facts::defer(&mut *rows, span);
    }
    if kind != types::NAMED {
        return facts::refuse(&mut *rows, span, faults::NO_FIELD, base, name, arena::NONE);
    }
    vessel symbol = rows[base + types::DETAIL];
    vessel found = field(&mut *rows, &*links, symbol, name, span);
    if found == arena::NONE {
        return types::NONE;
    }
    vessel arguments = facts::parts_of(&*rows, base);
    vessel swaps = facts::generic_swaps(&mut *rows, &mut *links, symbol, &arguments);
    vessel ty = rows[found + FIELD_TYPE];
    return types::substitute(&mut *rows, &mut *links, ty, &swaps);
}

/* -------------------------------------------------------------------- elements */

/// The type of an element, or of a slice for an index that is a range.
expose rite element(rows: &mut Vec[int], links: &mut Map[int, int], base: int, index: int, span: int) -> int {
    vessel ty = solver::normalize(&mut *rows, &mut *links, base);
    vessel kind = rows[ty];
    if kind == types::VAR {
        return facts::defer(&mut *rows, span);
    }
    if kind != types::ARRAY && kind != types::VEC && kind != types::SLICE {
        return facts::refuse(&mut *rows, span, faults::NOT_INDEXED, ty, 0, arena::NONE);
    }
    vessel inner = rows[ty + types::PARTS];
    if rows[solver::head(&*rows, index)] == types::RANGE {
        return types::one(&mut *rows, &mut *links, types::SLICE, inner);
    }
    vessel int_type = types::leaf(&*rows, types::INT);
    if !pairs::check(&mut *rows, &mut *links, int_type, index, span, arena::NONE) {
        return types::NONE;
    }
    return inner;
}

/// What a `for` over a type gives, or `NONE`.
expose rite iterated(rows: &mut Vec[int], links: &mut Map[int, int], iterable: int, span: int) -> int {
    vessel ty = solver::normalize(&mut *rows, &mut *links, iterable);
    vessel kind = rows[ty];
    if kind == types::RANGE || kind == types::ARRAY || kind == types::VEC || kind == types::SLICE {
        return rows[ty + types::PARTS];
    }
    if kind != types::REF {
        return bounds::iterator_item(&mut *rows, &mut *links, ty, span);
    }
    vessel inner = rows[ty + types::PARTS];
    if rows[inner] != types::ARRAY && rows[inner] != types::SLICE && rows[inner] != types::VEC {
        return facts::defer(&mut *rows, span);
    }
    vessel item = rows[inner + types::PARTS];
    vessel mutable = rows[ty + types::DETAIL];
    return types::reference(&mut *rows, &mut *links, item, mutable);
}

/* ------------------------------------------------------------- builtin methods */

rite borrowed(rows: &mut Vec[int], links: &mut Map[int, int], item: int) -> int {
    vessel shared = types::reference(&mut *rows, &mut *links, item, 0);
    return types::one(&mut *rows, &mut *links, types::OPTION, shared);
}

rite text_method(rows: &mut Vec[int], links: &mut Map[int, int], name: int) -> int {
    vessel text = types::leaf(&*rows, types::STR);
    vessel int_type = types::leaf(&*rows, types::INT);
    if name == names::UPPERCASE || name == names::TRIM {
        return supplier(&mut *rows, &mut *links, text);
    } else if name == names::PARSE {
        vessel parsed = types::one(&mut *rows, &mut *links, types::OPTION, int_type);
        return supplier(&mut *rows, &mut *links, parsed);
    } else if name == names::SPLIT {
        vessel pieces = types::one(&mut *rows, &mut *links, types::VEC, text);
        return function(&mut *rows, &mut *links, text, pieces);
    } else if name == names::BYTE_AT {
        vessel byte = types::one(&mut *rows, &mut *links, types::OPTION, int_type);
        return function(&mut *rows, &mut *links, int_type, byte);
    } else if name == names::SLICE {
        vessel piece = types::one(&mut *rows, &mut *links, types::OPTION, text);
        vessel mut parts = Vec::new();
        parts.push(int_type);
        parts.push(int_type);
        parts.push(piece);
        return types::make(&mut *rows, &mut *links, types::FUNCTION, 0, 0, &parts);
    }
    return types::NONE;
}

/// The type of a method of a collection, a text or a number without its receiver, or `NONE`,
/// and whether it changes the receiver.
expose rite builtin_method(rows: &mut Vec[int], links: &mut Map[int, int], receiver: int, name: int) -> (int, bool) {
    vessel kind = rows[receiver];
    if kind == types::INT && name == names::TO_FLOAT {
        vessel float_type = types::leaf(&*rows, types::FLOAT);
        return (supplier(&mut *rows, &mut *links, float_type), false);
    } else if kind == types::FLOAT && name == names::TO_INT {
        vessel whole = types::leaf(&*rows, types::INT);
        return (supplier(&mut *rows, &mut *links, whole), false);
    }
    if kind != types::STR && kind != types::VEC && kind != types::MAP && kind != types::SET && kind != types::QUEUE {
        return (types::NONE, false);
    }
    vessel bool_type = types::leaf(&*rows, types::BOOL);
    vessel int_type = types::leaf(&*rows, types::INT);
    vessel nothing = types::leaf(&*rows, types::VOID);
    if name == names::LEN {
        return (supplier(&mut *rows, &mut *links, int_type), false);
    } else if name == names::IS_EMPTY {
        return (supplier(&mut *rows, &mut *links, bool_type), false);
    } else if kind == types::STR {
        return (text_method(&mut *rows, &mut *links, name), false);
    }
    vessel first = rows[receiver + types::PARTS];
    vessel is_line = kind == types::VEC || kind == types::QUEUE;
    if is_line && name == names::PUSH {
        return (function(&mut *rows, &mut *links, first, nothing), true);
    } else if is_line && name == names::POP {
        vessel popped = types::one(&mut *rows, &mut *links, types::OPTION, first);
        return (supplier(&mut *rows, &mut *links, popped), true);
    } else if kind == types::VEC && name == names::GET {
        vessel found = borrowed(&mut *rows, &mut *links, first);
        return (function(&mut *rows, &mut *links, int_type, found), false);
    } else if kind == types::MAP && name == names::GET {
        vessel value = rows[receiver + types::PARTS + 1];
        vessel found = borrowed(&mut *rows, &mut *links, value);
        return (function(&mut *rows, &mut *links, first, found), false);
    } else if kind == types::MAP && name == names::INSERT {
        vessel mut parts = Vec::new();
        parts.push(first);
        parts.push(rows[receiver + types::PARTS + 1]);
        parts.push(nothing);
        return (types::make(&mut *rows, &mut *links, types::FUNCTION, 0, 0, &parts), true);
    } else if kind == types::SET && name == names::INSERT {
        return (function(&mut *rows, &mut *links, first, bool_type), true);
    } else if kind == types::SET && name == names::CONTAINS {
        return (function(&mut *rows, &mut *links, first, bool_type), false);
    } else if kind == types::QUEUE && name == names::PEEK {
        vessel found = borrowed(&mut *rows, &mut *links, first);
        return (supplier(&mut *rows, &mut *links, found), false);
    }
    return (types::NONE, false);
}
