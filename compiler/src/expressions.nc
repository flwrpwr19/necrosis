// Finds the types of statements, expressions and patterns.
//
// A type is `NONE` when it is not known, and then the reason is a lesion or a
// deferred place. `ret` is the type that a `return` must have here, or `NONE`.

graft std::collections::Map;
graft std::collections::Vec;
graft annotations;
graft arena;
graft bounds;
graft coverage;
graft facts;
graft faults;
graft kind;
graft literal;
graft names;
graft pairs;
graft project;
graft solver;
graft tree;
graft types;
graft values;
graft witness;

rite child(nodes: &Vec[int], node: int, index: int) -> int {
    return nodes[node + tree::CHILDREN + index];
}

// Find the types of the children of a node from `first` on, up to one without a type.
rite expr_list(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, first: int, span: int, ret: int, parts: &mut Vec[int]) -> bool {
    for i in first..nodes[node + tree::COUNT] {
        vessel ty = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, i), span, ret);
        if ty == types::NONE {
            return false;
        }
        parts.push(ty);
    }
    return true;
}

/// The type of an expression in this place.
expose rite expr(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    vessel ty = expr_inner(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    if ty != types::NONE {
        facts::set_note(&mut *rows, node, facts::TYPE, ty);
    }
    return ty;
}

/// The kind of type that a literal has, or `NONE` for any other node.
expose rite literal_kind(sort: int) -> int {
    if sort == tree::INT {
        return types::INT;
    } else if sort == tree::BOOL {
        return types::BOOL;
    } else if sort == tree::STR {
        return types::STR;
    } else if sort == tree::CHAR {
        return types::CHAR;
    } else if sort == tree::FLOAT {
        return types::FLOAT;
    } else if sort == tree::COLOR {
        return types::COLOR;
    } else if sort == tree::LENGTH {
        return types::LENGTH;
    } else if sort == tree::DURATION {
        return types::DURATION;
    }
    return types::NONE;
}

rite expr_inner(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    vessel sort = nodes[node];
    vessel simple = literal_kind(sort);
    if simple != types::NONE {
        return types::leaf(&*rows, simple);
    } else if sort == tree::IDENT || sort == tree::PATH {
        vessel (ty, _) = value(tokens, nodes, &mut *rows, &mut *links, node, span);
        return ty;
    } else if sort == tree::BINARY {
        return binary(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    } else if sort == tree::CALL {
        return call(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    } else if sort == tree::METHOD {
        return method_call(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    } else if sort == tree::INDEX {
        return index(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    } else if sort == tree::FIELD_ACCESS {
        vessel base = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
        if base == types::NONE {
            return types::NONE;
        }
        vessel whole = solver::normalize(&mut *rows, &mut *links, base);
        vessel plain = facts::beneath(&*rows, whole);
        return values::field_type(&mut *rows, &mut *links, plain, project::name(tokens, nodes, node), span);
    } else if sort == tree::MUT_BORROW {
        return borrow(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
    } else if sort == tree::UNARY {
        return unary(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    } else if sort == tree::BLOCK {
        return block(tokens, nodes, &mut *rows, &mut *links, node, ret);
    } else if sort == tree::IF {
        return if_value(tokens, nodes, &mut *rows, &mut *links, node, span, ret, true);
    } else if sort == tree::MATCH {
        return match_value(tokens, nodes, &mut *rows, &mut *links, node, span, ret, true);
    } else if sort == tree::TRY {
        return propagate(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    } else if sort == tree::RANGE || sort == tree::RANGE_INCLUSIVE {
        return range(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    } else if sort == tree::TUPLE {
        vessel mut parts = Vec::new();
        if !expr_list(tokens, nodes, &mut *rows, &mut *links, node, 0, span, ret, &mut parts) {
            return types::NONE;
        }
        return types::tuple(&mut *rows, &mut *links, &parts);
    } else if sort == tree::ARRAY {
        return array(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    } else if sort == tree::STRUCT {
        return construct(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    } else if sort == tree::CLOSURE {
        // Only the handler itself runs as an event.
        return closure(tokens, nodes, &mut *rows, &mut *links, node, 0);
    } else if sort == tree::RETURN_VALUE {
        vessel never = types::leaf(&*rows, types::NEVER);
        vessel actual = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
        if actual != never {
            pairs::check(&mut *rows, &mut *links, ret, actual, span, arena::NONE);
        }
        return never;
    }
    return facts::defer(&mut *rows, span);
}

rite array(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    vessel element = solver::fresh(&mut *rows);
    vessel mut complete = true;
    vessel count = nodes[node + tree::COUNT];
    for i in 0..count {
        vessel ty = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, i), span, ret);
        complete = complete && ty != types::NONE;
        pairs::check(&mut *rows, &mut *links, element, ty, span, arena::NONE);
    }
    if !complete {
        return types::NONE;
    }
    return types::array(&mut *rows, &mut *links, element, count);
}

/* ------------------------------------------------------------------- statements */

/// The type of a block, which is `never` when nothing reaches its end.
expose rite block(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, ret: int) -> int {
    facts::open_frame(&mut *rows);
    vessel mut falls_through = true;
    for i in 1..nodes[node + tree::COUNT] {
        if !statement(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, i), ret) {
            falls_through = false;
        }
    }
    vessel mut ty = types::leaf(&*rows, types::VOID);
    vessel tail = child(nodes, node, 0);
    if tail != tree::NONE {
        vessel span = facts::span_of(tokens, nodes, &mut *rows, tail);
        ty = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, tail, 0), span, ret);
    }
    facts::close_frame(&mut *rows, &mut *links);
    if falls_through {
        return ty;
    }
    return types::leaf(&*rows, types::NEVER);
}

// Whether control can go on after a statement.
rite statement(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, ret: int) -> bool {
    vessel span = facts::span_of(tokens, nodes, &mut *rows, node);
    vessel sort = nodes[node];
    vessel never = types::leaf(&*rows, types::NEVER);
    if sort == tree::EXPRESSION {
        return expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret) != never;
    } else if sort == tree::VESSEL || sort == tree::MUT_VESSEL {
        vessel_value(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    } else if sort == tree::CONTROL {
        vessel inner = child(nodes, node, 0);
        if nodes[inner] == tree::IF {
            return if_value(tokens, nodes, &mut *rows, &mut *links, inner, span, ret, false) != never;
        }
        return match_value(tokens, nodes, &mut *rows, &mut *links, inner, span, ret, false) != never;
    } else if sort == tree::RETURN {
        vessel mut actual = types::leaf(&*rows, types::VOID);
        if child(nodes, node, 0) != tree::NONE {
            actual = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
        }
        if actual != never {
            pairs::check(&mut *rows, &mut *links, ret, actual, span, arena::NONE);
        }
        return false;
    } else if sort == tree::WHILE {
        condition(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
        block(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 1), ret);
    } else if sort == tree::FOR {
        vessel iterable = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
        vessel mut item = types::NONE;
        if iterable != types::NONE {
            item = values::iterated(&mut *rows, &mut *links, iterable, span);
        }
        vessel body = child(nodes, node, 1);
        vessel place = facts::span_of(tokens, nodes, &mut *rows, body);
        facts::open_frame(&mut *rows);
        facts::bind(&mut *rows, &mut *links, project::name(tokens, nodes, node), item, place, false, 0);
        block(tokens, nodes, &mut *rows, &mut *links, body, ret);
        facts::close_frame(&mut *rows, &mut *links);
    } else if sort == tree::UNPACK || sort == tree::MUT_UNPACK {
        unpack(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    } else if sort == tree::FOSSIL {
        vessel written = child(nodes, node, 1);
        vessel expected = annotations::read(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span);
        vessel actual = expr(tokens, nodes, &mut *rows, &mut *links, written, span, ret);
        pairs::check(&mut *rows, &mut *links, expected, actual, span, arena::NONE);
        facts::bind(&mut *rows, &mut *links, project::name(tokens, nodes, node), expected, span, is_plain(nodes, written), 0);
    } else if sort == tree::BREAK && child(nodes, node, 0) != tree::NONE {
        facts::defer(&mut *rows, span);
    } else {
        return false;
    }
    return true;
}

// Whether making a value does nothing, so that each use of it can have its own type.
rite is_plain(nodes: &Vec[int], node: int) -> bool {
    vessel sort = nodes[node];
    if sort == tree::TUPLE || sort == tree::ARRAY {
        for i in 0..nodes[node + tree::COUNT] {
            if !is_plain(nodes, child(nodes, node, i)) {
                return false;
            }
        }
        return true;
    }
    return sort == tree::IDENT || sort == tree::PATH || literal_kind(sort) != types::NONE;
}

// The type that a vessel writes, or `NONE`.
rite written_type(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int) -> int {
    if node == tree::NONE {
        return types::NONE;
    }
    return annotations::read(tokens, nodes, &mut *rows, &mut *links, node, span);
}

rite vessel_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) {
    vessel annotation = child(nodes, node, 0);
    vessel init = child(nodes, node, 1);
    vessel expected = written_type(tokens, nodes, &mut *rows, &mut *links, annotation, span);
    vessel mut actual = types::NONE;
    if init != tree::NONE {
        actual = expr(tokens, nodes, &mut *rows, &mut *links, init, span, ret);
    }
    pairs::check(&mut *rows, &mut *links, expected, actual, span, arena::NONE);
    if annotation == tree::NONE && init == tree::NONE {
        facts::defer(&mut *rows, span);
    }
    vessel mut ty = expected;
    if ty == types::NONE {
        ty = actual;
    }
    vessel mut mutable = 0;
    if nodes[node] == tree::MUT_VESSEL {
        mutable = 1;
    }
    vessel general = mutable == 0 && init != tree::NONE && is_plain(nodes, init);
    facts::bind(&mut *rows, &mut *links, project::name(tokens, nodes, node), ty, span, general, mutable);
}

rite unpack(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) {
    vessel expected = written_type(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 1), span);
    vessel actual = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 2), span, ret);
    pairs::check(&mut *rows, &mut *links, expected, actual, span, arena::NONE);
    vessel mut bound = Vec::new();
    check_repeated(tokens, nodes, &mut *rows, child(nodes, node, 0), span, &mut bound);
    vessel mut ty = expected;
    if ty == types::NONE {
        ty = actual;
    }
    vessel mut mutable = 0;
    if nodes[node] == tree::MUT_UNPACK {
        mutable = 1;
    }
    unpack_parts(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), ty, span, mutable);
}

rite has(found: &Vec[int], name: int) -> bool {
    for i in 0..found.len() {
        if found[i] == name {
            return true;
        }
    }
    return false;
}

rite check_repeated(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], pattern: int, span: int, bound: &mut Vec[int]) {
    if nodes[pattern] == tree::BINDING {
        vessel name = project::name(tokens, nodes, pattern);
        if has(&*bound, name) {
            facts::refuse(&mut *rows, span, faults::DUPLICATE_BINDING, name, 0, arena::NONE);
        }
        bound.push(name);
        return;
    }
    for i in 0..nodes[pattern + tree::COUNT] {
        check_repeated(tokens, nodes, &mut *rows, child(nodes, pattern, i), span, &mut *bound);
    }
}

rite bind_all(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], pattern: int, span: int, mutable: int) {
    if nodes[pattern] == tree::BINDING {
        facts::bind(&mut *rows, &mut *links, project::name(tokens, nodes, pattern), types::NONE, span, false, mutable);
        return;
    }
    for i in 0..nodes[pattern + tree::COUNT] {
        bind_all(tokens, nodes, &mut *rows, &mut *links, child(nodes, pattern, i), span, mutable);
    }
}

