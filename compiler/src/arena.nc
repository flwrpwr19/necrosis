// What the compiler learns about a project: rows in one flat vector of integers.
//
// A row is its kind, the next row of its list, and the fields below. Rows refer
// to each other by index. A list is two integers, its first and last row, in the
// header or inside a row. `links` finds a row by its owner and its name.

graft std::collections::Map;
graft std::collections::Vec;

expose fossil NONE: int = 0;

// The header.
expose fossil TOMES: int = 1;
expose fossil SYMBOLS: int = 3;
expose fossil LESIONS: int = 5;
expose fossil SYMBOL_COUNT: int = 7;
expose fossil IMPORTS: int = 8;
// The roots of the module paths: every tome, those that a package can reach, and
// the tomes of each package below its name.
expose fossil MODULES: int = 10;
expose fossil DEPENDENCIES: int = 11;
expose fossil PACKAGES: int = 12;
// The references inside items, in the order of the tree.
expose fossil USES: int = 13;
// Where the types without parts are, the number of variables, and the last
// variable that a constraint changed.
expose fossil LEAVES: int = 15;
expose fossil VARIABLE_COUNT: int = 16;
expose fossil TRAIL: int = 17;
// The constraint that failed last.
expose fossil PROBLEM: int = 18;
expose fossil PROBLEM_EXPECTED: int = 19;
expose fossil PROBLEM_FOUND: int = 20;
// Where the notes on nodes and the ranks of names start.
expose fossil NOTES: int = 21;
expose fossil RANKS: int = 22;
// What the checker is inside of: a tome, the owner of the generics in scope, the
// tissue `Self`, the last local, the number of open frames, and a handler of events.
expose fossil HOME: int = 23;
expose fossil GENERIC_OWNER: int = 24;
expose fossil ACTIVE_SELF: int = 25;
expose fossil LOCALS: int = 26;
expose fossil FRAMES: int = 27;
expose fossil IN_EVENT: int = 28;
expose fossil OPEN_ALIASES: int = 29;
// What the checker found, and how much of it.
expose fossil FAULTS: int = 30;
expose fossil ERROR_COUNT: int = 32;
expose fossil DEFERRED: int = 33;
expose fossil DEFERRED_COUNT: int = 35;
expose fossil OBLIGATIONS: int = 36;
expose fossil PROJECTIONS: int = 38;
// The ranks of the names that start with an underscore, from the first to the end.
expose fossil UNDERSCORES: int = 40;
// The places that keep the bodies around them from the check of borrows.
expose fossil UNCHECKED: int = 42;
fossil HEADER: int = 44;

// Owners of links that are not rows: the names a scope binds, those it declares
// later, and the builtins that need no import.
expose fossil ACTIVE: int = 1;
expose fossil PENDING: int = 2;
expose fossil PRELUDE: int = 3;
// Types by their hash, places by their hash, and the locals in scope.
expose fossil TYPES: int = 4;
expose fossil PLACES: int = 5;
expose fossil VISIBLE: int = 6;
// The implementations for any tissue.
expose fossil BLANKET: int = 7;
/// The paths of one field.
expose fossil PATHS: int = 8;

// Kinds of rows.
expose fossil TOME: int = 1;
expose fossil PATH: int = 2;
expose fossil SYMBOL: int = 3;
expose fossil VARIANT: int = 4;
expose fossil BINDING: int = 5;
expose fossil SPAN: int = 6;
expose fossil LEXICAL: int = 7;
expose fossil SYNTACTIC: int = 8;
expose fossil NAMING: int = 9;
expose fossil IMPORT: int = 10;
expose fossil REFERENCE: int = 11;
expose fossil TYPING: int = 12;
expose fossil LIST: int = 13;
expose fossil LOCAL_NAME: int = 14;
expose fossil MEMBER: int = 15;
expose fossil METHOD: int = 16;
expose fossil IMPLEMENTATION: int = 17;
expose fossil OBLIGATION: int = 18;
expose fossil ASSOCIATED: int = 19;
expose fossil METHOD_CALL: int = 20;

