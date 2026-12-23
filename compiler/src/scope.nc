// Resolves the names inside the items of one tome. Follows crates/necrosis_resolve/src/scope.rs,
// because uses and lesions are written in the order the tree is walked.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft imports;
graft kind;
graft lesion;
graft names::IO;
graft names::NOTHING;
graft names::SELF_TYPE;
graft names::STD;
graft project;
graft tree;

// The scope: a header, then an entry for each name of the open frames.
fossil FRAME: int = 0;
fossil TOME: int = 1;
// Vessels and fossils of the tome that start here or later are not ready yet.
// It is -1 outside their initializers.
fossil CUTOFF: int = 2;
fossil REFUSED: int = 3;
fossil HEADER: int = 4;

// An entry: a name, the entry it hides, a target, and whether it is generic. A
// pending declaration has no name, and its target is the node that declares it.
fossil PREVIOUS: int = 1;
fossil TARGET: int = 2;
fossil GENERIC: int = 3;
fossil ENTRY: int = 4;

// Open a frame. The result is the frame around it, for `close`.
rite open(scope: &mut Vec[int]) -> int {
    vessel outer = scope[FRAME];
    scope[FRAME] = scope.len();
    return outer;
}

rite close(links: &mut Map[int, int], scope: &mut Vec[int], outer: int) {
    vessel first = scope[FRAME];
    while scope.len() > first {
        vessel entry = scope.len() - ENTRY;
        // Every pending declaration of the frame has been made by now.
        if scope[entry] != tree::NONE {
            arena::link(&mut *links, arena::ACTIVE, scope[entry], scope[entry + PREVIOUS]);
        }
        for _ in 0..ENTRY {
            scope.pop();
        }
    }
    scope[FRAME] = outer;
}

rite push(scope: &mut Vec[int], name: int, previous: int, target: int, generic: int) -> int {
    vessel entry = scope.len();
    scope.push(name);
    scope.push(previous);
    scope.push(target);
    scope.push(generic);
    return entry;
}

// Declare a local symbol in the open frame, at the place of a node.
rite bind(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], name: int, node: int, generic: int) {
    vessel (start, end) = project::place(tokens, nodes, node);
    vessel symbol = arena::add_symbol(&mut *rows, scope[TOME], start, end, name, arena::LOCAL);
    vessel earlier = arena::find(&*links, arena::ACTIVE, name);
    if earlier != arena::NONE && earlier >= scope[FRAME] {
        // A parameter with the name of a generic still counts as generic.
        scope[earlier + TARGET] = symbol;
        return;
    }
    vessel entry = push(&mut *scope, name, earlier, symbol, generic);
    arena::link(&mut *links, arena::ACTIVE, name, entry);
}

rite bind_name(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], node: int, place: int) {
    bind(tokens, nodes, &mut *rows, &mut *links, &mut *scope, project::name(tokens, nodes, node), place, 0);
}

rite report_early(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], tome: int, name: int, place: int, declared_start: int, declared_end: int) {
    vessel (start, end) = project::place(tokens, nodes, place);
    vessel early = arena::add_lesion(&mut *rows, arena::NAMING, tome, start, end, lesion::EARLY, name, 0);
    arena::reckon(&mut *rows, early, tome, declared_start, declared_end);
}

rite is_early(rows: &Vec[int], scope: &Vec[int], target: int) -> bool {
    if scope[CUTOFF] == -1 || target < 0 || rows[target] != arena::SYMBOL || rows[target + arena::PLACE] != scope[TOME] {
        return false;
    }
    vessel sort = rows[target + arena::SORT];
    return (sort == tree::VESSEL || sort == tree::FOSSIL) && rows[target + arena::START] >= scope[CUTOFF];
}

// Resolve a name that starts a path. A name that is used too early is reported
// here, and then the second result is false.
rite resolve_first(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &Map[int, int], scope: &Vec[int], name: int, place: int) -> (int, bool) {
    vessel tome = scope[TOME];
    vessel active = arena::find(links, arena::ACTIVE, name);
    if active != arena::NONE {
        return (scope[active + TARGET], true);
    }
    vessel binding = arena::find(links, tome, name);
    if binding != arena::NONE {
        vessel target = rows[binding + arena::TARGET];
        if is_early(&*rows, scope, target) {
            vessel start = rows[target + arena::START];
            vessel end = rows[target + arena::END];
            report_early(tokens, nodes, &mut *rows, tome, name, place, start, end);
            return (arena::NONE, false);
        }
        return (target, true);
    }
    vessel pending = arena::find(links, arena::PENDING, name);
    if pending != arena::NONE {
        vessel (start, end) = project::place(tokens, nodes, scope[pending + TARGET]);
        report_early(tokens, nodes, &mut *rows, tome, name, place, start, end);
        return (arena::NONE, false);
    }
    if name == IO {
        return (arena::find(links, 0 - STD, IO), true);
    }
    return (arena::find(links, arena::PRELUDE, name), true);
}

