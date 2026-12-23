// Turns the body of each rite into a graph of what happens to its vessels, and checks
// the graph. Follows crates/necrosis_borrow/src/lower.rs.
//
// A body that has something the check does not know yet is deferred as a whole. Then
// the result is None, and the graph has the place that stops it.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft bounds;
graft facts;
graft graph;
graft kind;
graft loans;
graft moves;
graft names;
graft project;
graft solver;
graft tree;
graft types;
graft values;

rite child(nodes: &Vec[int], node: int, index: int) -> int {
    return nodes[node + tree::CHILDREN + index];
}

rite stop(flow: &mut Vec[int], span: int) -> Option[int] {
    flow[graph::STOPPED] = span;
    return None;
}

/* ----------------------------------------------------------------------- types */

// Whether a type has a reference in it. A type inside of itself adds nothing.
rite has_reference(rows: &mut Vec[int], links: &mut Map[int, int], ty: int, active: &mut Vec[int]) -> bool {
    vessel sort = rows[ty];
    if sort == types::REF {
        return true;
    }
    if sort < types::TUPLE || sort == types::RANGE || sort == types::FUNCTION {
        return false;
    }
    for i in 0..rows[ty + types::COUNT] {
        vessel part = rows[ty + types::PARTS + i];
        if has_reference(&mut *rows, &mut *links, part, &mut *active) {
            return true;
        }
    }
    if sort != types::NAMED {
        return false;
    }
    vessel symbol = rows[ty + types::DETAIL];
    if rows[symbol + arena::KNOWN] == 0 {
        return false;
    }
    for i in 0..active.len() {
        if active[i] == symbol {
            return false;
        }
    }
    active.push(symbol);
    vessel arguments = facts::parts_of(&*rows, ty);
    vessel swaps = facts::generic_swaps(&mut *rows, &mut *links, symbol, &arguments);
    vessel mut found = false;
    vessel mut member = rows[symbol + arena::FIELDS];
    vessel mut slot = values::FIELD_TYPE;
    if rows[symbol + arena::SORT] == tree::ENUM {
        member = rows[symbol + arena::MEMBERS];
        slot = arena::PAYLOAD;
    }
    while member != arena::NONE && !found {
        vessel written = rows[member + slot];
        vessel filled = types::substitute(&mut *rows, &mut *links, written, &swaps);
        found = has_reference(&mut *rows, &mut *links, filled, &mut *active);
        member = rows[member + arena::NEXT];
    }
    active.pop();
    return found;
}

fossil CARRIES: int = 1;
fossil CARRIES_NOT: int = 2;

// Whether a value of a type can hold a loan. The first integer inside of a type owns
// the answer, after its constructors.
rite carries_loan(rows: &mut Vec[int], links: &mut Map[int, int], ty: int) -> bool {
    if ty == types::NONE {
        return false;
    }
    vessel known = arena::find(&*links, ty + 1, 1);
    if known != arena::NONE {
        return known == CARRIES;
    }
    vessel mut active = Vec::new();
    vessel found = has_reference(&mut *rows, &mut *links, ty, &mut active);
    vessel mut answer = CARRIES_NOT;
    if found {
        answer = CARRIES;
    }
    arena::link(&mut *links, ty + 1, 1, answer);
    return found;
}

// The type of a local that this place declares, or `NONE`.
rite local_type(rows: &mut Vec[int], links: &mut Map[int, int], name: int, span: int) -> int {
    vessel symbol = facts::local_symbol(&*rows, &*links, span, name);
    if symbol == arena::NONE || rows[symbol + arena::TYPE] == types::NONE {
        return types::NONE;
    }
    vessel ty = rows[symbol + arena::TYPE];
    return solver::normalize(&mut *rows, &mut *links, ty);
}

// The type that the checker found for an expression, or `NONE`.
rite known_type(rows: &mut Vec[int], links: &mut Map[int, int], node: int) -> int {
    vessel ty = facts::note(&*rows, node, facts::TYPE);
    if ty == types::NONE {
        return types::NONE;
    }
    return solver::normalize(&mut *rows, &mut *links, ty);
}

// The one method call in a place that has this name and receiver, or `NONE`. Several
// calls count when they agree.
rite method_signature(rows: &mut Vec[int], links: &mut Map[int, int], span: int, name: int, receiver: int) -> int {
    vessel mut found = arena::NONE;
    vessel mut result = types::NONE;
    vessel mut call = rows[span + facts::CALLS];
    while call != arena::NONE {
        vessel written = rows[call + facts::CALL_RECEIVER];
        vessel own = solver::normalize(&mut *rows, &mut *links, written);
        if rows[call + facts::CALL_NAME] == name && (receiver == types::NONE || facts::beneath(&*rows, receiver) == own) {
            vessel returned = rows[call + facts::CALL_RESULT];
            vessel plain = solver::normalize(&mut *rows, &mut *links, returned);
            if found == arena::NONE {
                found = call;
                result = plain;
            } else if plain != result || rows[call + facts::CALL_MODE] != rows[found + facts::CALL_MODE] {
                return arena::NONE;
            }
        }
        call = rows[call + arena::NEXT];
    }
    return found;
}

rite call_result(rows: &mut Vec[int], links: &mut Map[int, int], call: int) -> int {
    vessel returned = rows[call + facts::CALL_RESULT];
    return solver::normalize(&mut *rows, &mut *links, returned);
}

/* --------------------------------------------------------------------- lenders */

rite has_lifetime(nodes: &Vec[int], node: int) -> bool {
    return node != tree::NONE && (nodes[node] == tree::REGION_REF || nodes[node] == tree::MUT_REGION_REF);
}

rite is_reference(nodes: &Vec[int], node: int) -> bool {
    return has_lifetime(nodes, node) || node != tree::NONE && (nodes[node] == tree::REF || nodes[node] == tree::MUT_REF);
}

// The lifetime that a written type has, or `NO_NAME`.
rite lifetime(tokens: &Vec[int], nodes: &Vec[int], node: int) -> int {
    if has_lifetime(nodes, node) {
        return project::name(tokens, nodes, node);
    }
    return names::NO_NAME;
}

// Add the places of the parameters whose loans the result of a rite can hold.
rite find_lenders(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], symbol: int, places: &mut Vec[int]) {
    vessel node = rows[symbol + arena::NODE];
    if nodes[node] != tree::RITE || child(nodes, node, 3) == tree::NONE {
        return;
    }
    vessel params = child(nodes, node, 1);
    vessel written = child(nodes, node, 2);
    vessel count = nodes[params + tree::COUNT];
    if has_lifetime(nodes, written) {
        vessel wanted = lifetime(tokens, nodes, written);
        for i in 0..count {
            vessel given = lifetime(tokens, nodes, child(nodes, child(nodes, params, i), 0));
            if given != names::NO_NAME && (given == wanted || given == names::STATIC) {
                places.push(i);
            }
        }
        return;
    }
    vessel signature = rows[symbol + arena::TYPE];
    if written == tree::NONE || signature == types::NONE {
        return;
    }
    if is_reference(nodes, written) {
        vessel mut direct = 0;
        for i in 0..count {
            if is_reference(nodes, child(nodes, child(nodes, params, i), 0)) {
                direct = direct + 1;
            }
        }
        if direct != 1 {
            return;
        }
    } else {
        vessel result = rows[signature + types::PARTS + count];
        if facts::generic_count(&*rows, symbol) != 0 || !carries_loan(&mut *rows, &mut *links, result) {
            return;
        }
    }
    // A result can only hold what the caller lent, in any part of the parameters.
    for i in 0..count {
        vessel ty = rows[signature + types::PARTS + i];
        if carries_loan(&mut *rows, &mut *links, ty) {
            places.push(i);
        }
    }
}

