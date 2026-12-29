// Reads an object file for macOS on ARM64: the parts that a linker can place, the symbols
// in them, and the places that need an address.
//
// The object can be damaged. Every place and size in it is compared with its end before it
// is used. Whatever is unknown here is an error, as a linker that guesses makes programs
// that are wrong.

graft std::collections::Vec;
graft std::fmt;

/// The size of the row of a part, and its fields: the number of its file, what it is for,
/// its place in the bytes, which is 0 if it is zeroed, its size, its alignment in bytes, its
/// address modulo that, and the rows of its fixes, which are in order of their places.
expose fossil PART: int = 8;
expose fossil FILE: int = 0;
expose fossil ROOM: int = 1;
expose fossil START: int = 2;
expose fossil SIZE: int = 3;
expose fossil ALIGNMENT: int = 4;
expose fossil REMAINDER: int = 5;
expose fossil FIRST_FIX: int = 6;
expose fossil FIX_COUNT: int = 7;

// What a part is for.
expose fossil CODE: int = 1;
expose fossil CONSTANT: int = 2;
expose fossil TEXT: int = 3;
expose fossil POINTERS: int = 4;
expose fossil ZEROED: int = 5;

/// The size of the row of a symbol, and its fields: its part, or `NONE` if it is undefined
/// or in a section that is left out, its place in the part, who can use it, and the size of
/// a common symbol. Each common symbol has a part of its own.
expose fossil SYMBOL: int = 4;
expose fossil SYMBOL_PART: int = 0;
expose fossil SYMBOL_OFFSET: int = 1;
expose fossil SCOPE: int = 2;
expose fossil SYMBOL_SIZE: int = 3;
expose fossil NONE: int = -1;

// Who can use a symbol: its object, or all. A common one is shared by all that have it.
expose fossil OWN: int = 1;
expose fossil ALL: int = 2;
expose fossil COMMON: int = 3;

/// The size of the row of a fix, and its fields: its place in its part, its kind, the symbol
/// whose address it needs, and what to add to that.
expose fossil FIX: int = 4;
expose fossil FIX_OFFSET: int = 0;
expose fossil KIND: int = 1;
expose fossil FIX_SYMBOL: int = 2;
expose fossil ADDEND: int = 3;

// The kinds, with the numbers of `ARM64_RELOC`. The last one is a part of the fix after it,
// and is in no row.
expose fossil POINTER: int = 0;
expose fossil BRANCH: int = 2;
expose fossil PAGE: int = 3;
expose fossil PAGE_OFFSET: int = 4;
expose fossil TABLE_PAGE: int = 5;
expose fossil TABLE_PAGE_OFFSET: int = 6;
fossil ADDITION: int = 10;

/// The alignment of a common symbol.
fossil COMMON_ALIGNMENT: int = 16;

// The row of a section while its object is read. Its room, which is `NONE` if it is left
// out, its start, size and alignment have the places that they have in the row of a part.
fossil SECTION: int = 7;
fossil ADDRESS: int = 0;
fossil SECTION_FIXES: int = 5;
fossil FIXES_AT: int = 6;

fossil HEADER_SIZE: int = 32;
fossil SEGMENT_SIZE: int = 72;
fossil SECTION_SIZE: int = 80;
fossil SYMBOL_BYTES: int = 16;
fossil FIX_BYTES: int = 8;

/// The largest section or common symbol, as places in one have to fit in 31 bits.
fossil LARGEST: int = 2147483647;
/// As many symbols as fit in 24 bits.
fossil MOST_SYMBOLS: int = 16777216;
fossil MOST_SECTIONS: int = 255;
fossil LONGEST_NAME: int = 1024;
/// A page of memory, which is the largest alignment that a program keeps, as a power of two.
fossil PAGE_POWER: int = 14;

/// The characters from 32 to 126.
fossil CHARACTERS: str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz\{|\}~";

/* ------------------------------------------------------------ numbers and names */

// A number of four bytes.
rite four(bytes: &Vec[int], at: int) -> int {
    return bytes[at] | bytes[at + 1] << 8 | bytes[at + 2] << 16 | bytes[at + 3] << 24;
}

// A number of eight bytes, or -1 if it is 2^47 or more, where no program has an address.
rite eight(bytes: &Vec[int], at: int) -> int {
    vessel high = four(bytes, at + 4);
    if high >= 32768 {
        return -1;
    }
    return four(bytes, at) | high << 32;
}

