// Declares the items of a project: rites, tissues, enums, grafts and methods.

graft std::collections::Map;
graft std::collections::Vec;
graft annotations;
graft arena;
graft bounds;
graft facts;
graft faults;
graft names;
graft project;
graft solver;
graft tree;
graft types;
graft values;

/// The type of the receiver of a block of methods, among the notes on the block.
expose fossil RECEIVER: int = 2;

rite child(nodes: &Vec[int], node: int, index: int) -> int {
    return nodes[node + tree::CHILDREN + index];
}

/// Find the symbol of each item from its node, and what types need to know of it.
expose rite register(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int]) {
    vessel mut symbol = rows[arena::SYMBOLS];
    while symbol != arena::NONE {
        vessel sort = rows[symbol + arena::SORT];
        if sort != arena::LOCAL {
            vessel node = rows[symbol + arena::NODE];
            rows[arena::HOME] = rows[symbol + arena::PLACE];
            facts::set_note(&mut *rows, node, facts::TARGET, symbol);
            vessel inner = facts::span_of(tokens, nodes, &mut *rows, node);
            rows[symbol + arena::INNER] = inner;
            if sort == tree::TISSUE || sort == tree::ENUM || sort == tree::TYPE_ALIAS {
                vessel names = annotations::names_of(tokens, nodes, child(nodes, node, 0));
                facts::set_generics(&mut *rows, symbol, &names);
            }
        }
        symbol = rows[symbol + arena::NEXT];
    }
}

// The first parameter of a rite when it is a receiver, or `NONE`.
rite receiver_node(tokens: &Vec[int], nodes: &Vec[int], params: int) -> int {
    if nodes[params + tree::COUNT] == 0 || project::name(tokens, nodes, child(nodes, params, 0)) != names::SELF {
        return tree::NONE;
    }
    return child(nodes, params, 0);
}

// The type that a method receives, without the reference to it.
rite received(rows: &Vec[int], signature: int) -> int {
    vessel first = rows[signature + types::PARTS];
    if rows[first] == types::REF {
        return rows[first + types::PARTS];
    }
    return first;
}

rite add_method(rows: &mut Vec[int], span: int, name: int, signature: int, block: int, receiver: int) -> int {
    vessel tome = rows[span + arena::PLACE];
    vessel start = rows[span + arena::START];
    vessel end = rows[span + arena::END];
    vessel method = arena::add_placed(&mut *rows, arena::METHOD, tome, start, end);
    rows.push(name);
    rows.push(signature);
    rows.push(block);
    rows.push(receiver);
    rows.push(tree::NONE);
    rows.push(0);
    return method;
}

/* ----------------------------------------------------------------------- grafts */

/// Read the rites of a graft. It only counts when all of them can be read.
expose rite declare_graft(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int) {
    vessel symbol = facts::note(&*rows, node, facts::TARGET);
    vessel own = rows[symbol + arena::INNER];
    vessel generics = child(nodes, node, 0);
    vessel associated = annotations::names_of(tokens, nodes, child(nodes, node, 1));
    vessel mut members = annotations::names_of(tokens, nodes, generics);
    for i in 0..associated.len() {
        members.push(associated[i]);
    }
    facts::set_generics(&mut *rows, symbol, &members);
    rows[arena::GENERIC_OWNER] = symbol;
    if annotations::declare_bounds(tokens, nodes, &mut *rows, &mut *links, symbol, generics, own) {
        vessel active = types::parameter(&mut *rows, &mut *links, symbol, names::SELF_TYPE);
        rows[arena::ACTIVE_SELF] = active;
        vessel gives_items = associated.len() == 1 && associated[0] == names::ITEM;
        rows[symbol + arena::KNOWN] = 1;
        for i in 2..nodes[node + tree::COUNT] {
            if !declare_graft_rite(tokens, nodes, &mut *rows, &mut *links, symbol, child(nodes, node, i), gives_items) {
                rows[symbol + arena::KNOWN] = 0;
            }
        }
        rows[arena::ACTIVE_SELF] = types::NONE;
    }
    rows[arena::GENERIC_OWNER] = arena::NONE;
}