// The lenders of a rite, as a count and their places, or `NONE`.
rite lenders_of(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], symbol: int) -> int {
    vessel known = arena::find(&*links, symbol + arena::LENDERS_OF, 0);
    if known != arena::NONE {
        if known == -1 {
            return arena::NONE;
        }
        return known;
    }
    vessel mut places = Vec::new();
    find_lenders(tokens, nodes, &mut *rows, &mut *links, symbol, &mut places);
    if places.len() == 0 {
        arena::link(&mut *links, symbol + arena::LENDERS_OF, 0, -1);
        return arena::NONE;
    }
    vessel row = rows.len();
    rows.push(places.len());
    for i in 0..places.len() {
        rows.push(places[i]);
    }
    arena::link(&mut *links, symbol + arena::LENDERS_OF, 0, row);
    return row;
}

// The lenders of what a call returns, or `NONE`.
rite call_lenders(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], callee: int, span: int) -> int {
    if nodes[callee] != tree::PATH && (nodes[callee] != tree::IDENT || graph::find(&*links, project::name(tokens, nodes, callee)) != graph::NONE) {
        return arena::NONE;
    }
    vessel target = facts::target(tokens, &*rows, &*links, nodes[callee + tree::DETAIL], span);
    if target <= 0 || rows[target] != arena::SYMBOL || rows[target + arena::SORT] == arena::LOCAL {
        return arena::NONE;
    }
    return lenders_of(tokens, nodes, &mut *rows, &mut *links, target);
}

/* ---------------------------------------------------------------------- vessels */

// The place of the end of a scope, which is its last character.
rite scope_end(rows: &mut Vec[int], span: int) -> int {
    vessel tome = rows[span + arena::PLACE];
    vessel end = rows[span + arena::END];
    vessel mut start = end - 1;
    if end == 0 {
        start = 0;
    }
    return arena::add_placed(&mut *rows, arena::SPAN, tome, start, end);
}

rite happen(flow: &mut Vec[int], kind: int, target: int, span: int) {
    graph::simple(&mut *flow, kind, target, graph::NONE, span);
}

rite bind(rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], name: int, span: int, is_vessel: bool, initialized: bool) -> Option[int] {
    vessel ty = local_type(&mut *rows, &mut *links, name, span);
    if ty == types::NONE {
        return stop(&mut *flow, span);
    }
    vessel copied = bounds::copy_status(&*rows, &*links, ty);
    if copied == bounds::UNKNOWN {
        return stop(&mut *flow, span);
    }
    vessel row = graph::add_vessel(&mut *flow, name, span);
    vessel rank = rows[rows[arena::RANKS] + name];
    if is_vessel && (rank < rows[arena::UNDERSCORES] || rank >= rows[arena::UNDERSCORES + 1]) {
        flow[row + graph::REPORTED] = 1;
    }
    flow[row + graph::TYPE] = ty;
    flow[row + graph::COPIED] = copied;
    if carries_loan(&mut *rows, &mut *links, ty) {
        flow[row + graph::HOLDS_LOAN] = 1;
    }
    graph::declare(&mut *flow, &mut *links, row);
    if initialized {
        happen(&mut *flow, graph::WRITE, row, span);
    } else {
        happen(&mut *flow, graph::UNINITIALIZED, row, span);
    }
    return Some(row);
}

// A vessel without a name that starts with an event.
rite hold(flow: &mut Vec[int], origin: int, span: int) -> int {
    vessel holder = graph::add_vessel(&mut *flow, names::NO_NAME, span);
    graph::happen(&mut *flow, origin, holder, graph::NONE, span);
    return holder;
}

rite hold_new(flow: &mut Vec[int], span: int) -> int {
    vessel origin = graph::draft(&mut *flow, graph::WRITE, graph::NONE, graph::NONE);
    return hold(&mut *flow, origin, span);
}

// The event that copies every loan of a vessel.
rite alias(flow: &mut Vec[int], kind: int, source: int, moved: int, flatten: int) -> int {
    vessel event = graph::draft(&mut *flow, kind, source, graph::NONE);
    flow[event + graph::MOVED] = moved;
    flow[event + graph::FLATTEN] = flatten;
    return event;
}

rite release(flow: &mut Vec[int], held: &Vec[int], span: int) {
    for i in 0..held.len() {
        if held[i] != graph::NONE {
            happen(&mut *flow, graph::READ, held[i], span);
        }
    }
    for i in 0..held.len() {
        if held[i] != graph::NONE {
            happen(&mut *flow, graph::END_SCOPE, held[i], span);
        }
    }
}

rite is_reached(flow: &Vec[int]) -> bool {
    return flow[graph::CURRENT] != graph::NONE;
}

/* ------------------------------------------------------------------- statements */

rite block(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, returning: bool) -> Option[int] {
    graph::open_scope(&mut *flow);
    for i in 1..nodes[node + tree::COUNT] {
        if is_reached(&*flow) {
            statement(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, i))?;
        }
    }
    vessel tail = child(nodes, node, 0);
    if is_reached(&*flow) && tail != tree::NONE {
        vessel span = facts::span_of(tokens, nodes, &mut *rows, tail);
        branch(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, tail, 0), span, returning)?;
    }
    vessel place = facts::span_of(tokens, nodes, &mut *rows, node);
    vessel end = scope_end(&mut *rows, place);
    leave_scope(&mut *links, &mut *flow, end);
    return Some(graph::NONE);
}

// End the vessels of the open scope and forget its names.
rite leave_scope(links: &mut Map[int, int], flow: &mut Vec[int], span: int) {
    vessel around = graph::outer_scope(&*flow);
    graph::end_scopes(&mut *flow, around, span);
    graph::close_scope(&mut *flow, &mut *links);
}

rite branch(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int, returning: bool) -> Option[int] {
    if returning {
        return return_value(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span);
    }
    return expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span, true);
}

rite statement(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int) -> Option[int] {
    vessel span = facts::span_of(tokens, nodes, &mut *rows, node);
    vessel sort = nodes[node];
    if sort == tree::EXPRESSION {
        return expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span, true);
    } else if sort == tree::VESSEL || sort == tree::MUT_VESSEL || sort == tree::FOSSIL {
        return declare(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span);
    } else if sort == tree::UNPACK || sort == tree::MUT_UNPACK {
        vessel init = child(nodes, node, 2);
        expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, init, span, true)?;
        if is_reached(&*flow) {
            vessel source = pattern_source(tokens, nodes, &mut *rows, &mut *links, &mut *flow, init, span)?;
            bind_pattern(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span, source, graph::NONE, true)?;
            if source != graph::NONE {
                happen(&mut *flow, graph::END_SCOPE, source, span);
            }
        }
    } else if sort == tree::RETURN {
        if child(nodes, node, 0) != tree::NONE {
            return_value(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span)?;
        }
        flow[graph::CURRENT] = graph::NONE;
    } else if sort == tree::CONTROL {
        vessel inner = child(nodes, node, 0);
        if nodes[inner] == tree::IF {
            return if_value(tokens, nodes, &mut *rows, &mut *links, &mut *flow, inner, span, false);
        }
        return match_value(tokens, nodes, &mut *rows, &mut *links, &mut *flow, inner, span, false);
    } else if sort == tree::WHILE {
        return while_loop(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span);
    } else if sort == tree::FOR {
        return for_loop(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span);
    } else if sort == tree::BREAK {
        if child(nodes, node, 0) != tree::NONE {
            expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span, true)?;
        }
        return jump(&mut *flow, true, span);
    } else if sort == tree::CONTINUE {
        return jump(&mut *flow, false, span);
    }
    return Some(graph::NONE);
}

