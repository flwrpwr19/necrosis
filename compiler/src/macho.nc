// Object files for macOS on ARM64, in the format that its linker reads.

graft std::collections::Vec;
graft lexer;

/// A place in the code for the linker to fill: its word, how, and the symbol.
expose fossil FIX: int = 3;
expose fossil BRANCH: int = 2;
expose fossil PAGE: int = 3;
expose fossil PAGE_OFFSET: int = 4;

// A symbol: what it is, and its place there. Those of this object come first, then what
// it gives to others, and then what it needs from them.
fossil SYMBOL: int = 2;
expose fossil CODE: int = 0;
expose fossil CONSTANT: int = 1;
/// Code that other objects can call.
expose fossil EXPOSED: int = 2;
expose fossil MISSING: int = 3;

fossil HEADER_SIZE: int = 32;
fossil SEGMENT_SIZE: int = 232;
fossil VERSION_SIZE: int = 24;
fossil SYMBOLS_SIZE: int = 24;
fossil GROUPS_SIZE: int = 80;
fossil FIX_SIZE: int = 8;
fossil SYMBOL_SIZE: int = 16;

expose rite fix(fixes: &mut Vec[int], word: int, kind: int, symbol_number: int) {
    fixes.push(word);
    fixes.push(kind);
    fixes.push(symbol_number);
}

expose rite symbol(symbols: &mut Vec[int], kind: int, at: int) {
    symbols.push(kind);
    symbols.push(at);
}

rite number(bytes: &mut Vec[int], value: int, size: int) {
    vessel mut rest = value;
    for _ in 0..size {
        bytes.push(rest % 256);
        rest = rest / 256;
    }
}

// Some four-byte numbers in a row.
rite four(bytes: &mut Vec[int], first: int, second: int, third: int, fourth: int) {
    number(&mut *bytes, first, 4);
    number(&mut *bytes, second, 4);
    number(&mut *bytes, third, 4);
    number(&mut *bytes, fourth, 4);
}

// A name in a field of this size, or with a zero after it.
rite name(bytes: &mut Vec[int], text: &str, size: int) {
    for i in 0..text.len() {
        bytes.push(lexer::byte(text, i));
    }
    for _ in text.len()..size {
        bytes.push(0);
    }
}

rite align(bytes: &mut Vec[int], size: int) {
    while bytes.len() % size != 0 {
        bytes.push(0);
    }
}

rite section(bytes: &mut Vec[int], title: &str, segment: &str, at: int, size: int, start: int, alignment: int, fixes_start: int, fix_count: int, flags: int) {
    name(&mut *bytes, title, 16);
    name(&mut *bytes, segment, 16);
    number(&mut *bytes, at, 8);
    number(&mut *bytes, size, 8);
    four(&mut *bytes, start, alignment, fixes_start, fix_count);
    four(&mut *bytes, flags, 0, 0, 0);
}

/// Add the bytes of an object with this code, constants, symbols and places to fill.
expose rite write(words: &Vec[int], data: &Vec[int], names: &Vec[str], symbols: &Vec[int], fixes: &Vec[int], bytes: &mut Vec[int]) {
    vessel mut kept = 0;
    vessel mut given = 0;
    vessel mut needed = 0;
    for i in 0..names.len() {
        if symbols[i * SYMBOL] == MISSING {
            needed = needed + 1;
        } else if symbols[i * SYMBOL] == EXPOSED {
            given = given + 1;
        } else {
            kept = kept + 1;
        }
    }
    vessel fix_count = fixes.len() / FIX;
    vessel commands_size = SEGMENT_SIZE + VERSION_SIZE + SYMBOLS_SIZE + GROUPS_SIZE;
    vessel code_start = HEADER_SIZE + commands_size;
    vessel code_size = words.len() * 4;
    // The constants start at a multiple of eight.
    vessel data_at = (code_size + 7) / 8 * 8;
    vessel size = data_at + data.len();
    vessel fixes_start = (code_start + size + 7) / 8 * 8;
    vessel symbols_start = fixes_start + fix_count * FIX_SIZE;
    vessel names_start = symbols_start + names.len() * SYMBOL_SIZE;
    // The first name is empty.
    vessel mut names_size = 1;
    for i in 0..names.len() {
        names_size = names_size + names[i].len() + 1;
    }

    // The format, the processor and its variant, and an object file.
    four(&mut *bytes, 4277009103, 16777228, 0, 1);
    four(&mut *bytes, 4, commands_size, 0, 0);

    // One segment without a name, which can be read, written and run.
    number(&mut *bytes, 25, 4);
    number(&mut *bytes, SEGMENT_SIZE, 4);
    name(&mut *bytes, &"", 16);
    number(&mut *bytes, 0, 8);
    number(&mut *bytes, size, 8);
    number(&mut *bytes, code_start, 8);
    number(&mut *bytes, size, 8);
    four(&mut *bytes, 7, 7, 2, 0);
    // Only instructions.
    section(&mut *bytes, &"__text", &"__TEXT", 0, code_size, code_start, 2, fixes_start, fix_count, 2147484672);
    section(&mut *bytes, &"__const", &"__TEXT", data_at, data.len(), code_start + data_at, 3, 0, 0, 0);

    // For macOS 11, the first on ARM64.
    four(&mut *bytes, 50, VERSION_SIZE, 1, 720896);
    number(&mut *bytes, 720896, 4);
    number(&mut *bytes, 0, 4);

    four(&mut *bytes, 2, SYMBOLS_SIZE, symbols_start, names.len());
    number(&mut *bytes, names_start, 4);
    number(&mut *bytes, names_size, 4);

    four(&mut *bytes, 11, GROUPS_SIZE, 0, kept);
    four(&mut *bytes, kept, given, kept + given, needed);
    name(&mut *bytes, &"", GROUPS_SIZE - 32);

    for i in 0..words.len() {
        number(&mut *bytes, words[i], 4);
    }
    align(&mut *bytes, 8);
    for i in 0..data.len() {
        bytes.push(data[i]);
    }
    align(&mut *bytes, 8);

    for i in 0..fix_count {
        vessel kind = fixes[i * FIX + 1];
        number(&mut *bytes, fixes[i * FIX] * 4, 4);
        // The symbol, then whether the place counts from itself, its size of four bytes,
        // that it has a symbol, and the kind.
        vessel mut relative = 1;
        if kind == PAGE_OFFSET {
            relative = 0;
        }
        number(&mut *bytes, fixes[i * FIX + 2], 3);
        number(&mut *bytes, relative + 4 + 8 + kind * 16, 1);
    }

    vessel mut name_at = 1;
    for i in 0..names.len() {
        vessel kind = symbols[i * SYMBOL];
        vessel at = symbols[i * SYMBOL + 1];
        number(&mut *bytes, name_at, 4);
        if kind == MISSING {
            number(&mut *bytes, 1, 4);
            number(&mut *bytes, 0, 8);
        } else if kind == CONSTANT {
            number(&mut *bytes, 14 + 2 * 256, 4);
            number(&mut *bytes, data_at + at, 8);
        } else {
            vessel mut sort = 14;
            if kind == EXPOSED {
                sort = 15;
            }
            number(&mut *bytes, sort + 256, 4);
            number(&mut *bytes, at, 8);
        }
        name_at = name_at + names[i].len() + 1;
    }
    bytes.push(0);
    for i in 0..names.len() {
        name(&mut *bytes, &names[i], names[i].len() + 1);
    }
}
