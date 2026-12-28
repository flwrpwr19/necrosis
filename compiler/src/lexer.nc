// One pass over the source. Malformed text becomes a lesion and lexing resumes
// after it, so the token table always ends with one EOF.
//
// Every rite takes and returns byte offsets into the source.

graft std::collections::Vec;
graft kind;
graft unicode;

expose fossil OPEN_COMMENT: int = 0;
expose fossil OPEN_STRING: int = 1;
expose fossil OPEN_CHARACTER: int = 2;
expose fossil UNKNOWN_CHARACTER: int = 3;
expose fossil MALFORMED_COLOR: int = 4;

// A byte of the text, or -1 past its end.
expose rite byte(text: &str, at: int) -> int {
    match text.byte_at(at) {
        Some(value) => {
            return value;
        },
        None => {
            return 0 - 1;
        },
    }
}

expose rite is_digit(b: int) -> bool {
    return b >= 48 && b <= 57;
}

rite is_hex_digit(b: int) -> bool {
    return is_digit(b) || b >= 65 && b <= 70 || b >= 97 && b <= 102;
}

rite is_ascii_letter(b: int) -> bool {
    return b >= 97 && b <= 122 || b >= 65 && b <= 90 || b == 95;
}

// The offset after the scalar that starts here.
expose rite after_scalar(text: &str, at: int) -> int {
    vessel b = byte(text, at);
    if b < 192 {
        return at + 1;
    }
    if b < 224 {
        return at + 2;
    }
    if b < 240 {
        return at + 3;
    }
    return at + 4;
}

/// The number of the scalar that starts here.
expose rite scalar(text: &str, at: int) -> int {
    vessel b = byte(text, at);
    if b < 192 {
        return b;
    }
    vessel second = byte(text, at + 1) - 128;
    if b < 224 {
        return (b - 192) * 64 + second;
    }
    vessel third = byte(text, at + 2) - 128;
    if b < 240 {
        return ((b - 224) * 64 + second) * 64 + third;
    }
    return (((b - 240) * 64 + second) * 64 + third) * 64 + byte(text, at + 3) - 128;
}

rite hex(table: &str, start: int) -> int {
    vessel mut value = 0;
    for at in start..start + 5 {
        vessel b = byte(table, at);
        if b < 97 {
            value = value * 16 + b - 48;
        } else {
            value = value * 16 + b - 87;
        }
    }
    return value;
}

rite in_ranges(table: &str, value: int) -> bool {
    vessel mut low = 0;
    vessel mut high = table.len() / 10;
    while low < high {
        vessel middle = (low + high) / 2;
        if value < hex(table, middle * 10) {
            high = middle;
        } else if value > hex(table, middle * 10 + 5) {
            low = middle + 1;
        } else {
            return true;
        }
    }
    return false;
}

rite starts_identifier(text: &str, at: int) -> bool {
    vessel b = byte(text, at);
    if b < 128 {
        return is_ascii_letter(b);
    }
    return in_ranges(&unicode::identifier_starts(), scalar(text, at));
}

rite continues_identifier(text: &str, at: int) -> bool {
    vessel b = byte(text, at);
    if b < 128 {
        return is_ascii_letter(b) || is_digit(b);
    }
    return in_ranges(&unicode::identifier_continues(), scalar(text, at));
}

rite is_whitespace(text: &str, at: int) -> bool {
    vessel b = byte(text, at);
    if b < 128 {
        return b == 32 || b >= 9 && b <= 13;
    }
    return in_ranges(&unicode::whitespace(), scalar(text, at));
}

// The first scalar is already known to start an identifier.
rite identifier_end(text: &str, start: int) -> int {
    vessel mut at = after_scalar(text, start);
    while continues_identifier(text, at) {
        at = after_scalar(text, at);
    }
    return at;
}

rite line_end(text: &str, start: int) -> int {
    vessel mut at = start;
    while at < text.len() && byte(text, at) != 10 {
        at = at + 1;
    }
    return at;
}

// Block comments nest. Returns -1 when the comment is never closed.
rite block_comment_end(text: &str, start: int) -> int {
    vessel mut at = start + 2;
    vessel mut depth = 1;
    while depth > 0 {
        if at >= text.len() {
            return 0 - 1;
        }
        vessel b = byte(text, at);
        if b == 47 && byte(text, at + 1) == 42 {
            depth = depth + 1;
            at = at + 2;
        } else if b == 42 && byte(text, at + 1) == 47 {
            depth = depth - 1;
            at = at + 2;
        } else {
            at = at + 1;
        }
    }
    return at;
}

// Scan a string or character. The second part is false when the line ends first.
rite quoted_end(text: &str, start: int, quote: int) -> (int, bool) {
    vessel mut at = start + 1;
    while true {
        vessel mut b = byte(text, at);
        if b == quote {
            return (at + 1, true);
        }
        if b == 92 {
            at = at + 1;
            b = byte(text, at);
        }
        if b == 10 || b < 0 {
            return (at, false);
        }
        at = after_scalar(text, at);
    }
    return (at, false);
}