// Resolve the path that starts at a token, as a use at the place of a node.
rite resolve(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &Map[int, int], scope: &Vec[int], words: int, place: int) {
    vessel (first, on_time) = resolve_first(tokens, nodes, &mut *rows, links, scope, tokens[words * project::TOKEN + 3], place);
    if !on_time {
        return;
    }
    vessel target = imports::follow(tokens, &*rows, links, first, words);
    vessel (start, end) = project::place(tokens, nodes, place);
    if target == arena::NONE || imports::is_binding(&*rows, target) {
        imports::report(&mut *rows, scope[TOME], start, end, words, target);
        return;
    }
    arena::add_reference(&mut *rows, arena::USES, scope[TOME], start, end, words, target);
}

// The type of a receiver, which the source does not spell out.
rite resolve_self(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &Map[int, int], scope: &Vec[int], place: int) {
    vessel (target, on_time) = resolve_first(tokens, nodes, &mut *rows, links, scope, SELF_TYPE, place);
    if on_time {
        vessel (start, end) = project::place(tokens, nodes, place);
        arena::add_reference(&mut *rows, arena::USES, scope[TOME], start, end, 0 - SELF_TYPE, target);
    }
}

/* ----------------------------------------------------------------- tissues */

// The generic that a path of two names starts with, or `NONE`.
rite projected(tokens: &Vec[int], links: &Map[int, int], scope: &Vec[int], words: int) -> int {
    if tokens[(words + 1) * project::TOKEN] != kind::PATH_SEP || tokens[(words + 3) * project::TOKEN] == kind::PATH_SEP {
        return arena::NONE;
    }
    vessel entry = arena::find(links, arena::ACTIVE, tokens[words * project::TOKEN + 3]);
    if entry == arena::NONE || scope[entry + GENERIC] == 0 {
        return arena::NONE;
    }
    return scope[entry + TARGET];
}

rite walk_type(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], node: int, place: int) {
    if node == tree::NONE {
        return;
    }
    vessel sort = nodes[node];
    if sort == tree::SELF_TYPE {
        resolve_self(tokens, nodes, &mut *rows, &*links, &*scope, place);
        return;
    }
    if sort == tree::ARRAY_TYPE {
        walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN], place);
        walk_expr(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN + 1], place);
        return;
    }
    if sort == tree::NAMED {
        vessel words = nodes[node + tree::DETAIL];
        vessel generic = projected(tokens, &*links, &*scope, words);
        if generic == arena::NONE {
            resolve(tokens, nodes, &mut *rows, &*links, &*scope, words, place);
        } else {
            vessel (start, end) = project::place(tokens, nodes, place);
            arena::add_reference(&mut *rows, arena::USES, scope[TOME], start, end, words, generic);
        }
    }
    vessel mut first = 0;
    if sort == tree::FN {
        first = 1;
    }
    for i in first..nodes[node + tree::COUNT] {
        walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN + i], place);
    }
    // The result of a function comes first in the tree and last here.
    if sort == tree::FN {
        walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN], place);
    }
}

rite walk_generics(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], generics: int, place: int) {
    if generics == tree::NONE {
        return;
    }
    vessel count = nodes[generics + tree::COUNT];
    for i in 0..count {
        vessel name = project::name(tokens, nodes, nodes[generics + tree::CHILDREN + i]);
        bind(tokens, nodes, &mut *rows, &mut *links, &mut *scope, name, place, 1);
    }
    for i in 0..count {
        vessel generic = nodes[generics + tree::CHILDREN + i];
        walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[generic + tree::CHILDREN], place);
    }
}

// The tissues of a signature do not see its parameters.
rite walk_signature(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], params: int, result: int, place: int) {
    vessel count = nodes[params + tree::COUNT];
    for i in 0..count {
        vessel param = nodes[params + tree::CHILDREN + i];
        walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[param + tree::CHILDREN], param);
    }
    walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, result, place);
    for i in 0..count {
        vessel param = nodes[params + tree::CHILDREN + i];
        bind_name(tokens, nodes, &mut *rows, &mut *links, &mut *scope, param, param);
    }
}

