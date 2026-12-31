// Decides which types satisfy a bound, can be copied, or match an implementation.
//
// A visit is a type and a bound that are being decided, so that a bound which asks
// for itself is refused.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft facts;
graft faults;
graft names::COPY;
graft names::EQ;
graft names::ITERATOR;
graft names::NEXT;
graft names::ORD;
graft names::SELF_TYPE;
graft solver;
graft types;

// An implementation of a graft: its place, the graft, the receiver, the graft as a
// bound with its arguments, the tissue it is listed for, and the implementation of
// the graft before it. Its methods and associated tissues are linked to it by name.
expose fossil IMPL_GRAFT: int = 5;
expose fossil IMPL_RECEIVER: int = 6;
expose fossil IMPL_BOUND: int = 7;
expose fossil IMPL_TISSUE: int = 8;
expose fossil IMPL_EARLIER: int = 9;
expose fossil METHODS_OF: int = 1;
expose fossil ASSOCIATED_OF: int = 2;

// A method, or a rite of a graft: its place, name, type, the place of the block
// that it is in, and the receiver of that block.
expose fossil SIGNATURE: int = 6;
expose fossil BLOCK: int = 7;
expose fossil BLOCK_RECEIVER: int = 8;
// Its node and its number, which only a method with a body has.
expose fossil METHOD_NODE: int = 9;
expose fossil METHOD_NUMBER: int = 10;

/// The bound of a generic, or `NONE`.
expose rite bound_of(links: &Map[int, int], owner: int, name: int) -> int {
    return arena::find(links, owner + arena::BOUNDS_OF, name);
}

expose rite builtin(rows: &mut Vec[int], links: &mut Map[int, int], name: int) -> int {
    vessel parts = Vec::new();
    return types::make(&mut *rows, &mut *links, types::BUILTIN_BOUND, 0, name, &parts);
}

rite is_builtin(rows: &Vec[int], bound: int, name: int) -> bool {
    return bound != arena::NONE && rows[bound] == types::BUILTIN_BOUND && rows[bound + types::NAME] == name;
}

/* ---------------------------------------------------------------------- copies */

expose fossil UNKNOWN: int = -1;

/// Whether the parts of a type decide if it can be copied.
expose rite is_structural(kind: int) -> bool {
    return kind == types::TUPLE || kind == types::ARRAY || kind == types::RANGE || kind == types::OPTION || kind == types::RESULT;
}

/// Whether a type that is not structural can be copied.
expose rite is_copied_leaf(rows: &Vec[int], ty: int) -> bool {
    vessel kind = rows[ty];
    return kind >= types::INT && kind <= types::DURATION || kind == types::REF && rows[ty + types::DETAIL] == 0;
}

/// Whether a type can be copied: 1, 0, or `UNKNOWN` for one with a variable.
expose rite copy_status(rows: &Vec[int], links: &Map[int, int], ty: int) -> int {
    vessel kind = rows[ty];
    if kind == types::VAR {
        return UNKNOWN;
    }
    if kind == types::PARAMETER {
        if is_builtin(rows, bound_of(links, rows[ty + types::DETAIL], rows[ty + types::NAME]), COPY) {
            return 1;
        }
        return 0;
    }
    vessel mut result = 1;
    if kind == types::NAMED {
        vessel rule = rows[rows[ty + types::DETAIL] + arena::COPY_RULE];
        if rule == arena::NONE {
            return 0;
        }
        for i in 0..rows[rule] {
            vessel argument = rows[rule + 1 + i];
            if argument >= rows[ty + types::COUNT] {
                return UNKNOWN;
            }
            vessel status = copy_status(rows, links, rows[ty + types::PARTS + argument]);
            if status == UNKNOWN {
                return UNKNOWN;
            }
            result = result * status;
        }
        return result;
    }
    if !is_structural(kind) {
        if is_copied_leaf(rows, ty) {
            return 1;
        }
        return 0;
    }
    for i in 0..rows[ty + types::COUNT] {
        vessel status = copy_status(rows, links, rows[ty + types::PARTS + i]);
        if status == UNKNOWN {
            return UNKNOWN;
        }
        result = result * status;
    }
    return result;
}

/* ---------------------------------------------------------------------- bounds */

