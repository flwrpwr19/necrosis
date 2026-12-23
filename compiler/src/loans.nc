// Finds uses of a vessel that a live borrow forbids, and borrows that outlive what
// they borrow.
//
// What holds which loans is a flat list of facts: a vessel, the path of a field in it,
// and an origin, which is a loan or a parameter. A vessel is live where something can
// still read it, and so are the loans that it holds.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft facts;
graft faults;
graft graph;
graft names::STATIC;

fossil HOLDER: int = 0;
fossil PATH: int = 1;
fossil ORIGIN: int = 2;
fossil FACT: int = 3;

// An origin is the row of a parameter, or the row of a loan after this. Parameters come
// before loans.
fossil LOAN: int = 1099511627776;

// A live vessel and the path of the field that is read.
fossil LIVE: int = 2;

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

rite remove(state: &mut Vec[int], at: int, size: int) {
    vessel last = state.len() - size;
    for i in 0..size {
        vessel moved = state[last + i];
        state[at + i] = moved;
    }
    for _ in 0..size {
        state.pop();
    }
}

// Remove what a list has for a vessel, or for a field of it and what is inside.
rite forget(rows: &Vec[int], state: &mut Vec[int], holder: int, path: int, size: int) {
    vessel mut at = 0;
    while at < state.len() {
        if state[at] == holder && graph::starts_with(rows, state[at + PATH], path) {
            remove(&mut *state, at, size);
        } else {
            at = at + size;
        }
    }
}

/* -------------------------------------------------------------------- liveness */

rite add_live(flow: &Vec[int], live: &mut Vec[int], target: int, path: int) -> bool {
    // Only a vessel that can hold a loan matters.
    if flow[target + graph::IS_HOLDER] == 0 {
        return false;
    }
    for i in 0..live.len() / LIVE {
        if live[i * LIVE] == target && live[i * LIVE + PATH] == path {
            return false;
        }
    }
    live.push(target);
    live.push(path);
    return true;
}

// Go back over an event.
rite before(rows: &Vec[int], flow: &Vec[int], live: &mut Vec[int], event: int) {
    vessel kind = flow[event + graph::KIND];
    vessel target = flow[event + graph::VESSEL];
    vessel path = flow[event + graph::PATH];
    if kind == graph::WRITE || kind == graph::UNINITIALIZED || kind == graph::END_SCOPE || kind == graph::STORE_BORROW || kind == graph::STORE_ALIAS {
        forget(rows, &mut *live, target, path, LIVE);
    } else if kind != graph::EXTEND_ALIAS {
        add_live(flow, &mut *live, target, path);
    }
    if kind == graph::STORE_ALIAS || kind == graph::EXTEND_ALIAS {
        add_live(flow, &mut *live, flow[event + graph::SOURCE], flow[event + graph::SOURCE_PATH]);
    }
}

rite events_backwards(flow: &Vec[int], block: int) -> Vec[int] {
    vessel mut events = Vec::new();
    vessel mut event = flow[block + graph::EVENTS];
    while event != graph::NONE {
        events.push(event);
        event = flow[event + graph::NEXT];
    }
    vessel count = events.len();
    for i in 0..count / 2 {
        vessel first = events[i];
        vessel last = events[count - 1 - i];
        events[i] = last;
        events[count - 1 - i] = first;
    }
    return events;
}