// The end of a lifetime, or -1 when the quote opens a character instead.
rite lifetime_end(text: &str, start: int) -> int {
    if !starts_identifier(text, start + 1) {
        return 0 - 1;
    }
    vessel end = identifier_end(text, start + 1);
    if byte(text, end) == 39 {
        return 0 - 1;
    }
    return end;
}

rite digits_end(text: &str, start: int) -> int {
    vessel mut at = start;
    while is_digit(byte(text, at)) || byte(text, at) == 95 {
        at = at + 1;
    }
    return at;
}

rite number(text: &str, start: int) -> (int, int) {
    vessel mut found = kind::INT;
    vessel mut at = digits_end(text, start);
    if byte(text, at) == 46 && is_digit(byte(text, at + 1)) {
        found = kind::FLOAT;
        at = digits_end(text, at + 1);
    }
    vessel first = byte(text, at);
    vessel second = byte(text, at + 1);
    if first == 112 && second == 120 && !continues_identifier(text, at + 2) {
        return (kind::LENGTH, at + 2);
    }
    if first == 109 && second == 115 && !continues_identifier(text, at + 2) {
        return (kind::DURATION, at + 2);
    }
    return (found, at);
}

rite word_kind(text: &str, start: int, end: int) -> int {
    // Keywords are lowercase ASCII, from `if` to `continue`.
    vessel first = byte(text, start);
    if end - start < 2 || end - start > 8 || first < 97 || first > 119 {
        return kind::IDENT;
    }
    match text.slice(start, end) {
        Some(word) => match word {
            "rite" => {
                return kind::RITE;
            },
            "culture" => {
                return kind::CULTURE;
            },
            "extern" => {
                return kind::EXTERN;
            },
            "vessel" => {
                return kind::VESSEL;
            },
            "mut" => {
                return kind::MUT;
            },
            "tissue" => {
                return kind::TISSUE;
            },
            "graft" => {
                return kind::GRAFT;
            },
            "expose" => {
                return kind::EXPOSE;
            },
            "fossil" => {
                return kind::FOSSIL;
            },
            "surface" => {
                return kind::SURFACE;
            },
            "token" => {
                return kind::TOKEN;
            },
            "derived" => {
                return kind::DERIVED;
            },
            "ambient" => {
                return kind::AMBIENT;
            },
            "when" => {
                return kind::WHEN;
            },
            "impl" => {
                return kind::IMPL;
            },
            "for" => {
                return kind::FOR;
            },
            "in" => {
                return kind::IN;
            },
            "while" => {
                return kind::WHILE;
            },
            "if" => {
                return kind::IF;
            },
            "else" => {
                return kind::ELSE;
            },
            "match" => {
                return kind::MATCH;
            },
            "return" => {
                return kind::RETURN;
            },
            "break" => {
                return kind::BREAK;
            },
            "continue" => {
                return kind::CONTINUE;
            },
            "as" => {
                return kind::AS;
            },
            "true" => {
                return kind::TRUE;
            },
            "false" => {
                return kind::FALSE;
            },
            _ => {
                return kind::IDENT;
            },
        },
        None => {
            return kind::IDENT;
        },
    }
}

// The operator that starts here and its length. EOF when there is none.
rite operator(text: &str, at: int) -> (int, int) {
    vessel next = byte(text, at + 1);
    match byte(text, at) {
        33 => {
            if next == 61 {
                return (kind::NEQ, 2);
            }
            return (kind::BANG, 1);
        },
        37 => {
            return (kind::PERCENT, 1);
        },
        38 => {
            if next == 109 && byte(text, at + 2) == 117 && byte(text, at + 3) == 116 && !continues_identifier(text, at + 4) {
                return (kind::AMP_MUT, 4);
            }
            if next == 38 {
                return (kind::AND_AND, 2);
            }
            return (kind::AMP, 1);
        },
        40 => {
            return (kind::LPAREN, 1);
        },
        41 => {
            return (kind::RPAREN, 1);
        },
        42 => {
            return (kind::STAR, 1);
        },
        43 => {
            if next == 43 {
                return (kind::PLUS_PLUS, 2);
            }
            return (kind::PLUS, 1);
        },
        44 => {
            return (kind::COMMA, 1);
        },
        45 => {
            if next == 62 {
                return (kind::ARROW, 2);
            }
            return (kind::MINUS, 1);
        },
        46 => {
            if next != 46 {
                return (kind::DOT, 1);
            }
            if byte(text, at + 2) == 61 {
                return (kind::DOT_DOT_EQ, 3);
            }
            return (kind::DOT_DOT, 2);
        },
        47 => {
            return (kind::SLASH, 1);
        },
        58 => {
            if next == 58 {
                return (kind::PATH_SEP, 2);
            }
            return (kind::COLON, 1);
        },
        59 => {
            return (kind::SEMI, 1);
        },
        60 => {
            if next == 61 {
                return (kind::LE, 2);
            }
            if next == 60 {
                return (kind::SHL, 2);
            }
            return (kind::LT, 1);
        },
        61 => {
            if next == 61 {
                return (kind::EQ, 2);
            }
            if next == 62 {
                return (kind::FAT_ARROW, 2);
            }
            return (kind::ASSIGN, 1);
        },
        62 => {
            if next == 61 {
                return (kind::GE, 2);
            }
            if next == 62 {
                return (kind::SHR, 2);
            }
            return (kind::GT, 1);
        },
        63 => {
            return (kind::QUESTION, 1);
        },
        91 => {
            return (kind::LBRACK, 1);
        },
        93 => {
            return (kind::RBRACK, 1);
        },
        94 => {
            return (kind::CARET, 1);
        },
        123 => {
            return (kind::LBRACE, 1);
        },
        124 => {
            if next == 124 {
                return (kind::OR_OR, 2);
            }
            return (kind::PIPE, 1);
        },
        125 => {
            return (kind::RBRACE, 1);
        },
        126 => {
            return (kind::TILDE, 1);
        },
        _ => {
            return (kind::EOF, after_scalar(text, at) - at);
        },
    }
}

