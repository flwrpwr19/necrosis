graft std::collections::Map;
graft std::collections::Queue;
graft std::collections::Set;
graft std::io;

rite main() {
    vessel mut grams: Map[str, int] = Map::new();
    grams.insert("liver", 1500);
    grams.insert("rib", 30);
    grams.insert("rib", 32);
    match grams.get("rib") {
        Some(weight) => io::println(weight),
        None => io::println("not weighed"),
    }
    io::println(grams.len());

    vessel mut seen: Set[str] = Set::new();
    io::println(seen.insert("liver"));
    io::println(seen.insert("liver"));
    io::println(seen.contains("heart"));

    vessel mut waiting: Queue[str] = Queue::new();
    waiting.push("first");
    waiting.push("second");
    match waiting.pop() {
        Some(name) => io::println(name),
        None => io::println("nobody waits"),
    }
}
