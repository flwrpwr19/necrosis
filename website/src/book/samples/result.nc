graft std::io;

rite portion(grams: int, slides: int) -> Result[int, str] {
    if slides == 0 {
        return Err("no slides to fill");
    }
    return Ok(grams / slides);
}

rite two_batches(grams: int, first: int, second: int) -> Result[int, str] {
    vessel a = portion(grams, first)?;
    vessel b = portion(grams, second)?;
    return Ok(a + b);
}

rite main() {
    match two_batches(100, 4, 5) {
        Ok(grams) => io::println(grams),
        Err(message) => io::println(message),
    }
    match two_batches(100, 4, 0) {
        Ok(grams) => io::println(grams),
        Err(message) => io::println(message),
    }
}