// Find what is live at the end of each block, from the last block to the first.
rite solve_live(rows: &Vec[int], flow: &mut Vec[int], pool: &mut Vec[int]) {
    vessel empty = Vec::new();
    vessel nothing = save(&mut *pool, &empty);
    vessel mut queue = Vec::new();
    vessel mut block = flow[graph::BLOCKS];
    while block != graph::NONE {
        flow[block + graph::ENTRY] = nothing;
        queue.push(block);
        block = flow[block + graph::NEXT];
    }
    vessel initial = queue.len();
    vessel mut head = 0;
    while head < queue.len() {
        vessel mut current = queue[head];
        if head < initial {
            current = queue[initial - 1 - head];
        }
        head = head + 1;
        vessel mut live = Vec::new();
        vessel mut edge = flow[current + graph::SUCCESSORS];
        while edge != graph::NONE {
            vessel next = load(&*pool, flow[flow[edge + graph::TO] + graph::ENTRY]);
            for i in 0..next.len() / LIVE {
                add_live(&*flow, &mut live, next[i * LIVE], next[i * LIVE + PATH]);
            }
            edge = flow[edge + graph::NEXT];
        }
        flow[current + graph::EXIT] = save(&mut *pool, &live);
        vessel events = events_backwards(&*flow, current);
        for i in 0..events.len() {
            before(rows, &*flow, &mut live, events[i]);
        }
        vessel mut known = load(&*pool, flow[current + graph::ENTRY]);
        vessel mut changed = known.len() != live.len();
        for i in 0..live.len() / LIVE {
            if add_live(&*flow, &mut known, live[i * LIVE], live[i * LIVE + PATH]) {
                changed = true;
            }
        }
        if changed {
            flow[current + graph::ENTRY] = save(&mut *pool, &live);
            edge = flow[current + graph::PREDECESSORS];
            while edge != graph::NONE {
                queue.push(flow[edge + graph::TO]);
                edge = flow[edge + graph::NEXT];
            }
        }
    }
}

/* --------------------------------------------------------------------- origins */

rite add_origin(state: &mut Vec[int], holder: int, path: int, origin: int) -> bool {
    for i in 0..state.len() / FACT {
        vessel fact = i * FACT;
        if state[fact + HOLDER] == holder && state[fact + PATH] == path && state[fact + ORIGIN] == origin {
            return false;
        }
    }
    state.push(holder);
    state.push(path);
    state.push(origin);
    return true;
}

rite copy_origins(rows: &mut Vec[int], links: &mut Map[int, int], flow: &Vec[int], state: &mut Vec[int], event: int) {
    vessel target = flow[event + graph::VESSEL];
    vessel path = flow[event + graph::PATH];
    vessel source = flow[event + graph::SOURCE];
    vessel source_path = flow[event + graph::SOURCE_PATH];
    vessel mut copied = Vec::new();
    for i in 0..state.len() / FACT {
        vessel fact = i * FACT;
        vessel held = state[fact + PATH];
        if state[fact + HOLDER] == source && graph::overlaps(&*rows, held, source_path) {
            // A loan of the whole source can be one of any field in it.
            if flow[event + graph::FLATTEN] == 1 {
                copied.push(path);
            } else {
                copied.push(graph::rebase(&mut *rows, &mut *links, held, source_path, path));
            }
            copied.push(state[fact + ORIGIN]);
        }
    }
    if flow[event + graph::MOVED] == 1 {
        forget(&*rows, &mut *state, source, source_path, FACT);
    }
    if flow[event + graph::KIND] == graph::STORE_ALIAS {
        forget(&*rows, &mut *state, target, path, FACT);
    }
    for i in 0..copied.len() / 2 {
        add_origin(&mut *state, target, copied[i * 2], copied[i * 2 + 1]);
    }
}

// Go forward over an event.
rite after(rows: &mut Vec[int], links: &mut Map[int, int], flow: &Vec[int], state: &mut Vec[int], event: int) {
    vessel kind = flow[event + graph::KIND];
    vessel target = flow[event + graph::VESSEL];
    vessel path = flow[event + graph::PATH];
    if kind == graph::STORE_BORROW {
        forget(&*rows, &mut *state, target, path, FACT);
        add_origin(&mut *state, target, path, flow[event + graph::SOURCE] + LOAN);
    } else if kind == graph::STORE_ALIAS || kind == graph::EXTEND_ALIAS {
        copy_origins(&mut *rows, &mut *links, flow, &mut *state, event);
    } else if kind == graph::WRITE || kind == graph::UNINITIALIZED {
        forget(&*rows, &mut *state, target, path, FACT);
        // The first write to a parameter is the call.
        if kind == graph::WRITE && flow[target + graph::IS_PARAMETER] == 1 && flow[target + graph::HOLDS_LOAN] == 1 && facts::same_place(&*rows, flow[event + graph::SPAN], flow[target + graph::PLACE]) {
            forget(&*rows, &mut *state, target, graph::NONE, FACT);
            add_origin(&mut *state, target, graph::NONE, target);
        }
    } else if kind == graph::END_SCOPE {
        forget(&*rows, &mut *state, target, graph::NONE, FACT);
        if flow[target + graph::IS_LENDER] == 1 {
            vessel mut at = 0;
            while at < state.len() {
                if state[at + ORIGIN] > LOAN && flow[state[at + ORIGIN] - LOAN + graph::LENDER] == target {
                    remove(&mut *state, at, FACT);
                } else {
                    at = at + FACT;
                }
            }
        }
    }
}