// A vessel or a fossil with one name.
rite declare(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel init = child(nodes, node, 1);
    vessel name = project::name(tokens, nodes, node);
    vessel mut reference = graph::NONE;
    if init != tree::NONE {
        expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, init, span, true)?;
        vessel ty = local_type(&mut *rows, &mut *links, name, span);
        if is_reached(&*flow) && carries_loan(&mut *rows, &mut *links, ty) {
            reference = source_of(tokens, nodes, &mut *rows, &mut *links, &mut *flow, init, span)?;
        }
    }
    if is_reached(&*flow) {
        vessel initialized = init != tree::NONE && reference == graph::NONE;
        vessel target = bind(&mut *rows, &mut *links, &mut *flow, name, span, nodes[node] != tree::FOSSIL, initialized)?;
        if reference != graph::NONE {
            graph::happen(&mut *flow, reference, target, graph::NONE, span);
        }
    }
    return Some(graph::NONE);
}

/* ------------------------------------------------------------------------ loops */

// Start a loop, whose first block is current from here on.
rite enter_loop(flow: &mut Vec[int]) -> (int, int) {
    vessel before = flow[graph::CURRENT];
    vessel start = graph::add_block(&mut *flow);
    vessel end = graph::add_block(&mut *flow);
    graph::connect(&mut *flow, before, start);
    flow[graph::CURRENT] = start;
    graph::open_loop(&mut *flow, start, end);
    return (start, end);
}

rite jump(flow: &mut Vec[int], leaving: bool, span: int) -> Option[int] {
    vessel row = flow[graph::LOOP];
    if row == graph::NONE {
        return stop(&mut *flow, span);
    }
    vessel from = flow[graph::CURRENT];
    if from != graph::NONE {
        vessel around = flow[row + graph::AROUND];
        graph::end_scopes(&mut *flow, around, span);
        vessel mut to = flow[row + graph::START];
        if leaving {
            flow[row + graph::EXITS] = 1;
            to = flow[row + graph::END];
        }
        graph::connect(&mut *flow, from, to);
        flow[graph::CURRENT] = graph::NONE;
    }
    return Some(graph::NONE);
}

rite leave_loop(flow: &mut Vec[int]) {
    vessel row = flow[graph::LOOP];
    flow[graph::LOOP] = flow[row + graph::NEXT];
    vessel last = flow[graph::CURRENT];
    if last != graph::NONE {
        vessel start = flow[row + graph::START];
        graph::connect(&mut *flow, last, start);
    }
    flow[graph::CURRENT] = graph::NONE;
    if flow[row + graph::EXITS] == 1 {
        flow[graph::CURRENT] = flow[row + graph::END];
    }
}

// Whether a node is `true` or `false`, as 1 or 0, or -1 for anything else.
rite truth(tokens: &Vec[int], nodes: &Vec[int], node: int) -> int {
    if nodes[node] != tree::BOOL {
        return -1;
    }
    if project::is_kind(tokens, nodes[node + tree::DETAIL], kind::TRUE) {
        return 1;
    }
    return 0;
}

rite while_loop(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel (_, end) = enter_loop(&mut *flow);
    vessel holds = truth(tokens, nodes, child(nodes, node, 0));
    expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span, true)?;
    vessel test = flow[graph::CURRENT];
    if test != graph::NONE {
        flow[graph::CURRENT] = graph::NONE;
        if holds != 1 {
            graph::connect(&mut *flow, test, end);
            flow[flow[graph::LOOP] + graph::EXITS] = 1;
        }
        if holds != 0 {
            vessel body = graph::add_block(&mut *flow);
            graph::connect(&mut *flow, test, body);
            flow[graph::CURRENT] = body;
            block(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 1), false)?;
        }
    }
    leave_loop(&mut *flow);
    return Some(graph::NONE);
}

rite for_loop(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel iterable = child(nodes, node, 0);
    vessel body = child(nodes, node, 1);
    expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, iterable, span, true)?;
    if !is_reached(&*flow) {
        return Some(graph::NONE);
    }
    vessel mut iterator = graph::NONE;
    if carries_reference(tokens, nodes, &mut *rows, &mut *links, &mut *flow, iterable, span) {
        vessel origin = source_of(tokens, nodes, &mut *rows, &mut *links, &mut *flow, iterable, span)?;
        if origin == graph::NONE {
            return stop(&mut *flow, span);
        }
        iterator = hold(&mut *flow, origin, span);
    }
    vessel (start, end) = enter_loop(&mut *flow);
    // Each time around gives an item or ends the loop.
    graph::connect(&mut *flow, start, end);
    flow[flow[graph::LOOP] + graph::EXITS] = 1;
    vessel first = graph::add_block(&mut *flow);
    graph::connect(&mut *flow, start, first);
    flow[graph::CURRENT] = first;
    graph::open_scope(&mut *flow);
    vessel place = facts::span_of(tokens, nodes, &mut *rows, body);
    vessel item = bind(&mut *rows, &mut *links, &mut *flow, project::name(tokens, nodes, node), place, false, true)?;
    if flow[item + graph::HOLDS_LOAN] == 1 {
        if iterator == graph::NONE {
            return stop(&mut *flow, span);
        }
        vessel copied = alias(&mut *flow, graph::STORE_ALIAS, iterator, 0, 0);
        graph::happen(&mut *flow, copied, item, graph::NONE, place);
    }
    block(tokens, nodes, &mut *rows, &mut *links, &mut *flow, body, false)?;
    vessel last = scope_end(&mut *rows, place);
    leave_scope(&mut *links, &mut *flow, last);
    leave_loop(&mut *flow);
    if iterator != graph::NONE {
        happen(&mut *flow, graph::READ, iterator, span);
        happen(&mut *flow, graph::END_SCOPE, iterator, span);
    }
    return Some(graph::NONE);
}

/* --------------------------------------------------------------------- branches */

// Go on from two blocks, either of which can be `NONE`.
rite join(flow: &mut Vec[int], first: int, second: int) {
    if first != graph::NONE && second != graph::NONE {
        vessel both = graph::add_block(&mut *flow);
        graph::connect(&mut *flow, first, both);
        graph::connect(&mut *flow, second, both);
        flow[graph::CURRENT] = both;
    } else if first != graph::NONE {
        flow[graph::CURRENT] = first;
    } else {
        flow[graph::CURRENT] = second;
    }
}

rite split(flow: &mut Vec[int]) -> (int, int) {
    vessel from = flow[graph::CURRENT];
    vessel first = graph::add_block(&mut *flow);
    vessel second = graph::add_block(&mut *flow);
    graph::connect(&mut *flow, from, first);
    graph::connect(&mut *flow, from, second);
    return (first, second);
}

rite if_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int, returning: bool) -> Option[int] {
    vessel holds = truth(tokens, nodes, child(nodes, node, 0));
    vessel then = child(nodes, node, 1);
    vessel otherwise = child(nodes, node, 2);
    expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span, true)?;
    if holds == 1 {
        return block(tokens, nodes, &mut *rows, &mut *links, &mut *flow, then, returning);
    } else if holds == 0 {
        if otherwise != tree::NONE {
            branch(tokens, nodes, &mut *rows, &mut *links, &mut *flow, otherwise, span, returning)?;
        }
        return Some(graph::NONE);
    }
    if !is_reached(&*flow) {
        return Some(graph::NONE);
    }
    vessel (first, second) = split(&mut *flow);
    flow[graph::CURRENT] = first;
    block(tokens, nodes, &mut *rows, &mut *links, &mut *flow, then, returning)?;
    vessel end = flow[graph::CURRENT];
    flow[graph::CURRENT] = second;
    if otherwise != tree::NONE {
        branch(tokens, nodes, &mut *rows, &mut *links, &mut *flow, otherwise, span, returning)?;
    }
    vessel other = flow[graph::CURRENT];
    join(&mut *flow, end, other);
    return Some(graph::NONE);
}