/* -------------------------------------------------------------- statements */

// Collect the nodes that name the parts of a vessel tuple.
rite add_parts(nodes: &Vec[int], pattern: int, parts: &mut Vec[int]) {
    if nodes[pattern] == tree::BINDING {
        parts.push(pattern);
        return;
    }
    for i in 0..nodes[pattern + tree::COUNT] {
        add_parts(nodes, nodes[pattern + tree::CHILDREN + i], &mut *parts);
    }
}

// The nodes that name what a statement declares.
rite declared(nodes: &Vec[int], statement: int) -> Vec[int] {
    vessel mut parts = Vec::new();
    vessel sort = nodes[statement];
    if sort == tree::VESSEL || sort == tree::MUT_VESSEL || sort == tree::FOSSIL {
        parts.push(statement);
    } else if sort == tree::UNPACK || sort == tree::MUT_UNPACK {
        add_parts(nodes, nodes[statement + tree::CHILDREN], &mut parts);
    }
    return parts;
}

rite walk_block(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], block: int) {
    vessel outer = open(&mut *scope);
    // In reverse, so that the next declaration of a name is the one that is found.
    vessel mut i = nodes[block + tree::COUNT] - 1;
    while i > 0 {
        vessel statement = nodes[block + tree::CHILDREN + i];
        vessel parts = declared(nodes, statement);
        for part in 0..parts.len() {
            vessel name = project::name(tokens, nodes, parts[part]);
            vessel later = arena::find(&*links, arena::PENDING, name);
            vessel entry = push(&mut *scope, tree::NONE, later, statement, 0);
            arena::link(&mut *links, arena::PENDING, name, entry);
        }
        i = i - 1;
    }
    for i in 1..nodes[block + tree::COUNT] {
        vessel statement = nodes[block + tree::CHILDREN + i];
        walk_statement(tokens, nodes, &mut *rows, &mut *links, &mut *scope, statement);
        vessel parts = declared(nodes, statement);
        for part in 0..parts.len() {
            vessel name = project::name(tokens, nodes, parts[part]);
            vessel made = arena::find(&*links, arena::PENDING, name);
            arena::link(&mut *links, arena::PENDING, name, scope[made + PREVIOUS]);
            bind(tokens, nodes, &mut *rows, &mut *links, &mut *scope, name, statement, 0);
        }
    }
    vessel tail = nodes[block + tree::CHILDREN];
    if tail != tree::NONE {
        walk_expr(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[tail + tree::CHILDREN], tail);
    }
    close(&mut *links, &mut *scope, outer);
}

rite walk_statement(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], statement: int) {
    vessel sort = nodes[statement];
    if sort == tree::VESSEL || sort == tree::MUT_VESSEL || sort == tree::FOSSIL {
        walk_declaration(tokens, nodes, &mut *rows, &mut *links, &mut *scope, statement);
    } else if sort == tree::UNPACK || sort == tree::MUT_UNPACK {
        walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[statement + tree::CHILDREN + 1], statement);
        walk_expr(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[statement + tree::CHILDREN + 2], statement);
    } else if sort == tree::FOR {
        walk_expr(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[statement + tree::CHILDREN], statement);
        vessel body = nodes[statement + tree::CHILDREN + 1];
        vessel outer = open(&mut *scope);
        bind_name(tokens, nodes, &mut *rows, &mut *links, &mut *scope, statement, body);
        walk_block(tokens, nodes, &mut *rows, &mut *links, &mut *scope, body);
        close(&mut *links, &mut *scope, outer);
    } else {
        walk_parts(tokens, nodes, &mut *rows, &mut *links, &mut *scope, statement, statement);
    }
}

// The tissue and the value of a vessel or a fossil.
rite walk_declaration(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], node: int) {
    walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN], node);
    walk_expr(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN + 1], node);
}

/* ------------------------------------------------------------- expressions */

rite is_design_token(tokens: &Vec[int], nodes: &Vec[int], node: int) -> bool {
    vessel mut base = node;
    while nodes[base] == tree::FIELD_ACCESS {
        base = nodes[base + tree::CHILDREN];
    }
    return nodes[base] == tree::IDENT && tokens[nodes[base + tree::DETAIL] * project::TOKEN] == kind::TOKEN;
}

