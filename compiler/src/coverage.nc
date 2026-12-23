// Decides whether the arms of a match cover its type. Follows crates/necrosis_match,
// whose limits decide which matches are deferred.
//
// A matrix is the arms that count so far, with the same number of patterns in each.
// A search either finds values that no row covers, or finds that there are none, or
// gives up.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft facts;
graft names;
graft solver;
graft tree;
graft types;
graft values;
graft witness;

expose fossil COVERED: int = 0;
expose fossil UNCOVERED: int = 1;
expose fossil GAVE_UP: int = -1;

/// The steps that the searches of one match can take together.
expose fossil FUEL: int = 100000;
fossil MAX_DEPTH: int = 192;
fossil MAX_PATH: int = 48;

// A type that has no complete list of constructors.
fossil OPEN: int = -1;

/* --------------------------------------------------------------- constructors */

rite add_constructor(rows: &mut Vec[int], found: &mut Vec[int], sort: int, tag: int, parts: &Vec[int]) {
    found.push(witness::constructor(&mut *rows, sort, tag, 0, parts));
}

// Add the constructors of a type without solved variables. The result is false for
// an open type.
rite list_constructors(rows: &mut Vec[int], links: &mut Map[int, int], ty: int, found: &mut Vec[int]) -> bool {
    vessel kind = rows[ty];
    vessel parts = facts::parts_of(&*rows, ty);
    vessel empty = Vec::new();
    if kind == types::BOOL {
        add_constructor(&mut *rows, &mut *found, witness::LITERAL, names::FALSE, &empty);
        add_constructor(&mut *rows, &mut *found, witness::LITERAL, names::TRUE, &empty);
    } else if kind == types::VOID || kind == types::TUPLE {
        add_constructor(&mut *rows, &mut *found, witness::TUPLE, 0, &parts);
    } else if kind == types::OPTION {
        add_constructor(&mut *rows, &mut *found, witness::BUILTIN, names::SOME, &parts);
        add_constructor(&mut *rows, &mut *found, witness::BUILTIN, names::NOTHING, &empty);
    } else if kind == types::RESULT {
        vessel mut value = Vec::new();
        value.push(parts[0]);
        add_constructor(&mut *rows, &mut *found, witness::BUILTIN, names::OK, &value);
        vessel mut error = Vec::new();
        error.push(parts[1]);
        add_constructor(&mut *rows, &mut *found, witness::BUILTIN, names::ERR, &error);
    } else if kind == types::NAMED {
        vessel symbol = rows[ty + types::DETAIL];
        if rows[symbol + arena::KNOWN] == 0 {
            return false;
        }
        vessel swaps = facts::generic_swaps(&mut *rows, &mut *links, symbol, &parts);
        if rows[symbol + arena::SORT] == tree::ENUM {
            vessel mut variant = rows[symbol + arena::MEMBERS];
            while variant != arena::NONE {
                vessel payload = rows[variant + arena::PAYLOAD];
                vessel filled = types::substitute(&mut *rows, &mut *links, payload, &swaps);
                vessel fields = facts::parts_of(&*rows, filled);
                add_constructor(&mut *rows, &mut *found, witness::VARIANT, variant, &fields);
                variant = rows[variant + arena::NEXT];
            }
        } else {
            vessel mut fields = Vec::new();
            vessel mut field = rows[symbol + arena::FIELDS];
            while field != arena::NONE {
                vessel written = rows[field + values::FIELD_TYPE];
                fields.push(types::substitute(&mut *rows, &mut *links, written, &swaps));
                field = rows[field + arena::NEXT];
            }
            add_constructor(&mut *rows, &mut *found, witness::RECORD, symbol, &fields);
        }
    } else if kind != types::NEVER {
        return false;
    }
    return true;
}

// The constructors of a type, as their number and their rows, or `OPEN`. The first
// integer inside of a type owns the link to them.
rite domain(rows: &mut Vec[int], links: &mut Map[int, int], ty: int) -> int {
    vessel plain = solver::normalize(&mut *rows, &mut *links, ty);
    vessel known = arena::find(&*links, plain + 1, 0);
    if known != arena::NONE {
        return known;
    }
    vessel mut found = Vec::new();
    vessel mut row = OPEN;
    if list_constructors(&mut *rows, &mut *links, plain, &mut found) {
        row = rows.len();
        rows.push(found.len());
        for i in 0..found.len() {
            rows.push(found[i]);
        }
    }
    arena::link(&mut *links, plain + 1, 0, row);
    return row;
}