rite unpack_parts(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], pattern: int, ty: int, span: int, mutable: int) {
    if nodes[pattern] == tree::BINDING {
        facts::bind(&mut *rows, &mut *links, project::name(tokens, nodes, pattern), ty, span, false, mutable);
        return;
    }
    if nodes[pattern] != tree::TUPLE_PATTERN {
        return;
    }
    vessel count = nodes[pattern + tree::COUNT];
    if ty != types::NONE {
        vessel found = solver::normalize(&mut *rows, &mut *links, ty);
        vessel kind = rows[found];
        if kind != types::VAR && (kind != types::VOID || count != 0) && (kind != types::TUPLE || rows[found + types::COUNT] != count) {
            facts::refuse(&mut *rows, span, faults::NOT_PARTS, found, count, arena::NONE);
            bind_all(tokens, nodes, &mut *rows, &mut *links, pattern, span, mutable);
            return;
        }
    }
    vessel mut members = Vec::new();
    for _ in 0..count {
        members.push(solver::fresh(&mut *rows));
    }
    vessel shape = types::tuple(&mut *rows, &mut *links, &members);
    vessel agrees = pairs::check(&mut *rows, &mut *links, ty, shape, span, arena::NONE);
    for i in 0..count {
        vessel mut member = types::NONE;
        if agrees {
            member = members[i];
        }
        unpack_parts(tokens, nodes, &mut *rows, &mut *links, child(nodes, pattern, i), member, span, mutable);
    }
}

