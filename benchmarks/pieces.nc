// Many short-lived texts and small vectors.
graft std::collections::Vec;
graft std::fmt;

rite total(round: int) -> int {
    vessel mut pieces: Vec[str] = Vec::new();
    for i in 0..8 {
        pieces.push(fmt::format("{}:{}", round, i));
    }
    vessel mut length = 0;
    for i in 0..pieces.len() {
        length = length + pieces[i].len();
    }
    return length;
}

rite main() {
    vessel mut sum = 0;
    for round in 0..500000 {
        sum = sum + total(round);
    }
    io::println(sum);
}