rite declare_graft_rite(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], symbol: int, node: int, gives_items: bool) -> bool {
    vessel span = facts::span_of(tokens, nodes, &mut *rows, node);
    vessel name = project::name(tokens, nodes, node);
    vessel params = child(nodes, node, 0);
    vessel first = receiver_node(tokens, nodes, params);
    if first == tree::NONE {
        facts::defer(&mut *rows, span);
        return false;
    }
    vessel previous = arena::find(&*links, symbol + arena::METHODS_OF, name);
    if previous != arena::NONE {
        facts::refuse(&mut *rows, span, faults::REPEATED_RITE, name, 0, previous);
        return false;
    }
    vessel mut signature = annotations::signature(tokens, nodes, &mut *rows, &mut *links, params, child(nodes, node, 1), span);
    if signature == types::NONE {
        return false;
    }
    if received(&*rows, signature) != rows[arena::ACTIVE_SELF] {
        vessel place = facts::span_of(tokens, nodes, &mut *rows, first);
        vessel own = rows[symbol + arena::INNER];
        facts::refuse(&mut *rows, place, faults::GRAFT_RECEIVER, 0, 0, own);
        return false;
    }
    // An `Option` without its type gives the items of the graft.
    vessel last = rows[signature + types::COUNT] - 1;
    vessel result = rows[signature + types::PARTS + last];
    if gives_items && rows[result] == types::OPTION && rows[rows[result + types::PARTS]] == types::VAR {
        vessel item = types::parameter(&mut *rows, &mut *links, symbol, names::ITEM);
        vessel mut parts = facts::parts_of(&*rows, signature);
        parts[last] = types::one(&mut *rows, &mut *links, types::OPTION, item);
        signature = types::rebuild(&mut *rows, &mut *links, signature, &parts);
    }
    if rows[signature + types::OPEN] == 1 {
        facts::defer(&mut *rows, span);
        return false;
    }
    vessel method = add_method(&mut *rows, span, name, signature, arena::NONE, types::NONE);
    arena::append(&mut *rows, symbol + arena::FIELDS, method);
    arena::link(&mut *links, symbol + arena::METHODS_OF, name, method);
    return true;
}

/* ------------------------------------------------------------------------ items */

/// Read the type of an item.
expose rite declare(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int) {
    vessel sort = nodes[node];
    if sort == tree::DERIVE_COPY || sort == tree::IMPL || sort == tree::IMPORT || sort == tree::GRAFT {
        return;
    }
    vessel symbol = facts::note(&*rows, node, facts::TARGET);
    vessel span = rows[symbol + arena::INNER];
    vessel mut ty = types::NONE;
    if sort == tree::RITE || sort == tree::EXTERN_C {
        ty = rite_type(tokens, nodes, &mut *rows, &mut *links, symbol, node, span);
    } else if sort == tree::CULTURE {
        vessel nothing = types::leaf(&*rows, types::VOID);
        ty = types::one(&mut *rows, &mut *links, types::FUNCTION, nothing);
    } else if sort == tree::TISSUE {
        declare_fields(tokens, nodes, &mut *rows, &mut *links, symbol, node);
    } else if sort == tree::ENUM {
        declare_enum(tokens, nodes, &mut *rows, &mut *links, symbol, node);
    } else if sort == tree::TYPE_ALIAS {
        annotations::meaning(tokens, nodes, &mut *rows, &mut *links, symbol, span);
    } else if child(nodes, node, 0) != tree::NONE {
        ty = annotations::read(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span);
    } else {
        ty = solver::fresh(&mut *rows);
    }
    rows[symbol + arena::TYPE] = ty;
}

rite rite_type(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], symbol: int, node: int, span: int) -> int {
    vessel generics = child(nodes, node, 0);
    if annotations::generic_nodes(nodes, generics) > 0 {
        vessel names = annotations::names_of(tokens, nodes, generics);
        facts::set_generics(&mut *rows, symbol, &names);
    }
    rows[arena::GENERIC_OWNER] = symbol;
    vessel mut ty = types::NONE;
    if annotations::declare_bounds(tokens, nodes, &mut *rows, &mut *links, symbol, generics, span) {
        ty = annotations::signature(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 1), child(nodes, node, 2), span);
    }
    rows[arena::GENERIC_OWNER] = arena::NONE;
    return ty;
}