rite condition(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> bool {
    vessel ty = expr(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    vessel expected = types::leaf(&*rows, types::BOOL);
    return pairs::check(&mut *rows, &mut *links, expected, ty, span, arena::NONE);
}

// The type of an `if`. An `if` that nothing uses is `void`, unless it never ends.
rite if_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int, used: bool) -> int {
    vessel holds = condition(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
    vessel then = block(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 1), ret);
    vessel branch = child(nodes, node, 2);
    vessel nothing = types::leaf(&*rows, types::VOID);
    vessel mut otherwise = nothing;
    if branch != tree::NONE {
        if nodes[branch] == tree::IF {
            otherwise = if_value(tokens, nodes, &mut *rows, &mut *links, branch, span, ret, used);
        } else {
            otherwise = expr(tokens, nodes, &mut *rows, &mut *links, branch, span, ret);
        }
    }
    vessel never = types::leaf(&*rows, types::NEVER);
    if then == types::NONE || otherwise == types::NONE {
        return types::NONE;
    } else if then == never && otherwise == never {
        return never;
    } else if !used {
        return nothing;
    } else if !holds {
        return types::NONE;
    } else if then == never {
        return otherwise;
    } else if otherwise == never || pairs::check(&mut *rows, &mut *links, then, otherwise, span, arena::NONE) {
        return then;
    }
    return types::NONE;
}

rite is_assignment(tokens: &Vec[int], nodes: &Vec[int], node: int) -> bool {
    return nodes[node] == tree::BINARY && project::is_kind(tokens, nodes[node + tree::DETAIL], kind::ASSIGN);
}

// The type of a closure, whose body runs as an event or not.
rite closure(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, in_event: int) -> int {
    vessel params = child(nodes, node, 0);
    vessel body = child(nodes, node, 1);
    vessel mut parts = Vec::new();
    if !annotations::parameters(tokens, nodes, &mut *rows, &mut *links, params, &mut parts) {
        return types::NONE;
    }
    vessel result = solver::fresh(&mut *rows);
    vessel outer = rows[arena::IN_EVENT];
    rows[arena::IN_EVENT] = in_event;
    facts::open_frame(&mut *rows);
    bind_parameters(tokens, nodes, &mut *rows, &mut *links, params, &parts);
    vessel mut tail = block(tokens, nodes, &mut *rows, &mut *links, body, result);
    facts::close_frame(&mut *rows, &mut *links);
    rows[arena::IN_EVENT] = outer;
    if tail == types::NONE {
        return types::NONE;
    }
    // A handler can end with a write to a pulse that has no semicolon.
    vessel last = child(nodes, body, 0);
    if in_event == 1 && last != tree::NONE && is_assignment(tokens, nodes, child(nodes, last, 0)) {
        tail = types::leaf(&*rows, types::VOID);
    }
    vessel span = facts::span_of(tokens, nodes, &mut *rows, body);
    if tail != types::leaf(&*rows, types::NEVER) && !pairs::check(&mut *rows, &mut *links, result, tail, span, arena::NONE) {
        return types::NONE;
    }
    parts.push(result);
    return types::make(&mut *rows, &mut *links, types::FUNCTION, 0, 0, &parts);
}

/// Bring parameters into scope with the first of these types.
expose rite bind_parameters(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], params: int, parts: &Vec[int]) {
    for i in 0..nodes[params + tree::COUNT] {
        vessel param = child(nodes, params, i);
        vessel span = facts::span_of(tokens, nodes, &mut *rows, param);
        facts::bind(&mut *rows, &mut *links, project::name(tokens, nodes, param), parts[i], span, false, 0);
    }
}

/* ------------------------------------------------------------------------ names */

// The type of one use of a name or a path, and what declares it.
rite value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int) -> (int, int) {
    if nodes[node] == tree::IDENT {
        vessel local = facts::find_local(&*links, project::name(tokens, nodes, node));
        if local != arena::NONE {
            vessel scheme = rows[local + facts::LOCAL_TYPE];
            if scheme == types::NONE {
                return (types::NONE, arena::NONE);
            }
            return (solver::instantiate(&mut *rows, &mut *links, scheme), rows[local + facts::LOCAL_SPAN]);
        }
    }
    vessel target = facts::target(tokens, &*rows, &*links, nodes[node + tree::DETAIL], span);
    if target < 0 {
        return (values::builtin(&mut *rows, &mut *links, 0 - target, span), arena::NONE);
    } else if target != arena::NONE && rows[target] == arena::VARIANT {
        return (values::variant(&mut *rows, &mut *links, target, span), target);
    } else if target != arena::NONE && rows[target] == arena::SYMBOL {
        return (values::item(&mut *rows, &mut *links, target, span), target);
    }
    return (facts::defer(&mut *rows, span), arena::NONE);
}

rite is_named(nodes: &Vec[int], node: int) -> bool {
    return nodes[node] == tree::IDENT || nodes[node] == tree::PATH;
}

/* ------------------------------------------------------------------------ calls */

rite call(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    vessel callee = child(nodes, node, 0);
    vessel mut target = arena::NONE;
    if is_named(nodes, callee) {
        target = facts::target(tokens, &*rows, &*links, nodes[callee + tree::DETAIL], span);
    }
    if target == 0 - names::UI_SHOW {
        return show_surface(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    } else if target == 0 - names::FORMAT {
        return format(tokens, nodes, &mut *rows, &mut *links, node, types::STR, span, ret);
    } else if target == 0 - names::PANIC && nodes[node + tree::COUNT] > 2 {
        return format(tokens, nodes, &mut *rows, &mut *links, node, types::NEVER, span, ret);
    }
    vessel mut callable = types::NONE;
    vessel mut origin = arena::NONE;
    if is_named(nodes, callee) {
        vessel (ty, declared) = value(tokens, nodes, &mut *rows, &mut *links, callee, span);
        callable = ty;
        origin = declared;
    } else {
        callable = expr(tokens, nodes, &mut *rows, &mut *links, callee, span, ret);
    }
    vessel mut arguments = Vec::new();
    for i in 1..nodes[node + tree::COUNT] {
        vessel argument = child(nodes, node, i);
        vessel mut ty = types::NONE;
        if target == 0 - names::UI_SPAWN && nodes[argument] == tree::CLOSURE {
            ty = closure(tokens, nodes, &mut *rows, &mut *links, argument, 1);
        } else {
            ty = expr(tokens, nodes, &mut *rows, &mut *links, argument, span, ret);
        }
        if ty == types::NONE {
            return types::NONE;
        }
        arguments.push(ty);
    }
    if callable == types::NONE {
        return types::NONE;
    }
    return pairs::call(&mut *rows, &mut *links, callable, &arguments, span, origin);
}

rite show_surface(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    vessel mut arguments = Vec::new();
    if !expr_list(tokens, nodes, &mut *rows, &mut *links, node, 1, span, ret, &mut arguments) {
        return types::NONE;
    }
    vessel shown = types::leaf(&*rows, types::SURFACE);
    if arguments.len() == 1 {
        vessel ty = solver::normalize(&mut *rows, &mut *links, arguments[0]);
        if rows[ty] == types::FUNCTION && rows[ty + types::COUNT] == 1 && rows[ty + types::PARTS] == shown {
            arguments[0] = shown;
        }
    }
    vessel nothing = types::leaf(&*rows, types::VOID);
    vessel signature = types::two(&mut *rows, &mut *links, types::FUNCTION, shown, nothing);
    return pairs::call(&mut *rows, &mut *links, signature, &arguments, span, arena::NONE);
}

// The type of a call that takes a template, which is `never` when an argument is.
rite format(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, output: int, span: int, ret: int) -> int {
    vessel count = nodes[node + tree::COUNT] - 2;
    if count < 0 || nodes[child(nodes, node, 1)] != tree::STR {
        return facts::refuse(&mut *rows, span, faults::NO_TEMPLATE, 0, 0, arena::NONE);
    }
    vessel template = child(nodes, node, 1);
    vessel placeholders = facts::note(&*rows, template, facts::MARK);
    if placeholders == literal::BAD_OPENING {
        return facts::refuse(&mut *rows, span, faults::OPENING_BRACE, 0, 0, arena::NONE);
    } else if placeholders == literal::BAD_CLOSING {
        return facts::refuse(&mut *rows, span, faults::CLOSING_BRACE, 0, 0, arena::NONE);
    } else if placeholders != count {
        return facts::refuse(&mut *rows, span, faults::PLACEHOLDERS, placeholders, count, arena::NONE);
    }
    expr(tokens, nodes, &mut *rows, &mut *links, template, span, ret);
    vessel mut kind = output;
    for i in 0..count {
        vessel ty = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, i + 2), span, ret);
        if ty == types::NONE {
            return types::NONE;
        }
        vessel found = solver::normalize(&mut *rows, &mut *links, ty);
        if rows[found] == types::NEVER {
            kind = types::NEVER;
        } else if rows[found] != types::INT && rows[found] != types::BOOL && rows[found] != types::STR {
            return facts::refuse(&mut *rows, span, faults::FORMAT_ARGUMENT, found, 0, arena::NONE);
        }
    }
    return types::leaf(&*rows, kind);
}

