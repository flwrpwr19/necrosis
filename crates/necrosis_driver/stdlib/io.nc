graft intrinsic::io as raw;
graft intrinsic::collections::Vec;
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

/// Write one byte for each integer to the file at path. Every integer must be
/// from 0 to 255; otherwise the file is left as it was.
expose rite write_bytes(path: str, bytes: &Vec[int]) -> Result[void, str] {
    return raw::write_bytes(path, bytes);
}

/// Append one integer from 0 to 255 to `bytes` for each byte of the file at path.
/// After an error, `bytes` is as it was.
expose rite read_bytes(path: str, bytes: &mut Vec[int]) -> Result[void, str] {
    return raw::read_bytes(path, bytes);
}
