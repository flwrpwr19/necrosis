// Compact, rite-local CFG and temporary-use records.
extern "C" rite bootstrap_flow_reset();
extern "C" rite bootstrap_borrow_add_origin(parameter: int);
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

// Borrow graph nodes are temporaries (index + 1), block-entry values for
// reference locals, and node zero for references to the current frame.
fossil BORROW_HEADS: int = 10;
fossil BORROW_EVENTS: int = 11;
fossil BORROW_BLOCKS: int = 12;
fossil BORROW_NODES: int = 13;
fossil BORROW_EDGES: int = 14;
fossil BORROW_RETURNS: int = 15;

rite borrow_dependency(node: int, source: int) {
    vessel edge = bootstrap_flow_count(BORROW_EDGES);
    append(BORROW_EDGES, source);
    append(BORROW_EDGES, bootstrap_flow_get(BORROW_NODES, node));
    put(BORROW_NODES, node, edge);
}

rite ensure_borrow_node(node: int) {
    while bootstrap_flow_count(BORROW_NODES) <= node {
        append(BORROW_NODES, -1);
    }
}

expose rite record_frame_borrow(temp: int) {
    ensure_borrow_node(temp + 1);
    borrow_dependency(temp + 1, 0);
}

expose rite record_borrow_argument(result: int, argument: int) {
    ensure_borrow_node(result + 1);
    ensure_borrow_node(argument + 1);
    borrow_dependency(result + 1, argument + 1);
}

expose rite record_borrow_return(temp: int, line: int) {
    ensure_borrow_node(temp + 1);
    append(BORROW_RETURNS, temp + 1);
    append(BORROW_RETURNS, line);
}

expose rite record_borrow_local(local: int, temp: int, is_store: bool) {
    while bootstrap_flow_count(BORROW_HEADS) <= local {
        append(BORROW_HEADS, -1);
    }
    ensure_borrow_node(temp + 1);
    vessel edge = bootstrap_flow_count(BORROW_EVENTS);
    append(BORROW_EVENTS, current_block());
    if is_store {
        append(BORROW_EVENTS, -1 - temp);
    } else {
        append(BORROW_EVENTS, temp);
    }
    append(BORROW_EVENTS, bootstrap_flow_get(BORROW_HEADS, local));
    put(BORROW_HEADS, local, edge);
}

rite touch_borrow_block(block: int, stamp: int) {
    vessel offset = block * 3;
    if bootstrap_flow_get(BORROW_BLOCKS, offset) != stamp {
        put(BORROW_BLOCKS, offset, stamp);
        put(BORROW_BLOCKS, offset + 1, -1); // Last store's temporary.
        put(BORROW_BLOCKS, offset + 2, -1); // Incoming value's graph node.
    }
}

rite borrow_entry(block: int, depth: &mut int) -> int {
    vessel offset = block * 3 + 2;
    vessel previous = bootstrap_flow_get(BORROW_BLOCKS, offset);
    if previous >= 0 {
        return previous;
    }
    vessel node = bootstrap_flow_count(BORROW_NODES);
    append(BORROW_NODES, -1);
    put(BORROW_BLOCKS, offset, node);
    put(STACK, *depth, block);
    *depth = *depth + 1;
    return node;
}

