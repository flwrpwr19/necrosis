// The control flow of one rite, as what happens to its vessels in each block.
//
// Rows refer to each other by index, as in the arena. A graph lives as long as the
// check of its rite, but places and paths of fields are rows of the arena.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;

expose fossil NONE: int = 0;

// The header: lists of blocks, vessels and loans, and what the lowering is inside of.
expose fossil BLOCKS: int = 1;
expose fossil VESSELS: int = 3;
expose fossil LOANS: int = 5;
/// The block that is being filled, or `NONE` where nothing can follow.
expose fossil CURRENT: int = 7;
expose fossil SCOPE: int = 8;
expose fossil LOOP: int = 9;
/// The lifetime of the result, and whether the result is a reference.
expose fossil RESULT_LIFETIME: int = 10;
expose fossil RETURNS_REFERENCE: int = 11;
/// Whether a value leaves the rite with its loans.
expose fossil HAS_ESCAPE: int = 12;
/// The place that keeps the rite from being checked.
expose fossil STOPPED: int = 13;
fossil HEADER: int = 14;

expose fossil NEXT: int = 0;

// A block: lists of events, successors and predecessors, and then the places of what
// an analysis knows at its start and its end.
expose fossil EVENTS: int = 1;
expose fossil SUCCESSORS: int = 3;
expose fossil PREDECESSORS: int = 5;
expose fossil ENTRY: int = 7;
expose fossil EXIT: int = 8;

// An edge to another block.
expose fossil TO: int = 1;

// An event: a vessel, the path of a field in it, a place, a kind, and its operands.
expose fossil VESSEL: int = 1;
expose fossil PATH: int = 2;
expose fossil SPAN: int = 3;
expose fossil KIND: int = 4;
/// The loan, or the vessel whose loans are copied. The rest is for such a copy.
expose fossil SOURCE: int = 5;
expose fossil SOURCE_PATH: int = 6;
expose fossil MOVED: int = 7;
/// Whether it is not known which field each loan belongs to.
expose fossil FLATTEN: int = 8;
/// The vessels that are live before the event, when its loans can matter.
expose fossil LIVE: int = 9;

expose fossil UNINITIALIZED: int = 1;
expose fossil WRITE: int = 2;
expose fossil READ: int = 3;
expose fossil MOVE: int = 4;
expose fossil STORE_BORROW: int = 5;
expose fossil STORE_ALIAS: int = 6;
expose fossil EXTEND_ALIAS: int = 7;
expose fossil DEREF_WRITE: int = 8;
expose fossil MUT_BORROW: int = 9;
expose fossil RESERVE_BORROW: int = 10;
expose fossil ACTIVATE_BORROW: int = 11;
expose fossil END_SCOPE: int = 12;
expose fossil ESCAPE: int = 13;
expose fossil ESCAPE_BORROW: int = 14;
expose fossil ESCAPE_INDIRECT: int = 15;

// A vessel, which can be a value without a name. A lender has a loan, and a holder
// can have the loans of others.
expose fossil NAME: int = 1;
expose fossil PLACE: int = 2;
expose fossil REPORTED: int = 3;
expose fossil TYPE: int = 4;
expose fossil COPIED: int = 5;
expose fossil HOLDS_LOAN: int = 6;
expose fossil IS_PARAMETER: int = 7;
expose fossil LIFETIME: int = 8;
expose fossil USED: int = 9;
expose fossil IS_LENDER: int = 10;
expose fossil IS_HOLDER: int = 11;

// A loan: the vessel and the field that lend, a place, and how it is borrowed.
expose fossil LENDER: int = 1;
expose fossil LENT_PATH: int = 2;
expose fossil ORIGIN: int = 3;
expose fossil MUTABLE: int = 4;
expose fossil INDIRECT: int = 5;

// A scope and what it declares, from the last to the first, with the vessel that each
// name hides.
fossil OUTER: int = 1;
fossil DECLARED: int = 2;
fossil DECLARED_VESSEL: int = 1;
fossil HIDDEN: int = 2;

// A loop: where it starts, where it goes on, whether anything goes there, and the
// scope around it.
expose fossil START: int = 1;
expose fossil END: int = 2;
expose fossil EXITS: int = 3;
expose fossil AROUND: int = 4;

rite add(graph: &mut Vec[int], size: int) -> int {
    vessel row = graph.len();
    for _ in 0..size {
        graph.push(NONE);
    }
    return row;
}

expose rite append(graph: &mut Vec[int], list: int, row: int) {
    vessel last = graph[list + 1];
    if last == NONE {
        graph[list] = row;
    } else {
        graph[last + NEXT] = row;
    }
    graph[list + 1] = row;
}

expose rite add_block(graph: &mut Vec[int]) -> int {
    vessel row = add(&mut *graph, EXIT + 1);
    append(&mut *graph, BLOCKS, row);
    return row;
}

