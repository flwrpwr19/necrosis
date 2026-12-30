// Checks every project of a manifest and writes what it finds as text, in the format of
// `necrosis dump types`, `necrosis dump ownership` and `necrosis dump mir`.

graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;
graft std::io;
graft arena;
graft borrows;
graft branches;
graft checker;
graft equals;
graft facts;
graft faults;
graft fields;
graft imports;
graft inline;
graft joined;
graft loops;
graft lowering;
graft machine;
graft mir;
graft native;
graft outline;
graft placement;
graft prepare;
graft project;
graft ranges;
graft recursion;
graft solver;
graft symbols;
graft tree;
graft types;
graft unsupported;

fossil WITH_LESIONS: str = "no native code for a project with lesions";

rite show(names: &Vec[str], rows: &mut Vec[int], links: &mut Map[int, int], ty: int) -> str {
    vessel plain = solver::normalize(&mut *rows, &mut *links, ty);
    return types::show(names, &*rows, plain);
}

rite print_symbols(names: &Vec[str], rows: &mut Vec[int], links: &mut Map[int, int]) {
    vessel mut symbol = rows[arena::SYMBOLS];
    while symbol != arena::NONE {
        vessel mut declared = symbol;
        if rows[symbol + arena::SORT] == arena::LOCAL {
            // Locals with one place and one name share their type.
            declared = facts::local_symbol(&*rows, &*links, symbol, rows[symbol + arena::NAME]);
        }
        vessel ty = rows[declared + arena::TYPE];
        if ty != types::NONE {
            vessel text = show(names, &mut *rows, &mut *links, ty);
            io::println(fmt::format("type {} {}", rows[symbol + arena::SYMBOL_ID], text));
        }
        symbol = rows[symbol + arena::NEXT];
    }
}

rite print_notes(names: &Vec[str], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int) {
    vessel sort = nodes[node];
    if sort == tree::ARM {
        if facts::note(&*rows, node, facts::MARK) == 1 {
            io::print(" unreachable");
        }
        return;
    }
    if sort == tree::FOR {
        vessel span = facts::note(&*rows, node, facts::SPAN);
        if span != arena::NONE && rows[span + facts::ITERATOR] != arena::NONE {
            io::print(fmt::format(" -> {}", symbols::position(&*rows, rows[span + facts::ITERATOR])));
        }
        return;
    }
    vessel ty = facts::note(&*rows, node, facts::TYPE);
    if ty == types::NONE {
        return;
    }
    io::print(" : ");
    io::print(show(names, &mut *rows, &mut *links, ty));
    if sort != tree::METHOD {
        return;
    }
    vessel method = facts::note(&*rows, node, facts::TARGET);
    if method != arena::NONE {
        io::print(fmt::format(" -> {}", symbols::position(&*rows, method)));
    }
    vessel bound = facts::note(&*rows, node, facts::GRAFT);
    if bound != arena::NONE {
        io::print(fmt::format(" graft {}", rows[rows[bound + types::DETAIL] + arena::SYMBOL_ID]));
        for i in 0..rows[bound + types::COUNT] {
            io::print(" ");
            io::print(types::show(names, &*rows, rows[bound + types::PARTS + i]));
        }
    }
}

rite print_node(text: &str, names: &Vec[str], places: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, depth: int) {
    outline::print_label(text, places, nodes, node, depth);
    if node == tree::NONE {
        io::println("");
        return;
    }
    print_notes(names, nodes, &mut *rows, &mut *links, node);
    io::println("");
    for i in 0..nodes[node + tree::COUNT] {
        print_node(text, names, places, nodes, &mut *rows, &mut *links, nodes[node + tree::CHILDREN + i], depth + 1);
    }
}

rite print_trees(texts: &Vec[str], names: &Vec[str], tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) {
    vessel places = project::places(tokens);
    vessel mut tome = rows[arena::TOMES];
    while tome != arena::NONE {
        vessel root = rows[tome + arena::ROOT];
        vessel id = rows[tome + arena::ID];
        for i in 0..nodes[root + tree::COUNT] {
            print_node(&texts[id], names, &places, nodes, &mut *rows, &mut *links, nodes[root + tree::CHILDREN + i], 0);
        }
        tome = rows[tome + arena::NEXT];
    }
}