rite connect_borrow_local(head: int, local: int, parameters: int) {
    vessel mut event = head;
    vessel mut block = -1;
    vessel mut pending = -1;
    vessel mut depth = 0;
    // Read the local's events backwards. All loads since the closest store
    // depend on the same source. Loads before a store depend on block entry.
    while event >= 0 {
        vessel next = bootstrap_flow_get(BORROW_EVENTS, event);
        if next != block {
            if pending >= 0 {
                borrow_dependency(pending, borrow_entry(block, &mut depth));
                pending = -1;
            }
            block = next;
            touch_borrow_block(block, local + 1);
        }
        vessel temp = bootstrap_flow_get(BORROW_EVENTS, event + 1);
        if temp >= 0 {
            if pending < 0 {
                pending = temp + 1;
            } else {
                borrow_dependency(temp + 1, pending);
            }
        } else {
            vessel source = -temp;
            if bootstrap_flow_get(BORROW_BLOCKS, block * 3 + 1) < 0 {
                put(BORROW_BLOCKS, block * 3 + 1, source);
            }
            if pending >= 0 {
                borrow_dependency(pending, source);
                pending = -1;
            }
        }
        event = bootstrap_flow_get(BORROW_EVENTS, event + 2);
    }
    if pending >= 0 {
        borrow_dependency(pending, borrow_entry(block, &mut depth));
    }

    // Allocate block-entry nodes only along paths to unresolved reads.
    // A block without a predecessor gets its value from a rite parameter.
    while depth > 0 {
        depth = depth - 1;
        vessel target = bootstrap_flow_get(STACK, depth);
        vessel node = bootstrap_flow_get(BORROW_BLOCKS, target * 3 + 2);
        if target == 0 && local < parameters {
            borrow_dependency(node, -1 - local);
        }
        vessel mut edge = bootstrap_flow_get(BLOCKS, target * 4 + 1);
        while edge >= 0 {
            vessel pred = bootstrap_flow_get(EDGES, edge);
            touch_borrow_block(pred, local + 1);
            vessel mut source = bootstrap_flow_get(BORROW_BLOCKS, pred * 3 + 1);
            if source < 0 {
                source = borrow_entry(pred, &mut depth);
            }
            borrow_dependency(node, source);
            edge = bootstrap_flow_get(EDGES, edge + 3);
        }
    }
}

// Record origins share the local reaching-store graph with reference returns.
// These sentinels are outside the source range for parameter indices.
fossil FRESH_RECORD: int = -4294967297;
fossil FOREIGN_RECORD: int = -4294967298;
fossil RECORD_WRITES: int = 16;
fossil RECORD_FLAGS: int = 17;
fossil RECORD_REVERSE: int = 18;
fossil CURRENT_ORIGIN: int = 1;
fossil FOREIGN_ORIGIN: int = 2;

expose rite record_allocation(temp: int, current_frame: bool) {
    ensure_borrow_node(temp + 1);
    if current_frame {
        borrow_dependency(temp + 1, FRESH_RECORD);
    } else {
        borrow_dependency(temp + 1, FOREIGN_RECORD);
    }
}

expose rite record_reference_write(temp: int, line: int) {
    ensure_borrow_node(temp + 1);
    append(RECORD_WRITES, temp + 1);
    append(RECORD_WRITES, line);
}

rite mark_record_origin(node: int, flag: int, depth: &mut int) {
    vessel offset = node * 2;
    vessel origin = bootstrap_flow_get(RECORD_FLAGS, offset);
    if origin / flag % 2 == 0 {
        put(RECORD_FLAGS, offset, origin + flag);
        put(STACK, *depth, node * 2 + flag - 1);
        *depth = *depth + 1;
    }
}

rite verify_record_writes() {
    vessel writes = bootstrap_flow_count(RECORD_WRITES);
    if writes == 0 {
        return;
    }
    vessel nodes = bootstrap_flow_count(BORROW_NODES);
    for _ in 0..nodes {
        append(RECORD_FLAGS, 0);
        append(RECORD_FLAGS, -1);
    }
    vessel mut depth = 0;
    // Propagate each of the two origin flags once per node. Reversing the
    // dependency edges lets many writes through related aliases share work.
    for node in 1..nodes {
        vessel mut edge = bootstrap_flow_get(BORROW_NODES, node);
        while edge >= 0 {
            vessel source = bootstrap_flow_get(BORROW_EDGES, edge);
            if source > 0 {
                vessel reverse = bootstrap_flow_count(RECORD_REVERSE);
                append(RECORD_REVERSE, node);
                append(RECORD_REVERSE, bootstrap_flow_get(RECORD_FLAGS, source * 2 + 1));
                put(RECORD_FLAGS, source * 2 + 1, reverse);
            } else {
                vessel mut flag = FOREIGN_ORIGIN;
                if source == FRESH_RECORD {
                    flag = CURRENT_ORIGIN;
                }
                mark_record_origin(node, flag, &mut depth);
            }
            edge = bootstrap_flow_get(BORROW_EDGES, edge + 1);
        }
    }
    while depth > 0 {
        depth = depth - 1;
        vessel item = bootstrap_flow_get(STACK, depth);
        vessel flag = item % 2 + 1;
        vessel mut edge = bootstrap_flow_get(RECORD_FLAGS, item / 2 * 2 + 1);
        while edge >= 0 {
            mark_record_origin(bootstrap_flow_get(RECORD_REVERSE, edge), flag, &mut depth);
            edge = bootstrap_flow_get(RECORD_REVERSE, edge + 1);
        }
    }
    for index in 0..(writes / 2) {
        vessel node = bootstrap_flow_get(RECORD_WRITES, index * 2);
        if bootstrap_flow_get(RECORD_FLAGS, node * 2) != CURRENT_ORIGIN {
            vessel line = bootstrap_flow_get(RECORD_WRITES, index * 2 + 1);
            panic("MIR line {}: stack references can only initialize a record created in the current rite", line);
        }
    }
}

