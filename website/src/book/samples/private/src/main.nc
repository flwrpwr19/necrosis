graft std::io;
graft shelf;

rite main() {
    io::println(shelf::at_least_zero(-4));
}