rite is_deferred(rows: &Vec[int], span: int) -> bool {
    vessel mut row = rows[arena::DEFERRED];
    while row != arena::NONE {
        if facts::same_place(rows, row, span) {
            return true;
        }
        row = rows[row + arena::NEXT];
    }
    return false;
}

rite match_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int, returning: bool) -> Option[int] {
    if is_deferred(&*rows, span) {
        return stop(&mut *flow, span);
    }
    expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span, true)?;
    vessel source = pattern_source(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span)?;
    vessel dispatch = flow[graph::CURRENT];
    if dispatch == graph::NONE {
        return Some(graph::NONE);
    }
    vessel mut ends = Vec::new();
    for i in 1..nodes[node + tree::COUNT] {
        vessel arm = child(nodes, node, i);
        if facts::note(&*rows, arm, facts::MARK) == 1 {
            continue;
        }
        vessel place = facts::span_of(tokens, nodes, &mut *rows, arm);
        vessel start = graph::add_block(&mut *flow);
        graph::connect(&mut *flow, dispatch, start);
        flow[graph::CURRENT] = start;
        graph::open_scope(&mut *flow);
        bind_pattern(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, arm, 0), place, source, graph::NONE, false)?;
        branch(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, arm, 1), place, returning)?;
        leave_scope(&mut *links, &mut *flow, place);
        if is_reached(&*flow) {
            ends.push(flow[graph::CURRENT]);
        }
    }
    flow[graph::CURRENT] = graph::NONE;
    if ends.len() > 0 {
        vessel after = graph::add_block(&mut *flow);
        for i in 0..ends.len() {
            graph::connect(&mut *flow, ends[i], after);
        }
        flow[graph::CURRENT] = after;
    }
    if source != graph::NONE {
        happen(&mut *flow, graph::END_SCOPE, source, span);
    }
    return Some(graph::NONE);
}

/* --------------------------------------------------------------------- patterns */

// The vessel that holds the loans of a value while a pattern takes it apart, or `NONE`.
rite pattern_source(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    if !carries_reference(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span) {
        return Some(graph::NONE);
    }
    vessel origin = source_of(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span)?;
    if origin == graph::NONE {
        return Some(graph::NONE);
    }
    return Some(hold(&mut *flow, origin, span));
}

rite bind_pattern(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int, source: int, path: int, is_vessel: bool) -> Option[int] {
    vessel sort = nodes[node];
    if sort == tree::IDENT_PATTERN || sort == tree::BINDING {
        vessel name = project::name(tokens, nodes, node);
        if local_type(&mut *rows, &mut *links, name, span) == types::NONE {
            return Some(graph::NONE);
        }
        vessel target = bind(&mut *rows, &mut *links, &mut *flow, name, span, is_vessel, true)?;
        if source != graph::NONE && flow[target + graph::HOLDS_LOAN] == 1 {
            vessel copied = alias(&mut *flow, graph::STORE_ALIAS, source, 0, 0);
            flow[copied + graph::SOURCE_PATH] = path;
            graph::happen(&mut *flow, copied, target, graph::NONE, span);
        }
    } else if sort == tree::TUPLE_PATTERN || sort == tree::VARIANT_PATTERN {
        for i in 0..nodes[node + tree::COUNT] {
            vessel mut inner = path;
            if sort == tree::TUPLE_PATTERN {
                inner = graph::part(&mut *rows, &mut *links, path, i);
            }
            bind_pattern(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, i), span, source, inner, is_vessel)?;
        }
    } else if sort == tree::STRUCT_PATTERN {
        for i in 0..nodes[node + tree::COUNT] {
            vessel entry = child(nodes, node, i);
            vessel inner = graph::field(&mut *rows, &mut *links, path, project::name(tokens, nodes, entry));
            bind_pattern(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, entry, 0), span, source, inner, is_vessel)?;
        }
    }
    return Some(graph::NONE);
}

/* ----------------------------------------------------------------------- places */

// A place: the vessel it is in, the path of its field, its type, whether it is behind
// a reference, and whether it is one of the elements of something. Elements are not
// told apart, so the field that has them stands for all.
fossil IN: int = 0;
fossil PATH: int = 1;
fossil TYPE: int = 2;
fossil INDIRECT: int = 3;
fossil INDEXED: int = 4;

rite dereference(rows: &Vec[int], place: &mut Vec[int]) {
    while rows[place[TYPE]] == types::REF || rows[place[TYPE]] == types::OWNED {
        if rows[place[TYPE]] == types::REF {
            place[INDIRECT] = 1;
        }
        place[TYPE] = rows[place[TYPE] + types::PARTS];
    }
}

rite is_operator(tokens: &Vec[int], nodes: &Vec[int], node: int, operator: int) -> bool {
    return nodes[node] == tree::UNARY && project::is_kind(tokens, nodes[node + tree::DETAIL], operator);
}

rite is_dereference(tokens: &Vec[int], nodes: &Vec[int], node: int) -> bool {
    return is_operator(tokens, nodes, node, kind::STAR);
}

rite is_borrow(tokens: &Vec[int], nodes: &Vec[int], node: int) -> bool {
    return nodes[node] == tree::MUT_BORROW || is_operator(tokens, nodes, node, kind::AMP);
}

rite is_projection(tokens: &Vec[int], nodes: &Vec[int], node: int) -> bool {
    return nodes[node] == tree::FIELD_ACCESS || nodes[node] == tree::INDEX || is_dereference(tokens, nodes, node);
}

// Follow an expression to the place that it names. The result is false when it names none.
rite find_place(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, place: &mut Vec[int], flow: &Vec[int]) -> bool {
    if nodes[node] == tree::IDENT {
        vessel target = graph::find(&*links, project::name(tokens, nodes, node));
        if target == graph::NONE {
            return false;
        }
        place.push(target);
        place.push(graph::NONE);
        place.push(flow[target + graph::TYPE]);
        place.push(0);
        place.push(0);
        return true;
    }
    if !is_projection(tokens, nodes, node) || !find_place(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), &mut *place, flow) {
        return false;
    }
    if nodes[node] == tree::UNARY {
        vessel ty = place[TYPE];
        if rows[ty] != types::REF && rows[ty] != types::OWNED {
            return false;
        }
        if rows[ty] == types::REF {
            place[INDIRECT] = 1;
        }
        place[TYPE] = rows[ty + types::PARTS];
        return true;
    }
    dereference(&*rows, &mut *place);
    vessel ty = place[TYPE];
    if nodes[node] == tree::FIELD_ACCESS {
        if rows[ty] != types::NAMED {
            return false;
        }
        vessel symbol = rows[ty + types::DETAIL];
        vessel name = project::name(tokens, nodes, node);
        vessel field = arena::find(&*links, symbol + arena::FIELDS_OF, name);
        if field == arena::NONE || rows[symbol + arena::KNOWN] == 0 {
            return false;
        }
        vessel arguments = facts::parts_of(&*rows, ty);
        vessel swaps = facts::generic_swaps(&mut *rows, &mut *links, symbol, &arguments);
        vessel written = rows[field + values::FIELD_TYPE];
        place[TYPE] = types::substitute(&mut *rows, &mut *links, written, &swaps);
        if place[INDEXED] == 0 && place[INDIRECT] == 0 {
            vessel around = place[PATH];
            place[PATH] = graph::field(&mut *rows, &mut *links, around, name);
        }
        return true;
    }
    vessel sort = rows[ty];
    if sort != types::ARRAY && sort != types::SLICE && sort != types::VEC {
        return false;
    }
    vessel item = rows[ty + types::PARTS];
    vessel index = child(nodes, node, 1);
    // The exclusive references of an array are told apart by their places.
    if sort == types::ARRAY && nodes[index] == tree::INT && rows[item] == types::REF && rows[item + types::DETAIL] == 1 && place[INDEXED] == 0 && place[INDIRECT] == 0 && !is_smallest(&*rows, index) {
        vessel around = place[PATH];
        vessel number = facts::note(&*rows, index, facts::MARK);
        place[PATH] = graph::part(&mut *rows, &mut *links, around, number);
    } else {
        place[INDEXED] = 1;
    }
    if nodes[index] == tree::RANGE || nodes[index] == tree::RANGE_INCLUSIVE {
        place[TYPE] = types::one(&mut *rows, &mut *links, types::SLICE, item);
    } else {
        place[TYPE] = item;
    }
    return true;
}

