// Writes a program for macOS on ARM64 from the parts of its objects: gives each part a
// place, fills in the addresses, and adds what the system needs to load it.
//
// A place is a distance from the start of the program in memory. In the segments with code
// and constants it is also the place in the file.
//
// What an instruction needs has to fit it. Anything else is an error, as with the reader.

graft std::collections::Vec;
graft std::fmt;
graft lexer;
graft macho_read;
graft octets;
graft signature;

/// Where a program starts in memory. Nothing is before it.
fossil BASE: int = 4294967296;
/// A page of memory, and what `adrp` counts in.
fossil PAGE: int = 16384;
fossil SMALL_PAGE: int = 4096;
/// The end of the largest program. All distances in it fit in `adrp`, and all places in a
/// pointer and in four bytes.
fossil LARGEST: int = 2147483648;
/// Where each part with code starts, at a multiple of this. A small loop took about a fifth
/// longer at two of the 16 places in 64 bytes, measured on one processor (M5 Pro), so the code
/// before a rite has no say in its place. A part from a section that is aligned above 4 keeps its
/// remainder, and one that the code before it runs on into stays right after that.
fossil LINE: int = 64;
/// How far a branch goes, in either direction.
fossil FARTHEST: int = 134217728;

// The sections, in order of their places, and the fields of the row of each.
fossil CODE: int = 0;
fossil STUBS: int = 1;
fossil CONSTANTS: int = 2;
fossil TEXTS: int = 3;
fossil TABLE: int = 4;
fossil POINTERS: int = 5;
fossil ZEROED: int = 6;
fossil SECTIONS: int = 7;
fossil SECTION: int = 3;
fossil PLACE: int = 0;
fossil SIZE: int = 1;
fossil ALIGNMENT: int = 2;

/// The sizes of the header, of the command for a segment and of a section in it, and of all
/// commands together that are for no segment.
fossil HEADER_SIZE: int = 32;
fossil SEGMENT_SIZE: int = 72;
fossil SECTION_SIZE: int = 80;
fossil OTHERS_SIZE: int = 312;
fossil OTHERS_COUNT: int = 10;

/// The size of a jump to a system name, and of a pointer in the table.
fossil STUB_SIZE: int = 12;
fossil SLOT_SIZE: int = 8;

fossil NONE: int = -1;
/// The start of the pointers on a page without any.
fossil NO_POINTERS: int = 65535;
/// As many names as fit in 24 bits, and as many bytes of names as fit in 23.
fossil MOST_NAMES: int = 16777216;
fossil MOST_NAME_BYTES: int = 8388608;

// Where the segments after the code are. Without bytes in memory, one is left out.
tissue Segments {
    pointers: int,
    pointers_size: int,
    zeroed: int,
    zeroed_size: int,
    // The last segment, in memory. In the file it is right after the pointers.
    tables: int,
}

// Where the tables of the last segment are in the file, and how much they have.
tissue Tables {
    pointers: int,
    starts: int,
    symbols: int,
    own_count: int,
    all_count: int,
    outside_count: int,
    indirect: int,
    indirect_count: int,
    names: int,
    end: int,
}

/* --------------------------------------------------------------------- numbers */

rite round(size: int, to: int) -> int {
    return (size + to - 1) / to * to;
}

rite four(bytes: &Vec[int], at: int) -> int {
    return bytes[at] | bytes[at + 1] << 8 | bytes[at + 2] << 16 | bytes[at + 3] << 24;
}

rite put_four(bytes: &mut Vec[int], at: int, value: int) {
    bytes[at] = value & 255;
    bytes[at + 1] = value >> 8 & 255;
    bytes[at + 2] = value >> 16 & 255;
    bytes[at + 3] = value >> 24 & 255;
}

rite add_four(bytes: &mut Vec[int], value: int) {
    bytes.push(value & 255);
    bytes.push(value >> 8 & 255);
    bytes.push(value >> 16 & 255);
    bytes.push(value >> 24 & 255);
}

// Add zeros up to this place.
rite fill(out: &mut Vec[int], place: int) {
    for _ in out.len()..place {
        out.push(0);
    }
}

/* ---------------------------------------------------------------------- places */

rite section_of(room: int) -> int {
    if room == macho_read::CODE {
        return CODE;
    } else if room == macho_read::CONSTANT {
        return CONSTANTS;
    } else if room == macho_read::TEXT {
        return TEXTS;
    } else if room == macho_read::POINTERS {
        return POINTERS;
    }
    return ZEROED;
}

// Find which system names have a slot in the table of pointers, and which of these have a
// stub that jumps there. `slots` and `stubs` get the number of each one, or `NONE`.
rite find_slots(parts: &Vec[int], names: &Vec[str], fixes: &Vec[int], targets: &Vec[int], kept: &Vec[int], outside: &Vec[str], slots: &mut Vec[int], stubs: &mut Vec[int]) -> Result[int, str] {
    for _ in 0..outside.len() {
        slots.push(NONE);
        stubs.push(NONE);
    }
    for i in 0..kept.len() {
        vessel row = kept[i] * macho_read::PART;
        vessel first = parts[row + macho_read::FIRST_FIX];
        for fix in first..first + parts[row + macho_read::FIX_COUNT] {
            vessel symbol = fixes[fix * macho_read::FIX + macho_read::FIX_SYMBOL];
            vessel kind = fixes[fix * macho_read::FIX + macho_read::KIND];
            if targets[symbol] >= 0 || kind == macho_read::POINTER {
                continue;
            }
            vessel name = -1 - targets[symbol];
            if kind == macho_read::BRANCH {
                stubs[name] = 0;
            } else if kind != macho_read::TABLE_PAGE && kind != macho_read::TABLE_PAGE_OFFSET {
                return Err(fmt::format("an address of {} that is not in the table of pointers", names[symbol]));
            }
            slots[name] = 0;
        }
    }
    vessel mut slot_count = 0;
    vessel mut stub_count = 0;
    for name in 0..outside.len() {
        if slots[name] != NONE {
            slots[name] = slot_count;
            slot_count = slot_count + 1;
        }
        if stubs[name] != NONE {
            stubs[name] = stub_count;
            stub_count = stub_count + 1;
        }
    }
    return Ok(0);
}