// Whether this many bytes from here on are in an object of this size.
rite fits(at: int, size: int, limit: int) -> bool {
    return size <= limit && at <= limit - size;
}

rite characters() -> Vec[str] {
    vessel mut found = Vec::new();
    for i in 0..CHARACTERS.len() {
        match CHARACTERS.slice(i, i + 1) {
            Some(character) => {
                found.push(character);
            },
            None => {},
        }
    }
    return found;
}

// The text up to a zero or this end.
rite text(bytes: &Vec[int], characters: &Vec[str], start: int, end: int) -> Result[str, str] {
    vessel mut found = "";
    vessel mut at = start;
    while at < end && bytes[at] != 0 {
        if bytes[at] < 32 || bytes[at] > 126 {
            return Err(fmt::format("a name with the byte {} after '{}'", bytes[at], found));
        }
        found = found ++ characters[bytes[at] - 32];
        at = at + 1;
    }
    return Ok(found);
}

// The name of a symbol, which needs a zero after it.
rite name_at(bytes: &Vec[int], characters: &Vec[str], start: int, end: int) -> Result[str, str] {
    vessel mut last = end;
    if last - start > LONGEST_NAME {
        last = start + LONGEST_NAME;
    }
    vessel name = text(bytes, characters, start, last)?;
    if start + name.len() >= last {
        return Err("a name without an end, or a very long one");
    }
    if name == "" {
        return Err("a symbol without a name");
    }
    return Ok(name);
}

// Sort numbers in n log n steps, by merging ever longer runs.
rite sort(keys: &mut Vec[int]) {
    vessel count = keys.len();
    vessel mut merged = Vec::new();
    for i in 0..count {
        merged.push(0);
    }
    vessel mut run = 1;
    while run < count {
        vessel mut start = 0;
        while start < count {
            vessel middle = least(start + run, count);
            vessel end = least(middle + run, count);
            vessel mut left = start;
            vessel mut right = middle;
            for to in start..end {
                if left < middle && (right == end || keys[left] <= keys[right]) {
                    merged[to] = keys[left];
                    left = left + 1;
                } else {
                    merged[to] = keys[right];
                    right = right + 1;
                }
            }
            start = end;
        }
        for i in 0..count {
            keys[i] = merged[i];
        }
        run = run * 2;
    }
}

rite least(first: int, second: int) -> int {
    if first < second {
        return first;
    }
    return second;
}

/* ---------------------------------------------------------- header and commands */

// Whether the object says that what is between two symbols can move.
rite read_header(bytes: &Vec[int], start: int, limit: int) -> Result[bool, str] {
    if limit < HEADER_SIZE {
        return Err("an object that is cut off");
    }
    // The format, ARM64 without a variant, and an object file.
    if four(bytes, start) != 4277009103 || four(bytes, start + 4) != 16777228 || four(bytes, start + 8) != 0 || four(bytes, start + 12) != 1 {
        return Err("a file that is no object for ARM64");
    }
    vessel flags = four(bytes, start + 24);
    if flags != 0 && flags != 8192 {
        return Err(fmt::format("an object with the flags {}", flags));
    }
    return Ok(flags != 0);
}

// Read the commands. `table` gets where the symbols and their names are.
rite read_commands(bytes: &Vec[int], characters: &Vec[str], start: int, limit: int, sections: &mut Vec[int], table: &mut Vec[int], versions: &mut Vec[int]) -> Result[int, str] {
    vessel size = four(bytes, start + 20);
    if !fits(HEADER_SIZE, size, limit) {
        return Err("commands that are cut off");
    }
    vessel end = start + HEADER_SIZE + size;
    vessel mut at = start + HEADER_SIZE;
    vessel mut has_segment = false;
    vessel mut has_version = false;
    for _ in 0..four(bytes, start + 16) {
        if end - at < 8 {
            return Err("commands that are cut off");
        }
        vessel command = four(bytes, at);
        vessel length = four(bytes, at + 4);
        if length < 8 || length > end - at {
            return Err(fmt::format("the command {} with the size {}", command, length));
        }
        if command == 25 && !has_segment && length >= SEGMENT_SIZE {
            has_segment = true;
            read_sections(bytes, characters, start, limit, at, length, end - start, &mut *sections)?;
        } else if command == 50 && !has_version && length >= 24 {
            has_version = true;
            if four(bytes, at + 8) != 1 {
                return Err("an object for another system than macOS");
            }
            add_version(&mut *versions, four(bytes, at + 12), four(bytes, at + 16));
        } else if command == 2 && table.len() == 0 && length == 24 {
            for i in 0..4 {
                table.push(four(bytes, at + 8 + i * 4));
            }
        } else if command != 11 && command != 46 {
            // Not the groups of the symbols or hints for faster code, which are not needed.
            return Err(fmt::format("the command {}, which is unknown, damaged or there twice", command));
        }
        at = at + length;
    }
    if at != end || !has_segment || !has_version || table.len() == 0 {
        return Err("an object without sections, symbols or a version");
    }
    return Ok(0);
}