expose rite is_numeric(kind: int) -> bool {
    return kind == types::INT || kind == types::FLOAT;
}

expose rite is_ordered(kind: int) -> bool {
    return is_numeric(kind) || kind == types::CHAR || kind == types::STR || kind == types::LENGTH || kind == types::DURATION;
}

expose rite is_equatable(kind: int) -> bool {
    return is_ordered(kind) || kind == types::BOOL || kind == types::COLOR;
}

fossil MAX_VISITS: int = 32;

rite is_visited(visits: &Vec[int], ty: int, bound: int) -> bool {
    for i in 0..visits.len() / 2 {
        if visits[i * 2] == ty && visits[i * 2 + 1] == bound {
            return true;
        }
    }
    return false;
}

rite supports_inner(rows: &mut Vec[int], links: &mut Map[int, int], ty: int, needed: int, visits: &mut Vec[int]) -> bool {
    if rows[ty] == types::PARAMETER {
        vessel actual = bound_of(&*links, rows[ty + types::DETAIL], rows[ty + types::NAME]);
        if actual == needed || is_builtin(&*rows, needed, EQ) && is_builtin(&*rows, actual, ORD) {
            return true;
        }
    }
    if rows[needed] == types::BUILTIN_BOUND {
        vessel name = rows[needed + types::NAME];
        if name == ORD {
            return is_ordered(rows[ty]);
        } else if name == EQ {
            return is_equatable(rows[ty]);
        }
        return copy_status(&*rows, &*links, ty) == 1;
    }
    if visits.len() >= MAX_VISITS * 2 || is_visited(&*visits, ty, needed) {
        return false;
    }
    visits.push(ty);
    visits.push(needed);
    vessel supported = is_implemented(&mut *rows, &mut *links, ty, needed, &mut *visits);
    visits.pop();
    visits.pop();
    return supported;
}

/// Whether a type without solved variables satisfies a bound.
expose rite supports(rows: &mut Vec[int], links: &mut Map[int, int], ty: int, needed: int) -> bool {
    vessel mut visits = Vec::new();
    return supports_inner(&mut *rows, &mut *links, ty, needed, &mut visits);
}

rite is_implemented(rows: &mut Vec[int], links: &mut Map[int, int], ty: int, needed: int, visits: &mut Vec[int]) -> bool {
    vessel found = candidates(&*rows, &*links, ty);
    for i in 0..found.len() {
        vessel implementation = found[i];
        if rows[implementation + IMPL_GRAFT] == rows[needed + types::DETAIL] {
            vessel mut swaps = Vec::new();
            vessel pattern = rows[implementation + IMPL_BOUND];
            if applies(&mut *rows, &mut *links, implementation, ty, &mut *visits, &mut swaps) && types::substitute(&mut *rows, &mut *links, pattern, &swaps) == needed {
                return true;
            }
        }
    }
    return false;
}

/* ------------------------------------------------------------- implementations */

// The implementations for the tissue of a type, and then those for any type. Both
// lists are in the order of the grafts.
rite candidates(rows: &Vec[int], links: &Map[int, int], ty: int) -> Vec[int] {
    vessel mut found = Vec::new();
    if rows[ty] == types::NAMED {
        vessel mut implementation = facts::first_of(rows, links, rows[ty + types::DETAIL] + arena::IMPLS_OF, 0);
        while implementation != arena::NONE {
            found.push(implementation);
            implementation = rows[implementation + arena::NEXT];
        }
    }
    vessel mut implementation = facts::first_of(rows, links, arena::BLANKET, 0);
    while implementation != arena::NONE {
        found.push(implementation);
        implementation = rows[implementation + arena::NEXT];
    }
    return found;
}

rite collect(rows: &Vec[int], pattern: int, actual: int, block: int, swaps: &mut Vec[int]) -> bool {
    if rows[pattern] == types::PARAMETER && facts::same_place(rows, rows[pattern + types::DETAIL], block) {
        for i in 0..swaps.len() / 2 {
            if swaps[i * 2] == pattern {
                return swaps[i * 2 + 1] == actual;
            }
        }
        swaps.push(pattern);
        swaps.push(actual);
        return true;
    }
    if rows[pattern] != rows[actual] {
        return false;
    }
    for i in 0..rows[pattern + types::COUNT] {
        if i < rows[actual + types::COUNT] && !collect(rows, rows[pattern + types::PARTS + i], rows[actual + types::PARTS + i], block, &mut *swaps) {
            return false;
        }
    }
    return true;
}

