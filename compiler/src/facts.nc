// What the checker notes about nodes, places and names, and what it reports.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft kind;
graft project;
graft solver;
graft tree;
graft types;

// The notes on a node. There is one integer of notes for each integer of the
// tree, and no node is shorter than this.
expose fossil TYPE: int = 0;
/// The method that a call leads to, the symbol that an item declares, or the place
/// of a literal pattern in the order of its type.
expose fossil TARGET: int = 1;
/// The bound that provides the method of a call.
expose fossil GRAFT: int = 2;
expose fossil SPAN: int = 3;
/// The value of an integer, the number of placeholders in a template, the name of a
/// literal pattern, or whether an arm is unreachable.
expose fossil MARK: int = 4;

/// The place of the method that a `for` calls, in the row of its span.
expose fossil ITERATOR: int = 5;
/// The method calls in this place, in the row of its span: for each a name, the type
/// that has the method, how it receives itself, and what it returns.
expose fossil CALLS: int = 6;
expose fossil CALL_NAME: int = 2;
expose fossil CALL_RECEIVER: int = 3;
expose fossil CALL_MODE: int = 4;
expose fossil CALL_RESULT: int = 5;

// How a method receives itself.
expose fossil BY_VALUE: int = 0;
expose fossil SHARED: int = 1;
expose fossil MUTABLE: int = 2;

expose rite note(rows: &Vec[int], node: int, slot: int) -> int {
    return rows[rows[arena::NOTES] + node + slot];
}

expose rite set_note(rows: &mut Vec[int], node: int, slot: int, value: int) {
    vessel at = rows[arena::NOTES] + node + slot;
    rows[at] = value;
}

/// The place of a node of the tome that is checked now, as one row for each node.
expose rite span_of(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], node: int) -> int {
    vessel known = note(&*rows, node, SPAN);
    if known != arena::NONE {
        return known;
    }
    vessel (start, end) = project::place(tokens, nodes, node);
    vessel tome = rows[arena::HOME];
    vessel span = arena::add_placed(&mut *rows, arena::SPAN, tome, start, end);
    rows.push(arena::NONE);
    arena::push_list(&mut *rows);
    set_note(&mut *rows, node, SPAN, span);
    return span;
}

/// Remember a method call for the check of its borrows.
expose rite add_call(rows: &mut Vec[int], span: int, name: int, receiver: int, mode: int, result: int) {
    vessel row = arena::add(&mut *rows, arena::METHOD_CALL);
    rows.push(name);
    rows.push(receiver);
    rows.push(mode);
    rows.push(result);
    arena::append(&mut *rows, span + CALLS, row);
}

expose rite same_place(rows: &Vec[int], left: int, right: int) -> bool {
    return left == right || rows[left + arena::START] == rows[right + arena::START] && rows[left + arena::END] == rows[right + arena::END] && rows[left + arena::PLACE] == rows[right + arena::PLACE];
}

expose rite same_tome(rows: &Vec[int], left: int, right: int) -> bool {
    return rows[left + arena::PLACE] == rows[right + arena::PLACE];
}

/* ------------------------------------------------------------ names in places */

fossil BUCKETS: int = 1000003;

rite mix(hash: int, value: int) -> int {
    return (hash * 31 + value) % BUCKETS;
}

rite place_hash(rows: &Vec[int], row: int) -> int {
    return mix(mix(rows[row + arena::PLACE], rows[row + arena::START]), rows[row + arena::END]);
}

rite word_after(tokens: &Vec[int], word: int) -> int {
    if word < 0 || !project::is_kind(tokens, word + 1, kind::PATH_SEP) {
        return -1;
    }
    return word + 2;
}

// The name at a token, or a name that is not in the source.
rite word_name(tokens: &Vec[int], word: int) -> int {
    if word < 0 {
        return 0 - word;
    }
    return project::name_at(tokens, word);
}

rite path_hash(tokens: &Vec[int], rows: &Vec[int], row: int, words: int) -> int {
    vessel mut hash = mix(place_hash(rows, row), word_name(tokens, words));
    vessel mut word = word_after(tokens, words);
    while word != -1 {
        hash = mix(hash, project::name_at(tokens, word));
        word = word_after(tokens, word);
    }
    return hash;
}

expose rite same_words(tokens: &Vec[int], left: int, right: int) -> bool {
    vessel mut first = left;
    vessel mut second = right;
    while word_name(tokens, first) == word_name(tokens, second) {
        first = word_after(tokens, first);
        second = word_after(tokens, second);
        if first == -1 || second == -1 {
            return first == second;
        }
    }
    return false;
}

