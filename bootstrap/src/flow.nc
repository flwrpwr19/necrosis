// Compact, rite-local CFG and temporary-use records.
extern "C" rite bootstrap_flow_reset();
extern "C" rite bootstrap_flow_count(buffer: int) -> int;
extern "C" rite bootstrap_flow_get(buffer: int, index: int) -> int;
extern "C" rite bootstrap_flow_put(buffer: int, index: int, value: int) -> int;

fossil BLOCKS: int = 0;
fossil EDGES: int = 1;
fossil STACK: int = 2;
fossil ORDER: int = 3;
fossil USES: int = 4;
fossil DEFS: int = 5;
fossil LOCAL_HEADS: int = 6;
fossil SLOT_EVENTS: int = 7;
fossil SLOT_BLOCKS: int = 8;
fossil OWNER_HEADS: int = 9;

// Values returned by the last transfer in a block.
fossil INHERIT: int = 0;
fossil INITIALIZE: int = 1;
fossil CLEAR: int = 2;
fossil READ: int = 3;
// An exit cell packs the local's stamp and transfer. Entry cells hold visit stamps.
fossil TRANSFER_STRIDE: int = 3;

rite put(buffer: int, index: int, value: int) {
    if bootstrap_flow_put(buffer, index, value) == 0 {
        panic("MIR: could not allocate control-flow scratch");
    }
}

rite append(buffer: int, value: int) {
    put(buffer, bootstrap_flow_count(buffer), value);
}

expose rite reset_flow(temporaries: int) {
    bootstrap_flow_reset();
    for index in 0..temporaries {
        put(DEFS, index * 2, -1);
        put(DEFS, index * 2 + 1, 0);
    }
}

expose rite start_block() {
    // Outgoing edge, incoming edge, postorder rank, immediate dominator.
    for _ in 0..4 {
        append(BLOCKS, -1);
    }
}

rite current_block() -> int {
    return bootstrap_flow_count(BLOCKS) / 4 - 1;
}

expose rite record_edge(target: int) {
    vessel source = current_block();
    vessel entry = bootstrap_flow_count(EDGES);
    append(EDGES, source);
    append(EDGES, target);
    append(EDGES, bootstrap_flow_get(BLOCKS, source * 4));
    append(EDGES, -1);
    put(BLOCKS, source * 4, entry);
}

expose rite record_use(index: int, line: int) {
    append(USES, index);
    append(USES, current_block());
    append(USES, line);
}

expose rite record_definition(index: int, line: int) {
    put(DEFS, index * 2, current_block());
    put(DEFS, index * 2 + 1, line);
}

rite slot_event(heads: int, index: int, event: int, line: int) {
    // Populate event heads only as needed in the current rite.
    while bootstrap_flow_count(heads) <= index {
        append(heads, -1);
    }
    vessel offset = bootstrap_flow_count(SLOT_EVENTS);
    append(SLOT_EVENTS, current_block());
    append(SLOT_EVENTS, event);
    append(SLOT_EVENTS, line);
    append(SLOT_EVENTS, bootstrap_flow_get(heads, index));
    put(heads, index, offset);
}

expose rite read_local(index: int, line: int) {
    slot_event(LOCAL_HEADS, index, READ, line);
}

expose rite initialize_local(index: int) {
    slot_event(LOCAL_HEADS, index, INITIALIZE, 0);
}

expose rite clear_local(index: int) {
    slot_event(LOCAL_HEADS, index, CLEAR, 0);
}

expose rite read_owner_temp(index: int, line: int) {
    slot_event(OWNER_HEADS, index, READ, line);
}

expose rite initialize_owner_temp(index: int) {
    slot_event(OWNER_HEADS, index, INITIALIZE, 0);
}

expose rite clear_owner_temp(index: int, line: int, distinct: bool) {
    if distinct {
        vessel prior = bootstrap_flow_get(OWNER_HEADS, index);
        if bootstrap_flow_get(SLOT_EVENTS, prior + 1) == CLEAR && bootstrap_flow_get(SLOT_EVENTS, prior + 2) == line {
            panic("MIR line {}: owner is moved more than once in the call", line);
        }
    }
    slot_event(OWNER_HEADS, index, CLEAR, line);
}

// Locals use their index. Owned temporary IDs use -1 minus their index.
rite uninitialized(id: int, line: int) {
    if id < 0 {
        panic("MIR line {}: owned temporary {} is not available on every path", line, -1 - id);
    }
    panic("MIR line {}: local {} is not initialized on every path", line, id);
}

