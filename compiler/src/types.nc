// The types of a project. Equal types are the same row, so they compare as integers.
//
// A type is its kind, the next type of its bucket, a detail, a name, whether it
// holds a variable, whether it holds a parameter, and its parts. The receiver of a
// projection and the parameters of a rite come first, and the result comes last.

graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;
graft arena;

/// The type of something that has no known type.
expose fossil NONE: int = 0;

expose fossil VAR: int = 1;
expose fossil PARAMETER: int = 2;
expose fossil PROJECTION: int = 3;
expose fossil INT: int = 4;
expose fossil FLOAT: int = 5;
expose fossil BOOL: int = 6;
expose fossil CHAR: int = 7;
expose fossil STR: int = 8;
expose fossil VOID: int = 9;
expose fossil NEVER: int = 10;
expose fossil COLOR: int = 11;
expose fossil LENGTH: int = 12;
expose fossil DURATION: int = 13;
expose fossil TEXT_STYLE: int = 14;
expose fossil SURFACE: int = 15;
expose fossil TUPLE: int = 16;
expose fossil ARRAY: int = 17;
expose fossil SLICE: int = 18;
expose fossil VEC: int = 19;
expose fossil MAP: int = 20;
expose fossil SET: int = 21;
expose fossil QUEUE: int = 22;
expose fossil RANGE: int = 23;
expose fossil PULSE: int = 24;
expose fossil OPTION: int = 25;
expose fossil RESULT: int = 26;
expose fossil OWNED: int = 27;
expose fossil REF: int = 28;
expose fossil FUNCTION: int = 29;
expose fossil NAMED: int = 30;
/// Not a type: a type and the variables that each use of it replaces.
expose fossil SCHEME: int = 31;
/// Not types either, but bounds hold types and compare like them: a graft with its
/// arguments, or a builtin by its name.
expose fossil GRAFT_BOUND: int = 32;
expose fossil BUILTIN_BOUND: int = 33;

fossil BUCKET: int = 1;
/// The owner of a parameter, the graft of a projection, the length of an array,
/// whether a reference is mutable, or the symbol of a named type.
expose fossil DETAIL: int = 2;
/// The name of a parameter or a projection.
expose fossil NAME: int = 3;
expose fossil OPEN: int = 4;
expose fossil GENERIC: int = 5;
expose fossil COUNT: int = 6;
expose fossil PARTS: int = 7;

// A variable: its number in place of a detail, its parent in place of a name, and
// what the solver knows about it in place of the parts.
expose fossil PARENT: int = 3;
expose fossil BINDING: int = 7;
expose fossil RANK: int = 8;
expose fossil TRAIL: int = 9;
expose fossil RAISED: int = 10;

fossil BUCKETS: int = 1000003;

/// Add the types that have no parts.
expose rite prepare(rows: &mut Vec[int]) {
    vessel leaves = rows.len();
    rows[arena::LEAVES] = leaves - INT * PARTS;
    for kind in INT..TUPLE {
        rows.push(kind);
        for _ in 1..PARTS {
            rows.push(0);
        }
    }
}

/// The type of a kind that has no parts.
expose rite leaf(rows: &Vec[int], kind: int) -> int {
    return rows[arena::LEAVES] + kind * PARTS;
}

rite same(rows: &Vec[int], row: int, kind: int, detail: int, name: int, parts: &Vec[int]) -> bool {
    if rows[row] != kind || rows[row + DETAIL] != detail || rows[row + NAME] != name || rows[row + COUNT] != parts.len() {
        return false;
    }
    for i in 0..parts.len() {
        if rows[row + PARTS + i] != parts[i] {
            return false;
        }
    }
    return true;
}

/// The type with this kind, detail, name and parts.
expose rite make(rows: &mut Vec[int], links: &mut Map[int, int], kind: int, detail: int, name: int, parts: &Vec[int]) -> int {
    vessel mut hash = (detail % BUCKETS * 31 + name) % BUCKETS * 31 + kind;
    vessel mut open = 0;
    vessel mut generic = 0;
    if kind == PARAMETER || kind == PROJECTION {
        generic = 1;
    }
    for i in 0..parts.len() {
        vessel part = parts[i];
        hash = (hash % BUCKETS * 31 + part) % BUCKETS;
        if rows[part + OPEN] == 1 {
            open = 1;
        }
        if rows[part + GENERIC] == 1 {
            generic = 1;
        }
    }
    hash = hash % BUCKETS;
    vessel first = arena::find(&*links, arena::TYPES, hash);
    vessel mut found = first;
    while found != NONE {
        if same(&*rows, found, kind, detail, name, parts) {
            return found;
        }
        found = rows[found + BUCKET];
    }
    vessel row = rows.len();
    rows.push(kind);
    rows.push(first);
    rows.push(detail);
    rows.push(name);
    rows.push(open);
    rows.push(generic);
    rows.push(parts.len());
    for i in 0..parts.len() {
        rows.push(parts[i]);
    }
    arena::link(&mut *links, arena::TYPES, hash, row);
    return row;
}

/// A type with one part.
expose rite one(rows: &mut Vec[int], links: &mut Map[int, int], kind: int, part: int) -> int {
    vessel mut parts = Vec::new();
    parts.push(part);
    return make(&mut *rows, &mut *links, kind, 0, 0, &parts);
}

/// A type with two parts.
expose rite two(rows: &mut Vec[int], links: &mut Map[int, int], kind: int, first: int, second: int) -> int {
    vessel mut parts = Vec::new();
    parts.push(first);
    parts.push(second);
    return make(&mut *rows, &mut *links, kind, 0, 0, &parts);
}

