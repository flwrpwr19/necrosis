// The bytes of numbers and names in object files.

graft std::collections::Vec;
graft lexer;

/// Add a number with this many bytes, the lowest first.
expose rite number(bytes: &mut Vec[int], value: int, size: int) {
    vessel mut rest = value;
    for _ in 0..size {
        vessel byte = (rest % 256 + 256) % 256;
        bytes.push(byte);
        rest = (rest - byte) / 256;
    }
}

/// Add a name in a field of this size, or with a zero after it.
expose rite name(bytes: &mut Vec[int], text: &str, size: int) {
    for i in 0..text.len() {
        bytes.push(lexer::byte(text, i));
    }
    for _ in text.len()..size {
        bytes.push(0);
    }
}

/// Add an empty name, and then these with a zero after each.
expose rite names(bytes: &mut Vec[int], texts: &Vec[str]) {
    bytes.push(0);
    for i in 0..texts.len() {
        name(&mut *bytes, &texts[i], texts[i].len() + 1);
    }
}

expose rite align(bytes: &mut Vec[int], size: int) {
    while bytes.len() % size != 0 {
        bytes.push(0);
    }
}