// The smallest integer is the only negative one that is a single node.
rite is_smallest(rows: &Vec[int], node: int) -> bool {
    return facts::note(rows, node, facts::MARK) < 0;
}

// Whether an expression is a local or something inside of one.
rite has_root(tokens: &Vec[int], nodes: &Vec[int], links: &Map[int, int], node: int) -> bool {
    vessel mut root = node;
    while is_projection(tokens, nodes, root) {
        root = child(nodes, root, 0);
    }
    return nodes[root] == tree::IDENT && graph::find(links, project::name(tokens, nodes, root)) != graph::NONE;
}

// Evaluate the indexes of a place, from the first to the last.
rite evaluate_indexes(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    if is_projection(tokens, nodes, node) {
        evaluate_indexes(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span)?;
        if nodes[node] == tree::INDEX {
            expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 1), span, true)?;
        }
    }
    return Some(graph::NONE);
}

rite read_projection(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int, consume: bool) -> Option[int] {
    vessel mut place = Vec::new();
    if !find_place(tokens, nodes, &mut *rows, &mut *links, node, &mut place, &*flow) {
        return stop(&mut *flow, span);
    }
    evaluate_indexes(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span)?;
    vessel mut event = graph::READ;
    if consume {
        vessel copied = bounds::copy_status(&*rows, &*links, place[TYPE]);
        if copied == bounds::UNKNOWN || copied == 0 && (place[INDEXED] == 1 || place[INDIRECT] == 1) {
            return stop(&mut *flow, span);
        }
        if copied == 0 {
            event = graph::MOVE;
        }
    }
    graph::simple(&mut *flow, event, place[IN], place[PATH], span);
    return Some(graph::NONE);
}

rite write_projection(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, written: int, span: int) -> Option[int] {
    vessel mut place = Vec::new();
    if !find_place(tokens, nodes, &mut *rows, &mut *links, node, &mut place, &*flow) {
        return stop(&mut *flow, span);
    }
    evaluate_indexes(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span)?;
    vessel is_shared = place[INDIRECT] == 1 || place[INDEXED] == 1;
    vessel mut event = graph::NONE;
    if carries_reference(tokens, nodes, &mut *rows, &mut *links, &mut *flow, written, span) {
        // The loans of a place are only known when nothing else names it.
        if is_shared || nodes[node] == tree::UNARY {
            return stop(&mut *flow, span);
        }
        event = source_of(tokens, nodes, &mut *rows, &mut *links, &mut *flow, written, span)?;
    } else if is_shared {
        event = graph::draft(&mut *flow, graph::DEREF_WRITE, graph::NONE, graph::NONE);
    }
    if event == graph::NONE {
        event = graph::draft(&mut *flow, graph::WRITE, graph::NONE, graph::NONE);
    }
    graph::happen(&mut *flow, event, place[IN], place[PATH], span);
    return Some(graph::NONE);
}

/* --------------------------------------------------------------------- borrows */

// Literals live as long as the program, so a borrow of one needs no lender.
rite is_constant(sort: int) -> bool {
    return sort == tree::BOOL || sort >= tree::INT && sort <= tree::CHAR;
}

// Whether an expression makes a new value and does not name a place.
rite makes_value(tokens: &Vec[int], nodes: &Vec[int], node: int) -> bool {
    vessel sort = nodes[node];
    if sort == tree::BINARY {
        return !project::is_kind(tokens, nodes[node + tree::DETAIL], kind::ASSIGN);
    }
    return is_constant(sort) || sort == tree::CALL || sort == tree::METHOD || sort == tree::TUPLE || sort == tree::ARRAY || sort == tree::STRUCT || sort == tree::RECORD || is_operator(tokens, nodes, node, kind::MINUS) || is_operator(tokens, nodes, node, kind::BANG);
}

rite read_borrow(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int, mutable: bool) -> Option[int] {
    if nodes[node] == tree::IDENT || is_projection(tokens, nodes, node) {
        if !has_root(tokens, nodes, &*links, node) {
            if nodes[node] == tree::IDENT {
                return Some(graph::NONE);
            }
            return stop(&mut *flow, span);
        }
        vessel mut place = Vec::new();
        if !find_place(tokens, nodes, &mut *rows, &mut *links, node, &mut place, &*flow) {
            return stop(&mut *flow, span);
        }
        evaluate_indexes(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span)?;
        vessel mut event = graph::READ;
        if mutable {
            event = graph::MUT_BORROW;
        }
        graph::simple(&mut *flow, event, place[IN], place[PATH], span);
        return Some(graph::NONE);
    } else if nodes[node] == tree::PATH {
        return Some(graph::NONE);
    } else if mutable || !makes_value(tokens, nodes, node) || carries_reference(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span) {
        return stop(&mut *flow, span);
    }
    return expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span, true);
}

// A value that is borrowed without a name. It lives as long as the block around it.
rite temporary(links: &mut Map[int, int], flow: &mut Vec[int], span: int) -> int {
    vessel held = hold_new(&mut *flow, span);
    graph::declare(&mut *flow, &mut *links, held);
    return held;
}

// The event that stores a borrow of an expression, or `NONE` for one that needs no loan.
rite loan_source(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int, mutable: int) -> Option[int] {
    vessel sort = nodes[node];
    if (sort == tree::IDENT || sort == tree::PATH) && !has_root(tokens, nodes, &*links, node) || is_constant(sort) {
        return Some(graph::NONE);
    }
    vessel mut place = Vec::new();
    if makes_value(tokens, nodes, node) {
        place.push(temporary(&mut *links, &mut *flow, span));
        place.push(graph::NONE);
        place.push(types::NONE);
        place.push(0);
    } else if !find_place(tokens, nodes, &mut *rows, &mut *links, node, &mut place, &*flow) {
        return stop(&mut *flow, span);
    }
    vessel loan = graph::add_loan(&mut *flow, place[IN], place[PATH], span, mutable, place[INDIRECT]);
    return Some(graph::draft(&mut *flow, graph::STORE_BORROW, loan, graph::NONE));
}

rite escape_borrow(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    if has_root(tokens, nodes, &*links, node) {
        vessel mut place = Vec::new();
        if !find_place(tokens, nodes, &mut *rows, &mut *links, node, &mut place, &*flow) {
            return stop(&mut *flow, span);
        }
        vessel mut event = graph::ESCAPE_BORROW;
        if place[INDIRECT] == 1 {
            event = graph::ESCAPE_INDIRECT;
        }
        graph::simple(&mut *flow, event, place[IN], place[PATH], span);
    } else if makes_value(tokens, nodes, node) && !is_constant(nodes[node]) {
        vessel lender = temporary(&mut *links, &mut *flow, span);
        happen(&mut *flow, graph::ESCAPE_BORROW, lender, span);
    }
    return Some(graph::NONE);
}