/// Find the types that make the receiver of a block equal to a type, as swaps for
/// the generics of the block.
expose rite match_receiver(rows: &mut Vec[int], links: &mut Map[int, int], pattern: int, actual: int, block: int, swaps: &mut Vec[int]) -> bool {
    return collect(&*rows, pattern, actual, block, &mut *swaps) && types::substitute(&mut *rows, &mut *links, pattern, &*swaps) == actual;
}

rite satisfies(rows: &mut Vec[int], links: &mut Map[int, int], swaps: &Vec[int], visits: &mut Vec[int]) -> bool {
    for i in 0..swaps.len() / 2 {
        vessel owner = rows[swaps[i * 2] + types::DETAIL];
        vessel bound = bound_of(&*links, owner, rows[owner + arena::NAME]);
        if bound != arena::NONE {
            vessel needed = types::substitute(&mut *rows, &mut *links, bound, swaps);
            if !supports_inner(&mut *rows, &mut *links, swaps[i * 2 + 1], needed, &mut *visits) {
                return false;
            }
        }
    }
    return true;
}

rite applies(rows: &mut Vec[int], links: &mut Map[int, int], implementation: int, receiver: int, visits: &mut Vec[int], swaps: &mut Vec[int]) -> bool {
    vessel pattern = rows[implementation + IMPL_RECEIVER];
    return match_receiver(&mut *rows, &mut *links, pattern, receiver, implementation, &mut *swaps) && satisfies(&mut *rows, &mut *links, &*swaps, &mut *visits);
}

rite applies_alone(rows: &mut Vec[int], links: &mut Map[int, int], implementation: int, receiver: int, swaps: &mut Vec[int]) -> bool {
    vessel mut visits = Vec::new();
    return applies(&mut *rows, &mut *links, implementation, receiver, &mut visits, &mut *swaps);
}

/// The associated tissue of a type. The result is `NONE` without an implementation,
/// and `UNKNOWN` when they do not agree.
expose rite associated(rows: &mut Vec[int], links: &mut Map[int, int], receiver: int, bound: int, name: int, span: int) -> int {
    vessel found = candidates(&*rows, &*links, receiver);
    vessel mut near = 0;
    vessel mut near_differs = false;
    vessel mut far = 0;
    vessel mut far_differs = false;
    for i in 0..found.len() {
        vessel implementation = found[i];
        vessel mut swaps = Vec::new();
        vessel pattern = rows[implementation + IMPL_BOUND];
        vessel member = arena::find(&*links, implementation + ASSOCIATED_OF, name);
        if rows[implementation + IMPL_GRAFT] == rows[bound + types::DETAIL] && member != types::NONE && applies_alone(&mut *rows, &mut *links, implementation, receiver, &mut swaps) && types::substitute(&mut *rows, &mut *links, pattern, &swaps) == bound {
            vessel ty = types::substitute(&mut *rows, &mut *links, member, &swaps);
            if facts::same_tome(&*rows, implementation, span) {
                near_differs = near_differs || near != 0 && near != ty;
                near = ty;
            } else {
                far_differs = far_differs || far != 0 && far != ty;
                far = ty;
            }
        }
    }
    // The implementations of the tome itself come before those of others.
    if near == 0 {
        near = far;
        near_differs = far_differs;
    }
    if near_differs {
        return UNKNOWN;
    }
    return near;
}

/// Add a new variable for each generic of a method or a block that a type mentions.
expose rite open_generics(rows: &mut Vec[int], ty: int, owner: int, swaps: &mut Vec[int]) {
    if rows[ty + types::GENERIC] == 0 {
        return;
    }
    if rows[ty] == types::PARAMETER {
        if facts::same_place(&*rows, rows[ty + types::DETAIL], owner) {
            for i in 0..swaps.len() / 2 {
                if swaps[i * 2] == ty {
                    return;
                }
            }
            swaps.push(ty);
            swaps.push(solver::fresh(&mut *rows));
        }
        return;
    }
    for i in 0..rows[ty + types::COUNT] {
        vessel part = rows[ty + types::PARTS + i];
        open_generics(&mut *rows, part, owner, &mut *swaps);
    }
}

