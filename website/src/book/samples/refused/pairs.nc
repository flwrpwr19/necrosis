graft std::collections::Map;
graft std::io;

rite main() {
    vessel mut grams: Map[str, int] = Map::new();
    grams.insert("rib", 30);
    for entry in &grams {
        io::println("one entry");
    }
}
