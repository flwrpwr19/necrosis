// Object files for macOS on ARM64, in the format that its linker reads.

graft std::collections::Vec;
graft machine;
graft octets;

// How to fill a place in the code: a jump, or a page and a place there.
fossil BRANCH: int = 2;
fossil PAGE: int = 3;
fossil PAGE_OFFSET: int = 4;
// The same for an entry in the table of addresses.
fossil TABLE_PAGE: int = 5;
fossil TABLE_PAGE_OFFSET: int = 6;

/// An external symbol, with a multiple of 2^4 as its address: 0400 0001.
fossil SHARED: int = 67108865;

/// What the header says of the object: the linker can move and drop what is between two
/// symbols. So no code runs on past the next symbol, or knows how far away one is.
fossil SEPARATE: int = 8192;

/// The oldest system for our programs, macOS 12. It is the first one that knows the form in
/// which our linker writes the pointers of a program.
expose fossil OLDEST: int = 786432;

/// The kit that a program says it was built with, macOS 13. From it macOS chooses how it
/// treats the program. With an older one, `sieve` took 4 % longer and our compiler 2.5 %.
fossil KIT: int = 851968;

fossil HEADER_SIZE: int = 32;
fossil SEGMENT_SIZE: int = 232;
fossil VERSION_SIZE: int = 24;
fossil SYMBOLS_SIZE: int = 24;
fossil GROUPS_SIZE: int = 80;
fossil FIX_SIZE: int = 8;
fossil SYMBOL_SIZE: int = 16;

// Some four-byte numbers in a row.
rite four(bytes: &mut Vec[int], first: int, second: int, third: int, fourth: int) {
    octets::number(&mut *bytes, first, 4);
    octets::number(&mut *bytes, second, 4);
    octets::number(&mut *bytes, third, 4);
    octets::number(&mut *bytes, fourth, 4);
}

rite section(bytes: &mut Vec[int], title: &str, segment: &str, at: int, size: int, start: int, alignment: int, fixes_start: int, fix_count: int, flags: int) {
    octets::name(&mut *bytes, title, 16);
    octets::name(&mut *bytes, segment, 16);
    octets::number(&mut *bytes, at, 8);
    octets::number(&mut *bytes, size, 8);
    four(&mut *bytes, start, alignment, fixes_start, fix_count);
    four(&mut *bytes, flags, 0, 0, 0);
}

// Names of C have a line before them, and the linker drops those with this letter.
rite prefix_of(kind: int) -> str {
    if kind == machine::CONSTANT_TEXT {
        return "l_";
    }
    return "_";
}

/// Add the bytes of an object with this code, constants, symbols and places to fill.
expose rite write(words: &Vec[int], data: &Vec[int], names: &Vec[str], symbols: &Vec[int], fixes: &Vec[int], bytes: &mut Vec[int]) {
    vessel mut kept = 0;
    vessel mut given = 0;
    vessel mut needed = 0;
    for i in 0..names.len() {
        if symbols[i * machine::SYMBOL] >= machine::MISSING {
            needed = needed + 1;
        } else if symbols[i * machine::SYMBOL] == machine::EXPOSED {
            given = given + 1;
        } else {
            kept = kept + 1;
        }
    }
    vessel fix_count = fixes.len() / machine::FIX;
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
        names_size = names_size + names[i].len() + 1 + prefix_of(symbols[i * machine::SYMBOL]).len();
    }

    // The format, the processor and its variant, and an object file.
    four(&mut *bytes, 4277009103, 16777228, 0, 1);
    four(&mut *bytes, 4, commands_size, SEPARATE, 0);

    // One segment without a name, which can be read, written and run.
    octets::number(&mut *bytes, 25, 4);
    octets::number(&mut *bytes, SEGMENT_SIZE, 4);
    octets::name(&mut *bytes, &"", 16);
    octets::number(&mut *bytes, 0, 8);
    octets::number(&mut *bytes, size, 8);
    octets::number(&mut *bytes, code_start, 8);
    octets::number(&mut *bytes, size, 8);
    four(&mut *bytes, 7, 7, 2, 0);
    // Only instructions.
    section(&mut *bytes, &"__text", &"__TEXT", 0, code_size, code_start, 2, fixes_start, fix_count, 2147484672);
    section(&mut *bytes, &"__const", &"__TEXT", data_at, data.len(), code_start + data_at, 3, 0, 0, 0);

    four(&mut *bytes, 50, VERSION_SIZE, 1, OLDEST);
    octets::number(&mut *bytes, KIT, 4);
    octets::number(&mut *bytes, 0, 4);

    four(&mut *bytes, 2, SYMBOLS_SIZE, symbols_start, names.len());
    octets::number(&mut *bytes, names_start, 4);
    octets::number(&mut *bytes, names_size, 4);

    four(&mut *bytes, 11, GROUPS_SIZE, 0, kept);
    four(&mut *bytes, kept, given, kept + given, needed);
    octets::name(&mut *bytes, &"", GROUPS_SIZE - 32);

    for i in 0..words.len() {
        octets::number(&mut *bytes, words[i], 4);
    }
    octets::align(&mut *bytes, 8);
    for i in 0..data.len() {
        bytes.push(data[i]);
    }
    octets::align(&mut *bytes, 8);

    for i in 0..fix_count {
        vessel to = fixes[i * machine::FIX + 1];
        vessel mut kind = BRANCH;
        if to == machine::TO_TEXT || to == machine::TO_STATE {
            kind = PAGE;
        } else if to == machine::TO_TEXT_PLACE || to == machine::TO_STATE_PLACE {
            kind = PAGE_OFFSET;
        } else if to == machine::TO_ENTRY {
            kind = TABLE_PAGE;
        } else if to == machine::TO_ENTRY_PLACE {
            kind = TABLE_PAGE_OFFSET;
        }
        octets::number(&mut *bytes, fixes[i * machine::FIX] * 4, 4);
        // The symbol, then whether the place counts from itself, its size of four bytes,
        // that it has a symbol, and the kind.
        vessel mut relative = 1;
        if kind == PAGE_OFFSET || kind == TABLE_PAGE_OFFSET {
            relative = 0;
        }
        octets::number(&mut *bytes, fixes[i * machine::FIX + 2], 3);
        octets::number(&mut *bytes, relative + 4 + 8 + kind * 16, 1);
    }

    vessel mut name_at = 1;
    for i in 0..names.len() {
        vessel kind = symbols[i * machine::SYMBOL];
        vessel at = symbols[i * machine::SYMBOL + 1];
        octets::number(&mut *bytes, name_at, 4);
        if kind == machine::MISSING {
            octets::number(&mut *bytes, 1, 4);
            octets::number(&mut *bytes, 0, 8);
        } else if kind == machine::ZEROED {
            octets::number(&mut *bytes, SHARED, 4);
            octets::number(&mut *bytes, at, 8);
        } else if kind == machine::CONSTANT_TEXT {
            octets::number(&mut *bytes, 14 + 2 * 256, 4);
            octets::number(&mut *bytes, data_at + at, 8);
        } else {
            vessel mut sort = 14;
            if kind == machine::EXPOSED {
                sort = 15;
            }
            octets::number(&mut *bytes, sort + 256, 4);
            octets::number(&mut *bytes, at * 4, 8);
        }
        name_at = name_at + names[i].len() + 1 + prefix_of(kind).len();
    }
    bytes.push(0);
    for i in 0..names.len() {
        vessel prefix = prefix_of(symbols[i * machine::SYMBOL]);
        octets::name(&mut *bytes, &prefix, prefix.len());
        octets::name(&mut *bytes, &names[i], names[i].len() + 1);
    }
}