rite add_version(versions: &mut Vec[int], system: int, kit: int) {
    if versions.len() == 0 {
        versions.push(system);
        versions.push(kit);
        return;
    }
    if system > versions[0] {
        versions[0] = system;
    }
    if kit > versions[1] {
        versions[1] = kit;
    }
}

/* -------------------------------------------------------------------- sections */

// Read the sections of a segment. The bytes and the fixes of each come after those of the
// one before, so that together they are no larger than the object.
rite read_sections(bytes: &Vec[int], characters: &Vec[str], start: int, limit: int, at: int, length: int, first: int, sections: &mut Vec[int]) -> Result[int, str] {
    vessel count = four(bytes, at + 64);
    if count > MOST_SECTIONS || length != SEGMENT_SIZE + count * SECTION_SIZE {
        return Err(fmt::format("a segment with {} sections", count));
    }
    vessel mut bytes_end = start + first;
    vessel mut fixes_end = start + first;
    for i in 0..count {
        vessel row = sections.len();
        vessel place = at + SEGMENT_SIZE + i * SECTION_SIZE;
        vessel title = text(bytes, characters, place + 16, place + 32)? ++ "," ++ text(bytes, characters, place, place + 16)?;
        read_section(bytes, start, limit, place, title, &mut *sections)?;
        if sections[row + ROOM] == NONE {
            continue;
        }
        if sections[row + ROOM] != ZEROED && sections[row + SIZE] != 0 {
            if sections[row + START] < bytes_end {
                return Err(fmt::format("the section {}, which overlaps another", title));
            }
            bytes_end = sections[row + START] + sections[row + SIZE];
        }
        if sections[row + SECTION_FIXES] != 0 {
            if sections[row + FIXES_AT] < fixes_end {
                return Err(fmt::format("the section {}, whose relocations overlap others", title));
            }
            fixes_end = sections[row + FIXES_AT] + sections[row + SECTION_FIXES] * FIX_BYTES;
        }
    }
    return Ok(0);
}

// The room for a section, or `NONE`, and the flags that it has to have.
rite room_of(title: str) -> (int, int) {
    return match title {
        "__TEXT,__text" => (CODE, 0),
        "__TEXT,__const" => (CONSTANT, 0),
        "__TEXT,__cstring" => (TEXT, 2),
        "__TEXT,__literal4" => (CONSTANT, 3),
        "__TEXT,__literal8" => (CONSTANT, 4),
        "__TEXT,__literal16" => (CONSTANT, 14),
        "__DATA,__const" => (POINTERS, 0),
        "__DATA,__bss" => (ZEROED, 1),
        "__DATA,__common" => (ZEROED, 1),
        _ => (NONE, 0),
    };
}