// Field writes are monotone, matching the MIR oracle: a later store does not
// erase earlier borrow origins. A dynamic index may refer to any field.
fossil FIELD_WRITES: int = 19;
fossil FIELD_QUERIES: int = 20;
fossil FIELD_ALIAS_MARKS: int = 21;
fossil FIELD_BLOCK_MARKS: int = 22;
fossil FIELD_INDEX: int = 23;
fossil FIELD_LINKS: int = 24;
fossil RECORD_LOANS: int = 25;
fossil RECORD_TRANSFERS: int = 26;

expose rite record_field_write(receiver: int, source: int, index: int, dynamic: int, line: int) {
    ensure_borrow_node(source + 1);
    append(FIELD_WRITES, receiver + 1);
    append(FIELD_WRITES, source + 1);
    append(FIELD_WRITES, index);
    append(FIELD_WRITES, dynamic);
    append(FIELD_WRITES, current_block());
    append(FIELD_WRITES, line);
}

// Query destinations are positive for reference temporaries, zero for
// returns, and negative for the separate loan sets of opaque records.
rite field_query(receiver: int, destination: int, index: int, dynamic: int, line: int) {
    ensure_borrow_node(receiver);
    append(FIELD_QUERIES, receiver);
    append(FIELD_QUERIES, destination);
    append(FIELD_QUERIES, index);
    append(FIELD_QUERIES, dynamic);
    append(FIELD_QUERIES, current_block());
    append(FIELD_QUERIES, line);
}

expose rite record_field_read(receiver: int, result: int, index: int, dynamic: int, line: int) {
    ensure_borrow_node(result + 1);
    field_query(receiver + 1, result + 1, index, dynamic, line);
}

expose rite record_call_loan(output: int, input: int, record_result: bool, record_input: bool, line: int) {
    if !record_result && !record_input {
        record_borrow_argument(output, input);
        return;
    }
    ensure_borrow_node(output + 1);
    if record_input {
        vessel mut destination = output + 1;
        if record_result {
            destination = -destination;
        }
        field_query(input + 1, destination, 0, 1, line);
    } else {
        ensure_borrow_node(input + 1);
        append(RECORD_TRANSFERS, output + 1);
        append(RECORD_TRANSFERS, input + 1);
    }
}

rite loan_node(record: int) -> int {
    while bootstrap_flow_count(RECORD_LOANS) <= record {
        append(RECORD_LOANS, -1);
    }
    vessel existing = bootstrap_flow_get(RECORD_LOANS, record);
    if existing >= 0 {
        return existing;
    }
    vessel node = bootstrap_flow_count(BORROW_NODES);
    append(BORROW_NODES, -1);
    put(RECORD_LOANS, record, node);
    return node;
}

rite mark_field_alias(node: int, stamp: int, depth: &mut int) {
    if bootstrap_flow_get(FIELD_ALIAS_MARKS, node) != stamp {
        put(FIELD_ALIAS_MARKS, node, stamp);
        put(STACK, *depth, node);
        *depth = *depth + 1;
    }
}

