graft std::collections::Vec;
graft std::io;

tissue Jar {
    grams: int,
}

rite jars() -> Result[Vec[Jar], str] {
    vessel mut found: Vec[Jar] = Vec::new();
    found.push(Jar { grams: 4 });
    return Ok(found);
}

rite main() {
    match jars() {
        Ok(found) => io::println(found.len()),
        Err(message) => io::println(message),
    }
}
