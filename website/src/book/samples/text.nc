graft std::io;

rite main() {
    vessel line = "  Liver, 1500 ";
    vessel parts = line.trim().split(",");
    io::println(parts[0].uppercase());

    match parts[1].trim().parse() {
        Some(grams) => io::println(grams + 1),
        None => io::println("not a number"),
    }
    match "abcdef".slice(1, 4) {
        Some(piece) => io::println(piece),
        None => io::println("out of range"),
    }

    io::println("rib".len());
    io::println("née".len());
}