rite declare_fields(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], symbol: int, node: int) {
    if annotations::has_bounds(nodes, child(nodes, node, 0)) {
        facts::defer(&mut *rows, symbol);
        return;
    }
    rows[arena::GENERIC_OWNER] = symbol;
    vessel mut complete = 1;
    for i in 1..nodes[node + tree::COUNT] {
        vessel written = child(nodes, node, i);
        vessel span = facts::span_of(tokens, nodes, &mut *rows, written);
        vessel name = project::name(tokens, nodes, written);
        vessel ty = annotations::read(tokens, nodes, &mut *rows, &mut *links, child(nodes, written, 0), span);
        vessel previous = arena::find(&*links, symbol + arena::FIELDS_OF, name);
        if previous != arena::NONE {
            facts::refuse(&mut *rows, span, faults::REPEATED_FIELD, name, 0, previous);
            complete = 0;
        } else if ty == types::NONE {
            complete = 0;
        } else {
            vessel tome = rows[span + arena::PLACE];
            vessel start = rows[span + arena::START];
            vessel end = rows[span + arena::END];
            vessel field = arena::add_placed(&mut *rows, arena::MEMBER, tome, start, end);
            rows.push(name);
            rows.push(ty);
            arena::append(&mut *rows, symbol + arena::FIELDS, field);
            arena::link(&mut *links, symbol + arena::FIELDS_OF, name, field);
        }
    }
    rows[arena::GENERIC_OWNER] = arena::NONE;
    rows[symbol + arena::KNOWN] = complete;
}

// Read the payloads of an enum, up to the first that has no type.
rite declare_enum(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], symbol: int, node: int) {
    if annotations::has_bounds(nodes, child(nodes, node, 0)) {
        facts::defer(&mut *rows, symbol);
        return;
    }
    rows[arena::GENERIC_OWNER] = symbol;
    vessel mut complete = 1;
    vessel mut variant = rows[symbol + arena::MEMBERS];
    vessel mut i = 1;
    while variant != arena::NONE && complete == 1 {
        vessel written = child(nodes, node, i);
        vessel span = facts::span_of(tokens, nodes, &mut *rows, written);
        vessel mut parts = Vec::new();
        for part in 0..nodes[written + tree::COUNT] {
            if complete == 1 {
                vessel ty = annotations::read(tokens, nodes, &mut *rows, &mut *links, child(nodes, written, part), span);
                if ty == types::NONE {
                    complete = 0;
                }
                parts.push(ty);
            }
        }
        if complete == 1 {
            vessel payload = types::make(&mut *rows, &mut *links, types::TUPLE, 0, 0, &parts);
            rows[variant + arena::PAYLOAD] = payload;
        }
        variant = rows[variant + arena::NEXT];
        i = i + 1;
    }
    rows[arena::GENERIC_OWNER] = arena::NONE;
    rows[symbol + arena::KNOWN] = complete;
}

/* ----------------------------------------------------------------------- copies */

// What a symbol that derives Copy is linked to: the place of the derivation, how
// far its rule is, and why it has none.
fossil REQUEST: int = 0;
fossil PROGRESS: int = 1;
fossil REASON: int = 2;

fossil DERIVED: int = 1;
fossil REFUSED: int = 2;
fossil ACTIVE: int = 3;

fossil MAX_DERIVATIONS: int = 64;

/// Remember that an item derives Copy.
expose rite request_copy(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int) {
    vessel written = child(nodes, node, 0);
    vessel mut symbol = arena::NONE;
    if nodes[written] == tree::NAMED {
        symbol = facts::target(tokens, &*rows, &*links, nodes[written + tree::DETAIL], span);
    }
    if symbol <= 0 || rows[symbol] != arena::SYMBOL {
        facts::refuse(&mut *rows, span, faults::COPY_TARGET, 0, 0, arena::NONE);
        return;
    }
    vessel sort = rows[symbol + arena::SORT];
    if sort != tree::TISSUE && sort != tree::ENUM || nodes[written + tree::COUNT] != 0 || !facts::same_tome(&*rows, symbol, span) {
        facts::refuse(&mut *rows, span, faults::COPY_TARGET, 0, 0, symbol);
        return;
    }
    vessel previous = arena::find(&*links, symbol + arena::COPY_OF, REQUEST);
    if previous != arena::NONE {
        facts::refuse(&mut *rows, span, faults::REPEATED_COPY, 0, 0, previous);
        return;
    }
    arena::link(&mut *links, symbol + arena::COPY_OF, REQUEST, span);
}