// Find what holds which loans at the start of each block.
rite solve_origins(rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int], pool: &mut Vec[int]) {
    vessel empty = Vec::new();
    vessel first = flow[graph::BLOCKS];
    flow[first + graph::ENTRY] = save(&mut *pool, &empty);
    vessel mut queue = Vec::new();
    queue.push(first);
    vessel mut head = 0;
    while head < queue.len() {
        vessel block = queue[head];
        head = head + 1;
        vessel mut state = load(&*pool, flow[block + graph::ENTRY]);
        vessel mut event = flow[block + graph::EVENTS];
        while event != graph::NONE {
            after(&mut *rows, &mut *links, &*flow, &mut state, event);
            event = flow[event + graph::NEXT];
        }
        vessel mut edge = flow[block + graph::SUCCESSORS];
        while edge != graph::NONE {
            vessel to = flow[edge + graph::TO];
            vessel known = flow[to + graph::ENTRY];
            vessel mut merged = Vec::new();
            vessel mut changed = known == graph::NONE;
            if known != graph::NONE {
                merged = load(&*pool, known);
            }
            for i in 0..state.len() / FACT {
                vessel fact = i * FACT;
                if add_origin(&mut merged, state[fact + HOLDER], state[fact + PATH], state[fact + ORIGIN]) {
                    changed = true;
                }
            }
            if changed {
                flow[to + graph::ENTRY] = save(&mut *pool, &merged);
                queue.push(to);
            }
            edge = flow[edge + graph::NEXT];
        }
    }
}

/* --------------------------------------------------------------------- lesions */

rite report_escape(rows: &mut Vec[int], flow: &Vec[int], span: int, lender: int, origin: int) {
    vessel name = flow[lender + graph::NAME];
    if name == 0 {
        facts::refuse(&mut *rows, span, faults::OUTLIVES_VALUE, 0, 0, origin);
    } else {
        facts::refuse(&mut *rows, span, faults::OUTLIVES, name, 0, origin);
    }
}

// Whether the second of two facts comes before the first.
rite is_later(rows: &Vec[int], first_path: int, first_origin: int, second_path: int, second_origin: int) -> bool {
    if first_path != second_path {
        return graph::comes_before(rows, second_path, first_path);
    }
    return second_origin < first_origin;
}

// Add the origins of a place in the order of their paths, which the order of the
// lesions depends on.
rite push_origins(rows: &Vec[int], state: &Vec[int], holder: int, path: int, pending: &mut Vec[int]) {
    vessel mut paths = Vec::new();
    vessel mut origins = Vec::new();
    for i in 0..state.len() / FACT {
        vessel fact = i * FACT;
        if state[fact + HOLDER] == holder && graph::overlaps(rows, state[fact + PATH], path) {
            paths.push(state[fact + PATH]);
            origins.push(state[fact + ORIGIN]);
            vessel mut at = origins.len() - 1;
            while at > 0 && is_later(rows, paths[at - 1], origins[at - 1], paths[at], origins[at]) {
                vessel other_path = paths[at - 1];
                vessel other_origin = origins[at - 1];
                vessel own_path = paths[at];
                vessel own_origin = origins[at];
                paths[at] = other_path;
                origins[at] = other_origin;
                paths[at - 1] = own_path;
                origins[at - 1] = own_origin;
                at = at - 1;
            }
        }
    }
    for i in 0..origins.len() {
        pending.push(origins[i]);
    }
}