// Ask for the bounds of the generics of a method, in the order they are declared.
rite owe_method_bounds(rows: &mut Vec[int], links: &mut Map[int, int], method: int, swaps: &Vec[int], span: int) {
    vessel mut last = 0;
    vessel mut found = true;
    while found {
        found = false;
        vessel mut next = 0;
        for i in 0..swaps.len() / 2 {
            vessel owner = rows[swaps[i * 2] + types::DETAIL];
            if owner > last && facts::same_place(&*rows, owner, method) && (!found || owner < rows[swaps[next * 2] + types::DETAIL]) {
                next = i;
                found = true;
            }
        }
        if found {
            last = rows[swaps[next * 2] + types::DETAIL];
            vessel bound = bounds::bound_of(&*links, last, rows[last + arena::NAME]);
            if bound != arena::NONE {
                vessel needed = types::substitute(&mut *rows, &mut *links, bound, swaps);
                facts::owe(&mut *rows, arena::OBLIGATIONS, arena::OBLIGATION, span, swaps[next * 2 + 1], needed);
            }
        }
    }
}

rite method_call(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    vessel name = project::name(tokens, nodes, node);
    vessel (original, outer_access, origin) = place_base(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
    vessel mut arguments = Vec::new();
    vessel complete = expr_list(tokens, nodes, &mut *rows, &mut *links, node, 1, span, ret, &mut arguments);
    if original == types::NONE {
        return types::NONE;
    }
    vessel (receiver, access) = dereferenced(&*rows, original, outer_access);
    vessel (signature, changes) = values::builtin_method(&mut *rows, &mut *links, receiver, name);
    // A program's own method on a number comes before the built-in one.
    vessel is_number = rows[receiver] == types::INT || rows[receiver] == types::FLOAT;
    if signature != types::NONE && !(is_number && bounds::has_graft_method(&mut *rows, &mut *links, receiver, name)) {
        if changes && access != MUTABLE {
            return facts::refuse(&mut *rows, span, faults::MUTABLE_RECEIVER, name, 0, origin);
        }
        if !complete {
            return types::NONE;
        }
        vessel result = pairs::call(&mut *rows, &mut *links, signature, &arguments, span, arena::NONE);
        vessel mut mode = facts::SHARED;
        if changes {
            mode = facts::MUTABLE;
        }
        if result != types::NONE {
            facts::add_call(&mut *rows, span, name, receiver, mode, result);
        }
        return result;
    }

    vessel mut swaps = Vec::new();
    vessel method = bounds::method(&mut *rows, &mut *links, receiver, name, span, &mut swaps);
    if method == arena::NONE {
        return types::NONE;
    }
    vessel declared = rows[method + bounds::SIGNATURE];
    vessel own = rows[declared + types::PARTS];
    vessel mut actual = Vec::new();
    vessel mut mode = facts::BY_VALUE;
    if rows[own] == types::REF {
        vessel mutable = rows[own + types::DETAIL];
        mode = facts::SHARED + mutable;
        if mutable == 1 && access != MUTABLE {
            vessel mut place = origin;
            if place == arena::NONE {
                place = method;
            }
            return facts::refuse(&mut *rows, span, faults::MUTABLE_RECEIVER, name, 0, place);
        }
        actual.push(types::reference(&mut *rows, &mut *links, receiver, mutable));
    } else {
        actual.push(original);
    }
    if !complete {
        return types::NONE;
    }
    for i in 0..arguments.len() {
        actual.push(arguments[i]);
    }
    bounds::open_generics(&mut *rows, declared, method, &mut swaps);
    vessel used = types::substitute(&mut *rows, &mut *links, declared, &swaps);
    vessel result = pairs::call(&mut *rows, &mut *links, used, &actual, span, method);
    if result == types::NONE {
        return types::NONE;
    }
    facts::set_note(&mut *rows, node, facts::TARGET, method);
    if rows[receiver] == types::PARAMETER {
        vessel bound = bounds::bound_of(&*links, rows[receiver + types::DETAIL], rows[receiver + types::NAME]);
        if bound != arena::NONE && rows[bound] == types::GRAFT_BOUND {
            facts::set_note(&mut *rows, node, facts::GRAFT, bound);
        }
    }
    owe_method_bounds(&mut *rows, &mut *links, method, &swaps, span);
    facts::add_call(&mut *rows, span, name, receiver, mode, result);
    return result;
}

/* ----------------------------------------------------------------------- places */

// How a place can be used.
fossil IMMUTABLE: int = 0;
fossil MUTABLE: int = 1;
fossil SHARED: int = 2;

rite through(access: int, mutable: int) -> int {
    if mutable == 1 && access != SHARED {
        return MUTABLE;
    }
    return SHARED;
}

// The type below every reference and owner, and how it can be used.
rite dereferenced(rows: &Vec[int], ty: int, access: int) -> (int, int) {
    vessel mut inner = ty;
    vessel mut found = access;
    while rows[inner] == types::REF || rows[inner] == types::OWNED {
        if rows[inner] == types::REF {
            found = through(found, rows[inner + types::DETAIL]);
        }
        inner = rows[inner + types::PARTS];
    }
    return (inner, found);
}

rite is_dereference(tokens: &Vec[int], nodes: &Vec[int], node: int) -> bool {
    return nodes[node] == tree::UNARY && project::is_kind(tokens, nodes[node + tree::DETAIL], kind::STAR);
}

rite is_place(tokens: &Vec[int], nodes: &Vec[int], node: int) -> bool {
    return is_named(nodes, node) || nodes[node] == tree::FIELD_ACCESS || nodes[node] == tree::INDEX || is_dereference(tokens, nodes, node);
}

// A place: its type or `NONE`, how it can be used, and what declares it.
rite place(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> (int, int, int) {
    if is_named(nodes, node) {
        return named_place(tokens, nodes, &mut *rows, &mut *links, node, span);
    }
    vessel (ty, access, origin) = place_base(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
    if nodes[node] == tree::INDEX {
        vessel chosen = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 1), span, ret);
        if ty == types::NONE || chosen == types::NONE {
            return (types::NONE, IMMUTABLE, arena::NONE);
        }
        vessel (base, inner_access) = dereferenced(&*rows, ty, access);
        return (values::element(&mut *rows, &mut *links, base, chosen, span), inner_access, origin);
    }
    if ty == types::NONE {
        return (types::NONE, IMMUTABLE, arena::NONE);
    }
    if nodes[node] == tree::FIELD_ACCESS {
        vessel (base, inner_access) = dereferenced(&*rows, ty, access);
        return (values::field_type(&mut *rows, &mut *links, base, project::name(tokens, nodes, node), span), inner_access, origin);
    }
    if rows[ty] == types::REF {
        return (rows[ty + types::PARTS], through(access, rows[ty + types::DETAIL]), origin);
    } else if rows[ty] == types::OWNED {
        return (rows[ty + types::PARTS], access, origin);
    } else if rows[ty] == types::VAR {
        return (facts::defer(&mut *rows, span), access, origin);
    }
    return (facts::refuse(&mut *rows, span, faults::NOT_REFERENCE, ty, 0, origin), access, origin);
}

// A place that something is taken from. Any other value is an immutable one.
rite place_base(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> (int, int, int) {
    vessel mut ty = types::NONE;
    vessel mut access = IMMUTABLE;
    vessel mut origin = arena::NONE;
    if is_place(tokens, nodes, node) {
        vessel (found, found_access, found_origin) = place(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
        ty = found;
        access = found_access;
        origin = found_origin;
    } else {
        ty = expr(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    }
    if ty != types::NONE {
        ty = solver::normalize(&mut *rows, &mut *links, ty);
        facts::set_note(&mut *rows, node, facts::TYPE, ty);
    }
    return (ty, access, origin);
}

rite named_place(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int) -> (int, int, int) {
    vessel mut access = IMMUTABLE;
    vessel mut local = arena::NONE;
    if nodes[node] == tree::IDENT {
        local = facts::find_local(&*links, project::name(tokens, nodes, node));
    }
    if local != arena::NONE {
        access = rows[local + facts::LOCAL_MUTABLE];
    } else {
        vessel target = facts::target(tokens, &*rows, &*links, nodes[node + tree::DETAIL], span);
        if target > 0 && rows[target] == arena::SYMBOL && rows[target + arena::SORT] == tree::VESSEL && nodes[rows[target + arena::NODE]] == tree::MUT_VESSEL {
            access = MUTABLE;
        }
    }
    vessel (ty, origin) = value(tokens, nodes, &mut *rows, &mut *links, node, span);
    return (ty, access, origin);
}

rite assign(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    vessel left = child(nodes, node, 0);
    vessel actual = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 1), span, ret);
    if !is_place(tokens, nodes, left) {
        return facts::refuse(&mut *rows, span, faults::NOT_A_VESSEL, 0, 0, arena::NONE);
    }
    vessel (ty, access, origin) = place(tokens, nodes, &mut *rows, &mut *links, left, span, ret);
    if ty == types::NONE {
        return types::NONE;
    }
    vessel plain = solver::normalize(&mut *rows, &mut *links, ty);
    vessel mut destination = ty;
    if rows[plain] == types::PULSE {
        if rows[arena::IN_EVENT] == 0 {
            return facts::refuse(&mut *rows, span, faults::PULSE_WRITE, 0, 0, origin);
        }
        destination = rows[plain + types::PARTS];
    } else if access != MUTABLE {
        if is_named(nodes, left) {
            return facts::refuse(&mut *rows, span, faults::IMMUTABLE_NAME, nodes[left + tree::DETAIL], 0, origin);
        } else if access == SHARED {
            return facts::refuse(&mut *rows, span, faults::SHARED_PLACE, 0, 0, origin);
        }
        return facts::refuse(&mut *rows, span, faults::IMMUTABLE_PLACE, 0, 0, origin);
    } else if rows[plain] == types::SLICE {
        return facts::refuse(&mut *rows, span, faults::WHOLE_SLICE, 0, 0, origin);
    }
    if !pairs::check(&mut *rows, &mut *links, destination, actual, span, origin) {
        return types::NONE;
    }
    return destination;
}

rite borrow(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    if !is_place(tokens, nodes, node) {
        return facts::refuse(&mut *rows, span, faults::BORROWED_VALUE, 0, 0, arena::NONE);
    }
    vessel (ty, access, origin) = place(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    if ty == types::NONE {
        return types::NONE;
    }
    if access != MUTABLE {
        return facts::refuse(&mut *rows, span, faults::BORROWED_IMMUTABLE, 0, 0, origin);
    }
    return types::reference(&mut *rows, &mut *links, ty, 1);
}

/* -------------------------------------------------------------------- operators */

rite unary(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    vessel operator = nodes[node + tree::DETAIL];
    vessel ty = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
    if ty == types::NONE {
        return types::NONE;
    }
    if project::is_kind(tokens, operator, kind::AMP) {
        return types::reference(&mut *rows, &mut *links, ty, 0);
    } else if project::is_kind(tokens, operator, kind::TILDE) {
        return types::one(&mut *rows, &mut *links, types::OWNED, ty);
    } else if project::is_kind(tokens, operator, kind::BANG) {
        vessel expected = types::leaf(&*rows, types::BOOL);
        if pairs::check(&mut *rows, &mut *links, expected, ty, span, arena::NONE) {
            return expected;
        }
        return types::NONE;
    } else if project::is_kind(tokens, operator, kind::MINUS) {
        vessel operand = pairs::pulse_value(&mut *rows, &mut *links, ty);
        vessel plain = solver::normalize(&mut *rows, &mut *links, operand);
        vessel valid = bounds::is_numeric(rows[plain]);
        if !is_operand(&mut *rows, plain, valid, faults::NEGATION, span) {
            return types::NONE;
        }
        return operand;
    }
    vessel plain = solver::normalize(&mut *rows, &mut *links, ty);
    if rows[plain] == types::REF || rows[plain] == types::OWNED {
        return rows[plain + types::PARTS];
    } else if rows[plain] == types::VAR {
        return facts::defer(&mut *rows, span);
    }
    return facts::refuse(&mut *rows, span, faults::NOT_REFERENCE, plain, 0, arena::NONE);
}

// Whether an operator can take a type, or else the reason is reported.
rite is_operand(rows: &mut Vec[int], ty: int, valid: bool, fault: int, span: int) -> bool {
    if valid {
        return true;
    }
    if rows[ty] == types::VAR {
        facts::defer(&mut *rows, span);
    } else {
        facts::refuse(&mut *rows, span, fault, ty, 0, arena::NONE);
    }
    return false;
}

rite binary(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    vessel operator = 0 - project::name_at(tokens, nodes[node + tree::DETAIL]);
    if operator == kind::ASSIGN {
        return assign(tokens, nodes, &mut *rows, &mut *links, node, span, ret);
    }
    vessel first = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
    vessel second = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 1), span, ret);
    if first == types::NONE || second == types::NONE {
        return types::NONE;
    }
    vessel left = pairs::pulse_value(&mut *rows, &mut *links, first);
    vessel right = pairs::pulse_value(&mut *rows, &mut *links, second);
    vessel truth = types::leaf(&*rows, types::BOOL);
    if operator == kind::AND_AND || operator == kind::OR_OR {
        vessel left_holds = pairs::check(&mut *rows, &mut *links, truth, left, span, arena::NONE);
        vessel right_holds = pairs::check(&mut *rows, &mut *links, truth, right, span, arena::NONE);
        if left_holds && right_holds {
            return truth;
        }
        return types::NONE;
    }

    vessel left_plain = solver::normalize(&mut *rows, &mut *links, left);
    vessel right_plain = solver::normalize(&mut *rows, &mut *links, right);
    if rows[left_plain] == types::VAR && rows[right_plain] == types::VAR {
        return facts::defer(&mut *rows, span);
    }
    if !takes(&mut *rows, &mut *links, operator, left_plain, span) || !takes(&mut *rows, &mut *links, operator, right_plain, span) {
        return types::NONE;
    }
    if !pairs::check(&mut *rows, &mut *links, left, right, span, arena::NONE) {
        return types::NONE;
    }
    if operator >= kind::EQ && operator <= kind::GE {
        return truth;
    }
    return left;
}

// Whether a binary operator can take a type. A variable can still become one.
rite takes(rows: &mut Vec[int], links: &mut Map[int, int], operator: int, ty: int, span: int) -> bool {
    vessel sort = rows[ty];
    if sort == types::VAR {
        return true;
    }
    if operator == kind::PLUS_PLUS {
        return is_operand(&mut *rows, ty, sort == types::STR || sort == types::VEC, faults::CONCATENATION, span);
    } else if operator == kind::AMP || operator >= kind::PIPE && operator <= kind::SHR {
        return is_operand(&mut *rows, ty, sort == types::INT, faults::ARITHMETIC, span);
    } else if operator < kind::EQ || operator > kind::GE {
        return is_operand(&mut *rows, ty, bounds::is_numeric(sort), faults::ARITHMETIC, span);
    }
    vessel mut name = names::ORD;
    vessel mut fault = faults::ORDERING;
    if operator == kind::EQ || operator == kind::NEQ {
        name = names::EQ;
        fault = faults::EQUALITY;
    }
    vessel needed = bounds::builtin(&mut *rows, &mut *links, name);
    vessel supported = bounds::supports(&mut *rows, &mut *links, ty, needed);
    return is_operand(&mut *rows, ty, supported, fault, span);
}

rite range(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    vessel int_type = types::leaf(&*rows, types::INT);
    vessel start = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
    vessel end = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 1), span, ret);
    vessel starts = pairs::check(&mut *rows, &mut *links, int_type, start, span, arena::NONE);
    vessel ends = pairs::check(&mut *rows, &mut *links, int_type, end, span, arena::NONE);
    if starts && ends {
        return types::one(&mut *rows, &mut *links, types::RANGE, int_type);
    }
    return types::NONE;
}