// The event that copies the loans of a place.
rite projection_source(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel mut place = Vec::new();
    if !find_place(tokens, nodes, &mut *rows, &mut *links, node, &mut place, &*flow) || flow[place[IN] + graph::HOLDS_LOAN] == 0 {
        return stop(&mut *flow, span);
    }
    vessel ty = place[TYPE];
    vessel mut moved = 0;
    if place[INDEXED] == 1 {
        if nodes[node] != tree::INDEX || rows[ty] != types::REF || rows[ty + types::DETAIL] == 1 {
            return stop(&mut *flow, span);
        }
        vessel mut container = Vec::new();
        find_place(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), &mut container, &*flow);
        dereference(&*rows, &mut container);
        if rows[container[TYPE]] != types::ARRAY {
            return stop(&mut *flow, span);
        }
    } else if place[INDIRECT] == 0 {
        vessel copied = bounds::copy_status(&*rows, &*links, ty);
        if copied == bounds::UNKNOWN {
            return stop(&mut *flow, span);
        }
        moved = 1 - copied;
    }
    vessel event = alias(&mut *flow, graph::STORE_ALIAS, place[IN], moved, place[INDIRECT]);
    flow[event + graph::SOURCE_PATH] = place[PATH];
    return Some(event);
}

// The event that stores the loans of a value that was just evaluated, or `NONE`.
rite source_of(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel sort = nodes[node];
    if sort == tree::IDENT {
        vessel source = graph::find(&*links, project::name(tokens, nodes, node));
        if source == graph::NONE {
            return Some(graph::NONE);
        }
        vessel moved = 1 - flow[source + graph::COPIED];
        return Some(alias(&mut *flow, graph::STORE_ALIAS, source, moved, 0));
    } else if sort == tree::PATH {
        return Some(graph::NONE);
    } else if sort == tree::MUT_BORROW {
        return loan_source(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span, 1);
    } else if is_borrow(tokens, nodes, node) {
        return loan_source(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span, 0);
    } else if sort == tree::METHOD {
        return method_source(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span);
    } else if sort == tree::CALL {
        // The vessel that holds the result is noted on what is called.
        vessel held = facts::note(&*rows, child(nodes, node, 0), facts::MARK);
        if held == graph::NONE {
            return stop(&mut *flow, span);
        }
        return Some(alias(&mut *flow, graph::STORE_ALIAS, held, 1, 0));
    } else if is_compound(sort) {
        vessel held = facts::note(&*rows, node, facts::MARK);
        if held == graph::NONE {
            return Some(graph::NONE);
        }
        return Some(alias(&mut *flow, graph::STORE_ALIAS, held, 1, 0));
    } else if is_projection(tokens, nodes, node) {
        return projection_source(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span);
    }
    return stop(&mut *flow, span);
}

rite is_compound(sort: int) -> bool {
    return sort == tree::TUPLE || sort == tree::ARRAY || sort == tree::STRUCT || sort == tree::RECORD;
}

// Whether the value of an expression can hold a loan.
rite carries_reference(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> bool {
    vessel ty = known_type(&mut *rows, &mut *links, node);
    if ty != types::NONE {
        return carries_loan(&mut *rows, &mut *links, ty);
    }
    vessel sort = nodes[node];
    if is_borrow(tokens, nodes, node) {
        return true;
    } else if sort == tree::IDENT {
        vessel source = graph::find(&*links, project::name(tokens, nodes, node));
        return source != graph::NONE && flow[source + graph::HOLDS_LOAN] == 1;
    } else if sort == tree::METHOD {
        vessel call = signature_of(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span);
        if call == arena::NONE {
            return false;
        }
        vessel result = call_result(&mut *rows, &mut *links, call);
        return carries_loan(&mut *rows, &mut *links, result);
    } else if sort == tree::CALL {
        return call_lenders(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span) != arena::NONE;
    } else if sort == tree::BLOCK {
        return tail_carries(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node);
    } else if sort == tree::IF {
        if tail_carries(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 1)) {
            return true;
        }
        vessel otherwise = child(nodes, node, 2);
        return otherwise != tree::NONE && carries_reference(tokens, nodes, &mut *rows, &mut *links, &mut *flow, otherwise, span);
    }
    return false;
}

rite tail_carries(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int) -> bool {
    vessel tail = child(nodes, node, 0);
    if tail == tree::NONE {
        return false;
    }
    vessel span = facts::span_of(tokens, nodes, &mut *rows, tail);
    return carries_reference(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, tail, 0), span);
}

/* ------------------------------------------------------------------------ calls */

// What a method is called on, below a written borrow.
rite storage(tokens: &Vec[int], nodes: &Vec[int], receiver: int) -> int {
    if is_borrow(tokens, nodes, receiver) {
        return child(nodes, receiver, 0);
    }
    return receiver;
}

rite signature_of(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> int {
    vessel mut place = Vec::new();
    vessel mut ty = types::NONE;
    if find_place(tokens, nodes, &mut *rows, &mut *links, storage(tokens, nodes, child(nodes, node, 0)), &mut place, &*flow) {
        ty = place[TYPE];
    }
    return method_signature(&mut *rows, &mut *links, span, project::name(tokens, nodes, node), ty);
}

rite argument_carries(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> bool {
    for i in 1..nodes[node + tree::COUNT] {
        if carries_reference(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, i), span) {
            return true;
        }
    }
    return false;
}

// Whether a method puts its arguments into a collection.
rite stores_items(rows: &Vec[int], ty: int, name: int) -> bool {
    if ty == types::NONE {
        return false;
    }
    vessel sort = rows[facts::beneath(rows, ty)];
    return (sort == types::VEC || sort == types::QUEUE) && name == names::PUSH || (sort == types::MAP || sort == types::SET) && name == names::INSERT;
}

rite method_call(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel receiver = child(nodes, node, 0);
    vessel name = project::name(tokens, nodes, node);
    vessel stored = storage(tokens, nodes, receiver);
    vessel mut place = Vec::new();
    vessel is_place = find_place(tokens, nodes, &mut *rows, &mut *links, stored, &mut place, &*flow);
    vessel mut ty = types::NONE;
    if is_place {
        ty = place[TYPE];
    }
    vessel call = method_signature(&mut *rows, &mut *links, span, name, ty);
    if call == arena::NONE {
        return stop(&mut *flow, span);
    }
    vessel mode = rows[call + facts::CALL_MODE];
    if ty == types::NONE {
        ty = known_type(&mut *rows, &mut *links, receiver);
    }
    vessel lends = argument_carries(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span);
    vessel result = call_result(&mut *rows, &mut *links, call);
    if lends && stores_items(&*rows, ty, name) || carries_loan(&mut *rows, &mut *links, result) && (mode == facts::BY_VALUE || !is_place || lends) {
        return stop(&mut *flow, span);
    }

    vessel mut receiver_held = graph::NONE;
    vessel mut reserved = graph::NONE;
    if mode == facts::BY_VALUE {
        expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, receiver, span, true)?;
    } else if is_place {
        dereference(&*rows, &mut place);
        evaluate_indexes(tokens, nodes, &mut *rows, &mut *links, &mut *flow, stored, span)?;
        // A receiver that is borrowed for the call can still be read by its arguments.
        vessel is_reserved = stored == receiver && mode == facts::MUTABLE;
        vessel mut exclusive = 0;
        vessel mut event = graph::READ;
        if is_reserved {
            event = graph::RESERVE_BORROW;
        } else if nodes[receiver] == tree::MUT_BORROW {
            event = graph::MUT_BORROW;
        }
        if nodes[receiver] == tree::MUT_BORROW {
            exclusive = 1;
        }
        graph::simple(&mut *flow, event, place[IN], place[PATH], span);
        vessel loan = graph::add_loan(&mut *flow, place[IN], place[PATH], span, exclusive, place[INDIRECT]);
        vessel origin = graph::draft(&mut *flow, graph::STORE_BORROW, loan, graph::NONE);
        receiver_held = hold(&mut *flow, origin, span);
        if is_reserved {
            reserved = loan;
        }
    } else {
        expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, receiver, span, false)?;
    }
    vessel mut held = Vec::new();
    hold_arguments(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span, &mut held)?;
    held.push(receiver_held);
    if reserved != graph::NONE {
        vessel event = graph::draft(&mut *flow, graph::ACTIVATE_BORROW, reserved, graph::NONE);
        graph::happen(&mut *flow, event, place[IN], place[PATH], span);
    }
    release(&mut *flow, &held, span);
    return Some(graph::NONE);
}

