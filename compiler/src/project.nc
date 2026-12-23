// Loads the tomes of one project into shared tables.
//
// A manifest lists projects, one entry on each line. The path is the rest of the
// line, so it can hold spaces.
//
//     project NAME
//     tome MODULE PATH
//     package MODULE PATH
//     std NAME PATH
//
// A token is two integers here, because a project has many: a word and a place. The
// word of an identifier, a lifetime, or a keyword that can stand for a name, is its
// name. Any
// other word is the negative kind of the token. Tokens and nodes are numbered
// across the whole project.

graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;
graft std::io;
graft arena;
graft kind;
graft lesion;
graft lexer;
graft names::STD;
graft names::add_builtins;
graft names::intern;
graft parser;
graft tree;

fossil TOKEN: int = 2;
// A place is the start in the high half and the end in the low half.
fossil HALF: int = 4294967296;

/// The name of a token, or its negative kind.
expose rite name_at(tokens: &Vec[int], at: int) -> int {
    return tokens[at * TOKEN];
}

/// Whether a token has this kind, which must not be one that has a name.
expose rite is_kind(tokens: &Vec[int], at: int, kind: int) -> bool {
    return tokens[at * TOKEN] == 0 - kind;
}

/// Where a node starts and ends in its tome.
expose rite place(tokens: &Vec[int], nodes: &Vec[int], node: int) -> (int, int) {
    return (tokens[nodes[node + tree::FIRST] * TOKEN + 1] / HALF, tokens[nodes[node + tree::LAST] * TOKEN + 1] % HALF);
}

/// Where a token starts and ends in its tome.
expose rite token_place(tokens: &Vec[int], at: int) -> (int, int) {
    return (tokens[at * TOKEN + 1] / HALF, tokens[at * TOKEN + 1] % HALF);
}

/// The start and end of each token.
expose rite places(tokens: &Vec[int]) -> Vec[int] {
    vessel mut found = Vec::new();
    for at in 0..tokens.len() / TOKEN {
        vessel (start, end) = token_place(tokens, at);
        found.push(start);
        found.push(end);
    }
    return found;
}

/// The name that a node declares or uses.
expose rite name(tokens: &Vec[int], nodes: &Vec[int], node: int) -> int {
    return name_at(tokens, nodes[node + tree::DETAIL]);
}

// The text before the first space from `start`, or None without a space.
rite word(line: &str, start: int) -> Option[str] {
    vessel mut end = start;
    while end < line.len() {
        if lexer::byte(line, end) == 32 {
            return Some(lexer::piece(line, start, end));
        }
        end = end + 1;
    }
    return None;
}

expose rite malformed(line: &str) -> str {
    return fmt::format("malformed manifest entry: {}", line.trim());
}

/// Whether a line names the next project.
expose rite is_heading(line: &str) -> bool {
    return match line.slice(0, 8) {
        Some(start) => start == "project ",
        None => false,
    };
}

// The parser leaves abandoned nodes and its faults among the nodes, so only what
// the root reaches is copied.
rite copy_node(from: &Vec[int], nodes: &mut Vec[int], node: int, base: int) -> int {
    if node == tree::NONE {
        return tree::NONE;
    }
    vessel copy = nodes.len();
    vessel count = from[node + tree::COUNT];
    nodes.push(from[node]);
    nodes.push(from[node + tree::FIRST] + base);
    nodes.push(from[node + tree::LAST] + base);
    nodes.push(from[node + tree::DETAIL] + base);
    nodes.push(count);
    for _ in 0..count {
        nodes.push(tree::NONE);
    }
    for i in 0..count {
        vessel child = copy_node(from, &mut *nodes, from[node + tree::CHILDREN + i], base);
        nodes[copy + tree::CHILDREN + i] = child;
    }
    return copy;
}

rite add_path(ids: &mut Map[str, int], names: &mut Vec[str], rows: &mut Vec[int], links: &mut Map[int, int], root: int, module: &str) -> int {
    vessel mut at = root;
    vessel parts = module.split("::");
    for i in 0..parts.len() {
        vessel name = intern(&mut *ids, &mut *names, parts[i]);
        vessel mut step = arena::find(&*links, at, name);
        if step == arena::NONE {
            step = arena::add_path(&mut *rows);
            arena::link(&mut *links, at, name, step);
        }
        at = step;
    }
    return at;
}

// Packages do not see the tomes of the project. Each of them names its own tomes
// without the package, and here the last of several tomes with one path counts.
rite add_dependency(ids: &mut Map[str, int], names: &mut Vec[str], rows: &mut Vec[int], links: &mut Map[int, int], module: &str, tome: int) {
    vessel origin = rows[tome + arena::ORIGIN];
    vessel parts = module.split("::");
    if origin == arena::PROJECT && parts[0] != "std" {
        return;
    }
    vessel dependencies = rows[arena::DEPENDENCIES];
    vessel path = add_path(&mut *ids, &mut *names, &mut *rows, &mut *links, dependencies, module);
    rows[path + arena::PATH_TOME] = tome;
    if origin == arena::STD {
        vessel name = intern(&mut *ids, &mut *names, parts[1]);
        arena::link(&mut *links, 0 - STD, name, tome);
    } else if origin == arena::PACKAGE {
        vessel mut own = module.trim();
        if parts.len() == 1 {
            own = fmt::format("{}::lib", own);
        }
        vessel packages = rows[arena::PACKAGES];
        vessel relative = add_path(&mut *ids, &mut *names, &mut *rows, &mut *links, packages, &own);
        rows[relative + arena::PATH_TOME] = tome;
        vessel package = intern(&mut *ids, &mut *names, parts[0]);
        rows[tome + arena::OWN_MODULES] = arena::find(&*links, packages, package);
    }
}

