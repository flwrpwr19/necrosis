// Object files for Linux on x64, in the format that its linkers read.

graft std::collections::Vec;
graft machine;
graft octets;

fossil HEADER_SIZE: int = 64;
fossil SECTION_SIZE: int = 64;
fossil SYMBOL_SIZE: int = 24;
fossil FIX_SIZE: int = 24;

/// The sections in their order after an empty one, with the names in `section_names`.
fossil CODE_SECTION: int = 1;
fossil CONSTANT_SECTION: int = 2;
fossil SYMBOL_SECTION: int = 4;
fossil NAME_SECTION: int = 5;
fossil SECTION_NAMES: int = 6;
fossil SECTIONS: int = 8;
/// Instead of a section, for memory that starts as zeros. Its symbol has an alignment as
/// its place.
fossil SHARED_SECTION: int = 65522;
fossil STATE_ALIGNMENT: int = 16;

// What a section has.
fossil CONTENT: int = 1;
fossil SYMBOLS: int = 2;
fossil NAMES: int = 3;
fossil FIXES: int = 4;

/// Four thousand million, which moves a number to the upper half of eight bytes.
fossil UPPER: int = 4294967296;
/// How to fill a place: the distance to a constant, or to a rite, perhaps by a table.
fossil DISTANCE: int = 2;
fossil CALL_DISTANCE: int = 4;
/// The distance to an entry in the table of addresses.
fossil ENTRY_DISTANCE: int = 9;

rite section_names() -> Vec[str] {
    // The last one says that the stack has no code.
    return ".text .rodata .rela.text .symtab .strtab .shstrtab .note.GNU-stack".split(" ");
}

// A section: its name, what it has, its place in the file and its size. The rest depends
// on what it has.
rite section(bytes: &mut Vec[int], name_at: int, kind: int, flags: int, start: int, size: int, link: int, more: int, alignment: int, row: int) {
    octets::number(&mut *bytes, name_at, 4);
    octets::number(&mut *bytes, kind, 4);
    octets::number(&mut *bytes, flags, 8);
    octets::number(&mut *bytes, 0, 8);
    octets::number(&mut *bytes, start, 8);
    octets::number(&mut *bytes, size, 8);
    octets::number(&mut *bytes, link, 4);
    octets::number(&mut *bytes, more, 4);
    octets::number(&mut *bytes, alignment, 8);
    octets::number(&mut *bytes, row, 8);
}

rite symbol(bytes: &mut Vec[int], name_at: int, kind: int, section_number: int, at: int, size: int) {
    octets::number(&mut *bytes, name_at, 4);
    octets::number(&mut *bytes, kind, 2);
    octets::number(&mut *bytes, section_number, 2);
    octets::number(&mut *bytes, at, 8);
    octets::number(&mut *bytes, size, 8);
}

// A multiple of eight that is not less.
rite rounded(size: int) -> int {
    return (size + 7) / 8 * 8;
}