rite reference_at(tokens: &Vec[int], rows: &Vec[int], first: int, span: int, words: int) -> int {
    vessel mut row = first;
    while row != arena::NONE {
        if rows[row] == arena::REFERENCE && same_place(rows, row, span) && same_words(tokens, rows[row + arena::WORDS], words) {
            return row;
        }
        row = rows[row + arena::SAME_WORDS];
    }
    return arena::NONE;
}

/// What the path that starts at a token means in this place, or `NONE`.
expose rite target(tokens: &Vec[int], rows: &Vec[int], links: &Map[int, int], words: int, span: int) -> int {
    vessel first = arena::find(links, arena::PLACES, path_hash(tokens, rows, span, words));
    vessel row = reference_at(tokens, rows, first, span, words);
    if row == arena::NONE {
        return arena::NONE;
    }
    return rows[row + arena::TARGET];
}

// References and locals keep apart, because a local is found by its name too.
rite symbol_hash(rows: &Vec[int], span: int, name: int) -> int {
    return mix(place_hash(rows, span), name) + BUCKETS;
}

/// The symbol from here on that has this place and name.
expose rite same_symbol(rows: &Vec[int], first: int, span: int, name: int) -> int {
    vessel mut symbol = first;
    while symbol != arena::NONE {
        if rows[symbol + arena::NAME] == name && same_place(rows, symbol, span) {
            return symbol;
        }
        symbol = rows[symbol + arena::SAME_PLACE];
    }
    return arena::NONE;
}

/// The first local symbol that this place declares with this name.
expose rite local_symbol(rows: &Vec[int], links: &Map[int, int], span: int, name: int) -> int {
    return same_symbol(rows, arena::find(links, arena::PLACES, symbol_hash(rows, span, name)), span, name);
}

/// Make every reference and local symbol known by its place.
expose rite index(tokens: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) {
    vessel mut row = rows[arena::USES];
    while row != arena::NONE {
        vessel words = rows[row + arena::WORDS];
        vessel hash = path_hash(tokens, &*rows, row, words);
        vessel first = arena::find(&*links, arena::PLACES, hash);
        // The first use of a path in a place counts for all of them.
        if reference_at(tokens, &*rows, first, row, words) == arena::NONE {
            rows[row + arena::SAME_WORDS] = first;
            arena::link(&mut *links, arena::PLACES, hash, row);
        }
        row = rows[row + arena::NEXT];
    }
    row = rows[arena::SYMBOLS];
    while row != arena::NONE {
        if rows[row + arena::SORT] == arena::LOCAL {
            vessel hash = symbol_hash(&*rows, row, rows[row + arena::NAME]);
            vessel mut last = arena::find(&*links, arena::PLACES, hash);
            if last == arena::NONE {
                arena::link(&mut *links, arena::PLACES, hash, row);
            } else {
                while rows[last + arena::SAME_PLACE] != arena::NONE {
                    last = rows[last + arena::SAME_PLACE];
                }
                rows[last + arena::SAME_PLACE] = row;
            }
        }
        row = rows[row + arena::NEXT];
    }
}

/// Add a row to the list that an owner has for a name.
expose rite add_to(rows: &mut Vec[int], links: &mut Map[int, int], owner: int, name: int, row: int) {
    vessel mut list = arena::find(&*links, owner, name);
    if list == arena::NONE {
        list = arena::add(&mut *rows, arena::LIST);
        arena::push_list(&mut *rows);
        arena::link(&mut *links, owner, name, list);
    }
    arena::append(&mut *rows, list + 2, row);
}

/// The first row of the list that an owner has for a name.
expose rite first_of(rows: &Vec[int], links: &Map[int, int], owner: int, name: int) -> int {
    vessel list = arena::find(links, owner, name);
    if list == arena::NONE {
        return arena::NONE;
    }
    return rows[list + 2];
}

/// The rows of a list in the order of their names as text.
expose rite by_name(rows: &Vec[int], list: int) -> Vec[int] {
    vessel mut sorted = Vec::new();
    vessel mut row = rows[list];
    while row != arena::NONE {
        vessel rank = rows[rows[arena::RANKS] + rows[row + arena::NAME]];
        sorted.push(row);
        vessel mut at = sorted.len() - 1;
        while at > 0 && rows[rows[arena::RANKS] + rows[sorted[at - 1] + arena::NAME]] > rank {
            vessel moved = sorted[at - 1];
            sorted[at] = moved;
            at = at - 1;
        }
        sorted[at] = row;
        row = rows[row + arena::NEXT];
    }
    return sorted;
}

/* ------------------------------------------------------------------- reports */

/// Leave a place to a later version of the checker. The result is `NONE`.
expose rite defer(rows: &mut Vec[int], span: int) -> int {
    vessel tome = rows[span + arena::PLACE];
    vessel start = rows[span + arena::START];
    vessel end = rows[span + arena::END];
    vessel row = arena::add_placed(&mut *rows, arena::SPAN, tome, start, end);
    arena::append(&mut *rows, arena::DEFERRED, row);
    rows[arena::DEFERRED_COUNT] = rows[arena::DEFERRED_COUNT] + 1;
    return arena::NONE;
}

