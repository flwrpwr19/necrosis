// Gets the tables ready for the checker, with what it needs from the text itself.

graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;
graft arena;
graft decimals;
graft facts;
graft kind;
graft lexer;
graft literal;
graft names::FALSE;
graft names::TRUE;
graft names::intern;
graft project;
graft tree;
graft types;
graft witness;

/// The place of a literal that cannot be chosen for a missing pattern.
fossil NO_ORDINAL: int = -1;

// The number that a decimal text without redundant zeros stands for, or -1.
rite plain_number(text: &str) -> int {
    vessel length = text.len();
    if length == 0 || length > 15 || length > 1 && lexer::byte(text, 0) == 48 {
        return -1;
    }
    for at in 0..length {
        if !lexer::is_digit(lexer::byte(text, at)) {
            return -1;
        }
    }
    return literal::integer(text, 0, length);
}

rite quoted(text: &str, start: int, end: int, quote: str, code: int) -> str {
    vessel mut found = quote;
    vessel mut at = start + 1;
    while at < end - 1 {
        vessel (character, next) = literal::character(text, at);
        if character < 128 {
            found = found ++ witness::escaped(character, code);
        } else {
            found = found ++ lexer::piece(text, at, next);
        }
        at = next;
    }
    return found ++ quote;
}

// The place of a character when a missing one is chosen: the small letters are first.
rite character_ordinal(code: int) -> int {
    if code >= 97 && code < 123 {
        return code - 97;
    } else if code < 97 {
        return code + 26;
    } else if code >= 57344 {
        return code - 2048;
    }
    return code;
}

// The text of a literal pattern, by which equal ones are the same, and its place in
// the order of its type. The text is empty for one that no pattern can have.
rite literal_text(text: &str, sort: int, start: int, end: int, negative: bool) -> (str, int) {
    if sort == tree::INT {
        vessel value = literal::integer(text, start, end);
        if value == literal::MIN_MAGNITUDE {
            return ("-9223372036854775808", NO_ORDINAL);
        } else if negative {
            return (fmt::format("{}", 0 - value), 0 - value);
        }
        return (fmt::format("{}", value), value);
    } else if sort == tree::FLOAT {
        vessel mut digits = literal::decimal(text, start, end);
        vessel whole = plain_number(&digits);
        if whole != -1 {
            digits = digits ++ ".0";
        }
        if negative && whole != 0 {
            return ("-" ++ digits, NO_ORDINAL);
        }
        return (digits, whole);
    } else if sort == tree::CHAR {
        vessel (code, _) = literal::character(text, start + 1);
        return (quoted(text, start, end, "'", 39), character_ordinal(code));
    } else if sort == tree::STR {
        vessel content = lexer::piece(text, start + 1, end - 1);
        vessel mut ordinal = 0;
        if content.len() > 0 {
            ordinal = plain_number(&content);
            if ordinal != -1 {
                ordinal = ordinal + 1;
            }
        }
        return (quoted(text, start, end, "\"", 34), ordinal);
    } else if sort == tree::COLOR {
        vessel value = literal::color(text, start, end);
        return (witness::color(value), value);
    }
    return ("", NO_ORDINAL);
}

rite note_pattern(text: &str, ids: &mut Map[str, int], names: &mut Vec[str], tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], pattern: int) {
    vessel mut value = nodes[pattern + tree::CHILDREN];
    vessel negative = nodes[value] == tree::UNARY;
    if negative {
        value = nodes[value + tree::CHILDREN];
    }
    vessel word = nodes[value + tree::DETAIL];
    if nodes[value] == tree::BOOL {
        vessel mut name = FALSE;
        if project::is_kind(tokens, word, kind::TRUE) {
            name = TRUE;
        }
        facts::set_note(&mut *rows, pattern, facts::MARK, name);
        return;
    }
    vessel (start, end) = project::token_place(tokens, word);
    vessel (written, ordinal) = literal_text(text, nodes[value], start, end, negative);
    if written.len() != 0 {
        vessel name = intern(&mut *ids, &mut *names, written);
        facts::set_note(&mut *rows, pattern, facts::MARK, name);
        facts::set_note(&mut *rows, pattern, facts::TARGET, ordinal);
    }
}