rite has(found: &Vec[int], value: int) -> bool {
    for i in 0..found.len() {
        if found[i] == value {
            return true;
        }
    }
    return false;
}

// Report every loan that leaves the rite with a value, unless its caller lent it.
rite check_escape(rows: &mut Vec[int], flow: &Vec[int], state: &Vec[int], event: int) {
    vessel span = flow[event + graph::SPAN];
    vessel wanted = flow[graph::RESULT_LIFETIME];
    vessel mut pending = Vec::new();
    push_origins(&*rows, state, flow[event + graph::VESSEL], flow[event + graph::PATH], &mut pending);
    vessel mut visited = Vec::new();
    while pending.len() > 0 {
        vessel origin = pending[pending.len() - 1];
        pending.pop();
        if has(&visited, origin) {
            continue;
        }
        visited.push(origin);
        if origin > LOAN {
            vessel loan = origin - LOAN;
            vessel lender = flow[loan + graph::LENDER];
            if flow[loan + graph::INDIRECT] == 1 {
                push_origins(&*rows, state, lender, flow[loan + graph::LENT_PATH], &mut pending);
            } else {
                report_escape(&mut *rows, flow, span, lender, flow[loan + graph::ORIGIN]);
            }
        } else if wanted != 0 {
            vessel given = flow[origin + graph::LIFETIME];
            if given != wanted && given != STATIC {
                facts::refuse(&mut *rows, span, faults::LIFETIME, flow[origin + graph::NAME], wanted, flow[origin + graph::PLACE]);
            }
        }
    }
}

// The loans that something live holds, by itself or through other loans.
rite active_loans(rows: &Vec[int], flow: &Vec[int], state: &Vec[int], live: &Vec[int]) -> Vec[int] {
    vessel mut holders = Vec::new();
    vessel mut paths = Vec::new();
    for i in 0..live.len() / LIVE {
        holders.push(live[i * LIVE]);
        paths.push(live[i * LIVE + PATH]);
    }
    vessel mut active = Vec::new();
    vessel mut at = 0;
    while at < holders.len() {
        for i in 0..state.len() / FACT {
            vessel fact = i * FACT;
            vessel origin = state[fact + ORIGIN];
            if state[fact + HOLDER] == holders[at] && origin > LOAN && !has(&active, origin - LOAN) && graph::overlaps(rows, state[fact + PATH], paths[at]) {
                vessel loan = origin - LOAN;
                active.push(loan);
                holders.push(flow[loan + graph::LENDER]);
                paths.push(flow[loan + graph::LENT_PATH]);
            }
        }
        at = at + 1;
    }
    return active;
}

// What an event does to a vessel, as the lesions name it.
rite operation(kind: int) -> int {
    if kind == graph::READ {
        return faults::READS;
    } else if kind == graph::MOVE {
        return faults::MOVES;
    } else if kind == graph::MUT_BORROW || kind == graph::RESERVE_BORROW || kind == graph::ACTIVATE_BORROW {
        return faults::BORROWS;
    }
    return faults::WRITES;
}

// Whether the last lesions, which are for this place, have this one already.
rite is_reported(rows: &Vec[int], span: int, fault: int, name: int, done: int, origin: int) -> bool {
    vessel mut found = false;
    vessel mut lesion = rows[arena::FAULTS];
    while lesion != arena::NONE {
        if !facts::same_place(rows, lesion, span) {
            found = false;
        } else if rows[lesion + arena::FAULT] == fault && rows[lesion + arena::DETAIL] == name && rows[lesion + arena::EXPECTED] == done && facts::same_place(rows, rows[lesion + arena::RECKONING], origin) {
            found = true;
        }
        lesion = rows[lesion + arena::NEXT];
    }
    return found;
}

