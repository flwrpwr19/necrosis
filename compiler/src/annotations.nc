// Reads the types that the source writes.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft bounds;
graft facts;
graft faults;
graft kind;
graft names;
graft project;
graft solver;
graft tree;
graft types;

/// The type that a node writes in this place, or `NONE`.
expose rite read(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int) -> int {
    vessel sort = nodes[node];
    if sort == tree::NAMED {
        return read_named(tokens, nodes, &mut *rows, &mut *links, node, nodes[node + tree::DETAIL], span);
    } else if sort == tree::SELF_TYPE {
        return read_named(tokens, nodes, &mut *rows, &mut *links, node, 0 - names::SELF_TYPE, span);
    } else if sort == tree::UNIT {
        return types::leaf(&*rows, types::VOID);
    } else if sort == tree::FN {
        vessel mut parts = Vec::new();
        if !read_all(tokens, nodes, &mut *rows, &mut *links, node, 1, span, &mut parts) {
            return types::NONE;
        }
        vessel mut result = types::leaf(&*rows, types::VOID);
        if nodes[node + tree::CHILDREN] != tree::NONE {
            result = read(tokens, nodes, &mut *rows, &mut *links, nodes[node + tree::CHILDREN], span);
        }
        if result == types::NONE {
            return types::NONE;
        }
        parts.push(result);
        return types::make(&mut *rows, &mut *links, types::FUNCTION, 0, 0, &parts);
    } else if sort == tree::TUPLE_TYPE {
        vessel mut parts = Vec::new();
        if !read_all(tokens, nodes, &mut *rows, &mut *links, node, 0, span, &mut parts) {
            return types::NONE;
        }
        return types::tuple(&mut *rows, &mut *links, &parts);
    }

    vessel mut length = 0;
    if sort == tree::ARRAY_TYPE {
        vessel size = nodes[node + tree::CHILDREN + 1];
        if nodes[size] != tree::INT || facts::note(&*rows, size, facts::MARK) < 0 {
            return facts::defer(&mut *rows, span);
        }
        length = facts::note(&*rows, size, facts::MARK);
    }
    vessel inner = read(tokens, nodes, &mut *rows, &mut *links, nodes[node + tree::CHILDREN], span);
    if inner == types::NONE {
        return types::NONE;
    }
    if sort == tree::OWNED {
        return types::one(&mut *rows, &mut *links, types::OWNED, inner);
    } else if sort == tree::SLICE {
        return types::one(&mut *rows, &mut *links, types::SLICE, inner);
    } else if sort == tree::ARRAY_TYPE {
        return types::array(&mut *rows, &mut *links, inner, length);
    } else if sort == tree::MUT_REF || sort == tree::MUT_REGION_REF {
        return types::reference(&mut *rows, &mut *links, inner, 1);
    }
    return types::reference(&mut *rows, &mut *links, inner, 0);
}

// Read the children of a node from `first` on, up to one that has no type.
rite read_all(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, first: int, span: int, parts: &mut Vec[int]) -> bool {
    for i in first..nodes[node + tree::COUNT] {
        vessel part = read(tokens, nodes, &mut *rows, &mut *links, nodes[node + tree::CHILDREN + i], span);
        if part == types::NONE {
            return false;
        }
        parts.push(part);
    }
    return true;
}

// The second name of a path of two names, or `NO_NAME`.
rite member_name(tokens: &Vec[int], words: int) -> int {
    if words < 0 || !project::is_kind(tokens, words + 1, kind::PATH_SEP) || project::is_kind(tokens, words + 3, kind::PATH_SEP) {
        return names::NO_NAME;
    }
    return project::name_at(tokens, words + 2);
}

// A type that takes no arguments.
rite plain(nodes: &Vec[int], rows: &mut Vec[int], node: int, ty: int, span: int) -> int {
    if nodes[node + tree::COUNT] == 0 && ty != types::NONE {
        return ty;
    }
    return facts::defer(&mut *rows, span);
}