// The event that stores the loan of what a method returns, or `NONE`.
rite method_source(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel mut place = Vec::new();
    if !find_place(tokens, nodes, &mut *rows, &mut *links, storage(tokens, nodes, child(nodes, node, 0)), &mut place, &*flow) {
        return stop(&mut *flow, span);
    }
    vessel call = method_signature(&mut *rows, &mut *links, span, project::name(tokens, nodes, node), place[TYPE]);
    if call == arena::NONE {
        return stop(&mut *flow, span);
    }
    vessel result = call_result(&mut *rows, &mut *links, call);
    if !carries_loan(&mut *rows, &mut *links, result) {
        return Some(graph::NONE);
    }
    if rows[call + facts::CALL_MODE] == facts::BY_VALUE || argument_carries(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span) {
        return stop(&mut *flow, span);
    }
    vessel mut mutable = 0;
    if rows[call + facts::CALL_MODE] == facts::MUTABLE {
        mutable = 1;
    }
    dereference(&*rows, &mut place);
    vessel loan = graph::add_loan(&mut *flow, place[IN], place[PATH], span, mutable, place[INDIRECT]);
    return Some(graph::draft(&mut *flow, graph::STORE_BORROW, loan, graph::NONE));
}

// Evaluate the arguments of a call, and add what holds the loans of each, or `NONE`.
rite hold_arguments(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int, held: &mut Vec[int]) -> Option[int] {
    for i in 1..nodes[node + tree::COUNT] {
        vessel argument = child(nodes, node, i);
        expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, argument, span, true)?;
        vessel mut holder = graph::NONE;
        if carries_reference(tokens, nodes, &mut *rows, &mut *links, &mut *flow, argument, span) {
            vessel origin = source_of(tokens, nodes, &mut *rows, &mut *links, &mut *flow, argument, span)?;
            if origin != graph::NONE {
                holder = hold(&mut *flow, origin, span);
            }
        }
        held.push(holder);
    }
    return Some(graph::NONE);
}

rite is_constructor(rows: &Vec[int], target: int) -> bool {
    return target == 0 - names::SOME || target == 0 - names::OK || target == 0 - names::ERR || target > 0 && rows[target] == arena::VARIANT;
}

rite call(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel callee = child(nodes, node, 0);
    if nodes[callee] == tree::IDENT || nodes[callee] == tree::PATH {
        vessel target = facts::target(tokens, &*rows, &*links, nodes[callee + tree::DETAIL], span);
        if is_constructor(&*rows, target) && argument_carries(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span) {
            return stop(&mut *flow, span);
        }
    }
    expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, callee, span, false)?;
    vessel mut held = Vec::new();
    hold_arguments(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span, &mut held)?;
    vessel lenders = call_lenders(tokens, nodes, &mut *rows, &mut *links, callee, span);
    if lenders != arena::NONE {
        for i in 0..rows[lenders] {
            if rows[lenders + 1 + i] >= held.len() {
                return stop(&mut *flow, span);
            }
        }
        vessel result = hold_new(&mut *flow, span);
        for i in 0..rows[lenders] {
            vessel source = held[rows[lenders + 1 + i]];
            if source != graph::NONE {
                vessel copied = alias(&mut *flow, graph::EXTEND_ALIAS, source, 0, 1);
                graph::happen(&mut *flow, copied, result, graph::NONE, span);
            }
        }
        facts::set_note(&mut *rows, callee, facts::MARK, result);
    }
    release(&mut *flow, &held, span);
    return Some(graph::NONE);
}

/* ------------------------------------------------------------------ expressions */

// Evaluate the parts of a new value, and hold the loans of each at its own path.
rite compound(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel sort = nodes[node];
    vessel mut paths = Vec::new();
    vessel mut held = Vec::new();
    for i in 0..nodes[node + tree::COUNT] {
        vessel mut written = child(nodes, node, i);
        vessel mut path = graph::NONE;
        if sort == tree::STRUCT || sort == tree::RECORD {
            path = graph::field(&mut *rows, &mut *links, graph::NONE, project::name(tokens, nodes, written));
            written = child(nodes, written, 0);
        } else {
            path = graph::part(&mut *rows, &mut *links, graph::NONE, i);
        }
        expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, written, span, true)?;
        if carries_reference(tokens, nodes, &mut *rows, &mut *links, &mut *flow, written, span) {
            if sort == tree::ARRAY {
                vessel ty = known_type(&mut *rows, &mut *links, written);
                if ty == types::NONE || rows[ty] != types::REF {
                    return stop(&mut *flow, span);
                }
            }
            vessel origin = source_of(tokens, nodes, &mut *rows, &mut *links, &mut *flow, written, span)?;
            if origin != graph::NONE {
                paths.push(path);
                held.push(hold(&mut *flow, origin, span));
            }
        }
    }
    if held.len() > 0 {
        vessel result = hold_new(&mut *flow, span);
        for i in 0..held.len() {
            vessel copied = alias(&mut *flow, graph::EXTEND_ALIAS, held[i], 0, 0);
            graph::happen(&mut *flow, copied, result, paths[i], span);
        }
        facts::set_note(&mut *rows, node, facts::MARK, result);
        release(&mut *flow, &held, span);
    }
    return Some(graph::NONE);
}

rite return_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel sort = nodes[node];
    if sort == tree::CALL && flow[graph::RETURNS_REFERENCE] == 1 && call_lenders(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 0), span) == arena::NONE {
        return stop(&mut *flow, span);
    } else if sort == tree::BLOCK {
        return block(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, true);
    } else if sort == tree::IF {
        return if_value(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span, true);
    } else if sort == tree::MATCH {
        return match_value(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span, true);
    }
    expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span, true)?;
    if sort == tree::IDENT {
        vessel source = graph::find(&*links, project::name(tokens, nodes, node));
        if source != graph::NONE && flow[source + graph::HOLDS_LOAN] == 1 {
            happen(&mut *flow, graph::ESCAPE, source, span);
        }
    } else if is_borrow(tokens, nodes, node) {
        escape_borrow(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span)?;
    } else if carries_reference(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span) {
        vessel origin = source_of(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span)?;
        if origin != graph::NONE {
            vessel holder = hold(&mut *flow, origin, span);
            happen(&mut *flow, graph::ESCAPE, holder, span);
        }
    }
    return Some(graph::NONE);
}

rite assign(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel target = child(nodes, node, 0);
    vessel written = child(nodes, node, 1);
    expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, written, span, true)?;
    if is_projection(tokens, nodes, target) {
        return write_projection(tokens, nodes, &mut *rows, &mut *links, &mut *flow, target, written, span);
    } else if nodes[target] != tree::IDENT {
        return stop(&mut *flow, span);
    }
    vessel local = graph::find(&*links, project::name(tokens, nodes, target));
    if local != graph::NONE {
        vessel mut event = graph::NONE;
        if flow[local + graph::HOLDS_LOAN] == 1 {
            event = source_of(tokens, nodes, &mut *rows, &mut *links, &mut *flow, written, span)?;
        }
        if event == graph::NONE {
            event = graph::draft(&mut *flow, graph::WRITE, graph::NONE, graph::NONE);
        }
        graph::happen(&mut *flow, event, local, graph::NONE, span);
    }
    return Some(graph::NONE);
}

