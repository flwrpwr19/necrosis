graft std::io;
graft store::shelf;
graft store::shelf::Shelf;

rite main() {
    vessel top = Shelf { number: 3, jars: 9 };
    io::println(shelf::free(&top));
    io::println(shelf::CAPACITY);
}
