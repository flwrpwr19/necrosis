graft intrinsic::io as raw;
expose graft intrinsic::io::println;
expose graft intrinsic::io::eprintln;
expose graft intrinsic::io::print;

expose rite read_line() -> Result[str, str] {
    return raw::read_line();
}

expose rite read_to_string(path: str) -> Result[str, str] {
    return raw::read_to_string(path);
}

expose rite write(path: str, content: str) -> Result[void, str] {
    return raw::write(path, content);
}