/// Find the rule of every symbol that derives Copy, and report those without one.
expose rite derive_copies(rows: &mut Vec[int], links: &mut Map[int, int]) {
    vessel mut symbol = rows[arena::SYMBOLS];
    while symbol != arena::NONE {
        if arena::find(&*links, symbol + arena::COPY_OF, REQUEST) != arena::NONE {
            copy_rule(&mut *rows, &mut *links, symbol, 0);
        }
        symbol = rows[symbol + arena::NEXT];
    }
    symbol = rows[arena::SYMBOLS];
    while symbol != arena::NONE {
        if arena::find(&*links, symbol + arena::COPY_OF, PROGRESS) == REFUSED {
            vessel span = arena::find(&*links, symbol + arena::COPY_OF, REQUEST);
            vessel reason = arena::find(&*links, symbol + arena::COPY_OF, REASON);
            vessel name = rows[symbol + arena::NAME];
            facts::refuse(&mut *rows, span, faults::NOT_COPY, name, 0, reason);
        }
        symbol = rows[symbol + arena::NEXT];
    }
}

// Find which generics of a symbol must be copied for it to be. The result is `NONE`,
// or the place that stops it.
rite copy_rule(rows: &mut Vec[int], links: &mut Map[int, int], symbol: int, depth: int) -> int {
    vessel owner = symbol + arena::COPY_OF;
    vessel progress = arena::find(&*links, owner, PROGRESS);
    if progress == DERIVED {
        return arena::NONE;
    } else if progress == REFUSED {
        return arena::find(&*links, owner, REASON);
    }
    if arena::find(&*links, owner, REQUEST) == arena::NONE || depth >= MAX_DERIVATIONS || progress == ACTIVE {
        return symbol;
    }
    arena::link(&mut *links, owner, PROGRESS, ACTIVE);
    vessel mut required = Vec::new();
    for _ in 0..facts::generic_count(&*rows, symbol) {
        required.push(0);
    }
    vessel reason = copy_parts(&mut *rows, &mut *links, symbol, depth, &mut required);
    if reason != arena::NONE {
        arena::link(&mut *links, owner, PROGRESS, REFUSED);
        arena::link(&mut *links, owner, REASON, reason);
        return reason;
    }
    arena::link(&mut *links, owner, PROGRESS, DERIVED);
    vessel rule = rows.len();
    rows.push(0);
    for i in 0..required.len() {
        if required[i] == 1 {
            rows.push(i);
            rows[rule] = rows[rule] + 1;
        }
    }
    rows[symbol + arena::COPY_RULE] = rule;
    return arena::NONE;
}

rite copy_parts(rows: &mut Vec[int], links: &mut Map[int, int], symbol: int, depth: int, required: &mut Vec[int]) -> int {
    if rows[symbol + arena::KNOWN] == 0 {
        return symbol;
    }
    if rows[symbol + arena::SORT] == tree::TISSUE {
        vessel fields = facts::by_name(&*rows, symbol + arena::FIELDS);
        for i in 0..fields.len() {
            vessel ty = rows[fields[i] + values::FIELD_TYPE];
            if !require_copy(&mut *rows, &mut *links, ty, symbol, depth, &mut *required) {
                return fields[i];
            }
        }
        return arena::NONE;
    }
    vessel mut variant = rows[symbol + arena::MEMBERS];
    while variant != arena::NONE {
        vessel payload = rows[variant + arena::PAYLOAD];
        if !require_copy(&mut *rows, &mut *links, payload, symbol, depth, &mut *required) {
            return variant;
        }
        variant = rows[variant + arena::NEXT];
    }
    return arena::NONE;
}

