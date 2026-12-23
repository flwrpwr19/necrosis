// The wording of every lesion. The tables hold only a kind and a span.

graft std::fmt;
graft lexer;

rite message(code: str, start: int, end: int, title: str, cause: str, prognosis: str) -> str {
    return fmt::format("{} {} {} {}\n  cause: {}\n  prognosis: {}", code, start, end, title, cause, prognosis);
}

rite unterminated(start: int, end: int, what: str, quote: str) -> str {
    return message("E001", start, end, fmt::format("unterminated {} literal", what), fmt::format("the opening `{}` is never closed on this line", quote), fmt::format("add the closing `{}` before the end of the line", quote));
}

expose rite lexical(text: &str, fault: int, start: int, end: int) -> str {
    if fault == lexer::OPEN_COMMENT {
        return message("E001", start, end, "unterminated block comment", "this `/*` has no matching `*/`", "add the matching `*/`");
    }
    if fault == lexer::OPEN_STRING {
        return unterminated(start, end, "string", "\"");
    }
    if fault == lexer::OPEN_CHARACTER {
        return unterminated(start, end, "character", "'");
    }
    if fault == lexer::MALFORMED_COLOR {
        return message("E004", start, end, "malformed color literal", fmt::format("`#` must be followed by 3 or 6 hex digits, found {}", end - start - 1), "write `#fff` or `#ffffff`");
    }
    vessel found = lexer::piece(text, start, end);
    return message("E002", start, end, fmt::format("unknown character `{}`", found), fmt::format("no token starts with `{}`", found), "remove the character");
}