rite binary(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel operator = 0 - project::name_at(tokens, nodes[node + tree::DETAIL]);
    vessel left = child(nodes, node, 0);
    vessel right = child(nodes, node, 1);
    if operator == kind::ASSIGN {
        return assign(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span);
    }
    expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, left, span, true)?;
    if operator != kind::AND_AND && operator != kind::OR_OR {
        return expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, right, span, true);
    }
    vessel holds = truth(tokens, nodes, left);
    if holds != -1 {
        // The other side only runs when the first does not decide.
        if holds == 1 && operator == kind::AND_AND || holds == 0 && operator == kind::OR_OR {
            return expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, right, span, true);
        }
    } else if is_reached(&*flow) {
        vessel (evaluated, skipped) = split(&mut *flow);
        flow[graph::CURRENT] = evaluated;
        expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, right, span, true)?;
        vessel end = flow[graph::CURRENT];
        join(&mut *flow, end, skipped);
    }
    return Some(graph::NONE);
}

// Evaluate an expression. A value that is consumed moves out of the vessel it names.
rite expr(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], node: int, span: int, consume: bool) -> Option[int] {
    if !is_reached(&*flow) {
        return Some(graph::NONE);
    }
    vessel sort = nodes[node];
    if sort == tree::IDENT {
        vessel source = graph::find(&*links, project::name(tokens, nodes, node));
        if source != graph::NONE {
            if consume && flow[source + graph::COPIED] == 0 {
                happen(&mut *flow, graph::MOVE, source, span);
            } else {
                happen(&mut *flow, graph::READ, source, span);
            }
        }
        return Some(graph::NONE);
    } else if is_constant(sort) || sort == tree::PATH || sort == tree::UNDERSCORE {
        return Some(graph::NONE);
    } else if sort == tree::BINARY {
        return binary(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span);
    } else if sort == tree::RANGE || sort == tree::RANGE_INCLUSIVE {
        expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span, true)?;
        return expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 1), span, true);
    } else if is_borrow(tokens, nodes, node) {
        return read_borrow(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span, sort == tree::MUT_BORROW);
    } else if is_dereference(tokens, nodes, node) {
        if !consume {
            return stop(&mut *flow, span);
        }
        return read_projection(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span, true);
    } else if sort == tree::FIELD_ACCESS || sort == tree::INDEX {
        return read_projection(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span, consume);
    } else if sort == tree::UNARY || sort == tree::NAMED_ARGUMENT {
        return expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span, true);
    } else if sort == tree::CALL {
        return call(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span);
    } else if sort == tree::METHOD {
        return method_call(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span);
    } else if is_compound(sort) {
        return compound(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span);
    } else if sort == tree::IF {
        return if_value(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span, false);
    } else if sort == tree::MATCH {
        return match_value(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, span, false);
    } else if sort == tree::BLOCK {
        return block(tokens, nodes, &mut *rows, &mut *links, &mut *flow, node, false);
    } else if sort == tree::TRY {
        // What is returned early can hold a loan even when the value does not.
        if carries_reference(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span) {
            return stop(&mut *flow, span);
        }
        return expr(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span, true);
    } else if sort == tree::RETURN_VALUE {
        return_value(tokens, nodes, &mut *rows, &mut *links, &mut *flow, child(nodes, node, 0), span)?;
        flow[graph::CURRENT] = graph::NONE;
        return Some(graph::NONE);
    }
    return stop(&mut *flow, span);
}

/* ------------------------------------------------------------------------ rites */

rite lower(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], params: int, body: int) -> Option[int] {
    if params != tree::NONE {
        for i in 0..nodes[params + tree::COUNT] {
            vessel param = child(nodes, params, i);
            vessel span = facts::span_of(tokens, nodes, &mut *rows, param);
            vessel target = bind(&mut *rows, &mut *links, &mut *flow, project::name(tokens, nodes, param), span, false, true)?;
            flow[target + graph::IS_PARAMETER] = 1;
            flow[target + graph::IS_HOLDER] = flow[target + graph::HOLDS_LOAN];
            flow[target + graph::LIFETIME] = lifetime(tokens, nodes, child(nodes, param, 0));
        }
    }
    if body != tree::NONE {
        block(tokens, nodes, &mut *rows, &mut *links, &mut *flow, body, true)?;
    }
    return Some(graph::NONE);
}

// Leave a rite or a vessel unchecked, because of what is in this place.
rite leave_out(rows: &mut Vec[int], span: int) {
    vessel tome = rows[span + arena::PLACE];
    vessel start = rows[span + arena::START];
    vessel end = rows[span + arena::END];
    vessel row = arena::add_placed(&mut *rows, arena::SPAN, tome, start, end);
    arena::append(&mut *rows, arena::UNCHECKED, row);
}

rite check_rite(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], params: int, written: int, body: int) {
    vessel mut flow = graph::create();
    graph::open_scope(&mut flow);
    flow[graph::RESULT_LIFETIME] = lifetime(tokens, nodes, written);
    if is_reference(nodes, written) {
        flow[graph::RETURNS_REFERENCE] = 1;
    }
    match lower(tokens, nodes, &mut *rows, &mut *links, &mut flow, params, body) {
        Some(_) => {
            moves::analyze(&mut *rows, &mut flow);
            loans::analyze(&mut *rows, &mut *links, &mut flow);
        },
        None => {
            vessel span = flow[graph::STOPPED];
            leave_out(&mut *rows, span);
        },
    }
    // A body that stopped early leaves its scopes open.
    while flow[graph::SCOPE] != graph::NONE {
        graph::close_scope(&mut flow, &mut *links);
    }
}

rite check_item(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], item: int) {
    vessel mut node = item;
    while nodes[node] == tree::EXPOSE {
        node = child(nodes, node, 0);
    }
    vessel sort = nodes[node];
    if sort == tree::CULTURE {
        check_rite(tokens, nodes, &mut *rows, &mut *links, tree::NONE, tree::NONE, child(nodes, node, 0));
    } else if sort == tree::RITE || sort == tree::EXTERN_C && child(nodes, node, 3) != tree::NONE {
        check_rite(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 1), child(nodes, node, 2), child(nodes, node, 3));
    } else if sort == tree::IMPL {
        for i in 4..nodes[node + tree::COUNT] {
            vessel method = child(nodes, node, i);
            check_rite(tokens, nodes, &mut *rows, &mut *links, child(nodes, method, 1), child(nodes, method, 2), child(nodes, method, 3));
        }
    } else if sort == tree::VESSEL || sort == tree::MUT_VESSEL {
        vessel span = facts::span_of(tokens, nodes, &mut *rows, item);
        leave_out(&mut *rows, span);
    }
}

/// Check the moves and borrows of a project whose types fit. The lesions of this check
/// replace those of the checker, and `arena::UNCHECKED` lists what stops it.
expose rite check(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) {
    rows[arena::FAULTS] = arena::NONE;
    rows[arena::FAULTS + 1] = arena::NONE;
    vessel mut tome = rows[arena::TOMES];
    while tome != arena::NONE {
        rows[arena::HOME] = tome;
        vessel root = rows[tome + arena::ROOT];
        for i in 0..nodes[root + tree::COUNT] {
            check_item(tokens, nodes, &mut *rows, &mut *links, child(nodes, root, i));
        }
        tome = rows[tome + arena::NEXT];
    }
}