rite index(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    vessel base = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
    vessel chosen = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 1), span, ret);
    if base == types::NONE || chosen == types::NONE {
        return types::NONE;
    }
    vessel whole = solver::normalize(&mut *rows, &mut *links, base);
    vessel plain = facts::beneath(&*rows, whole);
    return values::element(&mut *rows, &mut *links, plain, chosen, span);
}

rite propagate(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    vessel ty = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
    if ty == types::NONE {
        return types::NONE;
    }
    vessel plain = solver::normalize(&mut *rows, &mut *links, ty);
    vessel mut returned = types::NONE;
    if rows[plain] == types::OPTION {
        vessel any = solver::fresh(&mut *rows);
        returned = types::one(&mut *rows, &mut *links, types::OPTION, any);
    } else if rows[plain] == types::RESULT {
        vessel any = solver::fresh(&mut *rows);
        vessel error = rows[plain + types::PARTS + 1];
        returned = types::two(&mut *rows, &mut *links, types::RESULT, any, error);
    } else if rows[plain] == types::VAR {
        return facts::defer(&mut *rows, span);
    } else {
        return facts::refuse(&mut *rows, span, faults::NOT_PROPAGATED, plain, 0, arena::NONE);
    }
    if ret == types::NONE {
        return facts::refuse(&mut *rows, span, faults::NOWHERE_TO_RETURN, 0, 0, arena::NONE);
    }
    if !pairs::check(&mut *rows, &mut *links, ret, returned, span, arena::NONE) {
        return types::NONE;
    }
    return rows[plain + types::PARTS];
}