rite count_of(numbers: &Vec[int]) -> int {
    vessel mut count = 0;
    for i in 0..numbers.len() {
        if numbers[i] != NONE {
            count = count + 1;
        }
    }
    return count;
}

// Whether the processor never goes on to the next instruction after this one. A call at the
// end of a rite does not come back, so a part is taken to end there even if the call would
// return to a label right after it.
rite is_end(word: int) -> bool {
    // `b` and `bl`, `br`, `blr` and `ret`, `brk`, and `udf`.
    return word >> 26 == 5 || word >> 26 == 37 || word & 4294966303 == 3592355840 || word & 4294966303 == 3594452992 || word & 4294966303 == 3596550144 || word & 4292870175 == 3558866944 || word < 65536;
}

// Whether the code of this part goes on after its end.
rite goes_on(bytes: &Vec[int], parts: &Vec[int], row: int) -> bool {
    vessel size = parts[row + macho_read::SIZE];
    return parts[row + macho_read::ROOM] == macho_read::CODE && size != 0 && !is_end(four(bytes, parts[row + macho_read::START] + size - 4));
}

// Give each part a place in its section, and each section its size and alignment. `places`
// has a number for each part, or `NONE` if it is not kept.
rite place_parts(bytes: &Vec[int], parts: &Vec[int], kept: &Vec[int], sections: &mut Vec[int], places: &mut Vec[int]) -> Result[int, str] {
    for _ in 0..parts.len() / macho_read::PART {
        places.push(NONE);
    }
    for i in 0..kept.len() {
        vessel row = kept[i] * macho_read::PART;
        vessel section = section_of(parts[row + macho_read::ROOM]) * SECTION;
        vessel mut alignment = parts[row + macho_read::ALIGNMENT];
        // Code that the part before it goes on into has to stay right after that.
        if section == CODE * SECTION && alignment < LINE && (kept[i] == 0 || places[kept[i] - 1] == NONE || !goes_on(bytes, parts, row - macho_read::PART)) {
            alignment = LINE;
        }
        vessel size = sections[section + SIZE];
        // The next place with the remainder that the part had in its object.
        vessel place = size + (parts[row + macho_read::REMAINDER] - size & alignment - 1);
        places[kept[i]] = place;
        sections[section + SIZE] = place + parts[row + macho_read::SIZE];
        if alignment > sections[section + ALIGNMENT] {
            sections[section + ALIGNMENT] = alignment;
        }
        if sections[section + SIZE] > LARGEST {
            return Err("a program that is too large");
        }
    }
    for i in 0..kept.len() {
        if sections[section_of(parts[kept[i] * macho_read::PART + macho_read::ROOM]) * SECTION + SIZE] == 0 {
            return Err("a symbol in a section without bytes");
        }
    }
    return Ok(0);
}

// What to call the code of a part in an error.
rite code_of(symbols: &Vec[int], names: &Vec[str], part: int) -> str {
    for symbol in 0..names.len() {
        // Not a name that only the assembler needs.
        if symbols[symbol * macho_read::SYMBOL + macho_read::SYMBOL_PART] == part && lexer::byte(&names[symbol], 0) != 108 {
            return fmt::format("the code of {}", names[symbol]);
        }
    }
    return "code";
}

// Code that goes on after its end needs the code that came next in its object. It is an
// error if that is not right after it in the program.
rite check_ends(bytes: &Vec[int], parts: &Vec[int], symbols: &Vec[int], names: &Vec[str], kept: &Vec[int], places: &Vec[int]) -> Result[int, str] {
    for i in 0..kept.len() {
        vessel row = kept[i] * macho_read::PART;
        if !goes_on(bytes, parts, row) {
            continue;
        }
        vessel size = parts[row + macho_read::SIZE];
        vessel end = parts[row + macho_read::START] + size;
        vessel next = row + macho_read::PART;
        if next < parts.len() && parts[next + macho_read::ROOM] == macho_read::CODE && parts[next + macho_read::SIZE] != 0 && parts[next + macho_read::FILE] == parts[row + macho_read::FILE] && parts[next + macho_read::START] == end && places[kept[i] + 1] == places[kept[i]] + size {
            continue;
        }
        return Err(fmt::format("{}, which runs on into code that is not after it", code_of(symbols, names, kept[i])));
    }
    return Ok(0);
}

// The distance in these bits of an instruction, which can be negative.
rite distance_in(word: int, first: int, count: int) -> int {
    vessel distance = word >> first & (1 << count) - 1;
    if distance >> count - 1 == 1 {
        return distance - (1 << count);
    }
    return distance;
}

