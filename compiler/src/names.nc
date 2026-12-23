// Every name of a project once, so that names compare as integers.

graft std::collections::Map;
graft std::collections::Vec;

/// The id of the empty text, which no declaration has.
expose fossil NO_NAME: int = 0;

/// The id of a name, which is its place in `names`.
expose rite intern(ids: &mut Map[str, int], names: &mut Vec[str], text: str) -> int {
    return match ids.get(text) {
        Some(id) => *id,
        None => {
            vessel id = names.len();
            ids.insert(text, id);
            names.push(text);
            id
        },
    };
}
