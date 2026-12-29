// Signs a program for macOS without a certificate, as a linker does: the digest of each of
// its pages is at its end. macOS runs no other programs on ARM64.
//
// The numbers of a signature have their highest byte first.

graft std::collections::Vec;
graft octets;
graft sha256;

/// What a digest is for, which is less than a page of memory.
fossil PAGE: int = 4096;
fossil DIGEST: int = 32;
/// The sizes of what is before the name: the list of what is signed, and the directory.
fossil LIST: int = 20;
fossil DIRECTORY: int = 88;
/// The name that `ld` gives to programs of the driver.
fossil NAME: str = "cyst";
/// The signature starts and ends at a multiple of these.
expose fossil ALIGNMENT: int = 16;
fossil END_ALIGNMENT: int = 8;

/// `LC_UUID`, and the size of the header before the commands.
fossil UUID: int = 27;
fossil HEADER: int = 32;

rite pages(limit: int) -> int {
    return (limit + PAGE - 1) / PAGE;
}

// The size of the directory with its name and digests.
rite directory_size(limit: int) -> int {
    return DIRECTORY + NAME.len() + 1 + pages(limit) * DIGEST;
}

/// The size of the signature of a program with this many bytes before it.
expose rite size(limit: int) -> int {
    return (LIST + directory_size(limit) + END_ALIGNMENT - 1) / END_ALIGNMENT * END_ALIGNMENT;
}

// Add a number of four bytes, the highest first.
rite number(out: &mut Vec[int], value: int) {
    out.push(value >> 24 & 255);
    out.push(value >> 16 & 255);
    out.push(value >> 8 & 255);
    out.push(value & 255);
}

rite is_empty(bytes: &Vec[int], start: int, end: int) -> bool {
    for i in start..end {
        if bytes[i] != 0 {
            return false;
        }
    }
    return true;
}

// The digests of all pages. Those of empty ones are all the same.
rite digests(bytes: &Vec[int]) -> Vec[int] {
    vessel mut found = Vec::new();
    vessel mut empty = Vec::new();
    for page in 0..pages(bytes.len()) {
        vessel start = page * PAGE;
        vessel mut end = start + PAGE;
        if end > bytes.len() {
            end = bytes.len();
        }
        if end - start == PAGE && is_empty(bytes, start, end) {
            if empty.len() == 0 {
                sha256::digest(bytes, start, end, &mut empty);
            }
            for i in 0..DIGEST {
                found.push(empty[i]);
            }
        } else {
            sha256::digest(bytes, start, end, &mut found);
        }
    }
    return found;
}

// A number of a command, which has its lowest byte first.
rite command_number(bytes: &Vec[int], at: int) -> int {
    return bytes[at] | bytes[at + 1] << 8 | bytes[at + 2] << 16 | bytes[at + 3] << 24;
}

// The place of the UUID, or -1.
rite uuid_place(bytes: &Vec[int]) -> int {
    vessel mut at = HEADER;
    for _ in 0..command_number(bytes, 16) {
        if command_number(bytes, at) == UUID {
            return at + 8;
        }
        at = at + command_number(bytes, at + 4);
    }
    return -1;
}

// Make the UUID from the digests of the pages, where its own bytes are still zero. It is on
// the first page, whose digest then changes.
rite add_uuid(out: &mut Vec[int], found: &mut Vec[int]) {
    vessel place = uuid_place(&*out);
    if place == -1 {
        return;
    }
    vessel mut whole = Vec::new();
    sha256::digest(&*found, 0, found.len(), &mut whole);
    // One that is made from the content of something: the version 3 and the usual variant.
    whole[6] = whole[6] & 15 | 48;
    whole[8] = whole[8] & 63 | 128;
    for i in 0..16 {
        out[place + i] = whole[i];
    }
    vessel mut first = Vec::new();
    sha256::digest(&*out, 0, PAGE, &mut first);
    for i in 0..DIGEST {
        found[i] = first[i];
    }
}

/// Write the UUID of a program and add its signature. Everything else has to be there, also
/// the command with the place and `size` of the signature. The program has more than a page,
/// and its length is a multiple of `ALIGNMENT`. `text_size` is how much of it is in the
/// segment with the code, which is at its start.
expose rite add(out: &mut Vec[int], text_size: int) {
    vessel limit = out.len();
    vessel mut found = digests(&*out);
    add_uuid(&mut *out, &mut found);

    // A list of one, the directory, which is right after it.
    number(&mut *out, 4208856256);
    number(&mut *out, LIST + directory_size(limit));
    number(&mut *out, 1);
    number(&mut *out, 0);
    number(&mut *out, LIST);

    number(&mut *out, 4208856066);
    number(&mut *out, directory_size(limit));
    // Its version, and that a linker made it without a certificate.
    number(&mut *out, 132096);
    number(&mut *out, 131074);
    // Where the digests and the name are, and how many digests there are of other things.
    number(&mut *out, DIRECTORY + NAME.len() + 1);
    number(&mut *out, DIRECTORY);
    number(&mut *out, 0);
    number(&mut *out, pages(limit));
    number(&mut *out, limit);
    // The size of a digest, SHA-256, no platform, and the size of a page as a power of two.
    out.push(DIGEST);
    out.push(2);
    out.push(0);
    out.push(12);
    // Nothing spare, scattered or of a team, and no limit of eight bytes.
    for _ in 0..6 {
        number(&mut *out, 0);
    }
    // Where the segment with the code starts, its size, and that this is a main program.
    number(&mut *out, 0);
    number(&mut *out, 0);
    number(&mut *out, 0);
    number(&mut *out, text_size);
    number(&mut *out, 0);
    number(&mut *out, 1);
    octets::name(&mut *out, &NAME, NAME.len() + 1);
    for i in 0..found.len() {
        out.push(found[i]);
    }
    octets::align(&mut *out, END_ALIGNMENT);
}
