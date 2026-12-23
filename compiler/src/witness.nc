// The patterns that the coverage of a match is made of, and their text.
//
// A pattern is `WILD` and its type, or a constructor: the sort of its tag, the tag,
// the place of a literal in the order of its type, and its parts. A constructor of
// a type has the same layout, with types as its parts.

graft std::collections::Vec;
graft std::fmt;
graft arena;
graft types;

expose fossil WILD: int = 1;
expose fossil LITERAL: int = 2;
/// A literal that no arm has. Its tag is the kind of its type.
expose fossil FRESH: int = 3;
expose fossil TUPLE: int = 4;
/// The tag is the row of a variant, or the name of a builtin one.
expose fossil VARIANT: int = 5;
expose fossil BUILTIN: int = 6;
/// The tag is the symbol of a tissue.
expose fossil RECORD: int = 7;

expose fossil TAG: int = 1;
expose fossil ORDINAL: int = 2;
expose fossil COUNT: int = 3;
expose fossil PARTS: int = 4;

expose rite wild(rows: &mut Vec[int], ty: int) -> int {
    vessel row = rows.len();
    rows.push(WILD);
    rows.push(ty);
    return row;
}

expose rite constructor(rows: &mut Vec[int], sort: int, tag: int, ordinal: int, parts: &Vec[int]) -> int {
    vessel row = rows.len();
    rows.push(sort);
    rows.push(tag);
    rows.push(ordinal);
    rows.push(parts.len());
    for i in 0..parts.len() {
        rows.push(parts[i]);
    }
    return row;
}

expose rite same_tag(rows: &Vec[int], left: int, right: int) -> bool {
    return rows[left] == rows[right] && rows[left + TAG] == rows[right + TAG];
}

rite hex(value: int, width: int) -> str {
    vessel digits = "0123456789abcdef";
    vessel mut text = "";
    vessel mut rest = value;
    while rest > 0 || text.len() < width {
        vessel digit = match digits.slice(rest % 16, rest % 16 + 1) {
            Some(found) => found,
            None => "",
        };
        text = digit ++ text;
        rest = rest / 16;
    }
    return text;
}

expose rite color(value: int) -> str {
    return "#" ++ hex(value, 8);
}

/// A byte of a quoted literal as the source would escape it.
expose rite escaped(code: int, quote: int) -> str {
    if code == 0 {
        return "\\0";
    } else if code == 9 {
        return "\\t";
    } else if code == 10 {
        return "\\n";
    } else if code == 13 {
        return "\\r";
    } else if code == 92 {
        return "\\\\";
    } else if code == quote {
        if code == 34 {
            return "\\\"";
        }
        return "\\'";
    } else if code < 32 || code == 127 {
        return fmt::format("\\u{{{}}}", hex(code, 1));
    }
    vessel printable = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";
    return match printable.slice(code - 32, code - 31) {
        Some(found) => found,
        None => "",
    };
}

// The literal at this place in the order in which a missing one is chosen.
rite fresh(kind: int, ordinal: int) -> str {
    if kind == types::INT {
        return fmt::format("{}", ordinal);
    } else if kind == types::FLOAT {
        return fmt::format("{}.0", ordinal);
    } else if kind == types::COLOR {
        return color(ordinal);
    } else if kind == types::STR {
        if ordinal == 0 {
            return "\"\"";
        }
        return fmt::format("\"{}\"", ordinal - 1);
    }
    // The small letters come first, and then the other characters.
    vessel mut code = ordinal;
    if ordinal < 26 {
        code = ordinal + 97;
    } else if ordinal < 123 {
        code = ordinal - 26;
    }
    return fmt::format("'{}'", escaped(code, 39));
}

rite show_parts(names: &Vec[str], rows: &Vec[int], pattern: int, typed: bool) -> str {
    vessel mut text = "";
    for i in 0..rows[pattern + COUNT] {
        if i > 0 {
            text = text ++ ", ";
        }
        text = text ++ show(names, rows, rows[pattern + PARTS + i], typed);
    }
    return text;
}

/// A pattern as the source would have it. A typed one names the types it matches.
expose rite show(names: &Vec[str], rows: &Vec[int], pattern: int, typed: bool) -> str {
    vessel sort = rows[pattern];
    vessel tag = rows[pattern + TAG];
    if sort == WILD {
        if !typed || rows[tag] == types::VAR {
            return "_";
        }
        if rows[tag] == types::NAMED {
            return names[rows[rows[tag + types::DETAIL] + arena::NAME]];
        }
        return types::show(names, rows, tag);
    }
    if sort == LITERAL {
        return names[tag];
    }
    if sort == FRESH {
        return fresh(tag, rows[pattern + ORDINAL]);
    }
    vessel count = rows[pattern + COUNT];
    if sort == TUPLE {
        if count == 1 {
            return fmt::format("({},)", show_parts(names, rows, pattern, false));
        }
        return fmt::format("({})", show_parts(names, rows, pattern, false));
    }
    if sort == RECORD {
        vessel mut text = "";
        vessel mut field = rows[tag + arena::FIELDS];
        for i in 0..count {
            if i > 0 {
                text = text ++ ", ";
            }
            text = fmt::format("{}{}: {}", text, names[rows[field + arena::NAME]], show(names, rows, rows[pattern + PARTS + i], false));
            field = rows[field + arena::NEXT];
        }
        return fmt::format("{} {{ {} }}", names[rows[tag + arena::NAME]], text);
    }
    vessel mut head = "";
    if sort == BUILTIN {
        head = names[tag];
    } else {
        vessel owner = rows[tag + arena::ENUM];
        head = fmt::format("{}::{}", names[rows[owner + arena::NAME]], names[rows[tag + arena::NAME]]);
    }
    if count == 0 {
        return head;
    }
    return fmt::format("{}({})", head, show_parts(names, rows, pattern, true));
}