// Whether an instruction at `at` in a part of this size uses no place outside of the part.
rite stays_inside(word: int, at: int, size: int) -> bool {
    vessel mut to = at;
    vessel mut length = 1;
    if word >> 26 & 31 == 5 {
        // `b` and `bl`.
        to = at + distance_in(word, 0, 26) * 4;
    } else if word >> 24 == 84 || word >> 25 & 63 == 26 {
        // `b.cond` and `bc.cond`, `cbz` and `cbnz`.
        to = at + distance_in(word, 5, 19) * 4;
    } else if word >> 25 & 63 == 58 {
        // `cbgt` and the others that compare and branch.
        to = at + distance_in(word, 5, 9) * 4;
    } else if word & 4290773023 == 1426063391 || word & 4290773023 == 4085252127 {
        // `retaasppc` and `retabsppc`, `autiasppc` and `autibsppc`, whose place is before them.
        to = at - (word >> 5 & 65535) * 4;
    } else if word >> 25 & 63 == 27 {
        // `tbz` and `tbnz`.
        to = at + distance_in(word, 5, 14) * 4;
    } else if word >> 24 & 31 == 16 {
        // `adrp`, which needs the page of its place, and `adr`.
        if word >> 31 == 1 {
            return false;
        }
        to = at + distance_in(word, 5, 19) * 4 + (word >> 29 & 3);
    } else if word >> 24 & 59 == 24 {
        // `ldr`, `ldrsw` and `prfm` with a distance. Only a vector register has 16 bytes.
        to = at + distance_in(word, 5, 19) * 4;
        length = 4;
        if word >> 26 & 1 == 1 {
            length = 4 << (word >> 30);
        } else if word >> 30 == 1 {
            length = 8;
        }
    }
    return to >= 0 && to + length <= size;
}

// An instruction can only use a place in another part if a relocation says so, as the parts
// move. Data in the code can look like such an instruction, which is an error too.
rite check_places(bytes: &Vec[int], parts: &Vec[int], symbols: &Vec[int], names: &Vec[str], fixes: &Vec[int], kept: &Vec[int]) -> Result[int, str] {
    for i in 0..kept.len() {
        vessel row = kept[i] * macho_read::PART;
        if parts[row + macho_read::ROOM] != macho_read::CODE {
            continue;
        }
        vessel start = parts[row + macho_read::START];
        vessel size = parts[row + macho_read::SIZE];
        vessel mut fix = parts[row + macho_read::FIRST_FIX];
        vessel last = fix + parts[row + macho_read::FIX_COUNT];
        // Instructions are at multiples of 4.
        vessel mut at = 0 - parts[row + macho_read::REMAINDER] & 3;
        while at + 4 <= size {
            while fix < last && fixes[fix * macho_read::FIX + macho_read::FIX_OFFSET] < at {
                fix = fix + 1;
            }
            vessel is_fixed = fix < last && fixes[fix * macho_read::FIX + macho_read::FIX_OFFSET] == at;
            if !is_fixed && !stays_inside(four(bytes, start + at), at, size) {
                return Err(fmt::format("{}, which uses a place outside of it without a relocation", code_of(symbols, names, kept[i])));
            }
            at = at + 4;
        }
    }
    return Ok(0);
}

// Give the sections from one to another their places after this one, and return the end.
rite place_sections(sections: &mut Vec[int], first: int, last: int, start: int) -> int {
    vessel mut end = start;
    for section in first..last + 1 {
        vessel row = section * SECTION;
        vessel place = round(end, sections[row + ALIGNMENT]);
        sections[row + PLACE] = place;
        if sections[row + SIZE] != 0 {
            end = place + sections[row + SIZE];
        }
    }
    return end;
}

rite sections_in(sections: &Vec[int], first: int, last: int) -> int {
    vessel mut count = 0;
    for section in first..last + 1 {
        if sections[section * SECTION + SIZE] != 0 {
            count = count + 1;
        }
    }
    return count;
}

// How many segments there are. Three are always there: the empty one before the program,
// the one with the code, and the last one.
rite segment_count(sections: &Vec[int]) -> int {
    vessel mut count = 3;
    if sections_in(sections, TABLE, POINTERS) != 0 {
        count = count + 1;
    }
    if sections_in(sections, ZEROED, ZEROED) != 0 {
        count = count + 1;
    }
    return count;
}

rite commands_size(sections: &Vec[int]) -> int {
    return segment_count(sections) * SEGMENT_SIZE + sections_in(sections, CODE, ZEROED) * SECTION_SIZE + OTHERS_SIZE;
}

// Give all sections their places.
rite place_segments(sections: &mut Vec[int]) -> Segments {
    vessel commands = HEADER_SIZE + commands_size(&*sections);
    vessel pointers = round(place_sections(&mut *sections, CODE, TEXTS, commands), PAGE);
    vessel zeroed = round(place_sections(&mut *sections, TABLE, POINTERS, pointers), PAGE);
    vessel tables = round(place_sections(&mut *sections, ZEROED, ZEROED, zeroed), PAGE);
    return Segments { pointers: pointers, pointers_size: zeroed - pointers, zeroed: zeroed, zeroed_size: tables - zeroed, tables: tables };
}

/* ----------------------------------------------------------------------- fixes */

// The place of a symbol in a part that is kept, with something added. It has to be in that
// part or right after it, as the next part can be another one than in the object.
rite place_of(parts: &Vec[int], symbols: &Vec[int], names: &Vec[str], places: &Vec[int], symbol: int, addend: int) -> Result[int, str] {
    vessel part = symbols[symbol * macho_read::SYMBOL + macho_read::SYMBOL_PART];
    vessel offset = symbols[symbol * macho_read::SYMBOL + macho_read::SYMBOL_OFFSET] + addend;
    if offset < 0 || offset > parts[part * macho_read::PART + macho_read::SIZE] {
        return Err(fmt::format("an address outside of {}", names[symbol]));
    }
    return Ok(places[part] + offset);
}