rite read_named(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, words: int, span: int) -> int {
    vessel target = facts::target(tokens, &*rows, &*links, words, span);
    vessel is_symbol = target > 0 && rows[target] == arena::SYMBOL;
    vessel is_local = is_symbol && rows[target + arena::SORT] == arena::LOCAL;
    vessel member = member_name(tokens, words);
    if is_local && member != names::NO_NAME {
        return read_projection(tokens, nodes, &mut *rows, &mut *links, node, words, target, span);
    }
    if is_local && rows[target + arena::VALUE] != types::NONE {
        vessel value = rows[target + arena::VALUE];
        return plain(nodes, &mut *rows, node, value, span);
    }
    vessel owner = rows[arena::GENERIC_OWNER];
    if owner != arena::NONE && words >= 0 && !project::is_kind(tokens, words + 1, kind::PATH_SEP) {
        vessel name = project::name_at(tokens, words);
        if facts::generic_index(&*rows, owner, name) != -1 {
            vessel parameter = types::parameter(&mut *rows, &mut *links, owner, name);
            return plain(nodes, &mut *rows, node, parameter, span);
        }
    }
    if target < 0 {
        return read_builtin(tokens, nodes, &mut *rows, &mut *links, node, 0 - target, span);
    }
    if !is_symbol {
        return facts::defer(&mut *rows, span);
    }
    vessel sort = rows[target + arena::SORT];
    if is_local && rows[target + arena::KNOWN] == 1 {
        vessel name = rows[target + arena::NAME];
        vessel parameter = types::parameter(&mut *rows, &mut *links, target, name);
        return plain(nodes, &mut *rows, node, parameter, span);
    } else if sort == tree::TYPE_ALIAS {
        return expand(tokens, nodes, &mut *rows, &mut *links, node, target, span);
    } else if sort == tree::TISSUE || sort == tree::ENUM {
        if !has_arity(nodes, &mut *rows, node, target, span) {
            return types::NONE;
        }
        vessel mut parts = Vec::new();
        if !read_all(tokens, nodes, &mut *rows, &mut *links, node, 0, span, &mut parts) {
            return types::NONE;
        }
        return types::make(&mut *rows, &mut *links, types::NAMED, target, 0, &parts);
    }
    return facts::defer(&mut *rows, span);
}

rite read_builtin(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, name: int, span: int) -> int {
    vessel count = nodes[node + tree::COUNT];
    if name == names::SELF_TYPE && count == 0 {
        vessel active = rows[arena::ACTIVE_SELF];
        return plain(nodes, &mut *rows, node, active, span);
    }
    vessel mut sort = 0;
    vessel mut arity = 1;
    if name == names::OPTION {
        sort = types::OPTION;
    } else if name == names::RESULT {
        sort = types::RESULT;
        arity = 2;
    } else if name == names::PULSE {
        sort = types::PULSE;
    } else if name == names::VEC {
        sort = types::VEC;
    } else if name == names::MAP {
        sort = types::MAP;
        arity = 2;
    } else if name == names::SET {
        sort = types::SET;
    } else if name == names::QUEUE {
        sort = types::QUEUE;
    }
    if sort != 0 && count == arity {
        vessel mut parts = Vec::new();
        if !read_all(tokens, nodes, &mut *rows, &mut *links, node, 0, span, &mut parts) {
            return types::NONE;
        }
        return types::make(&mut *rows, &mut *links, sort, 0, 0, &parts);
    }
    if count == 0 && sort == types::OPTION {
        vessel inner = solver::fresh(&mut *rows);
        return types::one(&mut *rows, &mut *links, types::OPTION, inner);
    } else if count == 0 && sort == types::RESULT {
        vessel value = solver::fresh(&mut *rows);
        vessel error = solver::fresh(&mut *rows);
        return types::two(&mut *rows, &mut *links, types::RESULT, value, error);
    }
    if count == 0 && name >= names::INT && name <= names::TEXT_STYLE {
        return types::leaf(&*rows, name - names::INT + types::INT);
    }
    return facts::defer(&mut *rows, span);
}

