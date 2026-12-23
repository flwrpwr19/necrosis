// The wording of what the checker finds.

graft std::collections::Vec;
graft std::fmt;
graft arena;
graft facts;
graft kind;
graft lesion;
graft project;
graft types;
graft witness;

expose fossil MISMATCH: int = 1;
expose fossil INFINITE: int = 2;
expose fossil C_SIGNATURE: int = 3;
expose fossil DUPLICATE_BINDING: int = 4;
expose fossil NOT_PARTS: int = 5;
expose fossil FORMAT_VALUE: int = 6;
expose fossil ARITY: int = 7;
expose fossil ALIAS_DEPTH: int = 8;
expose fossil RECURSIVE_ALIAS: int = 9;
expose fossil OVERSIZED_ALIAS: int = 10;
expose fossil REPEATED_FIELD: int = 11;
expose fossil NOT_RECORD: int = 12;
expose fossil REPEATED_VALUE: int = 13;
expose fossil MISSING_FIELD: int = 14;
expose fossil NO_FIELD: int = 15;
expose fossil UNKNOWN_FIELD: int = 16;
expose fossil REPEATED_PATTERN: int = 17;
expose fossil UNKNOWN_PATTERN: int = 18;
expose fossil NO_PAYLOAD: int = 19;
expose fossil ONE_PAYLOAD: int = 20;
expose fossil PAYLOADS: int = 21;
expose fossil NOT_PROPAGATED: int = 22;
expose fossil NOWHERE_TO_RETURN: int = 23;
expose fossil BAD_BOUND: int = 24;
expose fossil UNSATISFIED: int = 25;
expose fossil NO_BOUND_RITE: int = 26;
expose fossil NO_PROJECTION: int = 27;
expose fossil REPEATED_COPY: int = 28;
expose fossil COPY_TARGET: int = 29;
expose fossil NOT_COPY: int = 30;
expose fossil MANY_ASSOCIATED: int = 31;
expose fossil MANY_ITERATORS: int = 32;
expose fossil MANY_METHODS: int = 33;
expose fossil NOT_A_VESSEL: int = 34;
expose fossil PULSE_WRITE: int = 35;
expose fossil IMMUTABLE_NAME: int = 36;
expose fossil SHARED_PLACE: int = 37;
expose fossil IMMUTABLE_PLACE: int = 38;
expose fossil WHOLE_SLICE: int = 39;
expose fossil BORROWED_VALUE: int = 40;
expose fossil BORROWED_IMMUTABLE: int = 41;
expose fossil NOT_REFERENCE: int = 42;
expose fossil ARITHMETIC: int = 43;
expose fossil CONCATENATION: int = 44;
expose fossil EQUALITY: int = 45;
expose fossil ORDERING: int = 46;
expose fossil NEGATION: int = 47;
expose fossil NOT_INDEXED: int = 48;
expose fossil NO_TEMPLATE: int = 49;
expose fossil OPENING_BRACE: int = 50;
expose fossil CLOSING_BRACE: int = 51;
expose fossil PLACEHOLDERS: int = 52;
expose fossil FORMAT_ARGUMENT: int = 53;
expose fossil RECEIVER: int = 54;
expose fossil GRAFT_RECEIVER: int = 55;
expose fossil REPEATED_RITE: int = 56;
expose fossil NOT_GRAFT: int = 57;
expose fossil CONFLICTING_GRAFT: int = 58;
expose fossil GRAFT_ARITY: int = 59;
expose fossil INVALID_ASSOCIATED: int = 60;
expose fossil MISSING_ASSOCIATED: int = 61;
expose fossil UNDECLARED_RITE: int = 62;
expose fossil CONFLICTING_RITE: int = 63;
expose fossil MISSING_RITE: int = 64;
expose fossil GENERIC_RITE: int = 65;
expose fossil NO_RECEIVER: int = 66;
expose fossil RITE_SIGNATURE: int = 67;
expose fossil CONFLICTING_METHOD: int = 68;
expose fossil MUTABLE_RECEIVER: int = 69;
expose fossil NOT_EXHAUSTIVE: int = 70;
expose fossil NOT_TOKEN: int = 71;
expose fossil REPEATED_APPEARANCE: int = 72;
expose fossil REPEATED_STYLE: int = 73;
expose fossil UNKNOWN_STYLE: int = 74;
expose fossil TOKEN_VALUE: int = 75;
expose fossil MOVED: int = 76;
expose fossil MOVED_BY_LOOP: int = 77;
expose fossil UNINITIATED: int = 78;
expose fossil NEVER_READ: int = 79;
expose fossil BORROWED: int = 80;
expose fossil BORROWED_MUTABLY: int = 81;
expose fossil OUTLIVES: int = 82;
expose fossil OUTLIVES_VALUE: int = 83;
expose fossil LIFETIME: int = 84;
expose fossil UNREACHABLE: int = 85;