// Whether there is an instruction at the start of what a symbol means.
rite is_code(parts: &Vec[int], symbols: &Vec[int], symbol: int) -> bool {
    vessel part = symbols[symbol * macho_read::SYMBOL + macho_read::SYMBOL_PART] * macho_read::PART;
    return parts[part + macho_read::ROOM] == macho_read::CODE && symbols[symbol * macho_read::SYMBOL + macho_read::SYMBOL_OFFSET] < parts[part + macho_read::SIZE];
}

// The size of what an instruction loads or stores as a power of two, 0 for `add`, or `NONE`
// if it is another one or has a distance already.
rite scale_of(word: int) -> int {
    if word & 4193280 != 0 {
        return NONE;
    }
    // `add` with 64 bits, without a shift.
    if word & 4290772992 == 2432696320 {
        return 0;
    }
    if word >> 24 & 59 != 57 {
        return NONE;
    }
    vessel size = word >> 30;
    // A vector register with 128 bits has the size 0 and another bit.
    if word & 67108864 != 0 && word & 8388608 != 0 {
        if size != 0 {
            return NONE;
        }
        return 4;
    }
    return size;
}

// The instruction for the word at a place, with the distance or the address in it. For a
// load from the table of pointers, `is_direct` says that there is no slot, and that it has
// to calculate the address itself. `NONE` if the word does not fit its fix.
rite fixed(word: int, kind: int, at: int, to: int, is_direct: bool) -> int {
    if kind == macho_read::BRANCH {
        // `b` or `bl`.
        if word != 335544320 && word != 2483027968 {
            return NONE;
        }
        return word | (to - at >> 2) & 67108863;
    }
    if kind == macho_read::PAGE || kind == macho_read::TABLE_PAGE {
        // `adrp`, with its register.
        if word & 4294967264 != 2415919104 {
            return NONE;
        }
        vessel pages = to / SMALL_PAGE - at / SMALL_PAGE;
        return word | (pages & 3) << 29 | (pages >> 2 & 524287) << 5;
    }
    vessel offset = to % SMALL_PAGE;
    vessel scale = scale_of(word);
    if kind == macho_read::TABLE_PAGE_OFFSET {
        // `ldr` with 64 bits, which becomes `add`. There, 31 is no register but the stack.
        if scale == NONE || word & 4290772992 != 4181721088 || is_direct && word & 31 == 31 {
            return NONE;
        }
        if is_direct {
            return 2432696320 | word & 1023 | offset << 10;
        }
    }
    if scale == NONE || offset % (1 << scale) != 0 {
        return NONE;
    }
    return word | offset >> scale << 10;
}

// Fill in what the code of a part needs.
rite fix_code(out: &mut Vec[int], parts: &Vec[int], symbols: &Vec[int], names: &Vec[str], fixes: &Vec[int], targets: &Vec[int], places: &Vec[int], sections: &Vec[int], slots: &Vec[int], stubs: &Vec[int], part: int) -> Result[int, str] {
    vessel first = parts[part * macho_read::PART + macho_read::FIRST_FIX];
    for i in first..first + parts[part * macho_read::PART + macho_read::FIX_COUNT] {
        vessel row = i * macho_read::FIX;
        vessel at = places[part] + fixes[row + macho_read::FIX_OFFSET];
        vessel kind = fixes[row + macho_read::KIND];
        vessel symbol = fixes[row + macho_read::FIX_SYMBOL];
        vessel target = targets[symbol];
        vessel mut to = 0;
        if target >= 0 {
            if kind == macho_read::BRANCH && !is_code(parts, symbols, target) {
                return Err(fmt::format("a jump to {}, which is no code", names[symbol]));
            }
            to = place_of(parts, symbols, names, places, target, fixes[row + macho_read::ADDEND])?;
        } else if kind == macho_read::BRANCH {
            to = sections[STUBS * SECTION + PLACE] + stubs[-1 - target] * STUB_SIZE;
        } else {
            to = sections[TABLE * SECTION + PLACE] + slots[-1 - target] * SLOT_SIZE;
        }
        if kind == macho_read::BRANCH && (to - at < 0 - FARTHEST || to - at >= FARTHEST) {
            return Err(fmt::format("a jump to {}, which is too far away", names[symbol]));
        }
        vessel word = four(&*out, at);
        vessel instruction = fixed(word, kind, at, to, target >= 0);
        if instruction == NONE {
            return Err(fmt::format("the instruction {}, which does not fit its relocation to {}", word, names[symbol]));
        }
        put_four(&mut *out, at, instruction);
    }
    return Ok(0);
}

/* ------------------------------------------------------------- code and pointers */

// Add the bytes of the parts in a room, each at its place.
rite add_room(out: &mut Vec[int], bytes: &Vec[int], parts: &Vec[int], kept: &Vec[int], places: &Vec[int], room: int) {
    for i in 0..kept.len() {
        vessel row = kept[i] * macho_read::PART;
        if parts[row + macho_read::ROOM] == room {
            fill(&mut *out, places[kept[i]]);
            vessel start = parts[row + macho_read::START];
            for at in start..start + parts[row + macho_read::SIZE] {
                out.push(bytes[at]);
            }
        }
    }
}

