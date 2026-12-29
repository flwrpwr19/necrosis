graft std::io;

rite consume(label: ~str) {
    io::println(label);
}

rite main() {
    vessel label = ~"specimen 7";
    consume(label);
    io::println(label);
}
