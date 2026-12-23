// Finds the types that make the constraints of a project equal.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft types;

// What went wrong in the last constraint that failed.
expose fossil MISMATCH: int = 1;
expose fossil INFINITE: int = 2;

/// A new variable.
expose rite fresh(rows: &mut Vec[int]) -> int {
    vessel id = rows[arena::VARIABLE_COUNT];
    rows[arena::VARIABLE_COUNT] = id + 1;
    vessel row = rows.len();
    rows.push(types::VAR);
    rows.push(0);
    rows.push(id);
    rows.push(row);
    rows.push(1);
    for _ in types::GENERIC..types::RAISED + 1 {
        rows.push(0);
    }
    return row;
}

// The variable that stands for its whole group. The walk stays short because the
// lower group always joins the higher one.
rite root(rows: &Vec[int], variable: int) -> int {
    vessel mut at = variable;
    while rows[at + types::PARENT] != at {
        at = rows[at + types::PARENT];
    }
    return at;
}

/// The variable or the type that a type stands for, with its parts as they are.
expose rite head(rows: &Vec[int], ty: int) -> int {
    if rows[ty] != types::VAR {
        return ty;
    }
    vessel top = root(rows, ty);
    if rows[top + types::BINDING] != types::NONE {
        return rows[top + types::BINDING];
    }
    return top;
}

/// The type with every variable replaced by what it stands for.
expose rite normalize(rows: &mut Vec[int], links: &mut Map[int, int], ty: int) -> int {
    vessel top = head(&*rows, ty);
    if rows[top] == types::VAR || rows[top + types::OPEN] == 0 {
        return top;
    }
    vessel mut parts = Vec::new();
    for i in 0..rows[top + types::COUNT] {
        vessel part = rows[top + types::PARTS + i];
        parts.push(normalize(&mut *rows, &mut *links, part));
    }
    return types::rebuild(&mut *rows, &mut *links, top, &parts);
}

rite change(rows: &mut Vec[int], variable: int) {
    vessel last = rows[arena::TRAIL];
    rows[variable + types::TRAIL] = last;
    rows[arena::TRAIL] = variable;
}

rite unite(rows: &mut Vec[int], first: int, second: int) {
    if first == second {
        return;
    }
    vessel mut parent = first;
    vessel mut child = second;
    if rows[first + types::RANK] < rows[second + types::RANK] {
        parent = second;
        child = first;
    }
    change(&mut *rows, child);
    rows[child + types::PARENT] = parent;
    if rows[parent + types::RANK] == rows[child + types::RANK] {
        rows[parent + types::RANK] = rows[parent + types::RANK] + 1;
        rows[child + types::RAISED] = 1;
    } else {
        rows[child + types::RAISED] = 0;
    }
}

rite occurs(rows: &Vec[int], variable: int, ty: int) -> bool {
    vessel top = head(rows, ty);
    if rows[top] == types::VAR {
        return top == variable;
    }
    if rows[top + types::OPEN] == 0 {
        return false;
    }
    for i in 0..rows[top + types::COUNT] {
        if occurs(rows, variable, rows[top + types::PARTS + i]) {
            return true;
        }
    }
    return false;
}

rite fail(rows: &mut Vec[int], links: &mut Map[int, int], problem: int, expected: int, found: int) -> bool {
    vessel left = normalize(&mut *rows, &mut *links, expected);
    vessel right = normalize(&mut *rows, &mut *links, found);
    rows[arena::PROBLEM] = problem;
    rows[arena::PROBLEM_EXPECTED] = left;
    rows[arena::PROBLEM_FOUND] = right;
    return false;
}

rite bind(rows: &mut Vec[int], links: &mut Map[int, int], variable: int, ty: int) -> bool {
    if occurs(&*rows, variable, ty) {
        return fail(&mut *rows, &mut *links, INFINITE, variable, ty);
    }
    change(&mut *rows, variable);
    rows[variable + types::BINDING] = ty;
    return true;
}

rite constrain_parts(rows: &mut Vec[int], links: &mut Map[int, int], expected: int, found: int, first: int) -> bool {
    for i in first..rows[expected + types::COUNT] {
        vessel left = rows[expected + types::PARTS + i];
        vessel right = rows[found + types::PARTS + i];
        if !constrain(&mut *rows, &mut *links, left, right) {
            return false;
        }
    }
    return true;
}

