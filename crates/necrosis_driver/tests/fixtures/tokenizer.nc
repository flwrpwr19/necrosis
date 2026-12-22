fossil WORD: int = 1;
fossil NUMBER: int = 2;
fossil TEXT: int = 3;
fossil MARK: int = 4;

rite byte(text: &str, at: int) -> int {
    match text.byte_at(at) { Some(value) => { return value; }, None => { return 0 - 1; }, }
}
rite digit(b: int) -> bool { return b >= 48 && b <= 57; }
rite letter(b: int) -> bool { return b == 95 || b >= 65 && b <= 90 || b >= 97 && b <= 122; }

rite skip_blank(text: &str, from: int) -> int {
    vessel mut at = from;
    while true {
        vessel b = byte(text, at);
        if b == 47 && byte(text, at + 1) == 47 {
            while byte(text, at) != 10 && at < text.len() { at = at + 1; }
        } else if b == 32 || b == 10 || b == 9 || b == 13 { at = at + 1; }
        else { return at; }
    }
    return at;
}

rite scan(text: &str, start: int) -> (int, int) {
    vessel first = byte(text, start);
    vessel mut at = start + 1;
    if letter(first) {
        while letter(byte(text, at)) || digit(byte(text, at)) { at = at + 1; }
        return (WORD, at);
    }
    if digit(first) {
        while digit(byte(text, at)) { at = at + 1; }
        return (NUMBER, at);
    }
    if first == 34 {
        while byte(text, at) != 34 { if byte(text, at) == 92 { at = at + 1; } at = at + 1; }
        return (TEXT, at + 1);
    }
    return (MARK, at);
}

rite tokenize(text: &str, kinds: &mut Vec[int], starts: &mut Vec[int], ends: &mut Vec[int]) {
    vessel mut at = skip_blank(text, 0);
    while at < text.len() {
        vessel (kind, end) = scan(text, at);
        kinds.push(kind);
        starts.push(at);
        ends.push(end);
        at = skip_blank(text, end);
    }
}

rite scan_file(path: str) {
    match io::read_to_string(path) {
        Ok(text) => {
            vessel mut kinds = Vec::new();
            vessel mut starts = Vec::new();
            vessel mut ends = Vec::new();
            tokenize(&text, &mut kinds, &mut starts, &mut ends);
            vessel mut tally = Vec::new();
            tally.push(0); tally.push(0); tally.push(0); tally.push(0); tally.push(0);
            vessel mut i = 0;
            while i < kinds.len() {
                tally[kinds[i]] = tally[kinds[i]] + 1;
                if ends[i] <= starts[i] { io::println("empty token"); }
                i = i + 1;
            }
            io::println(fmt::format("{} {} {}", tally[1], tally[2], tally[3]));
        },
        Err(message) => { io::println(message); },
    }
}