rite has_arity(nodes: &Vec[int], rows: &mut Vec[int], node: int, symbol: int, span: int) -> bool {
    vessel arity = facts::generic_count(&*rows, symbol);
    vessel found = nodes[node + tree::COUNT];
    if found == arity {
        return true;
    }
    vessel name = rows[symbol + arena::NAME];
    vessel lesion = facts::report(&mut *rows, span, faults::ARITY, name, arity, found);
    facts::blame(&mut *rows, lesion, symbol);
    return false;
}

/// Whether a graft declares an associated tissue with this name.
expose rite has_associated(tokens: &Vec[int], nodes: &Vec[int], graft_node: int, name: int) -> bool {
    vessel list = nodes[graft_node + tree::CHILDREN + 1];
    for i in 0..nodes[list + tree::COUNT] {
        if project::name(tokens, nodes, nodes[list + tree::CHILDREN + i]) == name {
            return true;
        }
    }
    return false;
}

// An associated tissue of a generic, which its bound has to provide.
rite read_projection(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, words: int, symbol: int, span: int) -> int {
    vessel generic = project::name_at(tokens, words);
    vessel member = member_name(tokens, words);
    vessel mut owner = rows[arena::GENERIC_OWNER];
    if owner == arena::NONE || facts::generic_index(&*rows, owner, generic) == -1 {
        owner = symbol;
    }
    vessel bound = bounds::bound_of(&*links, owner, generic);
    if nodes[node + tree::COUNT] == 0 && bound != arena::NONE && rows[bound] == types::GRAFT_BOUND && has_associated(tokens, nodes, rows[rows[bound + types::DETAIL] + arena::NODE], member) {
        vessel receiver = types::parameter(&mut *rows, &mut *links, owner, generic);
        return bounds::projection(&mut *rows, &mut *links, bound, receiver, member);
    }
    return facts::refuse(&mut *rows, span, faults::NO_PROJECTION, words, 0, arena::NONE);
}

/* --------------------------------------------------------------------- aliases */

fossil MAX_ALIASES: int = 64;
fossil MAX_SIZE: int = 4096;
fossil MAX_DEPTH: int = 96;

fossil ALIAS_READ: int = 1;
fossil ALIAS_ACTIVE: int = 2;

// Count the types inside of a type, with these swaps for the generics of an alias.
// The result is -1 for one that is too large.
rite count_types(rows: &Vec[int], owner: int, ty: int, swaps: &Vec[int], depth: int, counted: int, swapped: bool) -> int {
    vessel mut at = ty;
    vessel mut is_swapped = swapped;
    if rows[ty] == types::PARAMETER && rows[ty + types::DETAIL] == owner && !swapped {
        for i in 0..swaps.len() / 2 {
            if swaps[i * 2] == ty {
                at = swaps[i * 2 + 1];
                is_swapped = true;
            }
        }
    }
    vessel mut count = counted + 1;
    if count > MAX_SIZE || depth > MAX_DEPTH {
        return -1;
    }
    for i in 0..rows[at + types::COUNT] {
        count = count_types(rows, owner, rows[at + types::PARTS + i], swaps, depth + 1, count, is_swapped);
        if count == -1 {
            return -1;
        }
    }
    return count;
}

rite fits(rows: &Vec[int], owner: int, ty: int, swaps: &Vec[int]) -> bool {
    return count_types(rows, owner, ty, swaps, 0, 0, false) != -1;
}

/// Whether any generic in a list has a bound.
expose rite has_bounds(nodes: &Vec[int], generics: int) -> bool {
    if generics != tree::NONE {
        for i in 0..nodes[generics + tree::COUNT] {
            if nodes[nodes[generics + tree::CHILDREN + i] + tree::CHILDREN] != tree::NONE {
                return true;
            }
        }
    }
    return false;
}