/// The part of a lesion that `arena::RECKONING` does not cover.
expose fossil THIRD: int = 10;

/// Report an error at a place. Its details are types, names or numbers.
expose rite report(rows: &mut Vec[int], span: int, fault: int, first: int, second: int, third: int) -> int {
    vessel tome = rows[span + arena::PLACE];
    vessel start = rows[span + arena::START];
    vessel end = rows[span + arena::END];
    vessel lesion = arena::add_placed(&mut *rows, arena::TYPING, tome, start, end);
    rows.push(fault);
    rows.push(first);
    rows.push(second);
    arena::push_list(&mut *rows);
    rows.push(third);
    arena::append(&mut *rows, arena::FAULTS, lesion);
    rows[arena::ERROR_COUNT] = rows[arena::ERROR_COUNT] + 1;
    return lesion;
}

/// Report something that is not an error.
expose rite warn(rows: &mut Vec[int], span: int, fault: int) {
    report(&mut *rows, span, fault, 0, 0, 0);
    rows[arena::ERROR_COUNT] = rows[arena::ERROR_COUNT] - 1;
}

/// Add the place of another row to the reckoning of a lesion.
expose rite blame(rows: &mut Vec[int], lesion: int, origin: int) {
    if origin != arena::NONE {
        vessel tome = rows[origin + arena::PLACE];
        vessel start = rows[origin + arena::START];
        vessel end = rows[origin + arena::END];
        arena::reckon(&mut *rows, lesion, tome, start, end);
    }
}

/// Report an error with two details, and where the other side of it is.
expose rite refuse(rows: &mut Vec[int], span: int, fault: int, first: int, second: int, origin: int) -> int {
    vessel lesion = report(&mut *rows, span, fault, first, second, 0);
    blame(&mut *rows, lesion, origin);
    return arena::NONE;
}

/* -------------------------------------------------------------------- locals */

// A local in scope: the local before it, its name, scheme, place, whether it can
// change, the local that it hides, its frame, and whether a later one replaced it.
fossil BEFORE: int = 1;
fossil NAME: int = 2;
expose fossil LOCAL_TYPE: int = 3;
expose fossil LOCAL_SPAN: int = 4;
expose fossil LOCAL_MUTABLE: int = 5;
fossil HIDES: int = 6;
fossil FRAME: int = 7;
fossil REPLACED: int = 8;

expose rite open_frame(rows: &mut Vec[int]) {
    rows[arena::FRAMES] = rows[arena::FRAMES] + 1;
}

expose rite close_frame(rows: &mut Vec[int], links: &mut Map[int, int]) {
    vessel frame = rows[arena::FRAMES];
    vessel mut local = rows[arena::LOCALS];
    while local != arena::NONE && rows[local + FRAME] == frame {
        arena::link(&mut *links, arena::VISIBLE, rows[local + NAME], rows[local + HIDES]);
        local = rows[local + BEFORE];
    }
    rows[arena::LOCALS] = local;
    rows[arena::FRAMES] = frame - 1;
}

expose rite find_local(links: &Map[int, int], name: int) -> int {
    return arena::find(links, arena::VISIBLE, name);
}

/// Whether the innermost frame has a local with this name.
expose rite is_bound(rows: &Vec[int], links: &Map[int, int], name: int) -> bool {
    vessel local = find_local(links, name);
    return local != arena::NONE && rows[local + FRAME] == rows[arena::FRAMES];
}

// The variables of a type that nothing outside of a binding mentions.
rite free_variables(rows: &Vec[int], ty: int) -> Vec[int] {
    vessel mut variables = Vec::new();
    solver::add_free(rows, ty, &mut variables);
    if variables.len() == 0 {
        return variables;
    }
    vessel mut row = rows[arena::LOCALS];
    while row != arena::NONE {
        if rows[row + REPLACED] == 0 && rows[row + LOCAL_TYPE] != types::NONE {
            solver::capture(rows, solver::body(rows, rows[row + LOCAL_TYPE]), &mut variables);
        }
        row = rows[row + BEFORE];
    }
    row = rows[arena::SYMBOLS];
    while row != arena::NONE {
        if rows[row + arena::SORT] != arena::LOCAL && rows[row + arena::TYPE] != types::NONE {
            solver::capture(rows, rows[row + arena::TYPE], &mut variables);
        }
        row = rows[row + arena::NEXT];
    }
    row = rows[arena::OBLIGATIONS];
    while row != arena::NONE {
        solver::capture(rows, rows[row + OWED_TYPE], &mut variables);
        row = rows[row + arena::NEXT];
    }
    row = rows[arena::PROJECTIONS];
    while row != arena::NONE {
        solver::capture(rows, rows[row + OWED_TYPE], &mut variables);
        row = rows[row + arena::NEXT];
    }
    return variables;
}