rite read_section(bytes: &Vec[int], start: int, limit: int, at: int, title: str, sections: &mut Vec[int]) -> Result[int, str] {
    vessel address = eight(bytes, at + 32);
    vessel size = eight(bytes, at + 40);
    vessel place = four(bytes, at + 48);
    vessel power = four(bytes, at + 52);
    vessel fixes_at = four(bytes, at + 56);
    vessel fix_count = four(bytes, at + 60);
    vessel mut flags = four(bytes, at + 64);
    vessel (room, expected) = room_of(title);
    if room == NONE {
        // How to unwind the stack, which only debuggers and exceptions need.
        vessel is_unwinding = title == "__LD,__compact_unwind" && flags == 33554432;
        if size != 0 && !is_unwinding {
            return Err(fmt::format("the section {}", title));
        }
        for i in 0..SECTION {
            sections.push(NONE);
        }
        return Ok(0);
    }
    if room == CODE {
        // That it has instructions, and nothing else.
        flags = flags & (2147484672 ^ -1);
    }
    if flags != expected {
        return Err(fmt::format("the section {} with the flags {}", title, flags));
    }
    if address < 0 || size < 0 || size > LARGEST || power > PAGE_POWER {
        return Err(fmt::format("the section {} with a size, address or alignment that is too large", title));
    }
    vessel mut from = 0;
    if room == ZEROED {
        if fix_count != 0 {
            return Err(fmt::format("the section {} with relocations", title));
        }
    } else {
        from = start + place;
        if !fits(place, size, limit) || !fits(fixes_at, fix_count * FIX_BYTES, limit) {
            return Err(fmt::format("the section {}, which is cut off", title));
        }
    }
    if room == CODE && size != 0 && (power < 2 || address % 4 != 0 || size % 4 != 0) {
        return Err(fmt::format("the section {} with instructions between words", title));
    }
    sections.push(address);
    sections.push(room);
    sections.push(from);
    sections.push(size);
    sections.push(1 << power);
    sections.push(fix_count);
    sections.push(start + fixes_at);
    return Ok(0);
}

/* ----------------------------------------------------------- symbols and parts */

// Read the symbols. `keys` gets a number for each one in a section: 8 bits for the section,
// 31 for the place there and 24 for the symbol. Sorted, they are in order of their places.
rite read_symbols(bytes: &Vec[int], characters: &Vec[str], start: int, limit: int, table: &Vec[int], sections: &Vec[int], symbols: &mut Vec[int], names: &mut Vec[str], keys: &mut Vec[int]) -> Result[int, str] {
    vessel count = table[1];
    if count >= MOST_SYMBOLS || !fits(table[0], count * SYMBOL_BYTES, limit) || !fits(table[2], table[3], limit) {
        return Err("symbols that are cut off");
    }
    for i in 0..count {
        vessel at = start + table[0] + i * SYMBOL_BYTES;
        vessel name_offset = four(bytes, at);
        if name_offset >= table[3] {
            return Err("a symbol whose name is outside of the names");
        }
        vessel name = name_at(bytes, characters, start + table[2] + name_offset, start + table[2] + table[3])?;
        vessel sort = bytes[at + 4];
        vessel section = bytes[at + 5] - 1;
        vessel detail = bytes[at + 6] | bytes[at + 7] << 8;
        vessel value = eight(bytes, at + 8);
        vessel mut scope = ALL;
        vessel mut size = 0;
        if sort == 1 && section == -1 {
            // Undefined, or common if it has a size. Its alignment is a power of two.
            if value != 0 {
                scope = COMMON;
                size = value;
            }
            if value < 0 || value > LARGEST || value == 0 && detail != 0 || detail & 61695 != 0 || detail >> 8 > 4 {
                return Err(fmt::format("the undefined symbol {} of an unknown kind", name));
            }
        } else if (sort == 14 || sort == 15) && section >= 0 && section < sections.len() / SECTION {
            if detail & 128 != 0 {
                return Err(fmt::format("the weak symbol {}", name));
            }
            // It may say that its code seldom runs.
            if detail & 64511 != 0 {
                return Err(fmt::format("the symbol {} of an unknown kind", name));
            }
            if sort == 14 {
                scope = OWN;
            }
            vessel row = section * SECTION;
            if sections[row + ROOM] != NONE {
                vessel offset = value - sections[row + ADDRESS];
                if value < 0 || offset < 0 || offset > sections[row + SIZE] || sections[row + ROOM] == CODE && offset % 4 != 0 {
                    return Err(fmt::format("the symbol {} outside of its section", name));
                }
                keys.push(section << 55 | offset << 24 | i);
            } else if scope == ALL {
                return Err(fmt::format("the symbol {} in a section that is left out", name));
            }
        } else {
            return Err(fmt::format("the symbol {} of an unknown kind", name));
        }
        names.push(name);
        symbols.push(NONE);
        symbols.push(0);
        symbols.push(scope);
        symbols.push(size);
    }
    return Ok(0);
}

