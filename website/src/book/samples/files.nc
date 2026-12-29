graft std::env;
graft std::io;

rite copy(from: str, to: str) -> Result[int, str] {
    vessel text = io::read_to_string(from)?;
    io::write(to, text.uppercase())?;
    return Ok(text.len());
}

rite main() -> Result[void, str] {
    vessel args = env::args();
    if args.len() != 2 {
        return Err("usage: files FROM TO");
    }
    io::println(copy(args[0], args[1])?);
    return Ok(());
}
