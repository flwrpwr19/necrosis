graft std::io;

tissue Point {
    x: int,
    y: int,
}

derive Copy for Point;

rite main() {
    vessel first = Point { x: 1, y: 2 };
    vessel mut second = first;
    second.x = 10;
    io::println(first.x);
    io::println(second.x);
}