rite add_part(parts: &mut Vec[int], file: int, room: int, start: int, size: int, alignment: int, remainder: int) {
    parts.push(file);
    parts.push(room);
    parts.push(start);
    parts.push(size);
    parts.push(alignment);
    parts.push(remainder);
    parts.push(0);
    parts.push(0);
}

// Add the part of a section from one place to another.
rite add_piece(parts: &mut Vec[int], file: int, sections: &Vec[int], row: int, from: int, to: int) {
    vessel mut start = 0;
    if sections[row + ROOM] != ZEROED {
        start = sections[row + START] + from;
    }
    vessel alignment = sections[row + ALIGNMENT];
    add_part(&mut *parts, file, sections[row + ROOM], start, to - from, alignment, (sections[row + ADDRESS] + from) % alignment);
}

// Cut the sections at their symbols, if they can be, and give each symbol its part. `firsts`
// gets the first part of each section.
rite add_parts(sections: &Vec[int], keys: &Vec[int], is_separate: bool, file: int, base: int, parts: &mut Vec[int], symbols: &mut Vec[int], firsts: &mut Vec[int]) {
    vessel mut next = 0;
    for section in 0..sections.len() / SECTION {
        firsts.push(parts.len() / PART);
        vessel row = section * SECTION;
        vessel first = next;
        vessel mut from = 0;
        while next < keys.len() && keys[next] >> 55 == section {
            vessel offset = keys[next] >> 24 & LARGEST;
            if is_separate && offset != from {
                add_piece(&mut *parts, file, sections, row, from, offset);
                from = offset;
            }
            vessel symbol = (base + (keys[next] & MOST_SYMBOLS - 1)) * SYMBOL;
            symbols[symbol + SYMBOL_PART] = parts.len() / PART;
            symbols[symbol + SYMBOL_OFFSET] = offset - from;
            next = next + 1;
        }
        // A symbol can be at the end, with nothing after it.
        if sections[row + ROOM] != NONE && (from < sections[row + SIZE] || next > first) {
            add_piece(&mut *parts, file, sections, row, from, sections[row + SIZE]);
        }
    }
    for symbol in base..symbols.len() / SYMBOL {
        vessel row = symbol * SYMBOL;
        if symbols[row + SCOPE] == COMMON {
            symbols[row + SYMBOL_PART] = parts.len() / PART;
            add_part(&mut *parts, file, ZEROED, 0, symbols[row + SYMBOL_SIZE], COMMON_ALIGNMENT, 0);
        }
    }
}

/* ----------------------------------------------------------------------- fixes */

// The four bits after the symbol: whether the place counts from itself, its size as a power
// of two, and whether it has a symbol. -1 for a kind that is unknown.
rite form_of(kind: int) -> int {
    if kind == POINTER {
        return 14;
    } else if kind == BRANCH || kind == PAGE || kind == TABLE_PAGE {
        return 13;
    } else if kind == PAGE_OFFSET || kind == TABLE_PAGE_OFFSET {
        return 12;
    } else if kind == ADDITION {
        return 4;
    }
    return -1;
}