/// A graph whose first block is current.
expose rite create() -> Vec[int] {
    vessel mut graph = Vec::new();
    add(&mut graph, HEADER);
    vessel first = add_block(&mut graph);
    graph[CURRENT] = first;
    return graph;
}

rite add_edge(graph: &mut Vec[int], list: int, to: int) {
    vessel edge = add(&mut *graph, TO + 1);
    graph[edge + TO] = to;
    append(&mut *graph, list, edge);
}

expose rite connect(graph: &mut Vec[int], from: int, to: int) {
    add_edge(&mut *graph, from + SUCCESSORS, to);
    add_edge(&mut *graph, to + PREDECESSORS, from);
}

/// An event that has its operands but no vessel yet.
expose rite draft(graph: &mut Vec[int], kind: int, source: int, source_path: int) -> int {
    vessel row = add(&mut *graph, LIVE + 1);
    graph[row + KIND] = kind;
    graph[row + SOURCE] = source;
    graph[row + SOURCE_PATH] = source_path;
    return row;
}

/// Let an event happen to a vessel, unless nothing gets here.
expose rite happen(graph: &mut Vec[int], event: int, vessel_row: int, path: int, span: int) {
    vessel kind = graph[event + KIND];
    if kind == STORE_BORROW || kind == STORE_ALIAS || kind == EXTEND_ALIAS {
        graph[vessel_row + IS_HOLDER] = 1;
    }
    graph[event + VESSEL] = vessel_row;
    graph[event + PATH] = path;
    graph[event + SPAN] = span;
    vessel block = graph[CURRENT];
    if block != NONE {
        append(&mut *graph, block + EVENTS, event);
        if kind >= ESCAPE {
            graph[HAS_ESCAPE] = 1;
        }
    }
}

/// An event without operands.
expose rite simple(graph: &mut Vec[int], kind: int, vessel_row: int, path: int, span: int) {
    vessel event = draft(&mut *graph, kind, NONE, NONE);
    happen(&mut *graph, event, vessel_row, path, span);
}

expose rite add_vessel(graph: &mut Vec[int], name: int, span: int) -> int {
    vessel row = add(&mut *graph, IS_HOLDER + 1);
    graph[row + NAME] = name;
    graph[row + PLACE] = span;
    append(&mut *graph, VESSELS, row);
    return row;
}

expose rite add_loan(graph: &mut Vec[int], lender: int, path: int, span: int, mutable: int, indirect: int) -> int {
    vessel row = add(&mut *graph, INDIRECT + 1);
    graph[row + LENDER] = lender;
    graph[row + LENT_PATH] = path;
    graph[row + ORIGIN] = span;
    graph[row + MUTABLE] = mutable;
    graph[row + INDIRECT] = indirect;
    graph[lender + IS_LENDER] = 1;
    append(&mut *graph, LOANS, row);
    return row;
}

/* ---------------------------------------------------------------------- scopes */

expose rite find(links: &Map[int, int], name: int) -> int {
    return arena::find(links, arena::VISIBLE, name);
}

expose rite open_scope(graph: &mut Vec[int]) {
    vessel outer = graph[SCOPE];
    vessel scope = add(&mut *graph, DECLARED + 1);
    graph[scope + OUTER] = outer;
    graph[SCOPE] = scope;
}

/// Declare a vessel in the open scope. One without a name only ends with it.
expose rite declare(graph: &mut Vec[int], links: &mut Map[int, int], vessel_row: int) {
    vessel scope = graph[SCOPE];
    vessel name = graph[vessel_row + NAME];
    vessel entry = add(&mut *graph, HIDDEN + 1);
    graph[entry + NEXT] = graph[scope + DECLARED];
    graph[entry + DECLARED_VESSEL] = vessel_row;
    graph[scope + DECLARED] = entry;
    if name != 0 {
        graph[entry + HIDDEN] = find(&*links, name);
        arena::link(&mut *links, arena::VISIBLE, name, vessel_row);
    }
}

/// End the vessels of every scope inside of this one.
expose rite end_scopes(graph: &mut Vec[int], around: int, span: int) {
    if graph[CURRENT] == NONE {
        return;
    }
    vessel mut scope = graph[SCOPE];
    while scope != around {
        vessel mut entry = graph[scope + DECLARED];
        while entry != NONE {
            vessel ended = graph[entry + DECLARED_VESSEL];
            simple(&mut *graph, END_SCOPE, ended, NONE, span);
            entry = graph[entry + NEXT];
        }
        scope = graph[scope + OUTER];
    }
}

/// Forget the names of the open scope.
expose rite close_scope(graph: &mut Vec[int], links: &mut Map[int, int]) {
    vessel scope = graph[SCOPE];
    vessel mut entry = graph[scope + DECLARED];
    while entry != NONE {
        vessel name = graph[graph[entry + DECLARED_VESSEL] + NAME];
        if name != 0 {
            arena::link(&mut *links, arena::VISIBLE, name, graph[entry + HIDDEN]);
        }
        entry = graph[entry + NEXT];
    }
    graph[SCOPE] = graph[scope + OUTER];
}