/// Append the tokens and lesions of one file. Each row of a table is one entry:
/// kinds, starts and ends for tokens, faults, fault_starts and fault_ends for lesions.
expose rite lex(text: &str, kinds: &mut Vec[int], starts: &mut Vec[int], ends: &mut Vec[int], faults: &mut Vec[int], fault_starts: &mut Vec[int], fault_ends: &mut Vec[int]) {
    vessel mut previous = kind::EOF;
    vessel mut at = 0;
    while at < text.len() {
        if is_whitespace(text, at) {
            at = after_scalar(text, at);
            continue;
        }

        vessel start = at;
        vessel first = byte(text, start);
        vessel mut found = kind::EOF;
        vessel mut fault = 0 - 1;
        vessel mut fault_end = start + 1;

        if first == 47 && byte(text, start + 1) == 47 {
            at = line_end(text, start);
            if byte(text, start + 2) != 47 {
                continue;
            }
            found = kind::DOC;
        } else if first == 47 && byte(text, start + 1) == 42 {
            at = block_comment_end(text, start);
            if at >= 0 {
                continue;
            }
            at = text.len();
            fault = OPEN_COMMENT;
            fault_end = start + 2;
        } else if first == 34 {
            vessel (end, closed) = quoted_end(text, start, first);
            at = end;
            if closed {
                found = kind::STR;
            } else {
                fault = OPEN_STRING;
            }
        } else if first == 39 {
            if previous == kind::AMP {
                at = lifetime_end(text, start);
            } else {
                at = 0 - 1;
            }
            if at >= 0 {
                found = kind::LIFETIME;
            } else {
                vessel (end, closed) = quoted_end(text, start, first);
                at = end;
                if closed {
                    found = kind::CHAR;
                } else {
                    fault = OPEN_CHARACTER;
                }
            }
        } else if first == 35 {
            at = at + 1;
            while is_hex_digit(byte(text, at)) {
                at = at + 1;
            }
            fault_end = at;
            if at - start == 4 || at - start == 7 {
                found = kind::COLOR;
            } else {
                fault = MALFORMED_COLOR;
            }
        } else if is_digit(first) {
            vessel (scanned, end) = number(text, start);
            found = scanned;
            at = end;
        } else if starts_identifier(text, start) {
            at = identifier_end(text, start);
            found = word_kind(text, start, at);
        } else {
            vessel (scanned, length) = operator(text, start);
            found = scanned;
            at = start + length;
            if found == kind::EOF {
                fault = UNKNOWN_CHARACTER;
                fault_end = at;
            }
        }

        if fault >= 0 {
            faults.push(fault);
            fault_starts.push(start);
            fault_ends.push(fault_end);
        } else {
            kinds.push(found);
            starts.push(start);
            ends.push(at);
            previous = found;
        }
    }
    kinds.push(kind::EOF);
    starts.push(at);
    ends.push(at);
}

/// The text a token carries. Keywords, operators and EOF carry none.
expose rite payload(text: &str, which: int, start: int, end: int) -> str {
    if which >= kind::EOF {
        return "";
    }
    if which != kind::DOC {
        return piece(text, start, end);
    }
    vessel mut from = start + 3;
    vessel mut to = end;
    if to > from && byte(text, to - 1) == 13 {
        to = to - 1;
    }
    if from < to && byte(text, from) == 32 {
        from = from + 1;
    }
    return piece(text, from, to);
}

expose rite piece(text: &str, start: int, end: int) -> str {
    match text.slice(start, end) {
        Some(found) => {
            return found;
        },
        None => {
            return "";
        },
    }
}