/// The constructor of a type at this place, or `NONE`.
expose rite constructor_at(rows: &mut Vec[int], links: &mut Map[int, int], ty: int, index: int) -> int {
    vessel all = domain(&mut *rows, &mut *links, ty);
    if all == OPEN || index >= rows[all] {
        return arena::NONE;
    }
    return rows[all + 1 + index];
}

rite constructor_parts(rows: &Vec[int], constructor: int) -> Vec[int] {
    vessel mut parts = Vec::new();
    for i in 0..rows[constructor + witness::COUNT] {
        parts.push(rows[constructor + witness::PARTS + i]);
    }
    return parts;
}

rite wilds(rows: &mut Vec[int], tissues: &Vec[int]) -> Vec[int] {
    vessel mut found = Vec::new();
    for i in 0..tissues.len() {
        found.push(witness::wild(&mut *rows, tissues[i]));
    }
    return found;
}

/* ----------------------------------------------------------- inhabited types */

rite spend(fuel: &mut Vec[int], cost: int) -> bool {
    if fuel[0] < cost {
        return false;
    }
    fuel[0] = fuel[0] - cost;
    return true;
}

// Whether a type has a value. A type inside of itself would need an endless one.
rite inhabited(rows: &mut Vec[int], links: &mut Map[int, int], fuel: &mut Vec[int], ty: int, path: &mut Vec[int]) -> int {
    if !spend(&mut *fuel, 1) {
        return GAVE_UP;
    }
    for i in 0..path.len() {
        if path[i] == ty {
            return 0;
        }
    }
    if path.len() >= MAX_PATH {
        return GAVE_UP;
    }
    vessel all = domain(&mut *rows, &mut *links, ty);
    if all == OPEN {
        return 1;
    }
    for i in 0..rows[all] {
        if rows[rows[all + 1 + i] + witness::COUNT] == 0 {
            return 1;
        }
    }
    path.push(ty);
    vessel mut found = 0;
    vessel mut i = 0;
    while found == 0 && i < rows[all] {
        vessel fields = constructor_parts(&*rows, rows[all + 1 + i]);
        found = all_inhabited(&mut *rows, &mut *links, &mut *fuel, &fields, &mut *path);
        i = i + 1;
    }
    path.pop();
    return found;
}

rite all_inhabited(rows: &mut Vec[int], links: &mut Map[int, int], fuel: &mut Vec[int], fields: &Vec[int], path: &mut Vec[int]) -> int {
    for i in 0..fields.len() {
        vessel found = inhabited(&mut *rows, &mut *links, &mut *fuel, fields[i], &mut *path);
        if found != 1 {
            return found;
        }
    }
    return 1;
}

/* --------------------------------------------------------------------- search */

// Whether the first column of a matrix has this constructor.
rite has_tag(rows: &Vec[int], matrix: &Vec[int], height: int, width: int, constructor: int) -> bool {
    for i in 0..height {
        if witness::same_tag(rows, matrix[i * width], constructor) {
            return true;
        }
    }
    return false;
}

rite has_wild_row(rows: &Vec[int], matrix: &Vec[int], height: int, width: int) -> bool {
    for i in 0..height {
        vessel mut is_wild = true;
        for column in 0..width {
            if rows[matrix[i * width + column]] != witness::WILD {
                is_wild = false;
            }
        }
        if is_wild {
            return true;
        }
    }
    return false;
}