rite check_conflict(rows: &mut Vec[int], flow: &Vec[int], state: &Vec[int], live: &Vec[int], event: int) {
    vessel kind = flow[event + graph::KIND];
    vessel target = flow[event + graph::VESSEL];
    vessel is_shared = kind == graph::READ || kind == graph::RESERVE_BORROW;
    vessel active = active_loans(&*rows, flow, state, live);
    vessel mut found = graph::NONE;
    for i in 0..active.len() {
        vessel loan = active[i];
        vessel is_own = kind == graph::ACTIVATE_BORROW && flow[event + graph::SOURCE] == loan;
        if !is_own && flow[loan + graph::LENDER] == target && (flow[loan + graph::MUTABLE] == 1 || !is_shared) && (found == graph::NONE || loan < found) && graph::overlaps(&*rows, flow[loan + graph::LENT_PATH], flow[event + graph::PATH]) {
            found = loan;
        }
    }
    if found == graph::NONE {
        return;
    }
    vessel span = flow[event + graph::SPAN];
    vessel origin = flow[found + graph::ORIGIN];
    if kind == graph::END_SCOPE {
        report_escape(&mut *rows, flow, span, target, origin);
        return;
    }
    vessel mut fault = faults::BORROWED;
    if flow[found + graph::MUTABLE] == 1 {
        fault = faults::BORROWED_MUTABLY;
    }
    vessel name = flow[target + graph::NAME];
    vessel done = operation(kind);
    // A call reports the borrow of its receiver when it is reserved.
    if kind != graph::ACTIVATE_BORROW || !is_reported(&*rows, span, fault, name, done, origin) {
        facts::refuse(&mut *rows, span, fault, name, done, origin);
    }
}

rite can_conflict(flow: &Vec[int], event: int) -> bool {
    vessel kind = flow[event + graph::KIND];
    return kind != graph::UNINITIALIZED && kind < graph::ESCAPE && flow[flow[event + graph::VESSEL] + graph::IS_LENDER] == 1;
}

/// Report what is wrong with the borrows of a rite.
expose rite analyze(rows: &mut Vec[int], links: &mut Map[int, int], flow: &mut Vec[int]) {
    if flow[graph::LOANS] == graph::NONE && flow[graph::HAS_ESCAPE] == 0 {
        return;
    }
    // No list starts at zero, which stands for a block that nothing reaches.
    vessel mut lives = Vec::new();
    lives.push(0);
    solve_live(&*rows, &mut *flow, &mut lives);
    vessel mut block = flow[graph::BLOCKS];
    while block != graph::NONE {
        flow[block + graph::ENTRY] = graph::NONE;
        vessel mut live = load(&lives, flow[block + graph::EXIT]);
        vessel events = events_backwards(&*flow, block);
        for i in 0..events.len() {
            before(&*rows, &*flow, &mut live, events[i]);
            if can_conflict(&*flow, events[i]) {
                flow[events[i] + graph::LIVE] = save(&mut lives, &live);
            }
        }
        block = flow[block + graph::NEXT];
    }

    vessel mut pool = Vec::new();
    pool.push(0);
    solve_origins(&mut *rows, &mut *links, &mut *flow, &mut pool);
    block = flow[graph::BLOCKS];
    while block != graph::NONE {
        if flow[block + graph::ENTRY] != graph::NONE {
            vessel mut state = load(&pool, flow[block + graph::ENTRY]);
            vessel mut event = flow[block + graph::EVENTS];
            while event != graph::NONE {
                vessel kind = flow[event + graph::KIND];
                if kind == graph::ESCAPE || kind == graph::ESCAPE_INDIRECT {
                    check_escape(&mut *rows, &*flow, &state, event);
                } else if kind == graph::ESCAPE_BORROW {
                    vessel lender = flow[event + graph::VESSEL];
                    report_escape(&mut *rows, &*flow, flow[event + graph::SPAN], lender, flow[lender + graph::PLACE]);
                } else if can_conflict(&*flow, event) {
                    vessel live = load(&lives, flow[event + graph::LIVE]);
                    check_conflict(&mut *rows, &*flow, &state, &live, event);
                }
                after(&mut *rows, &mut *links, &*flow, &mut state, event);
                event = flow[event + graph::NEXT];
            }
        }
        block = flow[block + graph::NEXT];
    }
}