rite field_reach(block: int, stamp: int) {
    // STACK is already used by the alias walk. ORDER is free after dominance.
    vessel mut depth = 0;
    vessel mut node = block;
    while node >= 0 {
        vessel mut edge = bootstrap_flow_get(BLOCKS, node * 4 + 1);
        while edge >= 0 {
            vessel pred = bootstrap_flow_get(EDGES, edge);
            if bootstrap_flow_get(FIELD_BLOCK_MARKS, pred) != stamp {
                put(FIELD_BLOCK_MARKS, pred, stamp);
                put(ORDER, depth, pred);
                depth = depth + 1;
            }
            edge = bootstrap_flow_get(EDGES, edge + 3);
        }
        node = -1;
        if depth > 0 {
            depth = depth - 1;
            node = bootstrap_flow_get(ORDER, depth);
        }
    }
}

rite connect_field_writes(allocation: int, query: int, reached: &mut bool) {
    vessel receiver_block = bootstrap_flow_get(FIELD_QUERIES, query + 4);
    vessel query_line = bootstrap_flow_get(FIELD_QUERIES, query + 5);
    vessel output = bootstrap_flow_get(FIELD_QUERIES, query + 1);
    vessel mut link = bootstrap_flow_get(FIELD_INDEX, allocation);
    while link >= 0 {
        vessel write = bootstrap_flow_get(FIELD_LINKS, link);
        if bootstrap_flow_get(FIELD_QUERIES, query + 3) != 0 || bootstrap_flow_get(FIELD_WRITES, write + 3) != 0 || bootstrap_flow_get(FIELD_QUERIES, query + 2) == bootstrap_flow_get(FIELD_WRITES, write + 2) {
            vessel source_block = bootstrap_flow_get(FIELD_WRITES, write + 4);
            vessel mut available = source_block == receiver_block && bootstrap_flow_get(FIELD_WRITES, write + 5) < query_line;
            if !available {
                if !*reached {
                    field_reach(receiver_block, query + 1);
                    *reached = true;
                }
                available = bootstrap_flow_get(FIELD_BLOCK_MARKS, source_block) == query + 1;
            }
            if available {
                borrow_dependency(output, bootstrap_flow_get(FIELD_WRITES, write + 1));
            }
        }
        link = bootstrap_flow_get(FIELD_LINKS, link + 1);
    }
}

rite walk_field_aliases(root: int, offset: int, stamp: int, indexing: bool) {
    vessel mut depth = 0;
    vessel mut reached = false;
    mark_field_alias(root, stamp, &mut depth);
    while depth > 0 {
        depth = depth - 1;
        vessel node = bootstrap_flow_get(STACK, depth);
        vessel mut edge = bootstrap_flow_get(BORROW_NODES, node);
        while edge >= 0 {
            vessel source = bootstrap_flow_get(BORROW_EDGES, edge);
            if source > 0 {
                mark_field_alias(source, stamp, &mut depth);
            }
            if source == FRESH_RECORD {
                if indexing {
                    vessel link = bootstrap_flow_count(FIELD_LINKS);
                    append(FIELD_LINKS, offset);
                    append(FIELD_LINKS, bootstrap_flow_get(FIELD_INDEX, node));
                    put(FIELD_INDEX, node, link);
                } else {
                    connect_field_writes(node, offset, &mut reached);
                }
            } else if !indexing && source == FOREIGN_RECORD {
                if node < bootstrap_flow_count(RECORD_LOANS) {
                    vessel loan = bootstrap_flow_get(RECORD_LOANS, node);
                    if loan >= 0 {
                        borrow_dependency(bootstrap_flow_get(FIELD_QUERIES, offset + 1), loan);
                    }
                }
            } else if !indexing && source < 0 {
                // MIR summaries conservatively treat a projected parameter
                // as carrying all the loans supplied by the caller.
                borrow_dependency(bootstrap_flow_get(FIELD_QUERIES, offset + 1), source);
            }
            edge = bootstrap_flow_get(BORROW_EDGES, edge + 1);
        }
    }
}

