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
        put(BLOCKS, node * 4 + 1, bootstrap_flow_get(BLOCKS, parent * 4));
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
            put(BLOCKS, node * 4, bootstrap_flow_get(BLOCKS, child * 4 + 1));
            put(BLOCKS, child * 4 + 2, rank);
            rank = rank + 1;
            put(STACK, depth, child);
            depth = depth + 1;
        }
    }
}

expose rite verify_flow(line: int) {
    build_predecessors();
    postorder(line);
    dominators();
    intervals();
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