expose rite reference(rows: &mut Vec[int], links: &mut Map[int, int], inner: int, mutable: int) -> int {
    vessel mut parts = Vec::new();
    parts.push(inner);
    return make(&mut *rows, &mut *links, REF, mutable, 0, &parts);
}

expose rite array(rows: &mut Vec[int], links: &mut Map[int, int], inner: int, length: int) -> int {
    vessel mut parts = Vec::new();
    parts.push(inner);
    return make(&mut *rows, &mut *links, ARRAY, length, 0, &parts);
}

/// A tuple. The empty one is `void`.
expose rite tuple(rows: &mut Vec[int], links: &mut Map[int, int], parts: &Vec[int]) -> int {
    if parts.len() == 0 {
        return leaf(&*rows, VOID);
    }
    return make(&mut *rows, &mut *links, TUPLE, 0, 0, parts);
}

expose rite parameter(rows: &mut Vec[int], links: &mut Map[int, int], owner: int, name: int) -> int {
    vessel parts = Vec::new();
    return make(&mut *rows, &mut *links, PARAMETER, owner, name, &parts);
}

/// The same type with other parts.
expose rite rebuild(rows: &mut Vec[int], links: &mut Map[int, int], ty: int, parts: &Vec[int]) -> int {
    vessel kind = rows[ty];
    vessel detail = rows[ty + DETAIL];
    vessel name = rows[ty + NAME];
    return make(&mut *rows, &mut *links, kind, detail, name, parts);
}

/// Replace each variable or parameter at an even place of `swaps` by the type after it.
expose rite substitute(rows: &mut Vec[int], links: &mut Map[int, int], ty: int, swaps: &Vec[int]) -> int {
    if rows[ty + OPEN] == 0 && rows[ty + GENERIC] == 0 {
        return ty;
    }
    if rows[ty] == VAR || rows[ty] == PARAMETER {
        // Of two generics with one name, the later one counts.
        vessel mut at = swaps.len();
        while at > 0 {
            at = at - 2;
            if swaps[at] == ty {
                return swaps[at + 1];
            }
        }
        return ty;
    }
    vessel mut parts = Vec::new();
    for i in 0..rows[ty + COUNT] {
        vessel part = rows[ty + PARTS + i];
        parts.push(substitute(&mut *rows, &mut *links, part, swaps));
    }
    return rebuild(&mut *rows, &mut *links, ty, &parts);
}

rite leaf_name(kind: int) -> str {
    if kind == INT {
        return "int";
    } else if kind == FLOAT {
        return "float";
    } else if kind == BOOL {
        return "bool";
    } else if kind == CHAR {
        return "char";
    } else if kind == STR {
        return "str";
    } else if kind == VOID {
        return "void";
    } else if kind == NEVER {
        return "never";
    } else if kind == COLOR {
        return "color";
    } else if kind == LENGTH {
        return "length";
    } else if kind == DURATION {
        return "duration";
    } else if kind == TEXT_STYLE {
        return "text_style";
    }
    return "surface";
}

rite show_list(names: &Vec[str], rows: &Vec[int], ty: int, count: int) -> str {
    vessel mut text = "";
    for i in 0..count {
        if i != 0 {
            text = text ++ ", ";
        }
        text = text ++ show(names, rows, rows[ty + PARTS + i]);
    }
    return text;
}

rite wrapper(kind: int) -> str {
    if kind == VEC {
        return "Vec";
    } else if kind == MAP {
        return "Map";
    } else if kind == SET {
        return "Set";
    } else if kind == QUEUE {
        return "Queue";
    } else if kind == RANGE {
        return "range";
    } else if kind == PULSE {
        return "pulse";
    } else if kind == OPTION {
        return "Option";
    } else if kind == RESULT {
        return "Result";
    }
    return "";
}

/// A type as text, with tissues and enums by number.
expose rite show(names: &Vec[str], rows: &Vec[int], ty: int) -> str {
    vessel kind = rows[ty];
    vessel count = rows[ty + COUNT];
    if kind == VAR {
        return fmt::format("?{}", rows[ty + DETAIL]);
    } else if kind == PARAMETER {
        return names[rows[ty + NAME]];
    } else if kind == PROJECTION {
        return fmt::format("{}::{}", show(names, rows, rows[ty + PARTS]), names[rows[ty + NAME]]);
    } else if kind < TUPLE {
        return leaf_name(kind);
    } else if kind == FUNCTION {
        return fmt::format("fn({}) -> {}", show_list(names, rows, ty, count - 1), show(names, rows, rows[ty + PARTS + count - 1]));
    }
    vessel list = show_list(names, rows, ty, count);
    if kind == TUPLE {
        if count == 1 {
            return fmt::format("({},)", list);
        }
        return fmt::format("({})", list);
    } else if kind == ARRAY {
        return fmt::format("[{}; {}]", list, rows[ty + DETAIL]);
    } else if kind == SLICE {
        return fmt::format("[{}]", list);
    } else if kind == OWNED {
        return fmt::format("~{}", list);
    } else if kind == REF {
        if rows[ty + DETAIL] == 1 {
            return fmt::format("&mut {}", list);
        }
        return fmt::format("&{}", list);
    } else if kind != NAMED {
        return fmt::format("{}[{}]", wrapper(kind), list);
    }
    vessel symbol = rows[ty + DETAIL];
    vessel head = fmt::format("tissue #{}", rows[symbol + arena::SYMBOL_ID]);
    if count == 0 {
        return head;
    }
    return fmt::format("{}[{}]", head, list);
}