rite require_copy(rows: &mut Vec[int], links: &mut Map[int, int], ty: int, symbol: int, depth: int, required: &mut Vec[int]) -> bool {
    vessel kind = rows[ty];
    if kind == types::PARAMETER && rows[ty + types::DETAIL] == symbol {
        vessel index = facts::generic_index(&*rows, symbol, rows[ty + types::NAME]);
        if index == -1 {
            return false;
        }
        required[index] = 1;
        return true;
    } else if kind == types::NAMED {
        vessel inner = rows[ty + types::DETAIL];
        if copy_rule(&mut *rows, &mut *links, inner, depth + 1) != arena::NONE {
            return false;
        }
        vessel rule = rows[inner + arena::COPY_RULE];
        for i in 0..rows[rule] {
            vessel argument = rows[ty + types::PARTS + rows[rule + 1 + i]];
            if !require_copy(&mut *rows, &mut *links, argument, symbol, depth, &mut *required) {
                return false;
            }
        }
        return true;
    } else if bounds::is_structural(kind) {
        for i in 0..rows[ty + types::COUNT] {
            vessel part = rows[ty + types::PARTS + i];
            if !require_copy(&mut *rows, &mut *links, part, symbol, depth, &mut *required) {
                return false;
            }
        }
        return true;
    }
    return bounds::is_copied_leaf(&*rows, ty);
}

/* ---------------------------------------------------------------------- methods */

// Whether some type could have both receivers, with the generics of each block free.
rite overlap(rows: &mut Vec[int], links: &mut Map[int, int], left: int, left_block: int, right: int, right_block: int) -> bool {
    vessel variables = rows[arena::VARIABLE_COUNT];
    vessel mut left_swaps = Vec::new();
    bounds::open_generics(&mut *rows, left, left_block, &mut left_swaps);
    vessel first = types::substitute(&mut *rows, &mut *links, left, &left_swaps);
    vessel mut right_swaps = Vec::new();
    bounds::open_generics(&mut *rows, right, right_block, &mut right_swaps);
    vessel second = types::substitute(&mut *rows, &mut *links, right, &right_swaps);
    vessel agrees = solver::can_unify(&mut *rows, &mut *links, first, second);
    // These variables are never seen, so later ones can have their numbers.
    rows[arena::VARIABLE_COUNT] = variables;
    return agrees;
}

/// Declare the methods of a block.
expose rite declare_methods(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int) {
    vessel span = facts::span_of(tokens, nodes, &mut *rows, node);
    vessel generics = child(nodes, node, 0);
    annotations::open_generics(tokens, nodes, &mut *rows, &*links, generics, span);
    if !annotations::declare_bounds(tokens, nodes, &mut *rows, &mut *links, arena::NONE, generics, span) {
        return;
    }
    vessel receiver = annotations::read(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 2), span);
    if receiver == types::NONE {
        return;
    }
    if child(nodes, node, 1) != tree::NONE {
        implement(tokens, nodes, &mut *rows, &mut *links, node, span, receiver);
        return;
    }
    if rows[receiver] != types::NAMED || rows[receiver + types::OPEN] == 1 || !facts::same_tome(&*rows, rows[receiver + types::DETAIL], span) {
        facts::defer(&mut *rows, span);
        return;
    }
    // Every generic of the block must follow from its receiver.
    vessel mut swaps = Vec::new();
    bounds::match_receiver(&mut *rows, &mut *links, receiver, receiver, span, &mut swaps);
    if swaps.len() / 2 != annotations::generic_nodes(nodes, generics) {
        facts::defer(&mut *rows, span);
        return;
    }
    facts::set_note(&mut *rows, node, RECEIVER, receiver);
    rows[arena::ACTIVE_SELF] = receiver;
    for i in 4..nodes[node + tree::COUNT] {
        declare_method(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, i), span, receiver);
    }
    rows[arena::ACTIVE_SELF] = types::NONE;
}

rite declare_method(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, block: int, receiver: int) {
    vessel owner = rows[receiver + types::DETAIL] + arena::METHODS_OF;
    vessel name = project::name(tokens, nodes, node);
    vessel span = facts::span_of(tokens, nodes, &mut *rows, node);
    vessel mut previous = facts::first_of(&*rows, &*links, owner, name);
    while previous != arena::NONE {
        vessel other = rows[previous + bounds::BLOCK_RECEIVER];
        vessel other_block = rows[previous + bounds::BLOCK];
        if overlap(&mut *rows, &mut *links, other, other_block, receiver, block) {
            facts::refuse(&mut *rows, span, faults::CONFLICTING_METHOD, name, 0, previous);
            return;
        }
        previous = rows[previous + arena::NEXT];
    }

    vessel params = child(nodes, node, 1);
    vessel first = receiver_node(tokens, nodes, params);
    if first == tree::NONE {
        facts::defer(&mut *rows, span);
        return;
    }
    vessel generics = child(nodes, node, 0);
    annotations::open_generics(tokens, nodes, &mut *rows, &*links, generics, span);
    if !annotations::declare_bounds(tokens, nodes, &mut *rows, &mut *links, arena::NONE, generics, span) {
        return;
    }
    vessel signature = annotations::signature(tokens, nodes, &mut *rows, &mut *links, params, child(nodes, node, 2), span);
    if signature == types::NONE {
        return;
    }
    if received(&*rows, signature) != receiver {
        vessel place = facts::span_of(tokens, nodes, &mut *rows, first);
        facts::refuse(&mut *rows, place, faults::RECEIVER, 0, 0, arena::NONE);
        return;
    }
    vessel method = add_method(&mut *rows, span, name, signature, block, receiver);
    facts::add_to(&mut *rows, &mut *links, owner, name, method);
    facts::set_note(&mut *rows, node, facts::TARGET, method);
}

