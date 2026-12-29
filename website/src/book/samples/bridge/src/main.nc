graft std::io;

extern "C" rite adjust(value: int) -> int;

extern "C" rite double_value(value: int) -> int {
    return value * 2;
}

rite main() {
    io::println(adjust(20));
}
