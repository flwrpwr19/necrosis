graft std::io;

rite main() {
    match io::read_line() {
        Ok(line) => io::println("Name: " ++ line.trim()),
        Err(message) => io::eprintln(message),
    }
    match io::read_all() {
        Ok(rest) => io::println(rest.split("\n").len()),
        Err(message) => io::eprintln(message),
    }
}
