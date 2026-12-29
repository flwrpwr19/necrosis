graft std::collections::Vec;
graft std::io;

rite main() {
    vessel mut trays: Vec[str] = Vec::new();
    trays.push("femur");
    trays.push("rib");
    trays.push("jaw");
    trays[1] = "skull";

    for tray in &trays {
        io::println(*tray);
    }

    match trays.get(9) {
        Some(tray) => io::println(tray),
        None => io::println("no tray 9"),
    }
    match trays.pop() {
        Some(tray) => io::println("took " ++ tray),
        None => io::println("empty"),
    }
    io::println(trays.len());
}