// Add the jumps to system names. Each one loads the address from its slot.
rite add_stubs(out: &mut Vec[int], sections: &Vec[int], slots: &Vec[int], stubs: &Vec[int]) {
    if sections[STUBS * SECTION + SIZE] == 0 {
        return;
    }
    fill(&mut *out, sections[STUBS * SECTION + PLACE]);
    for name in 0..stubs.len() {
        if stubs[name] != NONE {
            vessel at = out.len();
            vessel slot = sections[TABLE * SECTION + PLACE] + slots[name] * SLOT_SIZE;
            // `adrp x16`, `ldr x16, [x16]` and `br x16`.
            add_four(&mut *out, fixed(2415919120, macho_read::PAGE, at, slot, false));
            add_four(&mut *out, fixed(4181721616, macho_read::PAGE_OFFSET, at, slot, false));
            add_four(&mut *out, 3592356352);
        }
    }
}

// Write a pointer as two halves. The system finds the first one of each page in `starts`,
// and each of the others by its distance from the one before, which is `last`.
rite put_pointer(out: &mut Vec[int], starts: &mut Vec[int], segment: int, last: int, place: int, low: int, high: int) {
    vessel page = (place - segment) / PAGE;
    if starts[page] == NO_POINTERS {
        starts[page] = (place - segment) % PAGE;
    } else {
        vessel before = four(&*out, last + 4);
        put_four(&mut *out, last + 4, before | (place - last) / 4 << 19);
    }
    put_four(&mut *out, place, low);
    put_four(&mut *out, place + 4, high);
}

// Add the table of pointers and the constants with pointers, up to the end of the segment.
rite add_pointers(out: &mut Vec[int], bytes: &Vec[int], parts: &Vec[int], symbols: &Vec[int], names: &Vec[str], fixes: &Vec[int], targets: &Vec[int], kept: &Vec[int], places: &Vec[int], sections: &Vec[int], slots: &Vec[int], segments: &Segments, starts: &mut Vec[int]) -> Result[int, str] {
    for _ in 0..segments.pointers_size / PAGE {
        starts.push(NO_POINTERS);
    }
    vessel table = sections[TABLE * SECTION + PLACE];
    fill(&mut *out, table + sections[TABLE * SECTION + SIZE]);
    add_room(&mut *out, bytes, parts, kept, places, macho_read::POINTERS);
    fill(&mut *out, segments.zeroed);

    // The top bit says that the system has to find the name with this number.
    vessel mut last = NONE;
    for name in 0..slots.len() {
        if slots[name] != NONE {
            vessel place = table + slots[name] * SLOT_SIZE;
            put_pointer(&mut *out, &mut *starts, segments.pointers, last, place, name, 2147483648);
            last = place;
        }
    }
    for i in 0..kept.len() {
        vessel row = kept[i] * macho_read::PART;
        if parts[row + macho_read::ROOM] != macho_read::POINTERS {
            continue;
        }
        vessel first = parts[row + macho_read::FIRST_FIX];
        for fix in first..first + parts[row + macho_read::FIX_COUNT] {
            vessel place = places[kept[i]] + fixes[fix * macho_read::FIX + macho_read::FIX_OFFSET];
            vessel symbol = fixes[fix * macho_read::FIX + macho_read::FIX_SYMBOL];
            vessel addend = fixes[fix * macho_read::FIX + macho_read::ADDEND];
            vessel target = targets[symbol];
            if target >= 0 {
                vessel to = place_of(parts, symbols, names, places, target, addend)?;
                put_pointer(&mut *out, &mut *starts, segments.pointers, last, place, to, 0);
            } else {
                if addend < 0 || addend > 255 {
                    return Err(fmt::format("a pointer to {} with {} added", names[symbol], addend));
                }
                put_pointer(&mut *out, &mut *starts, segments.pointers, last, place, -1 - target | addend << 24, 2147483648);
            }
            last = place;
        }
    }
    return Ok(0);
}

/* ---------------------------------------------------------------------- tables */

// Add where the pointers are, and the system names that they need.
rite add_pointer_table(out: &mut Vec[int], sections: &Vec[int], segments: &Segments, starts: &Vec[int], outside: &Vec[str]) {
    vessel count = segment_count(sections);
    // After a header of 32 bytes: a number for each segment, and then the starts of the
    // only one that has pointers.
    vessel detail = round(4 + count * 4, 8);
    vessel mut imports = 32 + detail;
    if starts.len() != 0 {
        imports = round(imports + 22 + starts.len() * 2, 4);
    }
    vessel base = out.len();
    add_four(&mut *out, 0);
    add_four(&mut *out, 32);
    add_four(&mut *out, imports);
    add_four(&mut *out, imports + outside.len() * 4);
    add_four(&mut *out, outside.len());
    // The usual form of a name, and names that are not compressed.
    add_four(&mut *out, 1);
    add_four(&mut *out, 0);
    add_four(&mut *out, 0);

    add_four(&mut *out, count);
    for segment in 0..count {
        if segment == 2 && starts.len() != 0 {
            add_four(&mut *out, detail);
        } else {
            add_four(&mut *out, 0);
        }
    }
    fill(&mut *out, base + 32 + detail);
    if starts.len() != 0 {
        add_four(&mut *out, 22 + starts.len() * 2);
        octets::number(&mut *out, PAGE, 2);
        // `DYLD_CHAINED_PTR_64_OFFSET`
        octets::number(&mut *out, 6, 2);
        octets::number(&mut *out, segments.pointers, 8);
        add_four(&mut *out, 0);
        octets::number(&mut *out, starts.len(), 2);
        for page in 0..starts.len() {
            octets::number(&mut *out, starts[page], 2);
        }
    }
    fill(&mut *out, base + imports);

    // Each name is in library 1, and has its place after an empty one.
    vessel mut at = 1;
    for name in 0..outside.len() {
        add_four(&mut *out, 1 | at << 9);
        at = at + outside[name].len() + 1;
    }
    octets::names(&mut *out, outside);
    octets::align(&mut *out, 8);
}

