// The values of literal tokens. The lexer has already checked their shape.

graft std::collections::Vec;
graft std::fmt;
graft std::io;
graft lexer;

expose fossil VALID: int = 0;
expose fossil UNKNOWN_ESCAPE: int = 1;
expose fossil NOT_ONE_CHARACTER: int = 2;

// The magnitude of the smallest integer, which only fits once it is negated.
expose fossil MIN_MAGNITUDE: int = -1;
expose fossil TOO_LARGE: int = -2;

expose rite integer(text: &str, start: int, end: int) -> int {
    vessel mut value = 0;
    for at in start..end {
        vessel digit = lexer::byte(text, at) - 48;
        if digit >= 0 && digit <= 9 {
            if value == MIN_MAGNITUDE || value > 922337203685477580 {
                return TOO_LARGE;
            }
            if value == 922337203685477580 && digit > 7 {
                if digit == 9 {
                    return TOO_LARGE;
                }
                value = MIN_MAGNITUDE;
            } else {
                value = value * 10 + digit;
            }
        }
    }
    return value;
}

rite print_digits(text: &str, start: int, end: int) {
    for at in start..end {
        if lexer::is_digit(lexer::byte(text, at)) {
            io::print(lexer::piece(text, at, at + 1));
        }
    }
}

// The offset of the first byte from `start` that is not a zero or an underscore.
rite skip_zeros(text: &str, start: int, end: int) -> int {
    vessel mut at = start;
    while at < end && (lexer::byte(text, at) == 48 || lexer::byte(text, at) == 95) {
        at = at + 1;
    }
    return at;
}

/// Print a decimal without its redundant zeros and underscores. A float token has
/// this one form until something needs its binary value.
expose rite print_decimal(text: &str, start: int, end: int) {
    vessel mut dot = start;
    while dot < end && lexer::byte(text, dot) != 46 {
        dot = dot + 1;
    }
    vessel whole = skip_zeros(text, start, dot);
    if whole == dot {
        io::print("0");
    }
    print_digits(text, whole, dot);

    vessel mut last = end;
    while last > dot + 1 && (lexer::byte(text, last - 1) == 48 || lexer::byte(text, last - 1) == 95) {
        last = last - 1;
    }
    if last > dot + 1 {
        io::print(".");
        print_digits(text, dot + 1, last);
    }
}

/// `#abc` or `#aabbcc` as one integer.
expose rite color(text: &str, start: int, end: int) -> int {
    vessel mut value = 0;
    for at in start + 1..end {
        vessel b = lexer::byte(text, at);
        vessel mut digit = b - 48;
        if b >= 97 {
            digit = b - 87;
        } else if b >= 65 {
            digit = b - 55;
        }
        value = value * 16 + digit;
        if end - start == 4 {
            value = value * 16 + digit;
        }
    }
    return value;
}

rite is_escape(b: int) -> bool {
    // n r t 0 " ' \ { }
    return b == 110 || b == 114 || b == 116 || b == 48 || b == 34 || b == 39 || b == 92 || b == 123 || b == 125;
}

/// Check the escapes of a string or character, and the length of a character.
expose rite check_quoted(text: &str, start: int, end: int, character: bool) -> int {
    vessel mut at = start + 1;
    vessel mut length = 0;
    while at < end - 1 {
        if lexer::byte(text, at) == 92 {
            at = at + 1;
            if !is_escape(lexer::byte(text, at)) {
                return UNKNOWN_ESCAPE;
            }
        }
        at = lexer::after_scalar(text, at);
        length = length + 1;
    }
    if character && length != 1 {
        return NOT_ONE_CHARACTER;
    }
    return VALID;
}

/// Print the decoded text on one line, with only backslashes and control
/// characters escaped.
expose rite print_quoted(text: &str, start: int, end: int) {
    vessel mut from = start + 1;
    vessel mut at = from;
    while at < end - 1 {
        vessel b = lexer::byte(text, at);
        if b == 92 {
            vessel escape = lexer::byte(text, at + 1);
            if escape == 34 || escape == 39 || escape == 123 || escape == 125 {
                io::print(lexer::piece(text, from, at));
                from = at + 1;
            }
            at = at + 2;
        } else if b == 9 || b == 13 || b == 0 {
            io::print(lexer::piece(text, from, at));
            if b == 9 {
                io::print("\\t");
            } else if b == 13 {
                io::print("\\r");
            } else {
                io::print("\\0");
            }
            at = at + 1;
            from = at;
        } else {
            at = at + 1;
        }
    }
    io::print(lexer::piece(text, from, end - 1));
}
