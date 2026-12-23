// Finds vessels that are used before they have a value or after they are moved.
//
// A state is a flat list of facts: a vessel, the path of a field in it, whether it has
// no value yet, and where it was moved. Anything without a fact can be used.

graft std::collections::Vec;
graft arena;
graft facts;
graft faults;
graft graph;

fossil VESSEL: int = 0;
fossil PATH: int = 1;
fossil UNINITIALIZED: int = 2;
fossil MOVED: int = 3;
fossil FACT: int = 4;

// The earlier of two places where something was moved.
rite earlier(rows: &Vec[int], first: int, second: int) -> int {
    if first == arena::NONE || second != arena::NONE && rows[second + arena::START] < rows[first + arena::START] {
        return second;
    }
    return first;
}

rite remove(state: &mut Vec[int], at: int) {
    vessel last = state.len() - FACT;
    for i in 0..FACT {
        vessel moved = state[last + i];
        state[at + i] = moved;
    }
    for _ in 0..FACT {
        state.pop();
    }
}

// Forget what is known about a vessel, or about a field and what is inside of it.
rite forget(rows: &Vec[int], state: &mut Vec[int], vessel_row: int, path: int) {
    vessel mut at = 0;
    while at < state.len() {
        if state[at + VESSEL] == vessel_row && graph::starts_with(rows, state[at + PATH], path) {
            remove(&mut *state, at);
        } else {
            at = at + FACT;
        }
    }
}

rite find(state: &Vec[int], vessel_row: int, path: int) -> int {
    for i in 0..state.len() / FACT {
        if state[i * FACT + VESSEL] == vessel_row && state[i * FACT + PATH] == path {
            return i * FACT;
        }
    }
    return -1;
}

rite add_fact(state: &mut Vec[int], vessel_row: int, path: int, uninitialized: int, moved: int) {
    state.push(vessel_row);
    state.push(path);
    state.push(uninitialized);
    state.push(moved);
}

rite is_store(kind: int) -> bool {
    return kind == graph::WRITE || kind == graph::STORE_BORROW || kind == graph::STORE_ALIAS;
}

rite apply(rows: &Vec[int], flow: &Vec[int], state: &mut Vec[int], event: int) {
    vessel kind = flow[event + graph::KIND];
    vessel target = flow[event + graph::VESSEL];
    vessel path = flow[event + graph::PATH];
    if kind == graph::UNINITIALIZED {
        forget(rows, &mut *state, target, graph::NONE);
        add_fact(&mut *state, target, graph::NONE, 1, arena::NONE);
    } else if is_store(kind) {
        forget(rows, &mut *state, target, path);
    } else if kind == graph::EXTEND_ALIAS || kind == graph::END_SCOPE {
        forget(rows, &mut *state, target, graph::NONE);
    } else if kind == graph::MOVE {
        vessel span = flow[event + graph::SPAN];
        vessel at = find(&*state, target, path);
        if at == -1 {
            add_fact(&mut *state, target, path, 0, span);
        } else {
            vessel moved = earlier(rows, state[at + MOVED], span);
            state[at + MOVED] = moved;
        }
    }
}

/* --------------------------------------------------------------- the fixed point */

// The state at the start of a block is a length and its facts in the pool.
rite load(pool: &Vec[int], place: int) -> Vec[int] {
    vessel mut state = Vec::new();
    for i in 0..pool[place] {
        state.push(pool[place + 1 + i]);
    }
    return state;
}

rite save(pool: &mut Vec[int], state: &Vec[int]) -> int {
    vessel place = pool.len();
    pool.push(state.len());
    for i in 0..state.len() {
        pool.push(state[i]);
    }
    return place;
}

// Add the facts at the end of one block to those at the start of another.
rite merge(rows: &Vec[int], state: &mut Vec[int], input: &Vec[int]) -> bool {
    vessel mut changed = false;
    for i in 0..input.len() / FACT {
        vessel fact = i * FACT;
        vessel at = find(&*state, input[fact + VESSEL], input[fact + PATH]);
        if at == -1 {
            add_fact(&mut *state, input[fact + VESSEL], input[fact + PATH], input[fact + UNINITIALIZED], input[fact + MOVED]);
            changed = true;
        } else {
            vessel moved = earlier(rows, state[at + MOVED], input[fact + MOVED]);
            if moved != state[at + MOVED] || input[fact + UNINITIALIZED] > state[at + UNINITIALIZED] {
                state[at + MOVED] = moved;
                if input[fact + UNINITIALIZED] == 1 {
                    state[at + UNINITIALIZED] = 1;
                }
                changed = true;
            }
        }
    }
    return changed;
}