/* ---------------------------------------------------------------------- tissues */

rite construct(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int) -> int {
    vessel words = nodes[node + tree::DETAIL];
    vessel symbol = facts::target(tokens, &*rows, &*links, words, span);
    if symbol <= 0 || rows[symbol] != arena::SYMBOL {
        return facts::defer(&mut *rows, span);
    }
    if rows[symbol + arena::SORT] != tree::TISSUE {
        return facts::refuse(&mut *rows, span, faults::NOT_RECORD, words, 0, symbol);
    }
    if rows[symbol + arena::KNOWN] == 0 {
        return facts::defer(&mut *rows, span);
    }
    vessel arguments = facts::fresh_arguments(&mut *rows, symbol);
    vessel ty = types::make(&mut *rows, &mut *links, types::NAMED, symbol, 0, &arguments);
    vessel swaps = facts::generic_swaps(&mut *rows, &mut *links, symbol, &arguments);
    vessel mut given = Vec::new();
    vessel mut valid = true;
    for i in 0..nodes[node + tree::COUNT] {
        vessel entry = child(nodes, node, i);
        vessel name = project::name(tokens, nodes, entry);
        vessel actual = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, entry, 0), span, ret);
        vessel field = values::field(&mut *rows, &*links, symbol, name, span);
        if has(&given, name) {
            facts::refuse(&mut *rows, span, faults::REPEATED_VALUE, name, 0, field);
            valid = false;
        } else if field == arena::NONE {
            valid = false;
        } else {
            vessel written = rows[field + values::FIELD_TYPE];
            vessel expected = types::substitute(&mut *rows, &mut *links, written, &swaps);
            if !pairs::check(&mut *rows, &mut *links, expected, actual, span, field) {
                valid = false;
            }
        }
        given.push(name);
    }
    vessel fields = facts::by_name(&*rows, symbol + arena::FIELDS);
    for i in 0..fields.len() {
        vessel name = rows[fields[i] + arena::NAME];
        if !has(&given, name) {
            facts::refuse(&mut *rows, span, faults::MISSING_FIELD, name, words, fields[i]);
            valid = false;
        }
    }
    if !valid {
        return types::NONE;
    }
    return ty;
}