/* --------------------------------------------------------------------- methods */

// Report that several methods apply, with the place of each.
rite report_methods(rows: &mut Vec[int], span: int, fault: int, name: int, methods: &Vec[int]) {
    vessel lesion = facts::report(&mut *rows, span, fault, name, 0, 0);
    for i in 0..methods.len() {
        facts::blame(&mut *rows, lesion, methods[i]);
    }
}

rite has_near(rows: &Vec[int], methods: &Vec[int], grafts: &Vec[int], graft_symbol: int, span: int) -> bool {
    for i in 0..methods.len() {
        if grafts[i] == graft_symbol && facts::same_tome(rows, methods[i], span) {
            return true;
        }
    }
    return false;
}

/// The method that one graft gives a type, or `NONE`. The swaps are those of the
/// block that the method is in.
expose rite graft_method(rows: &mut Vec[int], links: &mut Map[int, int], receiver: int, name: int, span: int, swaps: &mut Vec[int]) -> int {
    vessel found = candidates(&*rows, &*links, receiver);
    vessel mut methods = Vec::new();
    vessel mut grafts = Vec::new();
    vessel mut blocks = Vec::new();
    for i in 0..found.len() {
        vessel method = arena::find(&*links, found[i] + METHODS_OF, name);
        vessel mut unused = Vec::new();
        if method != arena::NONE && applies_alone(&mut *rows, &mut *links, found[i], receiver, &mut unused) {
            methods.push(method);
            grafts.push(rows[found[i] + IMPL_GRAFT]);
            blocks.push(found[i]);
        }
    }
    vessel mut kept = Vec::new();
    vessel mut block = arena::NONE;
    for i in 0..methods.len() {
        if facts::same_tome(&*rows, methods[i], span) || !has_near(&*rows, &methods, &grafts, grafts[i], span) {
            kept.push(methods[i]);
            block = blocks[i];
        }
    }
    if kept.len() == 0 {
        return facts::defer(&mut *rows, span);
    }
    if kept.len() > 1 {
        report_methods(&mut *rows, span, faults::MANY_METHODS, name, &kept);
        return arena::NONE;
    }
    applies_alone(&mut *rows, &mut *links, block, receiver, &mut *swaps);
    return kept[0];
}

/// Whether some graft gives a type a method of this name.
expose rite has_graft_method(rows: &mut Vec[int], links: &mut Map[int, int], receiver: int, name: int) -> bool {
    vessel found = candidates(&*rows, &*links, receiver);
    for i in 0..found.len() {
        vessel mut unused = Vec::new();
        if arena::find(&*links, found[i] + METHODS_OF, name) != arena::NONE && applies_alone(&mut *rows, &mut *links, found[i], receiver, &mut unused) {
            return true;
        }
    }
    return false;
}

/// The method of a type by its name, or `NONE`.
expose rite method(rows: &mut Vec[int], links: &mut Map[int, int], receiver: int, name: int, span: int, swaps: &mut Vec[int]) -> int {
    if rows[receiver] == types::NAMED {
        vessel mut own = facts::first_of(&*rows, &*links, rows[receiver + types::DETAIL] + arena::METHODS_OF, name);
        while own != arena::NONE {
            vessel mut found = Vec::new();
            vessel mut visits = Vec::new();
            vessel pattern = rows[own + BLOCK_RECEIVER];
            vessel block = rows[own + BLOCK];
            if match_receiver(&mut *rows, &mut *links, pattern, receiver, block, &mut found) && satisfies(&mut *rows, &mut *links, &found, &mut visits) {
                for i in 0..found.len() {
                    swaps.push(found[i]);
                }
                return own;
            }
            own = rows[own + arena::NEXT];
        }
    } else if rows[receiver] == types::PARAMETER {
        vessel bound = bound_of(&*links, rows[receiver + types::DETAIL], rows[receiver + types::NAME]);
        if bound != arena::NONE && rows[bound] == types::GRAFT_BOUND {
            return bound_method(&mut *rows, &mut *links, bound, receiver, name, span, &mut *swaps);
        }
    }
    return graft_method(&mut *rows, &mut *links, receiver, name, span, &mut *swaps);
}