// Walk every child as an expression.
rite walk_parts(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], node: int, place: int) {
    for i in 0..nodes[node + tree::COUNT] {
        walk_expr(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN + i], place);
    }
}

rite walk_expr(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], node: int, place: int) {
    if node == tree::NONE {
        return;
    }
    vessel sort = nodes[node];
    if sort == tree::BLOCK {
        walk_block(tokens, nodes, &mut *rows, &mut *links, &mut *scope, node);
        return;
    }
    if sort == tree::CLOSURE {
        vessel outer = open(&mut *scope);
        walk_signature(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN], tree::NONE, place);
        walk_block(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN + 1]);
        close(&mut *links, &mut *scope, outer);
        return;
    }
    if sort == tree::MATCH {
        walk_expr(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN], place);
        for i in 1..nodes[node + tree::COUNT] {
            walk_arm(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN + i]);
        }
        return;
    }
    if sort == tree::FIELD_ACCESS && is_design_token(tokens, nodes, node) {
        if scope[REFUSED] == tree::NONE {
            scope[REFUSED] = place;
        }
        return;
    }
    if sort == tree::CALL {
        vessel called = nodes[node + tree::CHILDREN];
        if nodes[called] == tree::IDENT && tokens[nodes[called + tree::DETAIL] * project::TOKEN] == kind::AMBIENT {
            // The argument names a provider, not a vessel in scope.
            walk_expr(tokens, nodes, &mut *rows, &mut *links, &mut *scope, called, place);
            return;
        }
    }
    if sort == tree::IDENT || sort == tree::PATH || sort == tree::STRUCT {
        resolve(tokens, nodes, &mut *rows, &*links, &*scope, nodes[node + tree::DETAIL], place);
    }
    walk_parts(tokens, nodes, &mut *rows, &mut *links, &mut *scope, node, place);
}

rite walk_arm(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], arm: int) {
    vessel outer = open(&mut *scope);
    walk_pattern(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[arm + tree::CHILDREN], arm);
    walk_expr(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[arm + tree::CHILDREN + 1], arm);
    close(&mut *links, &mut *scope, outer);
}

// Whether a name in a pattern is a variant that the tome imports.
rite is_imported_variant(rows: &Vec[int], links: &Map[int, int], scope: &Vec[int], name: int) -> bool {
    vessel binding = arena::find(links, scope[TOME], name);
    if binding == arena::NONE || arena::find(links, arena::ACTIVE, name) != arena::NONE {
        return false;
    }
    vessel target = rows[binding + arena::TARGET];
    return target == 0 - NOTHING || target > 0 && rows[target] == arena::VARIANT;
}

rite walk_pattern(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], pattern: int, place: int) {
    vessel sort = nodes[pattern];
    if sort == tree::LITERAL_PATTERN {
        // A literal has no names in it.
        return;
    }
    if sort == tree::IDENT_PATTERN || sort == tree::BINDING {
        vessel name = project::name(tokens, nodes, pattern);
        if sort == tree::IDENT_PATTERN && (name == NOTHING || is_imported_variant(&*rows, &*links, &*scope, name)) {
            resolve(tokens, nodes, &mut *rows, &*links, &*scope, nodes[pattern + tree::DETAIL], place);
        } else {
            bind(tokens, nodes, &mut *rows, &mut *links, &mut *scope, name, place, 0);
        }
        return;
    }
    if sort == tree::VARIANT_PATTERN || sort == tree::STRUCT_PATTERN {
        resolve(tokens, nodes, &mut *rows, &*links, &*scope, nodes[pattern + tree::DETAIL], place);
    }
    for i in 0..nodes[pattern + tree::COUNT] {
        walk_pattern(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[pattern + tree::CHILDREN + i], place);
    }
}

/* ------------------------------------------------------------------- items */

rite walk_rite(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], node: int) {
    vessel outer = open(&mut *scope);
    walk_generics(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN], node);
    walk_signature(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN + 1], nodes[node + tree::CHILDREN + 2], node);
    vessel body = nodes[node + tree::CHILDREN + 3];
    if body != tree::NONE {
        walk_block(tokens, nodes, &mut *rows, &mut *links, &mut *scope, body);
    }
    close(&mut *links, &mut *scope, outer);
}