/// What an alias stands for, as a scheme, or `NONE`.
expose rite meaning(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], symbol: int, span: int) -> int {
    if rows[symbol + arena::KNOWN] == ALIAS_READ {
        return rows[symbol + arena::MEANING];
    }
    vessel own = rows[symbol + arena::INNER];
    vessel name = rows[symbol + arena::NAME];
    if rows[arena::OPEN_ALIASES] >= MAX_ALIASES {
        return facts::refuse(&mut *rows, span, faults::ALIAS_DEPTH, name, 0, own);
    }
    if rows[symbol + arena::KNOWN] == ALIAS_ACTIVE {
        return facts::refuse(&mut *rows, span, faults::RECURSIVE_ALIAS, name, 0, own);
    }
    rows[symbol + arena::KNOWN] = ALIAS_ACTIVE;
    rows[arena::OPEN_ALIASES] = rows[arena::OPEN_ALIASES] + 1;
    vessel outer = rows[arena::GENERIC_OWNER];
    rows[arena::GENERIC_OWNER] = symbol;
    vessel node = rows[symbol + arena::NODE];
    vessel mut ty = types::NONE;
    if has_bounds(nodes, nodes[node + tree::CHILDREN]) {
        facts::defer(&mut *rows, own);
    } else {
        ty = read(tokens, nodes, &mut *rows, &mut *links, nodes[node + tree::CHILDREN + 1], own);
    }
    rows[arena::GENERIC_OWNER] = outer;
    rows[arena::OPEN_ALIASES] = rows[arena::OPEN_ALIASES] - 1;
    rows[symbol + arena::KNOWN] = ALIAS_READ;
    if ty == types::NONE {
        return types::NONE;
    }
    vessel swaps = Vec::new();
    if !fits(&*rows, symbol, ty, &swaps) {
        return facts::refuse(&mut *rows, own, faults::OVERSIZED_ALIAS, name, 0, symbol);
    }
    vessel body = solver::normalize(&mut *rows, &mut *links, ty);
    vessel mut variables = Vec::new();
    solver::add_free(&*rows, body, &mut variables);
    vessel scheme = solver::scheme(&mut *rows, body, &variables);
    rows[symbol + arena::MEANING] = scheme;
    return scheme;
}

rite expand(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, symbol: int, span: int) -> int {
    if !has_arity(nodes, &mut *rows, node, symbol, span) {
        return types::NONE;
    }
    vessel scheme = meaning(tokens, nodes, &mut *rows, &mut *links, symbol, span);
    if scheme == types::NONE {
        return types::NONE;
    }
    vessel mut arguments = Vec::new();
    if !read_all(tokens, nodes, &mut *rows, &mut *links, node, 0, span, &mut arguments) {
        return types::NONE;
    }
    vessel swaps = facts::generic_swaps(&mut *rows, &mut *links, symbol, &arguments);
    if !fits(&*rows, symbol, solver::body(&*rows, scheme), &swaps) {
        vessel name = rows[symbol + arena::NAME];
        return facts::refuse(&mut *rows, span, faults::OVERSIZED_ALIAS, name, 0, symbol);
    }
    vessel body = solver::instantiate(&mut *rows, &mut *links, scheme);
    return types::substitute(&mut *rows, &mut *links, body, &swaps);
}

/* ------------------------------------------------------------------ signatures */

// The bound that a generic writes, or `NONE`.
rite read_bound(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int) -> int {
    if nodes[node] == tree::NAMED {
        vessel target = facts::target(tokens, &*rows, &*links, nodes[node + tree::DETAIL], span);
        vessel count = nodes[node + tree::COUNT];
        if count == 0 && (target == 0 - names::ORD || target == 0 - names::EQ || target == 0 - names::COPY) {
            return bounds::builtin(&mut *rows, &mut *links, 0 - target);
        }
        if target > 0 && rows[target] == arena::SYMBOL && rows[target + arena::SORT] == tree::GRAFT {
            vessel generics = nodes[rows[target + arena::NODE] + tree::CHILDREN];
            if count == generic_nodes(nodes, generics) {
                vessel mut arguments = Vec::new();
                if !read_all(tokens, nodes, &mut *rows, &mut *links, node, 0, span, &mut arguments) {
                    return arena::NONE;
                }
                return types::make(&mut *rows, &mut *links, types::GRAFT_BOUND, target, 0, &arguments);
            }
        }
    }
    return facts::refuse(&mut *rows, span, faults::BAD_BOUND, 0, 0, arena::NONE);
}