rite solve(rows: &Vec[int], flow: &mut Vec[int], pool: &mut Vec[int]) {
    vessel empty = Vec::new();
    vessel first = flow[graph::BLOCKS];
    flow[first + graph::ENTRY] = save(&mut *pool, &empty);
    vessel mut queue = Vec::new();
    queue.push(first);
    vessel mut head = 0;
    while head < queue.len() {
        vessel block = queue[head];
        head = head + 1;
        vessel mut after = load(&*pool, flow[block + graph::ENTRY]);
        vessel mut event = flow[block + graph::EVENTS];
        while event != graph::NONE {
            apply(rows, &*flow, &mut after, event);
            event = flow[event + graph::NEXT];
        }
        vessel mut edge = flow[block + graph::SUCCESSORS];
        while edge != graph::NONE {
            vessel to = flow[edge + graph::TO];
            vessel known = flow[to + graph::ENTRY];
            if known == graph::NONE {
                flow[to + graph::ENTRY] = save(&mut *pool, &after);
                queue.push(to);
            } else {
                vessel mut state = load(&*pool, known);
                if merge(rows, &mut state, &after) {
                    flow[to + graph::ENTRY] = save(&mut *pool, &state);
                    queue.push(to);
                }
            }
            edge = flow[edge + graph::NEXT];
        }
    }
}

/* --------------------------------------------------------------------- lesions */

// Report the use of a place, if a fact about it or the vessel around it says so.
rite check_use(rows: &mut Vec[int], flow: &Vec[int], state: &Vec[int], event: int, writing: bool) {
    vessel target = flow[event + graph::VESSEL];
    vessel path = flow[event + graph::PATH];
    vessel mut uninitialized = false;
    vessel mut moved = arena::NONE;
    for i in 0..state.len() / FACT {
        vessel fact = i * FACT;
        vessel known = state[fact + PATH];
        if state[fact + VESSEL] == target {
            // A write to a field can replace what was moved out of it, but the vessel
            // around it must have a value.
            vessel mut matters = graph::starts_with(&*rows, path, known);
            if writing {
                matters = matters && known != path;
            } else {
                matters = matters || graph::starts_with(&*rows, known, path);
            }
            if matters {
                uninitialized = uninitialized || state[fact + UNINITIALIZED] == 1;
                moved = earlier(&*rows, moved, state[fact + MOVED]);
            }
        }
    }
    vessel name = flow[target + graph::NAME];
    vessel span = flow[event + graph::SPAN];
    if uninitialized {
        facts::refuse(&mut *rows, span, faults::UNINITIATED, name, 0, flow[target + graph::PLACE]);
    } else if moved != arena::NONE {
        vessel mut fault = faults::MOVED;
        if facts::same_place(&*rows, moved, span) {
            fault = faults::MOVED_BY_LOOP;
        }
        facts::refuse(&mut *rows, span, fault, name, 0, moved);
    }
}

rite is_use(kind: int) -> bool {
    return kind == graph::READ || kind == graph::MOVE || kind == graph::MUT_BORROW || kind == graph::DEREF_WRITE || kind == graph::RESERVE_BORROW || kind == graph::ACTIVATE_BORROW;
}

/// Report what is wrong with the moves of a rite, and the vessels that nothing reads.
expose rite analyze(rows: &mut Vec[int], flow: &mut Vec[int]) {
    // No state starts at zero, which stands for a block that nothing reaches.
    vessel mut pool = Vec::new();
    pool.push(0);
    solve(&*rows, &mut *flow, &mut pool);
    vessel mut block = flow[graph::BLOCKS];
    while block != graph::NONE {
        if flow[block + graph::ENTRY] != graph::NONE {
            vessel mut state = load(&pool, flow[block + graph::ENTRY]);
            vessel mut event = flow[block + graph::EVENTS];
            while event != graph::NONE {
                vessel kind = flow[event + graph::KIND];
                if is_use(kind) {
                    flow[flow[event + graph::VESSEL] + graph::USED] = 1;
                    check_use(&mut *rows, &*flow, &state, event, false);
                } else if is_store(kind) && flow[event + graph::PATH] != graph::NONE {
                    check_use(&mut *rows, &*flow, &state, event, true);
                }
                apply(&*rows, &*flow, &mut state, event);
                event = flow[event + graph::NEXT];
            }
        }
        flow[block + graph::ENTRY] = graph::NONE;
        block = flow[block + graph::NEXT];
    }
    vessel mut declared = flow[graph::VESSELS];
    while declared != graph::NONE {
        if flow[declared + graph::REPORTED] == 1 && flow[declared + graph::USED] == 0 {
            facts::refuse(&mut *rows, flow[declared + graph::PLACE], faults::NEVER_READ, flow[declared + graph::NAME], 0, arena::NONE);
        }
        declared = flow[declared + graph::NEXT];
    }
}