// Search the values that start with one constructor. The first pattern is replaced
// by those of its parts.
rite search_constructor(rows: &mut Vec[int], links: &mut Map[int, int], fuel: &mut Vec[int], matrix: &Vec[int], height: int, query: &Vec[int], column_types: &Vec[int], depth: int, constructor: int, fields: &Vec[int], children: &Vec[int], found: &mut Vec[int]) -> int {
    vessel width = query.len();
    vessel mut specialized = Vec::new();
    vessel mut kept = 0;
    for i in 0..height {
        vessel first = matrix[i * width];
        if rows[first] == witness::WILD {
            for field in 0..fields.len() {
                specialized.push(witness::wild(&mut *rows, fields[field]));
            }
        } else if witness::same_tag(&*rows, first, constructor) {
            for part in 0..rows[first + witness::COUNT] {
                specialized.push(rows[first + witness::PARTS + part]);
            }
        } else {
            continue;
        }
        for column in 1..width {
            specialized.push(matrix[i * width + column]);
        }
        kept = kept + 1;
    }
    vessel mut columns = Vec::new();
    vessel mut tissues = Vec::new();
    for i in 0..children.len() {
        columns.push(children[i]);
        tissues.push(fields[i]);
    }
    for i in 1..width {
        columns.push(query[i]);
        tissues.push(column_types[i]);
    }
    vessel mut inner = Vec::new();
    vessel result = search(&mut *rows, &mut *links, &mut *fuel, &specialized, kept, &columns, &tissues, depth + 1, &mut inner);
    if result != UNCOVERED {
        return result;
    }
    vessel mut parts = Vec::new();
    for i in 0..fields.len() {
        parts.push(inner[i]);
    }
    vessel sort = rows[constructor];
    vessel tag = rows[constructor + witness::TAG];
    vessel ordinal = rows[constructor + witness::ORDINAL];
    found.push(witness::constructor(&mut *rows, sort, tag, ordinal, &parts));
    for i in fields.len()..inner.len() {
        found.push(inner[i]);
    }
    return UNCOVERED;
}

// A literal that is not in the first column of a matrix, or `NONE`.
rite fresh_literal(rows: &mut Vec[int], matrix: &Vec[int], height: int, width: int, ty: int) -> int {
    vessel kind = rows[ty];
    if kind != types::INT && kind != types::FLOAT && kind != types::STR && kind != types::CHAR && kind != types::COLOR {
        return arena::NONE;
    }
    vessel mut ordinal = 0;
    vessel mut row = 0;
    while row < height {
        vessel first = matrix[row * width];
        if rows[first] == witness::LITERAL && rows[first + witness::ORDINAL] == ordinal {
            ordinal = ordinal + 1;
            row = 0;
        } else {
            row = row + 1;
        }
    }
    vessel empty = Vec::new();
    return witness::constructor(&mut *rows, witness::FRESH, kind, ordinal, &empty);
}

// Search the values of a column that has no constructor to try. The first pattern of
// the result stands for any constructor that the column does not have.
rite search_rest(rows: &mut Vec[int], links: &mut Map[int, int], fuel: &mut Vec[int], matrix: &Vec[int], height: int, query: &Vec[int], column_types: &Vec[int], depth: int, viable: &Vec[int], is_open: bool, found: &mut Vec[int]) -> int {
    vessel width = query.len();
    vessel mut rest = Vec::new();
    vessel mut kept = 0;
    for i in 0..height {
        if rows[matrix[i * width]] == witness::WILD {
            for column in 1..width {
                rest.push(matrix[i * width + column]);
            }
            kept = kept + 1;
        }
    }
    vessel mut columns = Vec::new();
    vessel mut tissues = Vec::new();
    for i in 1..width {
        columns.push(query[i]);
        tissues.push(column_types[i]);
    }
    vessel mut inner = Vec::new();
    vessel result = search(&mut *rows, &mut *links, &mut *fuel, &rest, kept, &columns, &tissues, depth + 1, &mut inner);
    if result != UNCOVERED {
        return result;
    }
    vessel mut first = query[0];
    if !is_open {
        vessel mut at = 0;
        while has_tag(&*rows, matrix, height, width, viable[at]) {
            at = at + 1;
        }
        vessel missing = viable[at];
        vessel fields = constructor_parts(&*rows, missing);
        vessel parts = wilds(&mut *rows, &fields);
        vessel sort = rows[missing];
        vessel tag = rows[missing + witness::TAG];
        first = witness::constructor(&mut *rows, sort, tag, 0, &parts);
    } else if kept < height {
        first = fresh_literal(&mut *rows, matrix, height, width, column_types[0]);
        if first == arena::NONE {
            return GAVE_UP;
        }
    }
    found.push(first);
    for i in 0..inner.len() {
        found.push(inner[i]);
    }
    return UNCOVERED;
}