/// Add the bytes of an object with this code, constants, symbols and places to fill.
expose rite write(words: &Vec[int], data: &Vec[int], names: &Vec[str], symbols: &Vec[int], fixes: &Vec[int], bytes: &mut Vec[int]) {
    vessel fix_count = fixes.len() / machine::FIX;
    vessel titles = section_names();
    // The first name is empty.
    vessel mut names_size = 1;
    vessel mut kept = 1;
    for i in 0..names.len() {
        names_size = names_size + names[i].len() + 1;
        if symbols[i * machine::SYMBOL] < machine::EXPOSED {
            kept = kept + 1;
        }
    }
    vessel mut titles_size = 1;
    for i in 0..titles.len() {
        titles_size = titles_size + titles[i].len() + 1;
    }
    vessel mut starts = Vec::new();
    vessel mut sizes = Vec::new();
    sizes.push(words.len());
    sizes.push(data.len());
    sizes.push(fix_count * FIX_SIZE);
    sizes.push((names.len() + 1) * SYMBOL_SIZE);
    sizes.push(names_size);
    sizes.push(titles_size);
    sizes.push(0);
    vessel mut end = HEADER_SIZE;
    for i in 0..sizes.len() {
        starts.push(end);
        end = rounded(end + sizes[i]);
    }

    // The format, for 64 bits with the lowest byte first.
    octets::number(&mut *bytes, 1179403647, 4);
    octets::number(&mut *bytes, 65794, 4);
    octets::number(&mut *bytes, 0, 8);
    // An object file for x64.
    octets::number(&mut *bytes, 1, 2);
    octets::number(&mut *bytes, 62, 2);
    octets::number(&mut *bytes, 1, 4);
    octets::number(&mut *bytes, 0, 8);
    octets::number(&mut *bytes, 0, 8);
    octets::number(&mut *bytes, end, 8);
    octets::number(&mut *bytes, 0, 4);
    octets::number(&mut *bytes, HEADER_SIZE, 2);
    octets::number(&mut *bytes, 0, 4);
    octets::number(&mut *bytes, SECTION_SIZE, 2);
    octets::number(&mut *bytes, SECTIONS, 2);
    octets::number(&mut *bytes, SECTION_NAMES, 2);

    for i in 0..words.len() {
        bytes.push(words[i]);
    }
    octets::align(&mut *bytes, 8);
    for i in 0..data.len() {
        bytes.push(data[i]);
    }
    octets::align(&mut *bytes, 8);

    for i in 0..fix_count {
        vessel row = i * machine::FIX;
        octets::number(&mut *bytes, fixes[row], 8);
        vessel mut kind = CALL_DISTANCE;
        // The distance counts from the end of its four bytes.
        vessel mut more = -4;
        if fixes[row + 1] == machine::TO_TEXT {
            kind = DISTANCE;
            more = machine::TEXT_HEADER - 4;
        } else if fixes[row + 1] == machine::TO_STATE {
            kind = DISTANCE;
        } else if fixes[row + 1] == machine::TO_ENTRY {
            kind = ENTRY_DISTANCE;
        }
        octets::number(&mut *bytes, (fixes[row + 2] + 1) * UPPER + kind, 8);
        octets::number(&mut *bytes, more, 8);
    }

    symbol(&mut *bytes, 0, 0, 0, 0, 0);
    vessel mut name_at = 1;
    for i in 0..names.len() {
        vessel kind = symbols[i * machine::SYMBOL];
        vessel at = symbols[i * machine::SYMBOL + 1];
        // Whether others see it, and then whether it is data or code.
        if kind == machine::MISSING {
            symbol(&mut *bytes, name_at, 16, 0, 0, 0);
        } else if kind == machine::ZEROED {
            symbol(&mut *bytes, name_at, 17, SHARED_SECTION, STATE_ALIGNMENT, at);
        } else if kind == machine::CONSTANT_TEXT {
            symbol(&mut *bytes, name_at, 1, CONSTANT_SECTION, at, 0);
        } else if kind == machine::EXPOSED {
            symbol(&mut *bytes, name_at, 18, CODE_SECTION, at, 0);
        } else {
            symbol(&mut *bytes, name_at, 2, CODE_SECTION, at, 0);
        }
        name_at = name_at + names[i].len() + 1;
    }
    octets::names(&mut *bytes, names);
    octets::align(&mut *bytes, 8);
    octets::names(&mut *bytes, &titles);
    octets::align(&mut *bytes, 8);

    section(&mut *bytes, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    name_at = 1;
    for i in 0..titles.len() {
        vessel start = starts[i];
        vessel size = sizes[i];
        if i == 0 {
            // It is in memory as code.
            section(&mut *bytes, name_at, CONTENT, 6, start, size, 0, 0, 16, 0);
        } else if i == 1 {
            section(&mut *bytes, name_at, CONTENT, 2, start, size, 0, 0, 8, 0);
        } else if i == 2 {
            // The places are in the code.
            section(&mut *bytes, name_at, FIXES, 64, start, size, SYMBOL_SECTION, CODE_SECTION, 8, FIX_SIZE);
        } else if i == 3 {
            // The symbols that others see come after `kept` ones.
            section(&mut *bytes, name_at, SYMBOLS, 0, start, size, NAME_SECTION, kept, 8, SYMBOL_SIZE);
        } else if i == 6 {
            section(&mut *bytes, name_at, CONTENT, 0, start, size, 0, 0, 1, 0);
        } else {
            section(&mut *bytes, name_at, NAMES, 0, start, size, 0, 0, 1, 0);
        }
        name_at = name_at + titles[i].len() + 1;
    }
}
