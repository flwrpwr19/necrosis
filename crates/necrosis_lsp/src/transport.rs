use std::io::{self, BufRead, Read, Write};

use serde_json::Value;

const MAX_HEADER_BYTES: u64 = 8192;
const MAX_MESSAGE_BYTES: usize = 32 * 1024 * 1024;

pub(super) fn read(input: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut length = None;
    let mut headers = input.take(MAX_HEADER_BYTES);
    let mut line = String::new();
    loop {
        line.clear();
        if headers.read_line(&mut line)? == 0 {
            if headers.limit() == MAX_HEADER_BYTES {
                return Ok(None);
            }
            return Err(invalid("incomplete LSP header"));
        }
        if !line.ends_with("\r\n") {
            return Err(invalid("unterminated LSP header"));
        }
        if line == "\r\n" {
            break;
        }
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| invalid("malformed LSP header"))?;
        if name.eq_ignore_ascii_case("Content-Length") {
            length = match (length, value.trim().parse::<usize>()) {
                (None, Ok(size)) if size <= MAX_MESSAGE_BYTES => Some(size),
                _ => return Err(invalid("invalid LSP Content-Length")),
            };
        }
    }
    let mut message = vec![0; length.ok_or_else(|| invalid("missing LSP Content-Length"))?];
    input.read_exact(&mut message)?;
    Ok(Some(message))
}

pub(super) fn write(output: &mut impl Write, message: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(message)?;
    write!(output, "Content-Length: {}\r\n\r\n", bytes.len())?;
    output.write_all(&bytes)?;
    output.flush()
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