// Read the fixes of a section into `found`, and a number for each into `keys`: its place and
// its row. `base` is the first symbol of the object.
rite read_fixes(bytes: &Vec[int], sections: &Vec[int], section: int, base: int, symbols: &Vec[int], names: &Vec[str], found: &mut Vec[int], keys: &mut Vec[int]) -> Result[int, str] {
    // What to add in the next fix, and its place, or -1 if it adds nothing.
    vessel mut addend = 0;
    vessel mut addend_at = -1;
    for i in 0..sections[section + SECTION_FIXES] {
        vessel at = sections[section + FIXES_AT] + i * FIX_BYTES;
        vessel offset = four(bytes, at);
        vessel word = four(bytes, at + 4);
        vessel number = word & 16777215;
        vessel kind = word >> 28;
        if word >> 24 & 15 != form_of(kind) {
            return Err(fmt::format("a relocation of the kind {} in an unknown form", kind));
        }
        vessel mut size = 4;
        vessel mut room = CODE;
        if kind == POINTER {
            size = 8;
            room = POINTERS;
        }
        if sections[section + ROOM] != room || !fits(offset, size, sections[section + SIZE]) || (sections[section + ADDRESS] + offset) % size != 0 || sections[section + ALIGNMENT] < size {
            return Err(fmt::format("a relocation of the kind {} in a place where none can be", kind));
        }
        if addend_at != -1 && (addend_at != offset || kind != PAGE && kind != PAGE_OFFSET) {
            return Err("a relocation with an addend for nothing");
        }
        if kind == ADDITION {
            // It has a sign.
            addend = (number ^ 8388608) - 8388608;
            addend_at = offset;
            continue;
        }
        vessel symbol = base + number;
        if symbol >= names.len() {
            return Err("a relocation to a symbol that is not there");
        }
        if symbols[symbol * SYMBOL + SYMBOL_PART] == NONE && symbols[symbol * SYMBOL + SCOPE] == OWN {
            return Err(fmt::format("a relocation to {}, which is left out", names[symbol]));
        }
        if kind == POINTER {
            vessel low = four(bytes, sections[section + START] + offset);
            vessel high = four(bytes, sections[section + START] + offset + 4);
            addend = (low ^ 2147483648) - 2147483648;
            if high != addend >> 32 & 4294967295 {
                return Err(fmt::format("a pointer that is too far from {}", names[symbol]));
            }
        }
        keys.push(offset << 32 | found.len() / FIX);
        found.push(offset);
        found.push(kind);
        found.push(symbol);
        found.push(addend);
        addend = 0;
        addend_at = -1;
    }
    if addend_at != -1 {
        return Err("a relocation with an addend for nothing");
    }
    return Ok(0);
}

// Give the fixes of a section to its parts. Both are in order of their places, so that one
// walk is enough.
rite add_fixes(found: &Vec[int], keys: &Vec[int], first: int, parts: &mut Vec[int], fixes: &mut Vec[int]) -> Result[int, str] {
    vessel mut part = first * PART;
    vessel mut from = 0;
    vessel mut last = -1;
    for i in 0..keys.len() {
        vessel row = (keys[i] & 4294967295) * FIX;
        vessel offset = found[row + FIX_OFFSET];
        while offset >= from + parts[part + SIZE] {
            from = from + parts[part + SIZE];
            part = part + PART;
        }
        vessel mut size = 4;
        if found[row + KIND] == POINTER {
            size = 8;
        }
        if offset == last || offset - from + size > parts[part + SIZE] {
            return Err("relocations that overlap, or one across a symbol");
        }
        last = offset;
        if parts[part + FIX_COUNT] == 0 {
            parts[part + FIRST_FIX] = fixes.len() / FIX;
        }
        parts[part + FIX_COUNT] = parts[part + FIX_COUNT] + 1;
        fixes.push(offset - from);
        for field in KIND..FIX {
            fixes.push(found[row + field]);
        }
    }
    return Ok(0);
}

/// Add the parts, symbols and fixes of the object `bytes[start..end]`, which is the file with
/// this number. `versions` has the least system and the kit that the objects are for, each
/// the greatest of all objects. After an error, some rows may be there already.
expose rite read(bytes: &Vec[int], start: int, end: int, file: int, parts: &mut Vec[int], symbols: &mut Vec[int], names: &mut Vec[str], fixes: &mut Vec[int], versions: &mut Vec[int]) -> Result[int, str] {
    vessel limit = end - start;
    vessel is_separate = read_header(bytes, start, limit)?;
    vessel characters = characters();
    vessel mut sections = Vec::new();
    vessel mut table = Vec::new();
    read_commands(bytes, &characters, start, limit, &mut sections, &mut table, &mut *versions)?;

    vessel base = names.len();
    vessel mut places = Vec::new();
    read_symbols(bytes, &characters, start, limit, &table, &sections, &mut *symbols, &mut *names, &mut places)?;
    sort(&mut places);
    vessel mut firsts = Vec::new();
    add_parts(&sections, &places, is_separate, file, base, &mut *parts, &mut *symbols, &mut firsts);

    for i in 0..firsts.len() {
        if sections[i * SECTION + ROOM] != NONE && sections[i * SECTION + SECTION_FIXES] != 0 {
            vessel mut found = Vec::new();
            vessel mut keys = Vec::new();
            read_fixes(bytes, &sections, i * SECTION, base, &*symbols, &*names, &mut found, &mut keys)?;
            sort(&mut keys);
            add_fixes(&found, &keys, firsts[i], &mut *parts, &mut *fixes)?;
        }
    }
    return Ok(0);
}
