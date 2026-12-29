graft std::io;

rite double(n: int) -> int {
    return n * 2;
}

rite negate(n: int) -> int {
    return 0 - n;
}

rite twice(n: int, step: fn(int) -> int) -> int {
    return step(step(n));
}

rite main() {
    io::println(twice(5, double));
    io::println(twice(5, negate));
}
