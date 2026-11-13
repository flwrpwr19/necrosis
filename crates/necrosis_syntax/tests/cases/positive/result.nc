rite read_file(path: str) -> Result {
    match std::io::read_to_string(path) {
        Ok(content) => return Ok(content),
        Err(e) => return Err("failed to read: " ++ e),
    }
}

rite process() -> Result {
    vessel data = read_file("input.txt")?;
    vessel processed = data.uppercase();
    std::io::write("output.txt", processed)?;
    return Ok(());
}

rite main() -> void {
    match process() {
        Ok(_) => io::println("success"),
        Err(e) => io::eprintln("lesion: " ++ e),
    }
}