/* -------------------------------------------------------------- implementations */

// The earlier implementation of a graft in the same tome that overlaps, or `NONE`.
// Those for any type come first, and then those of each tissue in their order.
rite conflicting(rows: &mut Vec[int], links: &mut Map[int, int], graft_symbol: int, receiver: int, span: int) -> int {
    vessel mut found = arena::NONE;
    vessel mut other = arena::find(&*links, graft_symbol + arena::IMPLS_OF, 1);
    while other != arena::NONE {
        if facts::same_tome(&*rows, other, span) && (found == arena::NONE || rows[other + bounds::IMPL_TISSUE] <= rows[found + bounds::IMPL_TISSUE]) {
            vessel pattern = rows[other + bounds::IMPL_RECEIVER];
            if overlap(&mut *rows, &mut *links, pattern, other, receiver, span) {
                found = other;
            }
        }
        other = rows[other + bounds::IMPL_EARLIER];
    }
    return found;
}

// Implement a graft for a receiver.
rite implement(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, receiver: int) {
    vessel written = child(nodes, node, 1);
    vessel mut symbol = arena::NONE;
    if nodes[written] == tree::NAMED {
        symbol = facts::target(tokens, &*rows, &*links, nodes[written + tree::DETAIL], span);
    }
    if symbol <= 0 || rows[symbol] != arena::SYMBOL {
        facts::defer(&mut *rows, span);
        return;
    }
    vessel name = rows[symbol + arena::NAME];
    if rows[symbol + arena::SORT] != tree::GRAFT {
        facts::refuse(&mut *rows, span, faults::NOT_GRAFT, name, 0, symbol);
        return;
    }
    if rows[symbol + arena::KNOWN] == 0 {
        facts::defer(&mut *rows, span);
        return;
    }
    vessel previous = conflicting(&mut *rows, &mut *links, symbol, receiver, span);
    if previous != arena::NONE {
        facts::refuse(&mut *rows, span, faults::CONFLICTING_GRAFT, name, 0, previous);
        return;
    }
    rows[arena::ACTIVE_SELF] = receiver;
    vessel mut arguments = Vec::new();
    vessel mut swaps = Vec::new();
    if graft_arguments(tokens, nodes, &mut *rows, &mut *links, node, symbol, span, &mut arguments, &mut swaps) {
        vessel implementation = add_implementation(&mut *rows, &mut *links, symbol, span, receiver, &arguments);
        for i in 0..swaps.len() / 2 {
            if i > arguments.len() {
                arena::link(&mut *links, implementation + bounds::ASSOCIATED_OF, rows[swaps[i * 2] + types::NAME], swaps[i * 2 + 1]);
            }
        }
        for i in 0..arguments.len() {
            vessel bound = bounds::bound_of(&*links, symbol, facts::generic_name(&*rows, symbol, i));
            if bound != arena::NONE {
                vessel needed = types::substitute(&mut *rows, &mut *links, bound, &swaps);
                facts::owe(&mut *rows, arena::OBLIGATIONS, arena::OBLIGATION, span, arguments[i], needed);
            }
        }
        implement_rites(tokens, nodes, &mut *rows, &mut *links, node, symbol, span, implementation, &swaps);
        facts::set_note(&mut *rows, node, RECEIVER, receiver);
        publish(&mut *rows, &mut *links, implementation);
    }
    rows[arena::ACTIVE_SELF] = types::NONE;
}