/* --------------------------------------------------------------------- patterns */

// The variant that a name in a pattern means, or `NONE` when it binds.
rite named_variant(tokens: &Vec[int], nodes: &Vec[int], rows: &Vec[int], links: &Map[int, int], pattern: int, span: int) -> int {
    if nodes[pattern] != tree::IDENT_PATTERN {
        return arena::NONE;
    }
    vessel target = facts::target(tokens, rows, links, nodes[pattern + tree::DETAIL], span);
    if target == 0 - names::NOTHING || target > 0 && rows[target] == arena::VARIANT {
        return target;
    }
    return arena::NONE;
}

// Check a pattern and bind its names. The type can be `NONE`, and then so are those
// of the names. The result is whether all of it fits.
rite pattern(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, expected: int, span: int) -> bool {
    vessel sort = nodes[node];
    if sort == tree::WILDCARD {
        return expected != types::NONE;
    } else if sort == tree::IDENT_PATTERN || sort == tree::BINDING {
        if named_variant(tokens, nodes, &*rows, &*links, node, span) != arena::NONE {
            return variant_pattern(tokens, nodes, &mut *rows, &mut *links, node, expected, span);
        }
        vessel name = project::name(tokens, nodes, node);
        if facts::is_bound(&*rows, &*links, name) {
            facts::refuse(&mut *rows, span, faults::DUPLICATE_BINDING, name, 0, arena::NONE);
            return false;
        }
        facts::bind(&mut *rows, &mut *links, name, expected, span, false, 0);
        return expected != types::NONE;
    } else if sort == tree::LITERAL_PATTERN {
        vessel ty = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, types::NONE);
        return pairs::check(&mut *rows, &mut *links, expected, ty, span, arena::NONE);
    } else if sort == tree::STRUCT_PATTERN {
        return struct_pattern(tokens, nodes, &mut *rows, &mut *links, node, expected, span);
    } else if sort == tree::VARIANT_PATTERN {
        return variant_pattern(tokens, nodes, &mut *rows, &mut *links, node, expected, span);
    }
    vessel mut members = Vec::new();
    for _ in 0..nodes[node + tree::COUNT] {
        members.push(solver::fresh(&mut *rows));
    }
    vessel shape = types::tuple(&mut *rows, &mut *links, &members);
    vessel agrees = pairs::check(&mut *rows, &mut *links, expected, shape, span, arena::NONE);
    return pattern_parts(tokens, nodes, &mut *rows, &mut *links, node, &members, agrees, span);
}

// Check the patterns inside of a node against as many types, if the node itself fits.
rite pattern_parts(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, members: &Vec[int], agrees: bool, span: int) -> bool {
    vessel mut valid = agrees;
    for i in 0..nodes[node + tree::COUNT] {
        vessel mut member = types::NONE;
        if agrees {
            member = members[i];
        }
        if !pattern(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, i), member, span) {
            valid = false;
        }
    }
    return valid;
}

rite struct_pattern(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, expected: int, span: int) -> bool {
    vessel words = nodes[node + tree::DETAIL];
    vessel symbol = facts::target(tokens, &*rows, &*links, words, span);
    if symbol <= 0 || rows[symbol] != arena::SYMBOL {
        return false;
    }
    if rows[symbol + arena::SORT] != tree::TISSUE {
        facts::refuse(&mut *rows, span, faults::NOT_RECORD, words, 0, arena::NONE);
        return false;
    }
    vessel arguments = facts::fresh_arguments(&mut *rows, symbol);
    if rows[symbol + arena::KNOWN] == 0 {
        facts::defer(&mut *rows, span);
        return false;
    }
    vessel swaps = facts::generic_swaps(&mut *rows, &mut *links, symbol, &arguments);
    vessel shape = types::make(&mut *rows, &mut *links, types::NAMED, symbol, 0, &arguments);
    vessel agrees = pairs::check(&mut *rows, &mut *links, expected, shape, span, arena::NONE);
    vessel mut valid = agrees;
    vessel mut seen = Vec::new();
    for i in 0..nodes[node + tree::COUNT] {
        vessel entry = child(nodes, node, i);
        vessel name = project::name(tokens, nodes, entry);
        if has(&seen, name) {
            facts::refuse(&mut *rows, span, faults::REPEATED_PATTERN, name, 0, arena::NONE);
            valid = false;
            continue;
        }
        seen.push(name);
        vessel field = arena::find(&*links, symbol + arena::FIELDS_OF, name);
        vessel mut member = types::NONE;
        if field == arena::NONE {
            facts::refuse(&mut *rows, span, faults::UNKNOWN_PATTERN, name, 0, arena::NONE);
        } else if agrees {
            vessel written = rows[field + values::FIELD_TYPE];
            member = types::substitute(&mut *rows, &mut *links, written, &swaps);
        }
        if !pattern(tokens, nodes, &mut *rows, &mut *links, child(nodes, entry, 0), member, span) {
            valid = false;
        }
    }
    return valid;
}

rite variant_pattern(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, expected: int, span: int) -> bool {
    vessel words = nodes[node + tree::DETAIL];
    vessel target = facts::target(tokens, &*rows, &*links, words, span);
    vessel mut ty = types::NONE;
    if target == 0 - names::SOME || target == 0 - names::NOTHING || target == 0 - names::OK || target == 0 - names::ERR {
        ty = values::builtin_variant(&mut *rows, &mut *links, 0 - target);
    } else if target > 0 && rows[target] == arena::VARIANT {
        ty = values::variant(&mut *rows, &mut *links, target, span);
    } else {
        facts::defer(&mut *rows, span);
    }
    vessel count = nodes[node + tree::COUNT];
    if ty != types::NONE {
        vessel mut members = Vec::new();
        vessel mut output = ty;
        if rows[ty] == types::FUNCTION {
            members = facts::parts_of(&*rows, ty);
            output = match members.pop() {
                Some(last) => last,
                None => ty,
            };
        }
        if members.len() == count {
            vessel agrees = pairs::check(&mut *rows, &mut *links, expected, output, span, arena::NONE);
            return pattern_parts(tokens, nodes, &mut *rows, &mut *links, node, &members, agrees, span);
        }
        vessel mut fault = faults::PAYLOADS;
        if members.len() == 0 {
            fault = faults::NO_PAYLOAD;
        } else if members.len() == 1 {
            fault = faults::ONE_PAYLOAD;
        }
        facts::refuse(&mut *rows, span, fault, words, members.len(), arena::NONE);
    }
    for i in 0..count {
        pattern(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, i), types::NONE, span);
    }
    return false;
}

/* ---------------------------------------------------------------------- matches */