rite walk_graft(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], node: int) {
    vessel associated = nodes[node + tree::CHILDREN + 1];
    for i in 0..nodes[associated + tree::COUNT] {
        bind_name(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[associated + tree::CHILDREN + i], node);
    }
    for i in 2..nodes[node + tree::COUNT] {
        vessel item = nodes[node + tree::CHILDREN + i];
        vessel outer = open(&mut *scope);
        walk_signature(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[item + tree::CHILDREN], nodes[item + tree::CHILDREN + 1], item);
        close(&mut *links, &mut *scope, outer);
    }
}

rite walk_impl(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], node: int) {
    // The tissue comes before the graft that it implements.
    walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN + 2], node);
    walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN + 1], node);
    vessel associated = nodes[node + tree::CHILDREN + 3];
    for i in 0..nodes[associated + tree::COUNT] {
        vessel alias = nodes[associated + tree::CHILDREN + i];
        walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[alias + tree::CHILDREN + 1], alias);
    }
    for i in 0..nodes[associated + tree::COUNT] {
        vessel alias = nodes[associated + tree::CHILDREN + i];
        bind_name(tokens, nodes, &mut *rows, &mut *links, &mut *scope, alias, alias);
    }
    for i in 4..nodes[node + tree::COUNT] {
        walk_rite(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN + i]);
    }
}

// An item whose generics are in scope for all of it.
rite walk_generic_item(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], node: int) {
    vessel sort = nodes[node];
    vessel outer = open(&mut *scope);
    walk_generics(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN], node);
    if sort == tree::GRAFT {
        walk_graft(tokens, nodes, &mut *rows, &mut *links, &mut *scope, node);
    } else if sort == tree::IMPL {
        walk_impl(tokens, nodes, &mut *rows, &mut *links, &mut *scope, node);
    } else if sort == tree::TYPE_ALIAS {
        walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN + 1], node);
    } else {
        // Each field has one tissue, and each variant has any number of them.
        for i in 1..nodes[node + tree::COUNT] {
            vessel part = nodes[node + tree::CHILDREN + i];
            for j in 0..nodes[part + tree::COUNT] {
                walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[part + tree::CHILDREN + j], part);
            }
        }
    }
    close(&mut *links, &mut *scope, outer);
}

rite walk_item(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], scope: &mut Vec[int], item: int) {
    vessel mut node = item;
    while nodes[node] == tree::EXPOSE {
        node = nodes[node + tree::CHILDREN];
    }
    vessel sort = nodes[node];
    if sort == tree::RITE || sort == tree::EXTERN_C {
        walk_rite(tokens, nodes, &mut *rows, &mut *links, &mut *scope, node);
    } else if sort == tree::CULTURE {
        walk_block(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN]);
    } else if sort == tree::TISSUE || sort == tree::ENUM || sort == tree::TYPE_ALIAS || sort == tree::GRAFT || sort == tree::IMPL {
        walk_generic_item(tokens, nodes, &mut *rows, &mut *links, &mut *scope, node);
    } else if sort == tree::DERIVE_COPY {
        walk_type(tokens, nodes, &mut *rows, &mut *links, &mut *scope, nodes[node + tree::CHILDREN], item);
    } else if sort == tree::VESSEL || sort == tree::MUT_VESSEL || sort == tree::FOSSIL {
        vessel (start, _) = project::place(tokens, nodes, item);
        scope[CUTOFF] = start;
        walk_declaration(tokens, nodes, &mut *rows, &mut *links, &mut *scope, node);
        scope[CUTOFF] = -1;
    } else if sort == tree::TOKEN {
        walk_declaration(tokens, nodes, &mut *rows, &mut *links, &mut *scope, node);
        for i in 2..nodes[node + tree::COUNT] {
            vessel variant = nodes[node + tree::CHILDREN + i];
            walk_parts(tokens, nodes, &mut *rows, &mut *links, &mut *scope, variant, variant);
        }
    } else if sort == tree::SURFACE && scope[REFUSED] == tree::NONE {
        scope[REFUSED] = item;
    }
}

/// Resolve the names inside every item of a tome. The result is `NONE`, or the
/// place of the first surface or design token, which are not resolved yet.
expose rite walk(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], tome: int) -> int {
    vessel mut scope = Vec::new();
    scope.push(HEADER);
    scope.push(tome);
    scope.push(-1);
    scope.push(tree::NONE);
    vessel root = rows[tome + arena::ROOT];
    for i in 0..nodes[root + tree::COUNT] {
        walk_item(tokens, nodes, &mut *rows, &mut *links, &mut scope, nodes[root + tree::CHILDREN + i]);
    }
    return scope[REFUSED];
}