// Walk backwards from a block entry, stopping at predecessor writes.
// Entry marks are shared across all queries for this slot.
rite check_slot_entry(id: int, stamp: int, root: int, line: int, initialized: bool, writer: int) {
    if writer >= 0 {
        vessel rank = bootstrap_flow_get(BLOCKS, root * 4 + 2);
        if root == writer || rank < bootstrap_flow_get(BLOCKS, writer * 4 + 2) || rank >= bootstrap_flow_get(BLOCKS, writer * 4 + 3) {
            uninitialized(id, line);
        }
        return;
    }
    if bootstrap_flow_get(SLOT_BLOCKS, root * 2 + 1) == stamp {
        return;
    }
    vessel mut depth = 1;
    put(STACK, 0, root);
    put(SLOT_BLOCKS, root * 2 + 1, stamp);
    while depth > 0 {
        depth = depth - 1;
        vessel node = bootstrap_flow_get(STACK, depth);
        if node == 0 && !initialized {
            uninitialized(id, line);
        }
        vessel mut edge = bootstrap_flow_get(BLOCKS, node * 4 + 1);
        while edge >= 0 {
            vessel pred = bootstrap_flow_get(EDGES, edge);
            vessel mut transfer = INHERIT;
            vessel exit = bootstrap_flow_get(SLOT_BLOCKS, pred * 2);
            if exit / TRANSFER_STRIDE == stamp {
                transfer = exit % TRANSFER_STRIDE;
            }
            if transfer == CLEAR {
                uninitialized(id, line);
            }
            if transfer == INHERIT && bootstrap_flow_get(SLOT_BLOCKS, pred * 2 + 1) != stamp {
                put(SLOT_BLOCKS, pred * 2 + 1, stamp);
                put(STACK, depth, pred);
                depth = depth + 1;
            }
            edge = bootstrap_flow_get(EDGES, edge + 3);
        }
    }
}

rite check_slot(event_head: int, id: int, stamp: int, initialized: bool) {
    // Events are in reverse source order. Save each block's last transfer
    // and keep only reads that still need the block's incoming value.
    vessel exit_base = stamp * TRANSFER_STRIDE;
    vessel mut event = event_head;
    vessel mut block = -1;
    vessel mut read_line = 0;
    vessel mut queries = 0;
    vessel mut writes = 0;
    vessel mut writer = -1;
    vessel mut cleared = false;
    while event >= 0 {
        vessel node = bootstrap_flow_get(SLOT_EVENTS, event);
        if node != block {
            if read_line != 0 {
                put(ORDER, queries * 2, block);
                put(ORDER, queries * 2 + 1, read_line);
                queries = queries + 1;
                read_line = 0;
            }
            block = node;
            put(SLOT_BLOCKS, block * 2, exit_base);
        }
        vessel action = bootstrap_flow_get(SLOT_EVENTS, event + 1);
        if action == READ {
            read_line = bootstrap_flow_get(SLOT_EVENTS, event + 2);
        } else {
            if action == CLEAR {
                cleared = true;
                if read_line != 0 {
                    uninitialized(id, read_line);
                }
            } else {
                writes = writes + 1;
                writer = block;
            }
            read_line = 0;
            if bootstrap_flow_get(SLOT_BLOCKS, block * 2) == exit_base {
                put(SLOT_BLOCKS, block * 2, exit_base + action);
            }
        }
        event = bootstrap_flow_get(SLOT_EVENTS, event + 3);
    }
    if !cleared && initialized {
        return;
    }
    if cleared || writes != 1 {
        writer = -1;
    }
    if read_line != 0 {
        check_slot_entry(id, stamp, block, read_line, initialized, writer);
    }
    for query in 0..queries {
        check_slot_entry(id, stamp, bootstrap_flow_get(ORDER, query * 2), bootstrap_flow_get(ORDER, query * 2 + 1), initialized, writer);
    }
}

rite verify_slots(parameters: int) {
    vessel locals = bootstrap_flow_count(LOCAL_HEADS);
    vessel owners = bootstrap_flow_count(OWNER_HEADS);
    if locals == 0 && owners == 0 {
        return;
    }
    // A single reusable block table serves all slots. The stamps distinguish
    // exit transfers and visited entries without clearing the table per slot.
    for _ in 0..(bootstrap_flow_count(BLOCKS) / 4 * 2) {
        append(SLOT_BLOCKS, 0);
    }
    for index in 0..locals {
        vessel head = bootstrap_flow_get(LOCAL_HEADS, index);
        if head >= 0 {
            check_slot(head, index, index + 1, index < parameters);
        }
    }
    for index in 0..owners {
        vessel head = bootstrap_flow_get(OWNER_HEADS, index);
        if head >= 0 {
            check_slot(head, -1 - index, locals + index + 1, false);
        }
    }
}

rite build_predecessors() {
    vessel mut edge = 0;
    while edge < bootstrap_flow_count(EDGES) {
        vessel target = bootstrap_flow_get(EDGES, edge + 1);
        put(EDGES, edge + 3, bootstrap_flow_get(BLOCKS, target * 4 + 1));
        put(BLOCKS, target * 4 + 1, edge);
        edge = edge + 4;
    }
}