// Read the arguments of a graft and the associated tissues of a block. The swaps are
// `Self`, the arguments, and then the associated tissues.
rite graft_arguments(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, symbol: int, span: int, arguments: &mut Vec[int], swaps: &mut Vec[int]) -> bool {
    vessel written = child(nodes, node, 1);
    vessel contract = rows[symbol + arena::INNER];
    vessel declared = rows[symbol + arena::NODE];
    vessel arity = annotations::generic_nodes(nodes, child(nodes, declared, 0));
    if nodes[written + tree::COUNT] != arity {
        facts::refuse(&mut *rows, span, faults::GRAFT_ARITY, arity, 0, contract);
        return false;
    }
    swaps.push(types::parameter(&mut *rows, &mut *links, symbol, names::SELF_TYPE));
    swaps.push(rows[arena::ACTIVE_SELF]);
    for i in 0..arity {
        vessel argument = annotations::read(tokens, nodes, &mut *rows, &mut *links, child(nodes, written, i), span);
        if argument == types::NONE {
            return false;
        }
        arguments.push(argument);
        vessel name = facts::generic_name(&*rows, symbol, i);
        swaps.push(types::parameter(&mut *rows, &mut *links, symbol, name));
        swaps.push(argument);
    }
    vessel errors = rows[arena::ERROR_COUNT];
    vessel list = child(nodes, node, 3);
    for i in 0..nodes[list + tree::COUNT] {
        vessel alias = child(nodes, list, i);
        vessel place = facts::span_of(tokens, nodes, &mut *rows, alias);
        vessel name = project::name(tokens, nodes, alias);
        if !annotations::has_associated(tokens, nodes, declared, name) || is_swapped(&*rows, &*swaps, name) {
            facts::refuse(&mut *rows, place, faults::INVALID_ASSOCIATED, name, 0, contract);
            continue;
        }
        vessel ty = annotations::read(tokens, nodes, &mut *rows, &mut *links, child(nodes, alias, 1), place);
        if ty == types::NONE {
            return false;
        }
        vessel mut local = facts::local_symbol(&*rows, &*links, place, name);
        while local != arena::NONE {
            rows[local + arena::VALUE] = ty;
            vessel after = rows[local + arena::SAME_PLACE];
            local = facts::same_symbol(&*rows, after, place, name);
        }
        swaps.push(types::parameter(&mut *rows, &mut *links, symbol, name));
        swaps.push(ty);
    }
    for i in arity..facts::generic_count(&*rows, symbol) {
        vessel name = facts::generic_name(&*rows, symbol, i);
        if !is_swapped(&*rows, &*swaps, name) {
            facts::refuse(&mut *rows, span, faults::MISSING_ASSOCIATED, name, 0, contract);
        }
    }
    return errors == rows[arena::ERROR_COUNT];
}

rite is_swapped(rows: &Vec[int], swaps: &Vec[int], name: int) -> bool {
    for i in 0..swaps.len() / 2 {
        if rows[swaps[i * 2] + types::NAME] == name {
            return true;
        }
    }
    return false;
}

rite add_implementation(rows: &mut Vec[int], links: &mut Map[int, int], symbol: int, span: int, receiver: int, arguments: &Vec[int]) -> int {
    vessel bound = types::make(&mut *rows, &mut *links, types::GRAFT_BOUND, symbol, 0, arguments);
    vessel mut tissue_symbol = arena::NONE;
    if rows[receiver] == types::NAMED {
        tissue_symbol = rows[receiver + types::DETAIL];
    }
    vessel tome = rows[span + arena::PLACE];
    vessel start = rows[span + arena::START];
    vessel end = rows[span + arena::END];
    vessel row = arena::add_placed(&mut *rows, arena::IMPLEMENTATION, tome, start, end);
    rows.push(symbol);
    rows.push(receiver);
    rows.push(bound);
    rows.push(tissue_symbol);
    rows.push(arena::NONE);
    return row;
}

