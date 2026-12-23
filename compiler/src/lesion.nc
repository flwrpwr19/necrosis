// The wording of every lesion. The tables hold only a kind and a span.

graft std::fmt;
graft kind;
graft lexer;

// The place is a span, after its tome when there are several. An empty cause or prognosis is left out.
expose rite message(code: str, place: str, title: str, cause: str, prognosis: str) -> str {
    vessel mut lines = fmt::format("{} {} {}", code, place, title);
    if cause.len() != 0 {
        lines = fmt::format("{}\n  cause: {}", lines, cause);
    }
    if prognosis.len() != 0 {
        lines = fmt::format("{}\n  prognosis: {}", lines, prognosis);
    }
    return lines;
}

rite unterminated(place: str, what: str, quote: str) -> str {
    return message("E001", place, fmt::format("unterminated {} literal", what), fmt::format("the opening `{}` is never closed on this line", quote), fmt::format("add the closing `{}` before the end of the line", quote));
}

expose rite lexical(place: str, text: &str, fault: int, start: int, end: int) -> str {
    if fault == lexer::OPEN_COMMENT {
        return message("E001", place, "unterminated block comment", "this `/*` has no matching `*/`", "add the matching `*/`");
    }
    if fault == lexer::OPEN_STRING {
        return unterminated(place, "string", "\"");
    }
    if fault == lexer::OPEN_CHARACTER {
        return unterminated(place, "character", "'");
    }
    if fault == lexer::MALFORMED_COLOR {
        return message("E004", place, "malformed color literal", fmt::format("`#` must be followed by 3 or 6 hex digits, found {}", end - start - 1), "write `#fff` or `#ffffff`");
    }
    vessel found = lexer::piece(text, start, end);
    return message("E002", place, fmt::format("unknown character `{}`", found), fmt::format("no token starts with `{}`", found), "remove the character");
}

expose fossil EXPECTED_TOKEN: int = 0;
expose fossil EXPECTED_IDENTIFIER: int = 1;
expose fossil NESTING_LIMIT: int = 2;
expose fossil CHAIN_LIMIT: int = 3;
expose fossil EXPECTED_ITEM: int = 4;
expose fossil EXPECTED_COPY: int = 5;
expose fossil EXPECTED_C: int = 6;
expose fossil BORROWED_PARAMETER: int = 7;
expose fossil SHORT_VESSEL_TUPLE: int = 8;
expose fossil EXPECTED_SURFACE_ITEM: int = 9;
expose fossil EXPECTED_EXPRESSION: int = 10;
expose fossil EXPECTED_PATTERN: int = 11;
expose fossil EXPECTED_NUMBER: int = 12;
expose fossil NUMBER_RANGE: int = 13;
expose fossil BAD_ESCAPE: int = 14;
expose fossil BAD_CHARACTER: int = 15;

rite title(fault: int) -> str {
    return match fault {
        1 => "expected an identifier",
        2 => "syntax nesting limit exceeded",
        3 => "expression chain limit exceeded",
        4 => "expected a tome item",
        5 => "expected `Copy` after `derive`",
        6 => "expected `\"C\"` after `extern`",
        7 => "only a self receiver may start with a reference",
        8 => "a vessel tuple needs at least two parts",
        9 => "expected surface item",
        10 => "expected an expression",
        11 => "expected a pattern",
        12 => "expected a number after `-` in a pattern",
        13 => "numeric literal is out of range",
        14 => "unknown literal escape",
        15 => "character literal must contain one character",
        _ => "unknown lesion",
    };
}

rite cause(fault: int) -> str {
    return match fault {
        1 => "identifiers start with a letter or underscore",
        4 => "items start with `rite`, `culture`, `extern`, `tissue`, `graft`, `impl`, `expose`, `fossil`, `vessel`, `token`, or `surface`",
        9 => "surface items are `derived`, `vessel`, `ambient`, `when`, properties, or elements",
        10 => "expressions start with literals, identifiers, or operators",
        11 => "patterns are identifiers, literals, tuples, or `_`",
        _ => "",
    };
}

rite prognosis(fault: int) -> str {
    return match fault {
        1 => "write a name like `x` or `my_rite`",
        2 => "split this construct into smaller parts",
        3 => "split the expression into smaller parts",
        4 => "start a new item",
        8 => "write `vessel name = value;` for a single value",
        9 => "start a new item",
        10 => "write a value like `42`, `x`, or `f()`",
        11 => "write something like `x`, `42`, or `(a, b)`",
        _ => "",
    };
}

/// A fault of the parser, at the token with this kind and span.
expose rite syntactic(place: str, text: &str, fault: int, expected: int, found: int, start: int, end: int) -> str {
    if fault != EXPECTED_TOKEN {
        return message("E003", place, title(fault), cause(fault), prognosis(fault));
    }
    vessel mut seen = kind::spelling(found);
    if found == kind::EOF {
        seen = "end of input";
    } else if seen.len() == 0 {
        seen = lexer::piece(text, start, end);
    }
    vessel wanted = kind::spelling(expected);
    return message("E003", place, fmt::format("expected `{}`, found `{}`", wanted, seen), fmt::format("the parser was looking for `{}` here", wanted), fmt::format("write `{}`", wanted));
}

expose fossil DUPLICATE_DECLARATION: int = 0;
expose fossil DUPLICATE_VARIANT: int = 1;
expose fossil DUPLICATE_TOME: int = 2;
expose fossil UNRESOLVED: int = 3;
expose fossil PRIVATE: int = 4;
expose fossil CIRCULAR_IMPORT: int = 5;
expose fossil EARLY: int = 6;

/// Whether the detail of this naming lesion is a path instead of a name.
expose rite has_path(fault: int) -> bool {
    return fault == UNRESOLVED || fault == PRIVATE;
}

/// A fault in the names of a project.
expose rite naming(place: str, fault: int, name: str) -> str {
    if fault == UNRESOLVED {
        return message("E101", place, fmt::format("unresolved name `{}`", name), "", "");
    }
    if fault == EARLY {
        return message("E103", place, fmt::format("name `{}` is used before its declaration", name), "", "");
    }
    if fault == PRIVATE {
        return message("E104", place, fmt::format("name `{}` is private", name), "", "");
    }
    if fault == CIRCULAR_IMPORT {
        return message("E102", place, "circular tome import", "", "");
    }
    vessel what = match fault {
        0 => "declaration of",
        1 => "variant",
        _ => "tome path",
    };
    return message("E105", place, fmt::format("duplicate {} `{}`", what, name), "", "");
}
