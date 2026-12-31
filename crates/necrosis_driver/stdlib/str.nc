graft intrinsic::collections::Vec;
graft intrinsic::fmt as raw;

/// Count UTF-8 bytes.
expose rite len(value: &str) -> int {
    return value.len();
}

/// Remove leading and trailing Unicode whitespace.
expose rite trim(value: &str) -> str {
    return value.trim();
}

/// Convert to Unicode uppercase. One character can expand to several.
expose rite uppercase(value: &str) -> str {
    return value.uppercase();
}

/// Read the byte at index as a number from 0 to 255. Return None outside the text.
expose rite byte_at(value: &str, index: int) -> Option[int] {
    return value.byte_at(index);
}

/// Make a text from one integer for each byte. Every integer must be from 0 to 255, and the
/// bytes must be UTF-8; otherwise the error names the first place that is wrong, counted from 0.
expose rite from_bytes(bytes: &Vec[int]) -> Result[str, str] {
    return raw::from_bytes(bytes);
}

/// Copy bytes from start up to end. Return None if either index splits a UTF-8 character or the range is invalid.
expose rite slice(value: &str, start: int, end: int) -> Option[str] {
    return value.slice(start, end);
}

/// Split at each exact separator, preserving empty pieces. An empty separator splits at Unicode scalar boundaries.
expose rite split(value: &str, separator: str) -> Vec[str] {
    return value.split(separator);
}

/// Parse a signed decimal integer. Surrounding whitespace and out-of-range values return None.
expose rite parse(value: &str) -> Option[int] {
    return value.parse();
}
