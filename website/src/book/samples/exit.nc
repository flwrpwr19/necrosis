graft std::io;

rite main() -> Result[void, str] {
    vessel text = io::read_to_string("missing.txt")?;
    io::print(text);
    return Ok(());
}
