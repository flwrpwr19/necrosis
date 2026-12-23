// Makes the two sides of a use agree, and settles what a use leaves open.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft bounds;
graft facts;
graft faults;
graft names::COPY;
graft solver;
graft types;

/// What a pulse holds, when the other side does not ask for a pulse. Otherwise the
/// type itself.
rite read_pulse(rows: &mut Vec[int], links: &mut Map[int, int], expected: int, actual: int) -> int {
    vessel held = solver::head(&*rows, actual);
    vessel asked = rows[solver::head(&*rows, expected)];
    if rows[held] != types::PULSE || asked == types::PULSE || asked == types::VAR || asked == types::PARAMETER {
        return actual;
    }
    vessel inner = rows[held + types::PARTS];
    return solver::normalize(&mut *rows, &mut *links, inner);
}

/// What a pulse holds, or the type itself.
expose rite pulse_value(rows: &mut Vec[int], links: &mut Map[int, int], ty: int) -> int {
    vessel held = solver::head(&*rows, ty);
    if rows[held] != types::PULSE {
        return ty;
    }
    vessel inner = rows[held + types::PARTS];
    return solver::normalize(&mut *rows, &mut *links, inner);
}

// A reference to an array is one to a slice, and a reference to an owner is one to
// what it owns, when the other side asks for that. Otherwise the type itself.
rite coerce(rows: &mut Vec[int], links: &mut Map[int, int], expected: int, found: int) -> int {
    if rows[expected] != types::REF || rows[found] != types::REF || rows[expected + types::DETAIL] != rows[found + types::DETAIL] {
        return found;
    }
    vessel mutable = rows[found + types::DETAIL];
    vessel asked = rows[solver::head(&*rows, rows[expected + types::PARTS])];
    vessel inner = solver::head(&*rows, rows[found + types::PARTS]);
    if rows[inner] == types::ARRAY && asked == types::SLICE {
        vessel element = rows[inner + types::PARTS];
        vessel slice = types::one(&mut *rows, &mut *links, types::SLICE, element);
        return types::reference(&mut *rows, &mut *links, slice, mutable);
    }
    if rows[inner] == types::OWNED && asked != types::OWNED && asked != types::VAR && asked != types::PARAMETER {
        vessel owned = rows[inner + types::PARTS];
        return types::reference(&mut *rows, &mut *links, owned, mutable);
    }
    return found;
}

/// Require two types to be equal. Without one of them there is nothing to check.
expose rite check(rows: &mut Vec[int], links: &mut Map[int, int], expected: int, found: int, span: int, origin: int) -> bool {
    if expected == types::NONE || found == types::NONE {
        return false;
    }
    vessel value = read_pulse(&mut *rows, &mut *links, expected, found);
    vessel actual = coerce(&mut *rows, &mut *links, expected, value);
    if solver::unify(&mut *rows, &mut *links, expected, actual) {
        return true;
    }
    vessel left = rows[arena::PROBLEM_EXPECTED];
    vessel right = rows[arena::PROBLEM_FOUND];
    if rows[arena::PROBLEM] == solver::INFINITE {
        facts::refuse(&mut *rows, span, faults::INFINITE, right, 0, origin);
    } else {
        facts::refuse(&mut *rows, span, faults::MISMATCH, left, right, origin);
    }
    return false;
}

/// A rite type from the types of its parameters, whose last part is the result.
rite function(rows: &mut Vec[int], links: &mut Map[int, int], arguments: &Vec[int], result: int) -> int {
    vessel mut parts = Vec::new();
    for i in 0..arguments.len() {
        parts.push(arguments[i]);
    }
    parts.push(result);
    return types::make(&mut *rows, &mut *links, types::FUNCTION, 0, 0, &parts);
}

/// The type of a call, or `NONE`.
expose rite call(rows: &mut Vec[int], links: &mut Map[int, int], callable: int, arguments: &Vec[int], span: int, origin: int) -> int {
    vessel result = solver::fresh(&mut *rows);
    vessel expected = solver::normalize(&mut *rows, &mut *links, callable);
    vessel mut agrees = false;
    if rows[expected] == types::FUNCTION {
        vessel mut actual = Vec::new();
        for i in 0..arguments.len() {
            vessel mut argument = arguments[i];
            if i + 1 < rows[expected + types::COUNT] {
                vessel asked = rows[expected + types::PARTS + i];
                argument = read_pulse(&mut *rows, &mut *links, asked, argument);
                argument = coerce(&mut *rows, &mut *links, asked, argument);
            }
            actual.push(argument);
        }
        vessel used = function(&mut *rows, &mut *links, &actual, result);
        agrees = check(&mut *rows, &mut *links, callable, used, span, origin);
    } else {
        vessel used = function(&mut *rows, &mut *links, arguments, result);
        agrees = check(&mut *rows, &mut *links, used, callable, span, origin);
    }
    if !agrees {
        return types::NONE;
    }
    settle_projections(&mut *rows, &mut *links, false);
    // A call that never returns must be known at once, for what follows it.
    if rows[solver::head(&*rows, result)] == types::NEVER {
        return types::leaf(&*rows, types::NEVER);
    }
    return result;
}