/// A projection: an associated tissue of a type that a bound describes.
expose rite projection(rows: &mut Vec[int], links: &mut Map[int, int], bound: int, receiver: int, name: int) -> int {
    vessel mut parts = Vec::new();
    parts.push(receiver);
    for i in 0..rows[bound + types::COUNT] {
        parts.push(rows[bound + types::PARTS + i]);
    }
    vessel symbol = rows[bound + types::DETAIL];
    return types::make(&mut *rows, &mut *links, types::PROJECTION, symbol, name, &parts);
}

// A method that the bound of a generic provides.
rite bound_method(rows: &mut Vec[int], links: &mut Map[int, int], bound: int, receiver: int, name: int, span: int, swaps: &mut Vec[int]) -> int {
    vessel symbol = rows[bound + types::DETAIL];
    if rows[symbol + arena::KNOWN] == 0 {
        return facts::defer(&mut *rows, span);
    }
    vessel found = arena::find(&*links, symbol + arena::METHODS_OF, name);
    if found == arena::NONE {
        vessel contract = rows[symbol + arena::INNER];
        return facts::refuse(&mut *rows, span, faults::NO_BOUND_RITE, name, 0, contract);
    }
    vessel count = rows[bound + types::COUNT];
    for i in 0..count {
        vessel generic = facts::generic_name(&*rows, symbol, i);
        swaps.push(types::parameter(&mut *rows, &mut *links, symbol, generic));
        swaps.push(rows[bound + types::PARTS + i]);
    }
    swaps.push(types::parameter(&mut *rows, &mut *links, symbol, SELF_TYPE));
    swaps.push(receiver);
    // The associated tissues are listed after the generics.
    for i in count..facts::generic_count(&*rows, symbol) {
        vessel member = facts::generic_name(&*rows, symbol, i);
        swaps.push(types::parameter(&mut *rows, &mut *links, symbol, member));
        swaps.push(projection(&mut *rows, &mut *links, bound, receiver, member));
    }
    return found;
}

/// What a `for` over this type gives, from its one implementation of `Iterator`.
expose rite iterator_item(rows: &mut Vec[int], links: &mut Map[int, int], receiver: int, span: int) -> int {
    vessel found = candidates(&*rows, &*links, receiver);
    vessel mut methods = Vec::new();
    vessel mut items = Vec::new();
    vessel mut near = false;
    for i in 0..found.len() {
        vessel implementation = found[i];
        vessel method = arena::find(&*links, implementation + METHODS_OF, NEXT);
        if rows[rows[implementation + IMPL_GRAFT] + arena::NAME] != ITERATOR || rows[rows[implementation + IMPL_BOUND] + types::COUNT] != 0 || method == arena::NONE {
            continue;
        }
        vessel signature = rows[method + SIGNATURE];
        if rows[signature + types::COUNT] != 2 {
            continue;
        }
        vessel own = rows[signature + types::PARTS];
        vessel result = rows[signature + types::PARTS + 1];
        vessel mut swaps = Vec::new();
        if rows[own] == types::REF && rows[own + types::DETAIL] == 1 && rows[result] == types::OPTION && applies_alone(&mut *rows, &mut *links, implementation, receiver, &mut swaps) {
            vessel item = rows[result + types::PARTS];
            methods.push(method);
            items.push(types::substitute(&mut *rows, &mut *links, item, &swaps));
            near = near || facts::same_tome(&*rows, method, span);
        }
    }
    vessel mut kept = Vec::new();
    vessel mut item = types::NONE;
    for i in 0..methods.len() {
        if !near || facts::same_tome(&*rows, methods[i], span) {
            kept.push(methods[i]);
            item = items[i];
        }
    }
    if kept.len() == 0 {
        return facts::defer(&mut *rows, span);
    }
    if kept.len() > 1 {
        report_methods(&mut *rows, span, faults::MANY_ITERATORS, 0, &kept);
        return arena::NONE;
    }
    rows[span + facts::ITERATOR] = kept[0];
    return item;
}