// Add where each rite starts, as the distance from the one before. Of each seven bits, the
// top bit of the byte says whether more follow.
rite add_starts(out: &mut Vec[int], parts: &Vec[int], kept: &Vec[int], places: &Vec[int]) {
    vessel mut last = 0;
    for i in 0..kept.len() {
        vessel row = kept[i] * macho_read::PART;
        if parts[row + macho_read::ROOM] == macho_read::CODE && parts[row + macho_read::SIZE] != 0 {
            vessel mut rest = places[kept[i]] - last;
            while rest > 127 {
                out.push(rest & 127 | 128);
                rest = rest >> 7;
            }
            out.push(rest);
            last = places[kept[i]];
        }
    }
    out.push(0);
    octets::align(&mut *out, 8);
}

// Whether a symbol is the one that others see in a program. The names that objects have for
// each other are of no use after the link.
rite is_start(symbols: &Vec[int], names: &Vec[str], symbol: int) -> bool {
    return symbols[symbol * macho_read::SYMBOL + macho_read::SCOPE] == macho_read::ALL && names[symbol] == "_main";
}

// Add the symbols of the rites, either those that only the program itself sees or the others.
// `listed` gets their names, and `size` is how many bytes the names before them have. Returns
// that size with the new names.
rite add_rites(out: &mut Vec[int], parts: &Vec[int], symbols: &Vec[int], names: &Vec[str], places: &Vec[int], is_own: bool, listed: &mut Vec[str], size: int) -> int {
    vessel mut at = size;
    for symbol in 0..names.len() {
        vessel row = symbol * macho_read::SYMBOL;
        vessel part = symbols[row + macho_read::SYMBOL_PART];
        if is_start(symbols, names, symbol) == is_own || part == macho_read::NONE || places[part] == NONE || parts[part * macho_read::PART + macho_read::ROOM] != macho_read::CODE {
            continue;
        }
        // A name that only the assembler needs.
        if lexer::byte(&names[symbol], 0) == 108 {
            continue;
        }
        add_four(&mut *out, at);
        if is_own {
            out.push(14);
        } else {
            out.push(15);
        }
        // The section with the code is the first one.
        out.push(1);
        octets::number(&mut *out, 0, 2);
        add_four(&mut *out, places[part] + symbols[row + macho_read::SYMBOL_OFFSET]);
        add_four(&mut *out, BASE >> 32);
        listed.push(names[symbol]);
        at = at + names[symbol].len() + 1;
    }
    return at;
}

// Add all tables of the last segment, up to the signature.
rite add_tables(out: &mut Vec[int], parts: &Vec[int], symbols: &Vec[int], names: &Vec[str], kept: &Vec[int], outside: &Vec[str], places: &Vec[int], sections: &Vec[int], segments: &Segments, slots: &Vec[int], stubs: &Vec[int], starts: &Vec[int]) -> Tables {
    vessel pointers_at = out.len();
    add_pointer_table(&mut *out, sections, segments, starts, outside);
    vessel starts_at = out.len();
    add_starts(&mut *out, parts, kept, places);

    vessel symbols_at = out.len();
    vessel mut listed = Vec::new();
    vessel mut size = add_rites(&mut *out, parts, symbols, names, places, true, &mut listed, 1);
    vessel own_count = listed.len();
    size = add_rites(&mut *out, parts, symbols, names, places, false, &mut listed, size);
    vessel all_count = listed.len() - own_count;
    for name in 0..outside.len() {
        add_four(&mut *out, size);
        // Undefined, in no section, and in library 1.
        out.push(1);
        out.push(0);
        octets::number(&mut *out, 256, 2);
        octets::number(&mut *out, 0, 8);
        listed.push(outside[name]);
        size = size + outside[name].len() + 1;
    }

    // Which symbol each stub is for, and then each slot.
    vessel indirect_at = out.len();
    for name in 0..outside.len() {
        if stubs[name] != NONE {
            add_four(&mut *out, own_count + all_count + name);
        }
    }
    for name in 0..outside.len() {
        if slots[name] != NONE {
            add_four(&mut *out, own_count + all_count + name);
        }
    }
    vessel indirect_count = (out.len() - indirect_at) / 4;
    octets::align(&mut *out, 8);
    vessel names_at = out.len();
    octets::names(&mut *out, &listed);
    octets::align(&mut *out, signature::ALIGNMENT);
    return Tables { pointers: pointers_at, starts: starts_at, symbols: symbols_at, own_count: own_count, all_count: all_count, outside_count: outside.len(), indirect: indirect_at, indirect_count: indirect_count, names: names_at, end: out.len() };
}

/* ------------------------------------------------------------ header and commands */

// Add the command for a segment, before its sections.
rite add_segment(head: &mut Vec[int], title: &str, address: int, size: int, file_place: int, file_size: int, protection: int, count: int, flags: int) {
    add_four(&mut *head, 25);
    add_four(&mut *head, SEGMENT_SIZE + count * SECTION_SIZE);
    octets::name(&mut *head, title, 16);
    octets::number(&mut *head, address, 8);
    octets::number(&mut *head, size, 8);
    octets::number(&mut *head, file_place, 8);
    octets::number(&mut *head, file_size, 8);
    add_four(&mut *head, protection);
    add_four(&mut *head, protection);
    add_four(&mut *head, count);
    add_four(&mut *head, flags);
}

