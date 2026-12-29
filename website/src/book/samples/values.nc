graft std::io;

fossil TRAYS: int = 4;

rite main() {
    vessel name = "Femur";
    vessel mut samples: int = 12;
    samples = samples + 3;

    vessel weight: float = 41.5;
    vessel sealed = true;
    vessel grade = 'B';
    vessel (row, column) = (2, 7);

    io::println(name);
    io::println(samples * TRAYS);
    io::println(weight / 2.0);
    io::println(!sealed);
    io::println(grade);
    io::println(row + column);
}
