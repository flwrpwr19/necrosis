graft std::io;

tissue Fault {
    Empty,
    Broken(int),
}

rite open(jar: int) -> Result[int, Fault] {
    if jar < 0 {
        return Err(Fault::Broken(jar));
    }
    return Ok(jar);
}

rite main() {
    match open(-2) {
        Ok(jar) => io::println(jar),
        Err(fault) => io::println("it broke"),
    }
}