// The number of placeholders in a template, and the places of the text around them.
rite note_template(text: &str, rows: &mut Vec[int], template: int, start: int, end: int) {
    vessel mut cuts = Vec::new();
    vessel count = literal::placeholders(text, start, end, &mut cuts);
    facts::set_note(&mut *rows, template, facts::MARK, count);
    if count < 0 {
        return;
    }
    vessel parts = rows.len();
    rows.push(start + 1);
    for i in 0..cuts.len() {
        rows.push(cuts[i]);
    }
    rows.push(end - 1);
    facts::set_note(&mut *rows, template, facts::TARGET, parts);
}

rite note_literals(text: &str, ids: &mut Map[str, int], names: &mut Vec[str], tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], first: int, end: int) {
    vessel mut node = first;
    while node < end {
        vessel sort = nodes[node];
        if sort == tree::INT {
            vessel (from, to) = project::token_place(tokens, nodes[node + tree::DETAIL]);
            facts::set_note(&mut *rows, node, facts::MARK, literal::integer(text, from, to));
        } else if sort == tree::FLOAT {
            vessel (from, to) = project::token_place(tokens, nodes[node + tree::DETAIL]);
            facts::set_note(&mut *rows, node, facts::MARK, decimals::bits(text, from, to));
        } else if sort == tree::CHAR {
            vessel (from, _) = project::token_place(tokens, nodes[node + tree::DETAIL]);
            vessel (code, _) = literal::character(text, from + 1);
            facts::set_note(&mut *rows, node, facts::MARK, code);
        } else if sort == tree::LITERAL_PATTERN {
            note_pattern(text, &mut *ids, &mut *names, tokens, nodes, &mut *rows, node);
        } else if sort == tree::CALL && nodes[node + tree::COUNT] > 1 {
            vessel template = nodes[node + tree::CHILDREN + 1];
            if nodes[template] == tree::STR {
                vessel (from, to) = project::token_place(tokens, nodes[template + tree::DETAIL]);
                note_template(text, &mut *rows, template, from, to);
            }
        }
        node = node + tree::CHILDREN + nodes[node + tree::COUNT];
    }
}

// Every name by its text, merged from sorted runs that double in width.
rite sorted_names(names: &Vec[str]) -> Vec[int] {
    vessel count = names.len();
    vessel mut sorted = Vec::new();
    for name in 0..count {
        sorted.push(name);
    }
    vessel mut width = 1;
    while width < count {
        vessel mut merged = Vec::new();
        vessel mut start = 0;
        while start < count {
            vessel middle = least(start + width, count);
            vessel end = least(middle + width, count);
            vessel mut left = start;
            vessel mut right = middle;
            while left < middle || right < end {
                if right == end || left < middle && names[sorted[left]] < names[sorted[right]] {
                    merged.push(sorted[left]);
                    left = left + 1;
                } else {
                    merged.push(sorted[right]);
                    right = right + 1;
                }
            }
            start = end;
        }
        sorted = merged;
        width = width * 2;
    }
    return sorted;
}

rite least(left: int, right: int) -> int {
    if left < right {
        return left;
    }
    return right;
}

rite rank_names(names: &Vec[str], rows: &mut Vec[int]) {
    vessel sorted = sorted_names(names);
    vessel base = rows.len();
    rows[arena::RANKS] = base;
    for _ in 0..names.len() {
        rows.push(0);
    }
    for rank in 0..sorted.len() {
        rows[base + sorted[rank]] = rank;
        // The names that start with an underscore are next to each other.
        if names[sorted[rank]] < "_" {
            rows[arena::UNDERSCORES] = rank + 1;
        }
        if names[sorted[rank]] < "`" {
            rows[arena::UNDERSCORES + 1] = rank + 1;
        }
    }
}

/// Prepare a project whose names are resolved.
expose rite prepare(texts: &Vec[str], ids: &mut Map[str, int], names: &mut Vec[str], tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) {
    types::prepare(&mut *rows);
    vessel notes = rows.len();
    rows[arena::NOTES] = notes;
    for _ in 0..nodes.len() {
        rows.push(0);
    }
    vessel mut tome = rows[arena::TOMES];
    while tome != arena::NONE {
        vessel next = rows[tome + arena::NEXT];
        vessel mut end = nodes.len();
        if next != arena::NONE {
            end = rows[next + arena::ROOT];
        }
        vessel first = rows[tome + arena::ROOT];
        note_literals(&texts[rows[tome + arena::ID]], &mut *ids, &mut *names, tokens, nodes, &mut *rows, first, end);
        tome = next;
    }
    rank_names(&*names, &mut *rows);
    facts::index(tokens, &mut *rows, &mut *links);
}