rite match_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ret: int, used: bool) -> int {
    vessel scrutinee = expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span, ret);
    vessel mut valid = scrutinee != types::NONE;
    vessel mut outputs = Vec::new();
    for i in 1..nodes[node + tree::COUNT] {
        vessel arm = child(nodes, node, i);
        vessel arm_span = facts::span_of(tokens, nodes, &mut *rows, arm);
        facts::open_frame(&mut *rows);
        if !pattern(tokens, nodes, &mut *rows, &mut *links, child(nodes, arm, 0), scrutinee, arm_span) {
            valid = false;
        }
        outputs.push(expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, arm, 1), arm_span, ret));
        facts::close_frame(&mut *rows, &mut *links);
    }
    if !valid {
        return types::NONE;
    }
    vessel plain = solver::normalize(&mut *rows, &mut *links, scrutinee);
    if !check_coverage(tokens, nodes, &mut *rows, &mut *links, node, span, plain) {
        return types::NONE;
    }

    vessel never = types::leaf(&*rows, types::NEVER);
    vessel mut output = never;
    for i in 0..outputs.len() {
        vessel arm = child(nodes, node, i + 1);
        if facts::note(&*rows, arm, facts::MARK) == 1 {
            continue;
        }
        if outputs[i] == types::NONE {
            valid = false;
            continue;
        }
        vessel ty = solver::normalize(&mut *rows, &mut *links, outputs[i]);
        if ty == never {
            continue;
        }
        if output == never {
            output = ty;
        } else if used && valid {
            vessel arm_span = facts::span_of(tokens, nodes, &mut *rows, arm);
            valid = pairs::check(&mut *rows, &mut *links, output, ty, arm_span, arena::NONE);
        }
    }
    if !valid {
        return types::NONE;
    }
    if !used && output != never {
        return types::leaf(&*rows, types::VOID);
    }
    return output;
}

// Whether the arms cover a type. Arms that nothing reaches are marked.
rite check_coverage(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int, ty: int) -> bool {
    vessel mut fuel = Vec::new();
    fuel.push(coverage::FUEL);
    vessel mut arms = Vec::new();
    vessel mut unreached = Vec::new();
    vessel count = nodes[node + tree::COUNT];
    for i in 1..count {
        vessel arm = child(nodes, node, i);
        vessel arm_span = facts::span_of(tokens, nodes, &mut *rows, arm);
        vessel covering = covering_pattern(tokens, nodes, &mut *rows, &mut *links, child(nodes, arm, 0), ty, arm_span);
        if covering == arena::NONE {
            facts::defer(&mut *rows, span);
            return false;
        }
        vessel mut unused = Vec::new();
        vessel result = coverage::test(&mut *rows, &mut *links, &mut fuel, &arms, covering, ty, &mut unused);
        if result == coverage::GAVE_UP {
            facts::defer(&mut *rows, span);
            return false;
        } else if result == coverage::UNCOVERED {
            arms.push(covering);
        } else {
            unreached.push(arm);
        }
    }
    for i in 0..unreached.len() {
        facts::set_note(&mut *rows, unreached[i], facts::MARK, 1);
        vessel arm_span = facts::span_of(tokens, nodes, &mut *rows, unreached[i]);
        facts::warn(&mut *rows, arm_span, faults::UNREACHABLE);
    }
    vessel any = witness::wild(&mut *rows, ty);
    vessel mut missing = Vec::new();
    vessel result = coverage::test(&mut *rows, &mut *links, &mut fuel, &arms, any, ty, &mut missing);
    if result == coverage::GAVE_UP {
        facts::defer(&mut *rows, span);
    } else if result == coverage::UNCOVERED {
        vessel shown = coverage::settled(&mut *rows, &mut *links, missing[0]);
        facts::refuse(&mut *rows, span, faults::NOT_EXHAUSTIVE, shown, 0, arena::NONE);
    }
    return result == coverage::COVERED;
}

// The place of a variant in its type, or -1.
rite variant_place(rows: &Vec[int], target: int) -> int {
    if target == 0 - names::SOME || target == 0 - names::OK {
        return 0;
    } else if target == 0 - names::NOTHING || target == 0 - names::ERR {
        return 1;
    } else if target > 0 && rows[target] == arena::VARIANT {
        return rows[target + arena::ORDINAL];
    }
    return -1;
}

// What a pattern covers of a type, or `NONE` for a pattern that has no such form.
rite covering_pattern(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, ty: int, span: int) -> int {
    vessel sort = nodes[node];
    vessel named = named_variant(tokens, nodes, &*rows, &*links, node, span);
    if sort == tree::WILDCARD || sort == tree::BINDING || sort == tree::IDENT_PATTERN && named == arena::NONE {
        return witness::wild(&mut *rows, ty);
    }
    vessel mut parts = Vec::new();
    if sort == tree::LITERAL_PATTERN {
        vessel tag = facts::note(&*rows, node, facts::MARK);
        if tag == names::NO_NAME {
            return arena::NONE;
        }
        vessel ordinal = facts::note(&*rows, node, facts::TARGET);
        return witness::constructor(&mut *rows, witness::LITERAL, tag, ordinal, &parts);
    }
    vessel mut place = 0;
    if sort == tree::IDENT_PATTERN {
        place = variant_place(&*rows, named);
    } else if sort == tree::VARIANT_PATTERN {
        place = variant_place(&*rows, facts::target(tokens, &*rows, &*links, nodes[node + tree::DETAIL], span));
    }
    if place == -1 {
        return arena::NONE;
    }
    vessel constructor = coverage::constructor_at(&mut *rows, &mut *links, ty, place);
    if constructor == arena::NONE {
        return arena::NONE;
    }
    if sort == tree::STRUCT_PATTERN {
        return covering_fields(tokens, nodes, &mut *rows, &mut *links, node, constructor, span);
    }
    for i in 0..nodes[node + tree::COUNT] {
        if i < rows[constructor + witness::COUNT] {
            vessel member = rows[constructor + witness::PARTS + i];
            vessel part = covering_pattern(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, i), member, span);
            if part == arena::NONE {
                return arena::NONE;
            }
            parts.push(part);
        }
    }
    vessel tag_sort = rows[constructor];
    vessel tag = rows[constructor + witness::TAG];
    return witness::constructor(&mut *rows, tag_sort, tag, 0, &parts);
}

rite covering_fields(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, constructor: int, span: int) -> int {
    if rows[constructor] != witness::RECORD {
        return arena::NONE;
    }
    vessel symbol = rows[constructor + witness::TAG];
    vessel mut parts = Vec::new();
    vessel mut field = rows[symbol + arena::FIELDS];
    for i in 0..rows[constructor + witness::COUNT] {
        vessel member = rows[constructor + witness::PARTS + i];
        vessel mut part = arena::NONE;
        vessel mut is_written = false;
        for at in 0..nodes[node + tree::COUNT] {
            vessel entry = child(nodes, node, at);
            if !is_written && project::name(tokens, nodes, entry) == rows[field + arena::NAME] {
                is_written = true;
                part = covering_pattern(tokens, nodes, &mut *rows, &mut *links, child(nodes, entry, 0), member, span);
            }
        }
        if !is_written {
            part = witness::wild(&mut *rows, member);
        }
        if part == arena::NONE {
            return arena::NONE;
        }
        parts.push(part);
        field = rows[field + arena::NEXT];
    }
    return witness::constructor(&mut *rows, witness::RECORD, symbol, 0, &parts);
}