rite constrain(rows: &mut Vec[int], links: &mut Map[int, int], first: int, second: int) -> bool {
    vessel expected = head(&*rows, first);
    vessel found = head(&*rows, second);
    if expected == found {
        return true;
    }
    if rows[expected] == types::VAR {
        if rows[found] == types::VAR {
            unite(&mut *rows, expected, found);
            return true;
        }
        return bind(&mut *rows, &mut *links, expected, found);
    }
    if rows[found] == types::VAR {
        return bind(&mut *rows, &mut *links, found, expected);
    }
    vessel kind = rows[expected];
    if kind == types::PARAMETER || rows[found] != kind || rows[found + types::DETAIL] != rows[expected + types::DETAIL] || rows[found + types::NAME] != rows[expected + types::NAME] || rows[found + types::COUNT] != rows[expected + types::COUNT] {
        return fail(&mut *rows, &mut *links, MISMATCH, expected, found);
    }
    if kind != types::PROJECTION {
        return constrain_parts(&mut *rows, &mut *links, expected, found, 0);
    }
    // The receiver of a projection comes after its arguments.
    vessel receiver = rows[expected + types::PARTS];
    vessel other = rows[found + types::PARTS];
    return constrain_parts(&mut *rows, &mut *links, expected, found, 1) && constrain(&mut *rows, &mut *links, receiver, other);
}

/// Make two types equal. A constraint that fails changes nothing and leaves its
/// problem in the header.
expose rite unify(rows: &mut Vec[int], links: &mut Map[int, int], expected: int, found: int) -> bool {
    rows[arena::TRAIL] = arena::NONE;
    vessel agrees = constrain(&mut *rows, &mut *links, expected, found);
    if !agrees {
        undo(&mut *rows);
    }
    return agrees;
}

/// Whether two types can be equal. This changes nothing.
expose rite can_unify(rows: &mut Vec[int], links: &mut Map[int, int], expected: int, found: int) -> bool {
    rows[arena::TRAIL] = arena::NONE;
    vessel agrees = constrain(&mut *rows, &mut *links, expected, found);
    undo(&mut *rows);
    return agrees;
}

// Take back every change of the last constraint, from the newest to the oldest.
rite undo(rows: &mut Vec[int]) {
    vessel mut variable = rows[arena::TRAIL];
    while variable != arena::NONE {
        vessel parent = rows[variable + types::PARENT];
        if parent != variable {
            if rows[variable + types::RAISED] == 1 {
                rows[parent + types::RANK] = rows[parent + types::RANK] - 1;
            }
            rows[variable + types::PARENT] = variable;
        }
        rows[variable + types::BINDING] = types::NONE;
        variable = rows[variable + types::TRAIL];
    }
}

/// Add the free variables of a type to a list that stays in the order of their numbers.
expose rite add_free(rows: &Vec[int], ty: int, variables: &mut Vec[int]) {
    vessel top = head(rows, ty);
    if rows[top] == types::VAR {
        vessel mut at = variables.len();
        while at > 0 && variables[at - 1] > top {
            at = at - 1;
        }
        if at > 0 && variables[at - 1] == top {
            return;
        }
        variables.push(top);
        vessel mut last = variables.len() - 1;
        while last > at {
            vessel moved = variables[last - 1];
            variables[last] = moved;
            last = last - 1;
        }
        variables[at] = top;
    } else if rows[top + types::OPEN] == 1 {
        for i in 0..rows[top + types::COUNT] {
            add_free(rows, rows[top + types::PARTS + i], &mut *variables);
        }
    }
}

/// Replace the free variables of a type in a list by zero.
expose rite capture(rows: &Vec[int], ty: int, variables: &mut Vec[int]) {
    vessel top = head(rows, ty);
    if rows[top] == types::VAR {
        for i in 0..variables.len() {
            if variables[i] == top {
                variables[i] = 0;
            }
        }
    } else if rows[top + types::OPEN] == 1 {
        for i in 0..rows[top + types::COUNT] {
            capture(rows, rows[top + types::PARTS + i], &mut *variables);
        }
    }
}

/// A type that each use copies with new variables in place of these. Zeros are left out.
expose rite scheme(rows: &mut Vec[int], ty: int, variables: &Vec[int]) -> int {
    vessel mut count = 0;
    for i in 0..variables.len() {
        if variables[i] != 0 {
            count = count + 1;
        }
    }
    if count == 0 {
        return ty;
    }
    vessel row = rows.len();
    rows.push(types::SCHEME);
    rows.push(0);
    rows.push(ty);
    rows.push(0);
    rows.push(0);
    rows.push(0);
    rows.push(count);
    for i in 0..variables.len() {
        if variables[i] != 0 {
            rows.push(variables[i]);
        }
    }
    return row;
}

/// The type of a scheme, or of a plain type.
expose rite body(rows: &Vec[int], scheme: int) -> int {
    if rows[scheme] == types::SCHEME {
        return rows[scheme + types::DETAIL];
    }
    return scheme;
}

/// One use of a scheme, or of a plain type.
expose rite instantiate(rows: &mut Vec[int], links: &mut Map[int, int], scheme: int) -> int {
    if rows[scheme] != types::SCHEME {
        return scheme;
    }
    vessel mut swaps = Vec::new();
    for i in 0..rows[scheme + types::COUNT] {
        swaps.push(rows[scheme + types::PARTS + i]);
        swaps.push(fresh(&mut *rows));
    }
    vessel ty = rows[scheme + types::DETAIL];
    return types::substitute(&mut *rows, &mut *links, ty, &swaps);
}
