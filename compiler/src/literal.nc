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

rite digits(text: &str, start: int, end: int) -> str {
    vessel mut found = "";
    for at in start..end {
        if lexer::is_digit(lexer::byte(text, at)) {
            found = found ++ lexer::piece(text, at, at + 1);
        }
    }
    return found;
}

// The offset of the first byte from `start` that is not a zero or an underscore.
rite skip_zeros(text: &str, start: int, end: int) -> int {
    vessel mut at = start;
    while at < end && (lexer::byte(text, at) == 48 || lexer::byte(text, at) == 95) {
        at = at + 1;
    }
    return at;
}

/// A decimal without its redundant zeros and underscores. A float token has this
/// one form until something needs its binary value.
expose rite decimal(text: &str, start: int, end: int) -> str {
    vessel mut dot = start;
    while dot < end && lexer::byte(text, dot) != 46 {
        dot = dot + 1;
    }
    vessel mut found = digits(text, skip_zeros(text, start, dot), dot);
    if found.len() == 0 {
        found = "0";
    }
    vessel mut last = end;
    while last > dot + 1 && (lexer::byte(text, last - 1) == 48 || lexer::byte(text, last - 1) == 95) {
        last = last - 1;
    }
    if last > dot + 1 {
        found = fmt::format("{}.{}", found, digits(text, dot + 1, last));
    }
    return found;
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

/// The number of a character inside of quotes, and where the next one starts.
expose rite character(text: &str, at: int) -> (int, int) {
    if lexer::byte(text, at) != 92 {
        return (lexer::scalar(text, at), lexer::after_scalar(text, at));
    }
    vessel escape = lexer::byte(text, at + 1);
    vessel code = match escape {
        110 => 10,
        114 => 13,
        116 => 9,
        48 => 0,
        _ => escape,
    };
    return (code, at + 2);
}

expose fossil BAD_OPENING: int = -1;
expose fossil BAD_CLOSING: int = -2;

/// The number of placeholders in a template, or what is wrong with its braces. `cuts`
/// gets the place where each placeholder starts and the one after it.
expose rite placeholders(text: &str, start: int, end: int, cuts: &mut Vec[int]) -> int {
    vessel mut count = 0;
    vessel mut at = start + 1;
    while at < end - 1 {
        vessel first = at;
        vessel (code, next) = character(text, at);
        at = next;
        if code == 123 || code == 125 {
            vessel mut second = -1;
            if next < end - 1 {
                vessel (following, after) = character(text, next);
                second = following;
                at = after;
            }
            if code == 123 && second == 125 {
                count = count + 1;
                cuts.push(first);
                cuts.push(at);
            } else if code == 123 && second != 123 {
                return BAD_OPENING;
            } else if code == 125 && second != 125 {
                return BAD_CLOSING;
            }
        }
    }
    return count;
}