// Add a section to the command of its segment, if it has any bytes. `first` is its first
// entry in the table of indirect symbols, and `entry` the size of a stub.
rite add_section(head: &mut Vec[int], sections: &Vec[int], section: int, title: &str, segment: &str, flags: int, first: int, entry: int) {
    vessel row = section * SECTION;
    if sections[row + SIZE] == 0 {
        return;
    }
    octets::name(&mut *head, title, 16);
    octets::name(&mut *head, segment, 16);
    octets::number(&mut *head, BASE + sections[row + PLACE], 8);
    octets::number(&mut *head, sections[row + SIZE], 8);
    if section == ZEROED {
        add_four(&mut *head, 0);
    } else {
        add_four(&mut *head, sections[row + PLACE]);
    }
    vessel mut power = 0;
    while 1 << power < sections[row + ALIGNMENT] {
        power = power + 1;
    }
    add_four(&mut *head, power);
    add_four(&mut *head, 0);
    add_four(&mut *head, 0);
    add_four(&mut *head, flags);
    add_four(&mut *head, first);
    add_four(&mut *head, entry);
    add_four(&mut *head, 0);
}

rite add_segments(head: &mut Vec[int], sections: &Vec[int], segments: &Segments, tables: &Tables, stub_count: int) {
    add_segment(&mut *head, &"__PAGEZERO", 0, BASE, 0, 0, 0, 0, 0);
    // One can read and run the code, and read and write the pointers and what is zeroed.
    add_segment(&mut *head, &"__TEXT", BASE, segments.pointers, 0, segments.pointers, 5, sections_in(sections, CODE, TEXTS), 0);
    add_section(&mut *head, sections, CODE, &"__text", &"__TEXT", 2147484672, 0, 0);
    add_section(&mut *head, sections, STUBS, &"__stubs", &"__TEXT", 2147484680, 0, STUB_SIZE);
    add_section(&mut *head, sections, CONSTANTS, &"__const", &"__TEXT", 0, 0, 0);
    add_section(&mut *head, sections, TEXTS, &"__cstring", &"__TEXT", 2, 0, 0);
    if segments.pointers_size != 0 {
        // The system fills in the pointers and then makes them constant.
        add_segment(&mut *head, &"__DATA_CONST", BASE + segments.pointers, segments.pointers_size, segments.pointers, segments.pointers_size, 3, sections_in(sections, TABLE, POINTERS), 16);
        add_section(&mut *head, sections, TABLE, &"__got", &"__DATA_CONST", 6, stub_count, 0);
        add_section(&mut *head, sections, POINTERS, &"__const", &"__DATA_CONST", 0, 0, 0);
    }
    if segments.zeroed_size != 0 {
        add_segment(&mut *head, &"__DATA", BASE + segments.zeroed, segments.zeroed_size, 0, 0, 3, 1, 0);
        add_section(&mut *head, sections, ZEROED, &"__bss", &"__DATA", 1, 0, 0);
    }
    vessel size = tables.end + signature::size(tables.end) - tables.pointers;
    add_segment(&mut *head, &"__LINKEDIT", BASE + segments.tables, round(size, PAGE), tables.pointers, size, 1, 0, 0);
}

// Add a command that says where a table is.
rite add_place(head: &mut Vec[int], command: int, start: int, end: int) {
    add_four(&mut *head, command);
    add_four(&mut *head, 16);
    add_four(&mut *head, start);
    add_four(&mut *head, end - start);
}

// The header and all commands. `start` is the place of the first instruction to run.
rite header(sections: &Vec[int], segments: &Segments, tables: &Tables, stub_count: int, versions: &Vec[int], start: int) -> Vec[int] {
    vessel mut head = Vec::new();
    // The format, ARM64, and a program.
    add_four(&mut head, 4277009103);
    add_four(&mut head, 16777228);
    add_four(&mut head, 0);
    add_four(&mut head, 2);
    add_four(&mut head, segment_count(sections) + OTHERS_COUNT);
    add_four(&mut head, commands_size(sections));
    // `MH_NOUNDEFS`, `MH_DYLDLINK`, `MH_TWOLEVEL` and `MH_PIE`.
    add_four(&mut head, 2097285);
    add_four(&mut head, 0);

    add_segments(&mut head, sections, segments, tables, stub_count);
    // `LC_DYLD_CHAINED_FIXUPS`
    add_place(&mut head, 2147483700, tables.pointers, tables.starts);
    // `LC_SYMTAB`
    add_four(&mut head, 2);
    add_four(&mut head, 24);
    add_four(&mut head, tables.symbols);
    add_four(&mut head, tables.own_count + tables.all_count + tables.outside_count);
    add_four(&mut head, tables.names);
    add_four(&mut head, tables.end - tables.names);
    // `LC_DYSYMTAB`, with the first symbol of each of the three sorts and their count.
    add_four(&mut head, 11);
    add_four(&mut head, 80);
    add_four(&mut head, 0);
    add_four(&mut head, tables.own_count);
    add_four(&mut head, tables.own_count);
    add_four(&mut head, tables.all_count);
    add_four(&mut head, tables.own_count + tables.all_count);
    add_four(&mut head, tables.outside_count);
    for _ in 0..6 {
        add_four(&mut head, 0);
    }
    if tables.indirect_count == 0 {
        add_four(&mut head, 0);
    } else {
        add_four(&mut head, tables.indirect);
    }
    add_four(&mut head, tables.indirect_count);
    for _ in 0..4 {
        add_four(&mut head, 0);
    }
    // `LC_LOAD_DYLINKER`
    add_four(&mut head, 14);
    add_four(&mut head, 32);
    add_four(&mut head, 12);
    octets::name(&mut head, &"/usr/lib/dyld", 20);
    // `LC_UUID`, which the signature fills in.
    add_four(&mut head, 27);
    add_four(&mut head, 24);
    octets::number(&mut head, 0, 16);
    // `LC_BUILD_VERSION`, for macOS and without the versions of tools.
    add_four(&mut head, 50);
    add_four(&mut head, 24);
    add_four(&mut head, 1);
    add_four(&mut head, versions[0]);
    add_four(&mut head, versions[1]);
    add_four(&mut head, 0);
    // `LC_MAIN`, with the usual size of the stack.
    add_four(&mut head, 2147483688);
    add_four(&mut head, 24);
    octets::number(&mut head, start, 8);
    octets::number(&mut head, 0, 8);
    // `LC_LOAD_DYLIB`, with a time and the versions 1.0.0, which every system has.
    add_four(&mut head, 12);
    add_four(&mut head, 56);
    add_four(&mut head, 24);
    add_four(&mut head, 2);
    add_four(&mut head, 65536);
    add_four(&mut head, 65536);
    octets::name(&mut head, &"/usr/lib/libSystem.B.dylib", 32);
    // `LC_FUNCTION_STARTS` and `LC_CODE_SIGNATURE`
    add_place(&mut head, 38, tables.starts, tables.symbols);
    add_place(&mut head, 29, tables.end, tables.end + signature::size(tables.end));
    return head;
}