rite search(rows: &mut Vec[int], links: &mut Map[int, int], fuel: &mut Vec[int], matrix: &Vec[int], height: int, query: &Vec[int], column_types: &Vec[int], depth: int, found: &mut Vec[int]) -> int {
    vessel width = query.len();
    if !spend(&mut *fuel, height * width + 1) || depth >= MAX_DEPTH {
        return GAVE_UP;
    }
    if has_wild_row(&*rows, matrix, height, width) {
        return COVERED;
    }
    if width == 0 {
        return UNCOVERED;
    }
    vessel all = domain(&mut *rows, &mut *links, column_types[0]);
    vessel first = query[0];
    if rows[first] != witness::WILD {
        vessel mut fields = Vec::new();
        if all != OPEN {
            for i in 0..rows[all] {
                if witness::same_tag(&*rows, rows[all + 1 + i], first) {
                    fields = constructor_parts(&*rows, rows[all + 1 + i]);
                }
            }
        }
        vessel children = constructor_parts(&*rows, first);
        if fields.len() != children.len() {
            return GAVE_UP;
        }
        return search_constructor(&mut *rows, &mut *links, &mut *fuel, matrix, height, query, column_types, depth, first, &fields, &children, &mut *found);
    }

    vessel mut viable = Vec::new();
    vessel mut is_complete = all != OPEN;
    if all != OPEN {
        for i in 0..rows[all] {
            vessel constructor = rows[all + 1 + i];
            if has_tag(&*rows, matrix, height, width, constructor) {
                viable.push(constructor);
                continue;
            }
            // An absent constructor only counts when its parts have values.
            vessel mut path = Vec::new();
            vessel fields = constructor_parts(&*rows, constructor);
            vessel possible = all_inhabited(&mut *rows, &mut *links, &mut *fuel, &fields, &mut path);
            if possible == GAVE_UP {
                return GAVE_UP;
            }
            if possible == 1 {
                viable.push(constructor);
                is_complete = false;
            }
        }
    }
    if !is_complete {
        return search_rest(&mut *rows, &mut *links, &mut *fuel, matrix, height, query, column_types, depth, &viable, all == OPEN, &mut *found);
    }
    for i in 0..viable.len() {
        vessel fields = constructor_parts(&*rows, viable[i]);
        vessel children = wilds(&mut *rows, &fields);
        vessel result = search_constructor(&mut *rows, &mut *links, &mut *fuel, matrix, height, query, column_types, depth, viable[i], &fields, &children, &mut *found);
        if result != COVERED {
            return result;
        }
    }
    return COVERED;
}

/// Search for a value of a type that a pattern covers and these arms do not. The
/// value is added to `found`.
expose rite test(rows: &mut Vec[int], links: &mut Map[int, int], fuel: &mut Vec[int], arms: &Vec[int], pattern: int, ty: int, found: &mut Vec[int]) -> int {
    vessel mut query = Vec::new();
    query.push(pattern);
    vessel mut tissues = Vec::new();
    tissues.push(ty);
    return search(&mut *rows, &mut *links, &mut *fuel, arms, arms.len(), &query, &tissues, 0, &mut *found);
}

/// A pattern whose types do not change with what the checker learns later.
expose rite settled(rows: &mut Vec[int], links: &mut Map[int, int], pattern: int) -> int {
    if rows[pattern] == witness::WILD {
        vessel held = rows[pattern + witness::TAG];
        vessel ty = solver::normalize(&mut *rows, &mut *links, held);
        return witness::wild(&mut *rows, ty);
    }
    vessel mut parts = Vec::new();
    for i in 0..rows[pattern + witness::COUNT] {
        vessel part = rows[pattern + witness::PARTS + i];
        parts.push(settled(&mut *rows, &mut *links, part));
    }
    vessel sort = rows[pattern];
    vessel tag = rows[pattern + witness::TAG];
    vessel ordinal = rows[pattern + witness::ORDINAL];
    return witness::constructor(&mut *rows, sort, tag, ordinal, &parts);
}