expose fossil NEXT: int = 1;

// A tome: its number, module path as a name, manifest entry, tree, bindings, the
// progress of its imports, the root of the module paths in its own package, and
// whether it has a syntax error.
expose fossil ID: int = 2;
expose fossil MODULE: int = 3;
expose fossil ORIGIN: int = 4;
expose fossil ROOT: int = 5;
expose fossil BINDINGS: int = 6;
expose fossil STATE: int = 8;
expose fossil OWN_MODULES: int = 9;
expose fossil BROKEN: int = 10;

// The manifest entries a tome can come from.
expose fossil PROJECT: int = 0;
expose fossil PACKAGE: int = 1;
expose fossil STD: int = 2;

// One step of a module path, and the tome that the path up to here names.
expose fossil PATH_TOME: int = 2;

// Every other row has a place in the source.
expose fossil PLACE: int = 2;
expose fossil START: int = 3;
expose fossil END: int = 4;

// Symbols, variants and bindings have a name.
expose fossil NAME: int = 5;

// A symbol. Its sort is the tree node that declares it, or `LOCAL`.
expose fossil SYMBOL_ID: int = 6;
expose fossil SORT: int = 7;
expose fossil MEMBERS: int = 8;
/// What an alias stands for. It has no variants.
expose fossil MEANING: int = 8;
expose fossil LOCAL: int = 0;
// The next symbol or reference with the same hash of its place.
expose fossil SAME_PLACE: int = 10;
expose fossil TYPE: int = 11;
// The names of the generics. A local has the associated tissue that it names here.
expose fossil GENERICS: int = 12;
expose fossil VALUE: int = 12;
// Whether the checker knows all of an item, or whether a local is a generic.
expose fossil KNOWN: int = 13;
// The node that declares an item, and the place of that node.
expose fossil NODE: int = 14;
expose fossil INNER: int = 15;
expose fossil COPY_RULE: int = 16;
// The fields of a tissue, or the rites of a graft.
expose fossil FIELDS: int = 17;
// The owners of the other names of a symbol are the integers after its row.
expose fossil METHODS_OF: int = 1;
expose fossil BOUNDS_OF: int = 2;
expose fossil FIELDS_OF: int = 3;
expose fossil IMPLS_OF: int = 4;
expose fossil COPY_OF: int = 5;
expose fossil LENDERS_OF: int = 6;
/// The instances of a rite or a method, and whether a path leads to it.
expose fossil INSTANCES_OF: int = 7;

// A variant.
expose fossil ORDINAL: int = 6;
expose fossil ENUM: int = 7;
expose fossil PAYLOAD: int = 8;

// A name in the table of a tome: a BINDING for a declaration, or an IMPORT. The
// target is the row of a symbol, variant or tome, or the negative name of a builtin.
expose fossil TARGET: int = 6;
expose fossil EXPOSED: int = 7;

// A path that has a target, as the token of its first name, or the negative name
// of a path that is not in the source. The target has the same place as in a binding.
expose fossil WORDS: int = 5;
expose fossil SAME_WORDS: int = 7;

// A lesion. The detail is a name, the token kind that was found, or the first
// token of a path.
expose fossil FAULT: int = 5;
expose fossil DETAIL: int = 6;
expose fossil EXPECTED: int = 7;
expose fossil RECKONING: int = 8;

expose rite create() -> Vec[int] {
    vessel mut rows = Vec::new();
    for _ in 0..HEADER {
        rows.push(NONE);
    }
    return rows;
}

/// A new row outside any list. The caller pushes its fields.
expose rite add(rows: &mut Vec[int], kind: int) -> int {
    vessel row = rows.len();
    rows.push(kind);
    rows.push(NONE);
    return row;
}

/// A new row with a place, outside any list.
expose rite add_placed(rows: &mut Vec[int], kind: int, tome: int, start: int, end: int) -> int {
    vessel row = add(&mut *rows, kind);
    rows.push(tome);
    rows.push(start);
    rows.push(end);
    return row;
}