rite postorder(line: int) {
    vessel mut depth = 1;
    put(STACK, 0, 0);
    put(BLOCKS, 2, -2);
    while depth > 0 {
        vessel node = bootstrap_flow_get(STACK, depth - 1);
        vessel edge = bootstrap_flow_get(BLOCKS, node * 4);
        if edge < 0 {
            put(BLOCKS, node * 4 + 2, bootstrap_flow_count(ORDER));
            append(ORDER, node);
            depth = depth - 1;
        } else {
            put(BLOCKS, node * 4, bootstrap_flow_get(EDGES, edge + 2));
            vessel child = bootstrap_flow_get(EDGES, edge + 1);
            if bootstrap_flow_get(BLOCKS, child * 4 + 2) == -1 {
                put(BLOCKS, child * 4 + 2, -2);
                put(STACK, depth, child);
                depth = depth + 1;
            }
        }
    }
    if bootstrap_flow_count(ORDER) != bootstrap_flow_count(BLOCKS) / 4 {
        panic("MIR line {}: unreachable block", line);
    }
}

// Both fingers advance toward entry, whose postorder rank is the highest.
rite intersect(first: int, second: int) -> int {
    vessel mut left = first;
    vessel mut right = second;
    while left != right {
        if bootstrap_flow_get(BLOCKS, left * 4 + 2) < bootstrap_flow_get(BLOCKS, right * 4 + 2) {
            left = bootstrap_flow_get(BLOCKS, left * 4 + 3);
        } else {
            right = bootstrap_flow_get(BLOCKS, right * 4 + 3);
        }
    }
    return left;
}

rite dominators() {
    put(BLOCKS, 3, 0);
    vessel mut changed = true;
    while changed {
        changed = false;
        vessel mut rank = bootstrap_flow_count(ORDER) - 2;
        while rank >= 0 {
            vessel node = bootstrap_flow_get(ORDER, rank);
            vessel mut pred = bootstrap_flow_get(BLOCKS, node * 4 + 1);
            vessel mut parent = -1;
            while pred >= 0 {
                vessel source = bootstrap_flow_get(EDGES, pred);
                if bootstrap_flow_get(BLOCKS, source * 4 + 3) >= 0 {
                    if parent < 0 {
                        parent = source;
                    } else {
                        parent = intersect(parent, source);
                    }
                }
                pred = bootstrap_flow_get(EDGES, pred + 3);
            }
            if parent >= 0 && parent != bootstrap_flow_get(BLOCKS, node * 4 + 3) {
                put(BLOCKS, node * 4 + 3, parent);
                changed = true;
            }
            rank = rank - 1;
        }
    }
}

// Convert the dominator tree to intervals for constant-time use checks.
rite intervals() {
    vessel blocks = bootstrap_flow_count(BLOCKS) / 4;
    for node in 0..blocks {
        put(BLOCKS, node * 4, -1);
    }
    for node in 1..blocks {
        vessel parent = bootstrap_flow_get(BLOCKS, node * 4 + 3);
        put(ORDER, node, bootstrap_flow_get(BLOCKS, parent * 4));
        put(BLOCKS, parent * 4, node);
    }
    vessel mut depth = 1;
    vessel mut rank = 1;
    put(STACK, 0, 0);
    put(BLOCKS, 2, 0);
    while depth > 0 {
        vessel node = bootstrap_flow_get(STACK, depth - 1);
        vessel child = bootstrap_flow_get(BLOCKS, node * 4);
        if child < 0 {
            put(BLOCKS, node * 4 + 3, rank);
            depth = depth - 1;
        } else {
            put(BLOCKS, node * 4, bootstrap_flow_get(ORDER, child));
            put(BLOCKS, child * 4 + 2, rank);
            rank = rank + 1;
            put(STACK, depth, child);
            depth = depth + 1;
        }
    }
}

expose rite verify_flow(line: int, parameters: int) {
    build_predecessors();
    postorder(line);
    dominators();
    intervals();
    verify_slots(parameters);
    vessel mut entry = 0;
    while entry < bootstrap_flow_count(USES) {
        vessel temp = bootstrap_flow_get(USES, entry);
        vessel block = bootstrap_flow_get(USES, entry + 1);
        vessel use_line = bootstrap_flow_get(USES, entry + 2);
        vessel definition = bootstrap_flow_get(DEFS, temp * 2);
        vessel definition_line = bootstrap_flow_get(DEFS, temp * 2 + 1);
        vessel rank = bootstrap_flow_get(BLOCKS, block * 4 + 2);
        if (definition == block && definition_line >= use_line) || rank < bootstrap_flow_get(BLOCKS, definition * 4 + 2) || rank >= bootstrap_flow_get(BLOCKS, definition * 4 + 3) {
            panic("MIR line {}: temporary {} is not available on every path", use_line, temp);
        }
        entry = entry + 3;
    }
}