rite comes_after(rows: &Vec[int], left: int, right: int) -> bool {
    if rows[left + arena::PLACE] != rows[right + arena::PLACE] {
        return rows[left + arena::PLACE] > rows[right + arena::PLACE];
    } else if rows[left + arena::START] != rows[right + arena::START] {
        return rows[left + arena::START] > rows[right + arena::START];
    }
    return rows[left + arena::END] > rows[right + arena::END];
}

// Each deferred place once. They are few, so an insertion is enough.
rite print_deferred(rows: &Vec[int]) {
    vessel mut sorted = Vec::new();
    vessel mut row = rows[arena::DEFERRED];
    while row != arena::NONE {
        sorted.push(row);
        vessel mut at = sorted.len() - 1;
        while at > 0 && comes_after(rows, sorted[at - 1], row) {
            vessel moved = sorted[at - 1];
            sorted[at] = moved;
            at = at - 1;
        }
        sorted[at] = row;
        row = rows[row + arena::NEXT];
    }
    for i in 0..sorted.len() {
        if i == 0 || !facts::same_place(rows, sorted[i - 1], sorted[i]) {
            io::println(fmt::format("deferred {}", symbols::position(rows, sorted[i])));
        }
    }
}

rite print_fault(names: &Vec[str], tokens: &Vec[int], rows: &Vec[int], row: int) {
    io::println(faults::wording(names, tokens, rows, row, symbols::position(rows, row)));
    vessel mut span = rows[row + arena::RECKONING];
    while span != arena::NONE {
        io::println(fmt::format("  reckoning {}", symbols::position(rows, span)));
        span = rows[span + arena::NEXT];
    }
}

rite print_types(texts: &Vec[str], names: &Vec[str], tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) {
    print_symbols(names, &mut *rows, &mut *links);
    print_trees(texts, names, tokens, nodes, &mut *rows, &mut *links);
    print_deferred(&*rows);
    vessel mut row = rows[arena::FAULTS];
    while row != arena::NONE {
        print_fault(names, tokens, &*rows, row);
        row = rows[row + arena::NEXT];
    }
}

// The lesions of borrows are written by place, and only when the types fit.
rite print_ownership(names: &Vec[str], tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) {
    if rows[arena::ERROR_COUNT] > 0 {
        return;
    }
    borrows::check(tokens, nodes, &mut *rows, &mut *links);
    vessel mut row = rows[arena::UNCHECKED];
    while row != arena::NONE {
        io::println(fmt::format("deferred {}", symbols::position(&*rows, row)));
        row = rows[row + arena::NEXT];
    }
    vessel lesions = symbols::sorted_lesions(&*rows, arena::FAULTS);
    for i in 0..lesions.len() {
        print_fault(names, tokens, &*rows, lesions[i]);
    }
}

// The program of a project that has no lesions and no part that a check leaves out.
rite print_mir(texts: &Vec[str], names: &Vec[str], tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) {
    if rows[arena::ERROR_COUNT] > 0 || rows[arena::DEFERRED] != arena::NONE {
        return;
    }
    borrows::check(tokens, nodes, &mut *rows, &mut *links);
    if rows[arena::ERROR_COUNT] > 0 || rows[arena::UNCHECKED] != arena::NONE {
        return;
    }
    vessel mut code = mir::create();
    if lowering::lower(tokens, nodes, &mut *rows, &mut *links, &mut code) {
        mir::print_program(texts, names, &*rows, &code);
        return;
    }
    io::println(not_lowered(names, &*rows, &code));
}

rite not_lowered(names: &Vec[str], rows: &Vec[int], code: &Vec[int]) -> str {
    vessel place = symbols::position(rows, code[mir::FAULT_SPAN]);
    return fmt::format("E904 {} {}", place, unsupported::wording(names, rows, code[mir::FAULT], code[mir::DETAIL]));
}