rite add_tome(text: &str, module: str, origin: int, ids: &mut Map[str, int], names: &mut Vec[str], tokens: &mut Vec[int], nodes: &mut Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], id: int) {
    vessel mut kinds = Vec::new();
    vessel mut starts = Vec::new();
    vessel mut ends = Vec::new();
    vessel mut faults = Vec::new();
    vessel mut fault_starts = Vec::new();
    vessel mut fault_ends = Vec::new();
    lexer::lex(text, &mut kinds, &mut starts, &mut ends, &mut faults, &mut fault_starts, &mut fault_ends);

    vessel own = parser::syntax_tokens(&kinds, &starts, &ends);
    vessel mut parsed = tree::create();
    parser::parse(text, &own, &mut parsed);

    vessel base = tokens.len() / TOKEN;
    for i in 0..own.len() / 3 {
        vessel start = own[i * 3 + 1];
        vessel end = own[i * 3 + 2];
        vessel mut word = 0 - own[i * 3];
        if own[i * 3] == kind::IDENT || own[i * 3] == kind::TOKEN || own[i * 3] == kind::AMBIENT || own[i * 3] == kind::LIFETIME {
            word = intern(&mut *ids, &mut *names, lexer::piece(text, start, end));
        }
        tokens.push(word);
        tokens.push(start * HALF + end);
    }
    vessel root = copy_node(&parsed, &mut *nodes, parsed[tree::ROOT], base);

    vessel whole = intern(&mut *ids, &mut *names, module);
    vessel tome = arena::add_tome(&mut *rows, id, whole, origin, root);
    vessel modules = rows[arena::MODULES];
    vessel path = add_path(&mut *ids, &mut *names, &mut *rows, &mut *links, modules, &module);
    vessel earlier = rows[path + arena::PATH_TOME];
    if earlier == arena::NONE {
        rows[path + arena::PATH_TOME] = tome;
    } else {
        vessel duplicate = arena::add_lesion(&mut *rows, arena::NAMING, tome, 0, 0, lesion::DUPLICATE_TOME, whole, 0);
        arena::reckon(&mut *rows, duplicate, earlier, 0, 0);
    }
    add_dependency(&mut *ids, &mut *names, &mut *rows, &mut *links, &module, tome);

    if faults.len() > 0 || parsed[tree::FIRST_FAULT] != tree::NONE {
        rows[tome + arena::BROKEN] = 1;
    }
    for i in 0..faults.len() {
        arena::add_lesion(&mut *rows, arena::LEXICAL, tome, fault_starts[i], fault_ends[i], faults[i], 0, 0);
    }
    vessel mut entry = parsed[tree::FIRST_FAULT];
    while entry != tree::NONE {
        vessel at = parsed[entry + 1] * 3;
        arena::add_lesion(&mut *rows, arena::SYNTACTIC, tome, own[at + 1], own[at + 2], parsed[entry], own[at], parsed[entry + 2]);
        entry = parsed[entry + 3];
    }
}

rite add_entry(line: &str, texts: &mut Vec[str], ids: &mut Map[str, int], names: &mut Vec[str], tokens: &mut Vec[int], nodes: &mut Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) -> Result[void, str] {
    vessel entry = match word(line, 0) {
        Some(found) => found,
        None => return Err(malformed(line)),
    };
    vessel mut module = match word(line, entry.len() + 1) {
        Some(found) => found,
        None => return Err(malformed(line)),
    };
    vessel text = io::read_to_string(lexer::piece(line, entry.len() + module.len() + 2, line.len()))?;
    vessel mut origin = arena::PROJECT;
    if entry == "package" {
        origin = arena::PACKAGE;
    } else if entry == "std" {
        origin = arena::STD;
        module = fmt::format("std::{}", module);
    } else if entry != "tome" {
        return Err(malformed(line));
    }
    vessel id = texts.len();
    add_tome(&text, module, origin, &mut *ids, &mut *names, &mut *tokens, &mut *nodes, &mut *rows, &mut *links, id);
    texts.push(text);
    return Ok(());
}

/// Load the tomes listed from line `first` up to the next project, whose line
/// is returned. Every table must be new.
expose rite load(lines: &Vec[str], first: int, texts: &mut Vec[str], ids: &mut Map[str, int], names: &mut Vec[str], tokens: &mut Vec[int], nodes: &mut Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) -> Result[int, str] {
    add_builtins(&mut *ids, &mut *names, &mut *links);
    vessel modules = arena::add_path(&mut *rows);
    rows[arena::MODULES] = modules;
    vessel dependencies = arena::add_path(&mut *rows);
    rows[arena::DEPENDENCIES] = dependencies;
    vessel packages = arena::add_path(&mut *rows);
    rows[arena::PACKAGES] = packages;
    vessel mut at = first;
    while at < lines.len() && lines[at].len() != 0 && !is_heading(&lines[at]) {
        add_entry(&lines[at], &mut *texts, &mut *ids, &mut *names, &mut *tokens, &mut *nodes, &mut *rows, &mut *links)?;
        at = at + 1;
    }
    return Ok(at);
}