/// Bring a name into scope. A general binding gives each use its own variables. The
/// type can be `NONE`.
expose rite bind(rows: &mut Vec[int], links: &mut Map[int, int], name: int, ty: int, span: int, general: bool, mutable: int) {
    vessel mut scheme = types::NONE;
    if ty != types::NONE {
        vessel symbol = local_symbol(&*rows, &*links, span, name);
        if symbol != arena::NONE {
            rows[symbol + arena::TYPE] = ty;
        }
        scheme = solver::normalize(&mut *rows, &mut *links, ty);
        if general {
            vessel variables = free_variables(&*rows, scheme);
            scheme = solver::scheme(&mut *rows, scheme, &variables);
        }
    }
    vessel hidden = find_local(&*links, name);
    if is_bound(&*rows, &*links, name) {
        rows[hidden + REPLACED] = 1;
    }
    vessel before = rows[arena::LOCALS];
    vessel local = arena::add(&mut *rows, arena::LOCAL_NAME);
    rows[local + BEFORE] = before;
    rows.push(name);
    rows.push(scheme);
    rows.push(span);
    rows.push(mutable);
    rows.push(hidden);
    rows.push(rows[arena::FRAMES]);
    rows.push(0);
    rows[arena::LOCALS] = local;
    arena::link(&mut *links, arena::VISIBLE, name, local);
}

/* --------------------------------------------------------------- open duties */

/// A type that must satisfy a bound, or the variable that stands for a projection.
/// Both have a place, then the type, then the bound or the projection.
expose fossil OWED_TYPE: int = 5;
expose fossil OWED: int = 6;

expose rite owe(rows: &mut Vec[int], list: int, kind: int, span: int, ty: int, owed: int) {
    vessel tome = rows[span + arena::PLACE];
    vessel start = rows[span + arena::START];
    vessel end = rows[span + arena::END];
    vessel row = arena::add_placed(&mut *rows, kind, tome, start, end);
    rows.push(ty);
    rows.push(owed);
    arena::append(&mut *rows, list, row);
}

/* ------------------------------------------------------------------ generics */

/// Remember the names of the generics of a symbol.
expose rite set_generics(rows: &mut Vec[int], symbol: int, names: &Vec[int]) {
    vessel row = rows.len();
    rows.push(names.len());
    for i in 0..names.len() {
        rows.push(names[i]);
    }
    rows[symbol + arena::GENERICS] = row;
}

expose rite generic_count(rows: &Vec[int], symbol: int) -> int {
    vessel row = rows[symbol + arena::GENERICS];
    if row == arena::NONE {
        return 0;
    }
    return rows[row];
}

expose rite generic_name(rows: &Vec[int], symbol: int, index: int) -> int {
    return rows[rows[symbol + arena::GENERICS] + 1 + index];
}

/// The place of a name among the generics of a symbol, or -1.
expose rite generic_index(rows: &Vec[int], symbol: int, name: int) -> int {
    for i in 0..generic_count(rows, symbol) {
        if generic_name(rows, symbol, i) == name {
            return i;
        }
    }
    return -1;
}

/// The swaps that put these types in place of the generics of a symbol.
expose rite generic_swaps(rows: &mut Vec[int], links: &mut Map[int, int], symbol: int, arguments: &Vec[int]) -> Vec[int] {
    vessel mut swaps = Vec::new();
    for i in 0..arguments.len() {
        if i < generic_count(&*rows, symbol) {
            vessel name = generic_name(&*rows, symbol, i);
            swaps.push(types::parameter(&mut *rows, &mut *links, symbol, name));
            swaps.push(arguments[i]);
        }
    }
    return swaps;
}

/// A new variable for each generic of a symbol.
expose rite fresh_arguments(rows: &mut Vec[int], symbol: int) -> Vec[int] {
    vessel mut arguments = Vec::new();
    for _ in 0..generic_count(&*rows, symbol) {
        arguments.push(solver::fresh(&mut *rows));
    }
    return arguments;
}

/// The parts of a type.
expose rite parts_of(rows: &Vec[int], ty: int) -> Vec[int] {
    vessel mut parts = Vec::new();
    for i in 0..rows[ty + types::COUNT] {
        parts.push(rows[ty + types::PARTS + i]);
    }
    return parts;
}

/// The type below every reference and owner.
expose rite beneath(rows: &Vec[int], ty: int) -> int {
    vessel mut inner = ty;
    while rows[inner] == types::REF || rows[inner] == types::OWNED {
        inner = rows[inner + types::PARTS];
    }
    return inner;
}
