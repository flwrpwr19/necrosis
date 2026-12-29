graft std::io;

rite shelf(number: int) -> int {
    if number < 0 {
        panic("shelf {} does not exist", number);
    }
    return number * 10;
}

rite main() {
    io::println(shelf(2));
    io::println(shelf(-1));
}