/* -------------------------------------------------------------------- program */

// The place of the first instruction to run.
rite start_of(parts: &Vec[int], symbols: &Vec[int], names: &Vec[str], places: &Vec[int]) -> Result[int, str] {
    for symbol in 0..names.len() {
        vessel row = symbol * macho_read::SYMBOL;
        if is_start(symbols, names, symbol) && symbols[row + macho_read::SYMBOL_PART] != macho_read::NONE {
            if !is_code(parts, symbols, symbol) {
                return Err("the symbol _main, which is no code");
            }
            return place_of(parts, symbols, names, places, symbol, 0);
        }
    }
    return Err("no definition of _main");
}

/// Write the program to `out`, which has to be empty, up to its signature. The rows are those
/// of `macho_read` and `reach`, and `bytes` has the objects. Returns the size of the segment
/// with the code, which `signature::add` needs. After an error, `out` may have a part of the
/// program.
expose rite write(bytes: &Vec[int], parts: &Vec[int], symbols: &Vec[int], names: &Vec[str], fixes: &Vec[int], targets: &Vec[int], kept: &Vec[int], outside: &Vec[str], versions: &Vec[int], out: &mut Vec[int]) -> Result[int, str] {
    vessel mut name_bytes = 1;
    for name in 0..outside.len() {
        name_bytes = name_bytes + outside[name].len() + 1;
    }
    if outside.len() >= MOST_NAMES || name_bytes >= MOST_NAME_BYTES {
        return Err("a program with too many system names");
    }

    vessel mut slots = Vec::new();
    vessel mut stubs = Vec::new();
    find_slots(parts, names, fixes, targets, kept, outside, &mut slots, &mut stubs)?;
    vessel stub_count = count_of(&stubs);
    vessel mut sections = Vec::new();
    for _ in 0..SECTIONS {
        sections.push(0);
        sections.push(0);
        sections.push(1);
    }
    sections[STUBS * SECTION + SIZE] = stub_count * STUB_SIZE;
    sections[STUBS * SECTION + ALIGNMENT] = 4;
    sections[TABLE * SECTION + SIZE] = count_of(&slots) * SLOT_SIZE;
    sections[TABLE * SECTION + ALIGNMENT] = SLOT_SIZE;
    vessel mut places = Vec::new();
    place_parts(bytes, parts, kept, &mut sections, &mut places)?;
    check_ends(bytes, parts, symbols, names, kept, &places)?;
    check_places(bytes, parts, symbols, names, fixes, kept)?;
    vessel segments = place_segments(&mut sections);
    if segments.tables > LARGEST || segments.pointers_size / PAGE >= NO_POINTERS {
        return Err("a program that is too large");
    }
    for i in 0..kept.len() {
        vessel section = section_of(parts[kept[i] * macho_read::PART + macho_read::ROOM]);
        places[kept[i]] = places[kept[i]] + sections[section * SECTION + PLACE];
    }
    vessel start = start_of(parts, symbols, names, &places)?;

    // The header needs the places of the tables, and comes last.
    fill(&mut *out, HEADER_SIZE + commands_size(&sections));
    add_room(&mut *out, bytes, parts, kept, &places, macho_read::CODE);
    for i in 0..kept.len() {
        if parts[kept[i] * macho_read::PART + macho_read::ROOM] == macho_read::CODE {
            fix_code(&mut *out, parts, symbols, names, fixes, targets, &places, &sections, &slots, &stubs, kept[i])?;
        }
    }
    add_stubs(&mut *out, &sections, &slots, &stubs);
    add_room(&mut *out, bytes, parts, kept, &places, macho_read::CONSTANT);
    add_room(&mut *out, bytes, parts, kept, &places, macho_read::TEXT);
    fill(&mut *out, segments.pointers);
    vessel mut starts = Vec::new();
    add_pointers(&mut *out, bytes, parts, symbols, names, fixes, targets, kept, &places, &sections, &slots, &segments, &mut starts)?;
    vessel tables = add_tables(&mut *out, parts, symbols, names, kept, outside, &places, &sections, &segments, &slots, &stubs, &starts);
    if segments.tables + tables.end + signature::size(tables.end) > LARGEST {
        return Err("a program that is too large");
    }
    vessel head = header(&sections, &segments, &tables, stub_count, versions, start);
    for i in 0..head.len() {
        out[i] = head[i];
    }
    return Ok(segments.pointers);
}