// Make an implementation known, after those of earlier grafts for the same tissue.
rite publish(rows: &mut Vec[int], links: &mut Map[int, int], row: int) {
    vessel symbol = rows[row + bounds::IMPL_GRAFT];
    vessel earlier = arena::find(&*links, symbol + arena::IMPLS_OF, 1);
    rows[row + bounds::IMPL_EARLIER] = earlier;
    arena::link(&mut *links, symbol + arena::IMPLS_OF, 1, row);

    vessel mut owner = arena::BLANKET;
    if rows[row + bounds::IMPL_TISSUE] != arena::NONE {
        owner = rows[row + bounds::IMPL_TISSUE] + arena::IMPLS_OF;
    }
    vessel mut before = arena::NONE;
    vessel mut after = facts::first_of(&*rows, &*links, owner, 0);
    while after != arena::NONE && rows[after + bounds::IMPL_GRAFT] <= symbol {
        before = after;
        after = rows[after + arena::NEXT];
    }
    if after == arena::NONE {
        facts::add_to(&mut *rows, &mut *links, owner, 0, row);
        return;
    }
    rows[row + arena::NEXT] = after;
    if before == arena::NONE {
        vessel list = arena::find(&*links, owner, 0);
        rows[list + 2] = row;
    } else {
        rows[before + arena::NEXT] = row;
    }
}

rite implement_rites(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, symbol: int, span: int, implementation: int, swaps: &Vec[int]) {
    vessel contract = rows[symbol + arena::INNER];
    vessel mut names = Vec::new();
    vessel mut places = Vec::new();
    for i in 4..nodes[node + tree::COUNT] {
        vessel written = child(nodes, node, i);
        vessel name = project::name(tokens, nodes, written);
        vessel place = facts::span_of(tokens, nodes, &mut *rows, written);
        vessel declared = arena::find(&*links, symbol + arena::METHODS_OF, name);
        if declared == arena::NONE {
            facts::refuse(&mut *rows, place, faults::UNDECLARED_RITE, name, 0, contract);
            continue;
        }
        vessel previous = place_of(&names, &places, name);
        if previous != arena::NONE {
            facts::refuse(&mut *rows, place, faults::CONFLICTING_RITE, name, 0, previous);
            continue;
        }
        names.push(name);
        places.push(place);
        vessel signature = rows[declared + bounds::SIGNATURE];
        vessel expected = types::substitute(&mut *rows, &mut *links, signature, swaps);
        vessel method = implement_rite(tokens, nodes, &mut *rows, &mut *links, written, span, expected, declared);
        if method != arena::NONE {
            arena::link(&mut *links, implementation + bounds::METHODS_OF, name, method);
            facts::set_note(&mut *rows, written, facts::TARGET, method);
        }
    }
    vessel declared = facts::by_name(&*rows, symbol + arena::FIELDS);
    for i in 0..declared.len() {
        vessel name = rows[declared[i] + arena::NAME];
        if place_of(&names, &places, name) == arena::NONE {
            facts::refuse(&mut *rows, span, faults::MISSING_RITE, name, 0, declared[i]);
        }
    }
}

rite place_of(names: &Vec[int], places: &Vec[int], name: int) -> int {
    for i in 0..names.len() {
        if names[i] == name {
            return places[i];
        }
    }
    return arena::NONE;
}

// A rite must have the type that its graft declares. The result can be `NONE`.
rite implement_rite(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, block: int, expected: int, declared: int) -> int {
    vessel span = facts::span_of(tokens, nodes, &mut *rows, node);
    vessel name = project::name(tokens, nodes, node);
    vessel params = child(nodes, node, 1);
    if annotations::generic_nodes(nodes, child(nodes, node, 0)) > 0 {
        return facts::refuse(&mut *rows, span, faults::GENERIC_RITE, name, 0, declared);
    }
    if receiver_node(tokens, nodes, params) == tree::NONE {
        return facts::refuse(&mut *rows, span, faults::NO_RECEIVER, name, 0, declared);
    }
    vessel signature = annotations::signature(tokens, nodes, &mut *rows, &mut *links, params, child(nodes, node, 2), span);
    if signature == types::NONE {
        return arena::NONE;
    }
    if rows[signature + types::OPEN] == 1 {
        return facts::defer(&mut *rows, span);
    }
    if signature != expected {
        vessel lesion = facts::report(&mut *rows, span, faults::RITE_SIGNATURE, name, expected, signature);
        facts::blame(&mut *rows, lesion, declared);
        return arena::NONE;
    }
    vessel receiver = rows[arena::ACTIVE_SELF];
    return add_method(&mut *rows, span, name, signature, block, receiver);
}
