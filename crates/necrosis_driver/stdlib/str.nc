graft intrinsic::collections::Vec;

expose rite len(value: &str) -> int {
    return value.len();
}

expose rite trim(value: &str) -> str {
    return value.trim();
}

expose rite uppercase(value: &str) -> str {
    return value.uppercase();
}

expose rite slice(value: &str, start: int, end: int) -> Option[str] {
    return value.slice(start, end);
}

expose rite split(value: &str, separator: str) -> Vec[str] {
    return value.split(separator);
}

expose rite parse(value: &str) -> Option[int] {
    return value.parse();
}