/// The two integers of an empty list.
expose rite push_list(rows: &mut Vec[int]) {
    rows.push(NONE);
    rows.push(NONE);
}

expose rite append(rows: &mut Vec[int], list: int, row: int) {
    vessel last = rows[list + 1];
    if last == NONE {
        rows[list] = row;
    } else {
        rows[last + NEXT] = row;
    }
    rows[list + 1] = row;
}

expose rite add_tome(rows: &mut Vec[int], id: int, module: int, origin: int, root: int) -> int {
    vessel row = add(&mut *rows, TOME);
    rows.push(id);
    rows.push(module);
    rows.push(origin);
    rows.push(root);
    push_list(&mut *rows);
    rows.push(NONE);
    rows.push(NONE);
    rows.push(0);
    append(&mut *rows, TOMES, row);
    return row;
}

expose rite add_symbol(rows: &mut Vec[int], tome: int, start: int, end: int, name: int, sort: int) -> int {
    vessel id = rows[SYMBOL_COUNT];
    rows[SYMBOL_COUNT] = id + 1;
    vessel row = add_placed(&mut *rows, SYMBOL, tome, start, end);
    rows.push(name);
    rows.push(id);
    rows.push(sort);
    for _ in MEMBERS..FIELDS + 2 {
        rows.push(NONE);
    }
    append(&mut *rows, SYMBOLS, row);
    return row;
}

expose rite add_variant(rows: &mut Vec[int], symbol: int, start: int, end: int, name: int, ordinal: int) -> int {
    vessel tome = rows[symbol + PLACE];
    vessel row = add_placed(&mut *rows, VARIANT, tome, start, end);
    rows.push(name);
    rows.push(ordinal);
    rows.push(symbol);
    rows.push(NONE);
    append(&mut *rows, symbol + MEMBERS, row);
    return row;
}

expose rite add_path(rows: &mut Vec[int]) -> int {
    vessel row = add(&mut *rows, PATH);
    rows.push(NONE);
    return row;
}

expose rite add_binding(rows: &mut Vec[int], kind: int, tome: int, start: int, end: int, name: int, target: int, exposed: int) -> int {
    vessel row = add_placed(&mut *rows, kind, tome, start, end);
    rows.push(name);
    rows.push(target);
    rows.push(exposed);
    append(&mut *rows, tome + BINDINGS, row);
    return row;
}

expose rite add_reference(rows: &mut Vec[int], list: int, tome: int, start: int, end: int, words: int, target: int) {
    vessel row = add_placed(&mut *rows, REFERENCE, tome, start, end);
    rows.push(words);
    rows.push(target);
    rows.push(NONE);
    append(&mut *rows, list, row);
}

expose rite add_lesion(rows: &mut Vec[int], kind: int, tome: int, start: int, end: int, fault: int, detail: int, expected: int) -> int {
    vessel row = add_placed(&mut *rows, kind, tome, start, end);
    rows.push(fault);
    rows.push(detail);
    rows.push(expected);
    push_list(&mut *rows);
    append(&mut *rows, LESIONS, row);
    return row;
}

/// Add the place of another row to the reckoning of a lesion.
expose rite reckon(rows: &mut Vec[int], lesion: int, tome: int, start: int, end: int) {
    vessel span = add_placed(&mut *rows, SPAN, tome, start, end);
    append(&mut *rows, lesion + RECKONING, span);
}

rite key(owner: int, name: int) -> int {
    return owner * 4294967296 + name;
}

/// The row or target that a name leads to from its owner, or `NONE`.
expose rite find(links: &Map[int, int], owner: int, name: int) -> int {
    return match links.get(key(owner, name)) {
        Some(row) => *row,
        None => NONE,
    };
}

expose rite link(links: &mut Map[int, int], owner: int, name: int, row: int) {
    links.insert(key(owner, name), row);
}