/// The number of generics in a list, which can be `NONE`.
expose rite generic_nodes(nodes: &Vec[int], generics: int) -> int {
    if generics == tree::NONE {
        return 0;
    }
    return nodes[generics + tree::COUNT];
}

/// Remember the bounds of generics for their owner. Without an owner, each generic
/// owns its bound. The result is false when a bound is wrong.
expose rite declare_bounds(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], owner: int, generics: int, span: int) -> bool {
    for i in 0..generic_nodes(nodes, generics) {
        vessel generic = nodes[generics + tree::CHILDREN + i];
        if nodes[generic + tree::CHILDREN] == tree::NONE {
            continue;
        }
        vessel bound = read_bound(tokens, nodes, &mut *rows, &mut *links, nodes[generic + tree::CHILDREN], span);
        if bound == arena::NONE {
            return false;
        }
        vessel name = project::name(tokens, nodes, generic);
        vessel mut holder = owner;
        if owner == arena::NONE {
            holder = facts::local_symbol(&*rows, &*links, span, name);
        }
        if holder != arena::NONE {
            arena::link(&mut *links, holder + arena::BOUNDS_OF, name, bound);
        }
    }
    return true;
}

/// Make each generic of a block or a method a type of its own.
expose rite open_generics(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &Map[int, int], generics: int, span: int) {
    for i in 0..generic_nodes(nodes, generics) {
        vessel name = project::name(tokens, nodes, nodes[generics + tree::CHILDREN + i]);
        vessel mut symbol = facts::local_symbol(&*rows, links, span, name);
        while symbol != arena::NONE {
            rows[symbol + arena::KNOWN] = 1;
            vessel after = rows[symbol + arena::SAME_PLACE];
            symbol = facts::same_symbol(&*rows, after, span, name);
        }
    }
}

/// The names of generics, in order.
expose rite names_of(tokens: &Vec[int], nodes: &Vec[int], list: int) -> Vec[int] {
    vessel mut found = Vec::new();
    for i in 0..generic_nodes(nodes, list) {
        found.push(project::name(tokens, nodes, nodes[list + tree::CHILDREN + i]));
    }
    return found;
}

/// Read the types of parameters, up to one that has none.
expose rite parameters(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], params: int, parts: &mut Vec[int]) -> bool {
    for i in 0..nodes[params + tree::COUNT] {
        vessel param = nodes[params + tree::CHILDREN + i];
        vessel span = facts::span_of(tokens, nodes, &mut *rows, param);
        vessel ty = read(tokens, nodes, &mut *rows, &mut *links, nodes[param + tree::CHILDREN], span);
        if ty == types::NONE {
            return false;
        }
        parts.push(ty);
    }
    return true;
}

/// The type of a rite from its parameters and result, or `NONE`.
expose rite signature(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], params: int, result: int, span: int) -> int {
    vessel mut parts = Vec::new();
    vessel complete = parameters(tokens, nodes, &mut *rows, &mut *links, params, &mut parts);
    // The result is read even when a parameter has no type, for its lesions.
    vessel mut returned = types::leaf(&*rows, types::VOID);
    if result != tree::NONE {
        returned = read(tokens, nodes, &mut *rows, &mut *links, result, span);
    }
    if !complete || returned == types::NONE {
        return types::NONE;
    }
    parts.push(returned);
    return types::make(&mut *rows, &mut *links, types::FUNCTION, 0, 0, &parts);
}