// Add the object file of a project whose names resolve to `object`, or write its lesions.
rite write_native(object: &mut Vec[int], processor: int, purpose: int, texts: &Vec[str], names: &Vec[str], tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) -> Result[void, str] {
    if rows[arena::ERROR_COUNT] == 0 {
        borrows::check(tokens, nodes, &mut *rows, &mut *links);
    }
    vessel lesions = symbols::sorted_lesions(&*rows, arena::FAULTS);
    for i in 0..lesions.len() {
        print_fault(names, tokens, &*rows, lesions[i]);
    }
    if rows[arena::ERROR_COUNT] > 0 {
        return Err(WITH_LESIONS);
    } else if rows[arena::DEFERRED] != arena::NONE || rows[arena::UNCHECKED] != arena::NONE {
        return Err("no native code for a project that is not fully checked");
    }
    vessel mut code = mir::create();
    if !lowering::lower(tokens, nodes, &mut *rows, &mut *links, &mut code) {
        return Err(not_lowered(names, &*rows, &code));
    }
    if purpose == machine::RUNTIME {
        native::find_memory(names, &mut code);
        inline::runtime_rites(&mut code);
        inline::drop_unused(&mut code, mir::NONE);
        branches::straighten(&mut code);
        equals::simplify(&mut code);
    } else if purpose == machine::RELEASE {
        vessel entry = native::entry_of(names, &*rows, &code)?;
        inline::small_rites(&mut code);
        inline::drop_unused(&mut code, entry);
        // Without this, options and records that a copy gives would cost more than the call.
        placement::replace(&mut code);
        recursion::repeat_last_calls(&mut code);
        recursion::test_before_calls(&mut code);
        branches::straighten(&mut code);
        // The loops that take the place of calls are simplified as well, and all of them can
        // still lose their checks.
        equals::simplify(&mut code);
        loops::join_ways_back(&mut code);
        ranges::check_before_loops(&mut code);
        fields::hold(&mut code);
        joined::join_checks(&mut code);
        equals::simplify(&mut code);
    }
    return native::write(texts, names, &*rows, &code, processor, purpose, &mut *object);
}

/// Write a stage of every project of a manifest as text. The stage `native` adds the bytes
/// of the first project's object file to `object` instead.
expose rite write(path: str, stage: str, object: &mut Vec[int], processor: int, purpose: int) -> Result[void, str] {
    vessel lines = io::read_to_string(path)?.split("\n");
    vessel mut at = 0;
    while at < lines.len() && lines[at].len() != 0 {
        if !project::is_heading(&lines[at]) {
            return Err(project::malformed(&lines[at]));
        }
        if stage != "native" {
            io::println(lines[at]);
        }
        vessel mut texts = Vec::new();
        vessel mut ids = Map::new();
        vessel mut names = Vec::new();
        vessel mut tokens = Vec::new();
        vessel mut nodes = tree::create();
        vessel mut rows = arena::create();
        vessel mut links = Map::new();
        at = project::load(&lines, at + 1, &mut texts, &mut ids, &mut names, &mut tokens, &mut nodes, &mut rows, &mut links)?;
        imports::declare(&mut ids, &mut names, &tokens, &nodes, &mut rows, &mut links);
        imports::bind(&tokens, &nodes, &mut rows, &mut links);
        vessel refused = symbols::resolve_bodies(&tokens, &nodes, &mut rows, &mut links);
        if refused.len() != 0 {
            if stage == "native" {
                return Err(fmt::format("no native code: refused {}", refused));
            }
            io::println(fmt::format("refused {}", refused));
            continue;
        }
        // A project whose names do not resolve has no types.
        if rows[arena::LESIONS] != arena::NONE {
            if stage == "types" || stage == "native" {
                symbols::print_lesions(&texts, &names, &tokens, &rows);
            }
            if stage == "native" {
                return Err(WITH_LESIONS);
            }
            continue;
        }
        prepare::prepare(&texts, &mut ids, &mut names, &tokens, &nodes, &mut rows, &mut links);
        checker::check(&tokens, &nodes, &mut rows, &mut links);
        if stage == "native" {
            return write_native(&mut *object, processor, purpose, &texts, &names, &tokens, &nodes, &mut rows, &mut links);
        } else if stage == "types" {
            print_types(&texts, &names, &tokens, &nodes, &mut rows, &mut links);
        } else if stage == "mir" {
            print_mir(&texts, &names, &tokens, &nodes, &mut rows, &mut links);
        } else {
            print_ownership(&names, &tokens, &nodes, &mut rows, &mut links);
        }
    }
    return Ok(());
}