/* ----------------------------------------------------------------- open duties */

/// Put a variable in place of each projection of a type, to be settled later.
expose rite open_projections(rows: &mut Vec[int], links: &mut Map[int, int], ty: int, span: int) -> int {
    if rows[ty + types::GENERIC] == 0 || rows[ty + types::COUNT] == 0 {
        return ty;
    }
    vessel mut parts = Vec::new();
    for i in 0..rows[ty + types::COUNT] {
        vessel part = rows[ty + types::PARTS + i];
        parts.push(open_projections(&mut *rows, &mut *links, part, span));
    }
    vessel opened = types::rebuild(&mut *rows, &mut *links, ty, &parts);
    if rows[opened] != types::PROJECTION {
        return opened;
    }
    vessel result = solver::fresh(&mut *rows);
    facts::owe(&mut *rows, arena::PROJECTIONS, arena::ASSOCIATED, span, result, opened);
    return result;
}

// The graft of a projection with its arguments, as a bound.
rite projected_bound(rows: &mut Vec[int], links: &mut Map[int, int], projection: int) -> int {
    vessel mut arguments = Vec::new();
    for i in 1..rows[projection + types::COUNT] {
        arguments.push(rows[projection + types::PARTS + i]);
    }
    vessel symbol = rows[projection + types::DETAIL];
    return types::make(&mut *rows, &mut *links, types::GRAFT_BOUND, symbol, 0, &arguments);
}

// Whether a projection is settled now. One without an implementation is reported by
// the bound of its receiver.
rite settle(rows: &mut Vec[int], links: &mut Map[int, int], entry: int, last: bool) -> bool {
    vessel written = rows[entry + facts::OWED];
    vessel projection = solver::normalize(&mut *rows, &mut *links, written);
    if rows[projection + types::OPEN] == 1 {
        return false;
    }
    vessel receiver = rows[projection + types::PARTS];
    vessel name = rows[projection + types::NAME];
    vessel mut found = projection;
    if rows[receiver] != types::PARAMETER && rows[receiver] != types::PROJECTION {
        vessel bound = projected_bound(&mut *rows, &mut *links, projection);
        found = bounds::associated(&mut *rows, &mut *links, receiver, bound, name, entry);
    }
    if found == types::NONE {
        return last;
    }
    vessel origin = rows[rows[projection + types::DETAIL] + arena::INNER];
    if found == bounds::UNKNOWN {
        facts::refuse(&mut *rows, entry, faults::MANY_ASSOCIATED, name, 0, origin);
    } else {
        vessel result = rows[entry + facts::OWED_TYPE];
        check(&mut *rows, &mut *links, found, result, entry, origin);
    }
    return true;
}

/// Settle projections until none of the rest can be. The last time, the rest is deferred.
expose rite settle_projections(rows: &mut Vec[int], links: &mut Map[int, int], last: bool) {
    vessel mut progress = rows[arena::PROJECTIONS] != arena::NONE;
    while progress {
        progress = false;
        vessel mut entry = rows[arena::PROJECTIONS];
        rows[arena::PROJECTIONS] = arena::NONE;
        rows[arena::PROJECTIONS + 1] = arena::NONE;
        while entry != arena::NONE {
            vessel next = rows[entry + arena::NEXT];
            rows[entry + arena::NEXT] = arena::NONE;
            if settle(&mut *rows, &mut *links, entry, last) {
                progress = true;
            } else {
                arena::append(&mut *rows, arena::PROJECTIONS, entry);
            }
            entry = next;
        }
    }
    if last {
        vessel mut entry = rows[arena::PROJECTIONS];
        while entry != arena::NONE {
            facts::defer(&mut *rows, entry);
            entry = rows[entry + arena::NEXT];
        }
    }
}

/// Check every bound that a use has to satisfy.
expose rite settle_obligations(rows: &mut Vec[int], links: &mut Map[int, int]) {
    vessel mut entry = rows[arena::OBLIGATIONS];
    while entry != arena::NONE {
        vessel written = rows[entry + facts::OWED_TYPE];
        vessel ty = solver::normalize(&mut *rows, &mut *links, written);
        vessel owed = rows[entry + facts::OWED];
        vessel bound = solver::normalize(&mut *rows, &mut *links, owed);
        vessel is_copy = rows[bound] == types::BUILTIN_BOUND && rows[bound + types::NAME] == COPY;
        if rows[ty] == types::VAR || is_copy && bounds::copy_status(&*rows, &*links, ty) == bounds::UNKNOWN {
            facts::defer(&mut *rows, entry);
        } else if !bounds::supports(&mut *rows, &mut *links, ty, bound) {
            if rows[bound] == types::GRAFT_BOUND {
                vessel symbol = rows[bound + types::DETAIL];
                vessel name = rows[symbol + arena::NAME];
                facts::refuse(&mut *rows, entry, faults::UNSATISFIED, ty, name, symbol);
            } else {
                vessel name = rows[bound + types::NAME];
                facts::refuse(&mut *rows, entry, faults::UNSATISFIED, ty, name, arena::NONE);
            }
        }
        entry = rows[entry + arena::NEXT];
    }
}
