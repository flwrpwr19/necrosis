// Checks the types of a project whose names are resolved. Follows
// crates/necrosis_infer/src/source.rs, because lesions are written in the order that
// the checker finds them.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft bounds;
graft declarations;
graft design_tokens;
graft expressions;
graft facts;
graft faults;
graft names;
graft pairs;
graft tree;
graft types;

// The steps that go over every item.
fossil GRAFTS: int = 0;
fossil ITEMS: int = 1;
fossil COPIES: int = 2;
fossil METHODS: int = 3;
fossil BODIES: int = 4;

rite child(nodes: &Vec[int], node: int, index: int) -> int {
    return nodes[node + tree::CHILDREN + index];
}

rite check_body(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], params: int, body: int, signature: int) {
    vessel parts = facts::parts_of(&*rows, signature);
    vessel ret = parts[parts.len() - 1];
    facts::open_frame(&mut *rows);
    if params != tree::NONE {
        expressions::bind_parameters(tokens, nodes, &mut *rows, &mut *links, params, &parts);
    }
    if body != tree::NONE {
        vessel deferred = rows[arena::DEFERRED_COUNT];
        vessel errors = rows[arena::ERROR_COUNT];
        vessel ty = expressions::block(tokens, nodes, &mut *rows, &mut *links, body, ret);
        // The end of a body only counts when all of it is understood.
        if deferred == rows[arena::DEFERRED_COUNT] && errors == rows[arena::ERROR_COUNT] && ty != types::leaf(&*rows, types::NEVER) {
            vessel span = facts::span_of(tokens, nodes, &mut *rows, body);
            pairs::check(&mut *rows, &mut *links, ret, ty, span, arena::NONE);
        }
    }
    facts::close_frame(&mut *rows, &mut *links);
}

// Whether C can call a rite.
rite fits_c(rows: &Vec[int], symbol: int) -> bool {
    vessel ty = rows[symbol + arena::TYPE];
    vessel last = rows[ty + types::COUNT] - 1;
    for i in 0..last {
        if rows[rows[ty + types::PARTS + i]] != types::INT {
            return false;
        }
    }
    vessel result = rows[rows[ty + types::PARTS + last]];
    return rows[symbol + arena::NAME] != names::MAIN && facts::generic_count(rows, symbol) == 0 && (result == types::INT || result == types::VOID);
}

rite check_rite(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, symbol: int) {
    vessel signature = rows[symbol + arena::TYPE];
    if signature == types::NONE {
        facts::defer(&mut *rows, symbol);
        return;
    }
    if nodes[node] == tree::EXTERN_C && !fits_c(&*rows, symbol) {
        facts::refuse(&mut *rows, symbol, faults::C_SIGNATURE, 0, 0, arena::NONE);
        return;
    }
    rows[arena::GENERIC_OWNER] = symbol;
    if nodes[node] == tree::CULTURE {
        check_body(tokens, nodes, &mut *rows, &mut *links, tree::NONE, child(nodes, node, 0), signature);
    } else {
        check_body(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 1), child(nodes, node, 3), signature);
    }
    rows[arena::GENERIC_OWNER] = arena::NONE;
}

rite check_methods(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int) {
    vessel receiver = facts::note(&*rows, node, declarations::RECEIVER);
    if receiver == types::NONE {
        return;
    }
    rows[arena::ACTIVE_SELF] = receiver;
    for i in 4..nodes[node + tree::COUNT] {
        vessel written = child(nodes, node, i);
        vessel method = facts::note(&*rows, written, facts::TARGET);
        if method != arena::NONE {
            vessel signature = rows[method + bounds::SIGNATURE];
            check_body(tokens, nodes, &mut *rows, &mut *links, child(nodes, written, 1), child(nodes, written, 3), signature);
        }
    }
    rows[arena::ACTIVE_SELF] = types::NONE;
}

rite check_item(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int) {
    vessel sort = nodes[node];
    if sort == tree::RITE || sort == tree::CULTURE || sort == tree::EXTERN_C {
        vessel symbol = facts::note(&*rows, node, facts::TARGET);
        check_rite(tokens, nodes, &mut *rows, &mut *links, node, symbol);
    } else if sort == tree::TOKEN {
        design_tokens::check(tokens, nodes, &mut *rows, &mut *links, node);
    } else if sort == tree::IMPL {
        check_methods(tokens, nodes, &mut *rows, &mut *links, node);
    } else if (sort == tree::VESSEL || sort == tree::MUT_VESSEL || sort == tree::FOSSIL) && child(nodes, node, 1) != tree::NONE {
        vessel symbol = facts::note(&*rows, node, facts::TARGET);
        vessel span = rows[symbol + arena::INNER];
        vessel actual = expressions::expr(tokens, nodes, &mut *rows, &mut *links, child(nodes, node, 1), span, types::NONE);
        vessel expected = rows[symbol + arena::TYPE];
        pairs::check(&mut *rows, &mut *links, expected, actual, span, arena::NONE);
    }
}

rite each_item(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], step: int) {
    vessel mut tome = rows[arena::TOMES];
    while tome != arena::NONE {
        rows[arena::HOME] = tome;
        vessel root = rows[tome + arena::ROOT];
        for i in 0..nodes[root + tree::COUNT] {
            vessel item = child(nodes, root, i);
            vessel mut node = item;
            while nodes[node] == tree::EXPOSE {
                node = child(nodes, node, 0);
            }
            if step == GRAFTS && nodes[node] == tree::GRAFT {
                declarations::declare_graft(tokens, nodes, &mut *rows, &mut *links, node);
            } else if step == ITEMS {
                declarations::declare(tokens, nodes, &mut *rows, &mut *links, node);
            } else if step == COPIES && nodes[node] == tree::DERIVE_COPY {
                vessel span = facts::span_of(tokens, nodes, &mut *rows, item);
                declarations::request_copy(tokens, nodes, &mut *rows, &mut *links, node, span);
            } else if step == METHODS && nodes[node] == tree::IMPL {
                declarations::declare_methods(tokens, nodes, &mut *rows, &mut *links, node);
            } else if step == BODIES {
                check_item(tokens, nodes, &mut *rows, &mut *links, node);
            }
        }
        tome = rows[tome + arena::NEXT];
    }
}

/// Check a prepared project. The types are left as notes on its nodes and symbols,
/// and `arena::FAULTS` and `arena::DEFERRED` list what is wrong and what is not known.
expose rite check(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) {
    declarations::register(tokens, nodes, &mut *rows);
    each_item(tokens, nodes, &mut *rows, &mut *links, GRAFTS);
    each_item(tokens, nodes, &mut *rows, &mut *links, ITEMS);
    each_item(tokens, nodes, &mut *rows, &mut *links, COPIES);
    declarations::derive_copies(&mut *rows, &mut *links);
    each_item(tokens, nodes, &mut *rows, &mut *links, METHODS);
    each_item(tokens, nodes, &mut *rows, &mut *links, BODIES);
    pairs::settle_obligations(&mut *rows, &mut *links);
    pairs::settle_projections(&mut *rows, &mut *links, true);
}
