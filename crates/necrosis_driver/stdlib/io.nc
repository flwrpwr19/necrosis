graft intrinsic::io as raw;
/// Write a value and a newline to standard output.
expose graft intrinsic::io::println;
/// Write a value and a newline to standard error.
expose graft intrinsic::io::eprintln;
/// Write a value to standard output without a trailing newline.
expose graft intrinsic::io::print;

/// Read a line from standard input and return the text or an error.
expose rite read_line() -> Result[str, str] {
    return raw::read_line();
}

/// Read standard input to its end, returning an error if it cannot be read as text.
expose rite read_all() -> Result[str, str] {
    return raw::read_all();
}

/// Read a UTF-8 file, returning an error if it cannot be read as text.
expose rite read_to_string(path: str) -> Result[str, str] {
    return raw::read_to_string(path);
}

/// Write the supplied text to the file at path.
expose rite write(path: str, content: str) -> Result[void, str] {
    return raw::write(path, content);
}