// What a use does to a vessel that is borrowed.
expose fossil READS: int = 0;
expose fossil MOVES: int = 1;
expose fossil BORROWS: int = 2;
expose fossil WRITES: int = 3;

rite plural(word: str, count: int) -> str {
    if count == 1 {
        return fmt::format("{} {}", count, word);
    }
    return fmt::format("{} {}s", count, word);
}

rite operation(done: int) -> str {
    return match done {
        0 => "read",
        1 => "move",
        2 => "mutably borrow",
        _ => "write to",
    };
}

/// The path that starts at this token, or a negative name.
expose rite words(names: &Vec[str], tokens: &Vec[int], first: int) -> str {
    if first < 0 {
        return names[0 - first];
    }
    vessel mut path = names[project::name_at(tokens, first)];
    vessel mut word = first;
    while project::is_kind(tokens, word + 1, kind::PATH_SEP) {
        word = word + 2;
        path = fmt::format("{}::{}", path, names[project::name_at(tokens, word)]);
    }
    return path;
}

/// The text of a lesion of the checker.
expose rite wording(names: &Vec[str], tokens: &Vec[int], rows: &Vec[int], row: int, place: str) -> str {
    vessel first = rows[row + arena::DETAIL];
    vessel second = rows[row + arena::EXPECTED];
    vessel third = rows[row + facts::THIRD];
    return match rows[row + arena::FAULT] {
        1 => lesion::message("E201", place, fmt::format("mismatched tissue: expected `{}`, found `{}`", types::show(names, rows, first), types::show(names, rows, second)), "", fmt::format("provide a value of tissue `{}`", types::show(names, rows, first))),
        2 => lesion::message("E201", place, fmt::format("cannot infer a finite tissue for `{}`", types::show(names, rows, first)), "", "rewrite the constraint to break the recursive type"),
        3 => lesion::message("E214", place, "C ABI requires a non-generic rite with int parameters and int or void return, named other than main", "", ""),
        4 => lesion::message("E201", place, fmt::format("duplicate pattern binding `{}`", names[first]), "", ""),
        5 => lesion::message("E201", place, fmt::format("cannot unpack `{}` into {} parts", types::show(names, rows, first), second), "", ""),
        6 => lesion::message("E201", place, "format must be called directly with a literal template", "", ""),
        7 => lesion::message("E201", place, fmt::format("`{}` expects {} type argument(s), found {}", names[first], second, third), "", ""),
        8 => lesion::message("E201", place, fmt::format("tissue alias `{}` exceeds the expansion depth limit", names[first]), "", ""),
        9 => lesion::message("E201", place, fmt::format("recursive tissue alias `{}`", names[first]), "", ""),
        10 => lesion::message("E201", place, fmt::format("tissue alias `{}` expands to an oversized type", names[first]), "", ""),
        11 => lesion::message("E201", place, fmt::format("field `{}` is declared more than once", names[first]), "", ""),
        12 => lesion::message("E201", place, fmt::format("`{}` is not a record tissue", words(names, tokens, first)), "", ""),
        13 => lesion::message("E201", place, fmt::format("field `{}` is initialized more than once", names[first]), "", ""),
        14 => lesion::message("E205", place, fmt::format("missing field `{}` in `{}`", names[first], words(names, tokens, second)), "", ""),
        15 => lesion::message("E201", place, fmt::format("tissue `{}` has no field `{}`", types::show(names, rows, first), names[second]), "", ""),
        16 => lesion::message("E206", place, fmt::format("unknown field `{}` on `{}`", names[first], names[second]), "", ""),
        17 => lesion::message("E201", place, fmt::format("duplicate pattern field `{}`", names[first]), "", ""),
        18 => lesion::message("E206", place, fmt::format("unknown pattern field `{}`", names[first]), "", ""),
        19 => lesion::message("E201", place, fmt::format("`{}` has no payload pattern", words(names, tokens, first)), "", ""),
        20 => lesion::message("E201", place, fmt::format("`{}` expects one payload pattern", words(names, tokens, first)), "", ""),
        21 => lesion::message("E201", place, fmt::format("`{}` expects {} payload patterns", words(names, tokens, first), second), "", ""),
        22 => lesion::message("E201", place, fmt::format("`?` requires an Option or Result, found `{}`", types::show(names, rows, first)), "", ""),
        23 => lesion::message("E201", place, "`?` requires an enclosing rite or closure", "", ""),
        24 => lesion::message("E213", place, "a generic bound must name a graft", "", ""),
        25 => lesion::message("E213", place, fmt::format("tissue `{}` does not satisfy graft `{}`", types::show(names, rows, first), names[second]), "", ""),
        26 => lesion::message("E213", place, fmt::format("graft bound does not provide rite `{}`", names[first]), "", ""),
        27 => lesion::message("E213", place, fmt::format("no graft bound provides associated tissue `{}`", words(names, tokens, first)), "", ""),
        28 => lesion::message("E202", place, "duplicate Copy derivation", "", ""),
        29 => lesion::message("E202", place, "derive Copy requires a local record or enum declaration name", "", ""),
        30 => lesion::message("E202", place, fmt::format("cannot derive Copy for `{}`: a field or payload is not Copy", names[first]), "", ""),
        31 => lesion::message("E212", place, fmt::format("multiple impls provide associated tissue `{}`", names[first]), "", ""),
        32 => lesion::message("E212", place, "multiple Iterator implementations apply", "", ""),
        33 => lesion::message("E212", place, fmt::format("multiple grafts provide method `{}`", names[first]), "", ""),
        34 => lesion::message("E201", place, "assignment requires a vessel as its destination", "", ""),
        35 => lesion::message("E407", place, "pulse writes require a UI event context", "", ""),
        36 => lesion::message("E201", place, fmt::format("cannot assign to immutable name `{}`", words(names, tokens, first)), "", ""),
        37 => lesion::message("E201", place, "cannot assign through a shared reference", "", ""),
        38 => lesion::message("E201", place, "cannot assign to an immutable place", "", ""),
        39 => lesion::message("E201", place, "cannot assign to a whole slice", "", ""),
        40 => lesion::message("E201", place, "mutable borrowing requires a place", "", ""),
        41 => lesion::message("E201", place, "cannot borrow this place mutably", "", ""),
        42 => lesion::message("E201", place, fmt::format("cannot dereference tissue `{}`", types::show(names, rows, first)), "", ""),
        43 => lesion::message("E201", place, fmt::format("arithmetic requires int or float, found `{}`", types::show(names, rows, first)), "", ""),
        44 => lesion::message("E201", place, fmt::format("`++` requires strings or vectors, found `{}`", types::show(names, rows, first)), "", ""),
        45 => lesion::message("E201", place, fmt::format("equality requires comparable primitive tissues, found `{}`", types::show(names, rows, first)), "", ""),
        46 => lesion::message("E201", place, fmt::format("ordering requires comparable ordered tissues, found `{}`", types::show(names, rows, first)), "", ""),
        47 => lesion::message("E201", place, fmt::format("unary `-` requires int or float, found `{}`", types::show(names, rows, first)), "", ""),
        48 => lesion::message("E201", place, fmt::format("cannot index tissue `{}`", types::show(names, rows, first)), "", ""),
        49 => lesion::message("E201", place, "formatting requires a string literal template", "", ""),
        50 => lesion::message("E201", place, "unsupported opening brace in format template", "", ""),
        51 => lesion::message("E201", place, "unmatched closing brace in format template", "", ""),
        52 => lesion::message("E201", place, fmt::format("format template has {} but {}", plural("placeholder", first), plural("argument", second)), "", ""),
        53 => lesion::message("E201", place, fmt::format("format argument must have tissue int, bool, or str, found `{}`", types::show(names, rows, first)), "", ""),
        54 => lesion::message("E201", place, "expected a self, &self, or &mut self receiver", "", ""),
        55 => lesion::message("E211", place, "expected a self, &self, or &mut self receiver", "", ""),
        56 => lesion::message("E211", place, fmt::format("duplicate graft rite `{}`", names[first]), "", ""),
        57 => lesion::message("E211", place, fmt::format("`{}` is not a graft", names[first]), "", ""),
        58 => lesion::message("E210", place, fmt::format("conflicting implementation of graft `{}`", names[first]), "", ""),
        59 => lesion::message("E211", place, fmt::format("graft expects {} type argument(s)", first), "", ""),
        60 => lesion::message("E211", place, fmt::format("invalid associated tissue `{}`", names[first]), "", ""),
        61 => lesion::message("E211", place, fmt::format("missing associated tissue `{}`", names[first]), "", ""),
        62 => lesion::message("E211", place, fmt::format("rite `{}` is not declared by the graft", names[first]), "", ""),
        63 => lesion::message("E210", place, fmt::format("conflicting graft method `{}`", names[first]), "", ""),
        64 => lesion::message("E211", place, fmt::format("missing graft rite `{}`", names[first]), "", ""),
        65 => lesion::message("E211", place, fmt::format("graft rite `{}` does not declare type parameters", names[first]), "", ""),
        66 => lesion::message("E211", place, fmt::format("graft rite `{}` requires a self receiver", names[first]), "", ""),
        67 => lesion::message("E211", place, fmt::format("graft rite `{}` expects `{}`, found `{}`", names[first], types::show(names, rows, second), types::show(names, rows, third)), "", ""),
        68 => lesion::message("E210", place, fmt::format("conflicting inherent method `{}`", names[first]), "", ""),
        69 => lesion::message("E201", place, fmt::format("method `{}` requires a mutable receiver", names[first]), "", ""),
        70 => lesion::message("E401", place, fmt::format("match not exhaustive: missing `{}`", witness::show(names, rows, first, false)), "", "add a match arm for the missing pattern"),
        71 => lesion::message("E201", place, fmt::format("`{}` is not a design token tissue", types::show(names, rows, first)), "", ""),
        72 => lesion::message("E201", place, fmt::format("duplicate appearance variant `{}`", names[first]), "", ""),
        73 => lesion::message("E201", place, fmt::format("duplicate text style field `{}`", names[first]), "", ""),
        74 => lesion::message("E201", place, fmt::format("unknown text style field `{}`", names[first]), "", ""),
        75 => lesion::message("E201", place, fmt::format("design token value must be a literal of tissue `{}`", types::show(names, rows, first)), "", ""),
        76 => lesion::message("E301", place, fmt::format("vessel `{}` was moved", names[first]), "", ""),
        77 => lesion::message("E301", place, fmt::format("vessel `{}` was moved", names[first]), "a previous loop iteration may have moved this vessel", ""),
        78 => lesion::message("E302", place, fmt::format("vessel `{}` was uninitiated", names[first]), "", ""),
        79 => lesion::message("E303", place, fmt::format("vessel `{}` was never read", names[first]), "", "prefix the name with `_` to acknowledge decay"),
        80 => lesion::message("E304", place, fmt::format("cannot {} `{}` while it is immutably borrowed", operation(second), names[first]), "", ""),
        81 => lesion::message("E305", place, fmt::format("cannot {} `{}` while it is mutably borrowed", operation(second), names[first]), "", ""),
        82 => lesion::message("E306", place, fmt::format("borrow of `{}` outlives its lender", names[first]), "", ""),
        83 => lesion::message("E306", place, "borrow of a temporary value outlives its lender", "", ""),
        84 => lesion::message("E306", place, fmt::format("returning a borrow from `{}` requires lifetime `{}`", names[first], names[second]), "", ""),
        _ => lesion::message("W402", place, "match arm is unreachable", "preceding arms already cover this pattern", "remove the redundant arm"),
    };
}