rite connect_record_fields() {
    vessel writes = bootstrap_flow_count(FIELD_WRITES);
    vessel queries = bootstrap_flow_count(FIELD_QUERIES);
    if queries == 0 {
        return;
    }
    for transfer in 0..(bootstrap_flow_count(RECORD_TRANSFERS) / 2) {
        vessel target = bootstrap_flow_get(RECORD_TRANSFERS, transfer * 2);
        vessel source = bootstrap_flow_get(RECORD_TRANSFERS, transfer * 2 + 1);
        borrow_dependency(loan_node(target), source);
    }
    for read in 0..(queries / 6) {
        vessel offset = read * 6;
        vessel destination = bootstrap_flow_get(FIELD_QUERIES, offset + 1);
        if destination < 0 {
            put(FIELD_QUERIES, offset + 1, loan_node(-destination));
        } else if destination == 0 {
            vessel node = bootstrap_flow_count(BORROW_NODES);
            append(BORROW_NODES, -1);
            put(FIELD_QUERIES, offset + 1, node);
            append(BORROW_RETURNS, node);
            append(BORROW_RETURNS, bootstrap_flow_get(FIELD_QUERIES, offset + 5));
        }
    }
    for _ in 0..bootstrap_flow_count(BORROW_NODES) {
        append(FIELD_ALIAS_MARKS, 0);
        append(FIELD_INDEX, -1);
    }
    for _ in 0..(bootstrap_flow_count(BLOCKS) / 4) {
        append(FIELD_BLOCK_MARKS, 0);
    }
    for write in 0..(writes / 6) {
        vessel offset = write * 6;
        walk_field_aliases(bootstrap_flow_get(FIELD_WRITES, offset), offset, offset + 1, true);
    }
    for read in 0..(queries / 6) {
        vessel offset = read * 6;
        walk_field_aliases(bootstrap_flow_get(FIELD_QUERIES, offset), offset, writes + offset + 1, false);
    }
}

rite visit_borrow(node: int, line: int, depth: &mut int) {
    if node == 0 {
        panic("MIR line {}: return value borrows a local in the current frame", line);
    }
    if node < 0 {
        bootstrap_borrow_add_origin(-1 - node);
        return;
    }
    vessel edge = bootstrap_flow_get(BORROW_NODES, node);
    if edge >= 0 {
        put(BORROW_NODES, node, -2);
        put(STACK, *depth, edge);
        *depth = *depth + 1;
    }
}

rite verify_borrow_origins(parameters: int) {
    if bootstrap_flow_count(BORROW_RETURNS) == 0 && bootstrap_flow_count(RECORD_WRITES) == 0 && bootstrap_flow_count(FIELD_QUERIES) == 0 {
        return;
    }
    if bootstrap_flow_count(BORROW_HEADS) != 0 {
        for _ in 0..(bootstrap_flow_count(BLOCKS) / 4 * 3) {
            append(BORROW_BLOCKS, 0);
        }
        for local in 0..bootstrap_flow_count(BORROW_HEADS) {
            vessel head = bootstrap_flow_get(BORROW_HEADS, local);
            if head >= 0 {
                connect_borrow_local(head, local, parameters);
            }
        }
    }
    verify_record_writes();
    connect_record_fields();
    for index in 0..(bootstrap_flow_count(BORROW_RETURNS) / 2) {
        vessel mut depth = 0;
        vessel line = bootstrap_flow_get(BORROW_RETURNS, index * 2 + 1);
        visit_borrow(bootstrap_flow_get(BORROW_RETURNS, index * 2), line, &mut depth);
        while depth > 0 {
            vessel edge = bootstrap_flow_get(STACK, depth - 1);
            if edge < 0 {
                depth = depth - 1;
            } else {
                put(STACK, depth - 1, bootstrap_flow_get(BORROW_EDGES, edge + 1));
                visit_borrow(bootstrap_flow_get(BORROW_EDGES, edge), line, &mut depth);
            }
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
    verify_borrow_origins(parameters);
}