/// The scope around the open one.
expose rite outer_scope(graph: &Vec[int]) -> int {
    return graph[graph[SCOPE] + OUTER];
}

expose rite open_loop(graph: &mut Vec[int], start: int, end: int) {
    vessel outer = graph[LOOP];
    vessel around = graph[SCOPE];
    vessel row = add(&mut *graph, AROUND + 1);
    graph[row + NEXT] = outer;
    graph[row + START] = start;
    graph[row + END] = end;
    graph[row + AROUND] = around;
    graph[LOOP] = row;
}

/* ----------------------------------------------------------------------- paths */

// The path of a field is a row of the arena: the path around it, its last name, and
// its length. The empty path is `NONE`. A place in a tuple or an array is negative.
fossil PARENT: int = 0;
fossil LAST: int = 1;
fossil LENGTH: int = 2;

expose rite field(rows: &mut Vec[int], links: &mut Map[int, int], path: int, name: int) -> int {
    vessel mut owner = path;
    if path == NONE {
        owner = arena::PATHS;
    }
    vessel known = arena::find(&*links, owner, name);
    if known != arena::NONE {
        return known;
    }
    vessel length = length_of(&*rows, path) + 1;
    vessel row = rows.len();
    rows.push(path);
    rows.push(name);
    rows.push(length);
    arena::link(&mut *links, owner, name, row);
    return row;
}

/// The path of a part without a name, by its number.
expose rite part(rows: &mut Vec[int], links: &mut Map[int, int], path: int, index: int) -> int {
    return field(&mut *rows, &mut *links, path, -1 - index);
}

expose rite length_of(rows: &Vec[int], path: int) -> int {
    if path == NONE {
        return 0;
    }
    return rows[path + LENGTH];
}

/// Whether a path is inside of another, or is the same.
expose rite starts_with(rows: &Vec[int], path: int, start: int) -> bool {
    vessel length = length_of(rows, start);
    vessel mut at = path;
    while length_of(rows, at) > length {
        at = rows[at + PARENT];
    }
    return at == start;
}

expose rite overlaps(rows: &Vec[int], left: int, right: int) -> bool {
    return starts_with(rows, left, right) || starts_with(rows, right, left);
}

/// Put the end of a path after its start `from` behind another path.
expose rite rebase(rows: &mut Vec[int], links: &mut Map[int, int], path: int, from: int, onto: int) -> int {
    if length_of(&*rows, path) <= length_of(&*rows, from) {
        return onto;
    }
    vessel parent = rows[path + PARENT];
    vessel last = rows[path + LAST];
    vessel base = rebase(&mut *rows, &mut *links, parent, from, onto);
    return field(&mut *rows, &mut *links, base, last);
}

// Whether a number comes before another as text, which starts with the first digits.
rite digits_before(left: int, right: int) -> bool {
    vessel mut left_scale = 1;
    while left / left_scale >= 10 {
        left_scale = left_scale * 10;
    }
    vessel mut right_scale = 1;
    while right / right_scale >= 10 {
        right_scale = right_scale * 10;
    }
    while left_scale > 0 && right_scale > 0 {
        vessel left_digit = left / left_scale % 10;
        vessel right_digit = right / right_scale % 10;
        if left_digit != right_digit {
            return left_digit < right_digit;
        }
        left_scale = left_scale / 10;
        right_scale = right_scale / 10;
    }
    return left_scale == 0 && right_scale > 0;
}

rite name_before(rows: &Vec[int], left: int, right: int) -> bool {
    if left < 0 && right < 0 {
        return digits_before(-1 - left, -1 - right);
    } else if left < 0 || right < 0 {
        return left < 0;
    }
    return rows[rows[arena::RANKS] + left] < rows[rows[arena::RANKS] + right];
}

/// Whether a path comes before another in the order of their names as text.
expose rite comes_before(rows: &Vec[int], left: int, right: int) -> bool {
    if left == right {
        return false;
    } else if starts_with(rows, right, left) {
        return true;
    } else if starts_with(rows, left, right) {
        return false;
    }
    // The first names that differ decide.
    vessel mut first = left;
    vessel mut second = right;
    while length_of(rows, first) > length_of(rows, second) {
        first = rows[first + PARENT];
    }
    while length_of(rows, second) > length_of(rows, first) {
        second = rows[second + PARENT];
    }
    while first != NONE && rows[first + PARENT] != rows[second + PARENT] {
        first = rows[first + PARENT];
        second = rows[second + PARENT];
    }
    return name_before(rows, rows[first + LAST], rows[second + LAST]);
}
