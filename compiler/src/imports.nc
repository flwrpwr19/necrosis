// Declares the names of every tome and binds its imports. Follows crates/necrosis_resolve/src/resolve.rs,
// because lesions at the same place are reported in the order they are found.

graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;
graft arena;
graft kind;
graft lesion;
graft names::INTRINSIC;
graft names::STD;
graft names::intern;
graft project;
graft tree;

// A design token shares the table of the tome, under a name no identifier has.
rite token_name(ids: &mut Map[str, int], names: &mut Vec[str], tokens: &Vec[int], first: int) -> int {
    vessel mut path = "token";
    vessel mut at = first;
    while true {
        path = fmt::format("{}.{}", path, names[tokens[at * project::TOKEN + 3]]);
        if tokens[(at + 1) * project::TOKEN] != kind::DOT {
            break;
        }
        at = at + 2;
    }
    return intern(&mut *ids, &mut *names, path);
}

// Bind a name in a tome. The first of several declarations keeps it.
rite insert(rows: &mut Vec[int], links: &mut Map[int, int], kind: int, tome: int, start: int, end: int, name: int, target: int, exposed: int) -> bool {
    vessel earlier = arena::find(&*links, tome, name);
    if earlier != arena::NONE {
        vessel duplicate = arena::add_lesion(&mut *rows, arena::NAMING, tome, start, end, lesion::DUPLICATE_DECLARATION, name, 0);
        vessel earlier_start = rows[earlier + arena::START];
        vessel earlier_end = rows[earlier + arena::END];
        arena::reckon(&mut *rows, duplicate, tome, earlier_start, earlier_end);
        return false;
    }
    vessel binding = arena::add_binding(&mut *rows, kind, tome, start, end, name, target, exposed);
    arena::link(&mut *links, tome, name, binding);
    return true;
}

rite declare_variants(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], symbol: int, node: int) {
    vessel tome = rows[symbol + arena::PLACE];
    // The list of generics comes before the variants.
    for i in 1..nodes[node + tree::COUNT] {
        vessel variant = nodes[node + tree::CHILDREN + i];
        vessel start = tokens[nodes[variant + tree::FIRST] * project::TOKEN + 1];
        vessel end = tokens[nodes[variant + tree::LAST] * project::TOKEN + 2];
        vessel name = tokens[nodes[variant + tree::DETAIL] * project::TOKEN + 3];
        vessel earlier = arena::find(&*links, symbol, name);
        if earlier == arena::NONE {
            vessel row = arena::add_variant(&mut *rows, symbol, start, end, name, i - 1);
            arena::link(&mut *links, symbol, name, row);
        } else {
            vessel duplicate = arena::add_lesion(&mut *rows, arena::NAMING, tome, start, end, lesion::DUPLICATE_VARIANT, name, 0);
            vessel earlier_start = rows[earlier + arena::START];
            vessel earlier_end = rows[earlier + arena::END];
            arena::reckon(&mut *rows, duplicate, tome, earlier_start, earlier_end);
        }
    }
}

rite declare_item(ids: &mut Map[str, int], names: &mut Vec[str], tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], tome: int, item: int) {
    vessel start = tokens[nodes[item + tree::FIRST] * project::TOKEN + 1];
    vessel end = tokens[nodes[item + tree::LAST] * project::TOKEN + 2];
    vessel mut node = item;
    vessel mut exposed = 0;
    while nodes[node] == tree::EXPOSE {
        exposed = 1;
        node = nodes[node + tree::CHILDREN];
    }

    vessel mut sort = nodes[node];
    if sort == tree::EXTERN_C {
        sort = tree::RITE;
    } else if sort == tree::MUT_VESSEL {
        sort = tree::VESSEL;
    }
    vessel detail = nodes[node + tree::DETAIL];
    vessel mut name = tokens[detail * project::TOKEN + 3];
    if sort == tree::TOKEN {
        name = token_name(&mut *ids, &mut *names, tokens, detail);
    } else if sort != tree::RITE && sort != tree::CULTURE && sort != tree::TISSUE && sort != tree::ENUM && sort != tree::TYPE_ALIAS && sort != tree::GRAFT && sort != tree::FOSSIL && sort != tree::VESSEL && sort != tree::SURFACE {
        return;
    }

    vessel symbol = arena::add_symbol(&mut *rows, tome, start, end, name, sort);
    // An enum that lost its name to an earlier declaration has no variants.
    if insert(&mut *rows, &mut *links, arena::BINDING, tome, start, end, name, symbol, exposed) && sort == tree::ENUM {
        declare_variants(tokens, nodes, &mut *rows, &mut *links, symbol, node);
    }
}

/// Declare the symbols and variants of every tome, in the order of the source.
expose rite declare(ids: &mut Map[str, int], names: &mut Vec[str], tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) {
    vessel mut tome = rows[arena::TOMES];
    while tome != arena::NONE {
        vessel root = rows[tome + arena::ROOT];
        for i in 0..nodes[root + tree::COUNT] {
            declare_item(&mut *ids, &mut *names, tokens, nodes, &mut *rows, &mut *links, tome, nodes[root + tree::CHILDREN + i]);
        }
        tome = rows[tome + arena::NEXT];
    }
}

// The states of a tome while its imports are bound.
fossil ACTIVE: int = 1;
fossil DONE: int = 2;

/// The member of a target, or `NONE`. A private member is its binding instead.
expose rite member(rows: &Vec[int], links: &Map[int, int], target: int, name: int) -> int {
    vessel found = arena::find(links, target, name);
    if is_binding(rows, found) && rows[found + arena::EXPOSED] == 1 {
        return rows[found + arena::TARGET];
    }
    return found;
}

rite is_binding(rows: &Vec[int], row: int) -> bool {
    return row > 0 && (rows[row] == arena::BINDING || rows[row] == arena::IMPORT);
}

/// Report a path that `member` could not follow, by what it returned.
expose rite report(rows: &mut Vec[int], tome: int, start: int, end: int, words: int, found: int) {
    if found == arena::NONE {
        arena::add_lesion(&mut *rows, arena::NAMING, tome, start, end, lesion::UNRESOLVED, words, 0);
        return;
    }
    vessel private = arena::add_lesion(&mut *rows, arena::NAMING, tome, start, end, lesion::PRIVATE, words, 0);
    vessel owner = rows[found + arena::PLACE];
    vessel declared_start = rows[found + arena::START];
    vessel declared_end = rows[found + arena::END];
    arena::reckon(&mut *rows, private, owner, declared_start, declared_end);
}

rite name_at(tokens: &Vec[int], word: int) -> int {
    return tokens[word * project::TOKEN + 3];
}

// The token of the next name in a path, or -1 after the last one.
rite next_name(tokens: &Vec[int], word: int) -> int {
    if tokens[(word + 1) * project::TOKEN] == kind::PATH_SEP {
        return word + 2;
    }
    return -1;
}

// The tome with the longest path that starts these words, and the last word of it.
rite longest(tokens: &Vec[int], rows: &Vec[int], links: &Map[int, int], root: int, words: int) -> (int, int) {
    vessel mut found = arena::NONE;
    vessel mut last = words;
    vessel mut step = root;
    vessel mut word = words;
    while word != -1 {
        step = arena::find(links, step, name_at(tokens, word));
        if step == arena::NONE {
            break;
        }
        if rows[step + arena::PATH_TOME] != arena::NONE {
            found = rows[step + arena::PATH_TOME];
            last = word;
        }
        word = next_name(tokens, word);
    }
    return (found, last);
}

// Where an import starts: a tome, `std` or `intrinsic`, and the last word of it.
rite base(tokens: &Vec[int], rows: &Vec[int], links: &Map[int, int], tome: int, words: int) -> (int, int) {
    vessel first = name_at(tokens, words);
    vessel origin = rows[tome + arena::ORIGIN];
    if origin == arena::STD && first == INTRINSIC {
        return (0 - INTRINSIC, words);
    }
    vessel mut visible = rows[arena::MODULES];
    if origin == arena::PACKAGE {
        vessel (own, last) = longest(tokens, rows, links, rows[tome + arena::OWN_MODULES], words);
        if own != arena::NONE {
            return (own, last);
        }
        visible = rows[arena::DEPENDENCIES];
    }
    vessel (found, last) = longest(tokens, rows, links, visible, words);
    if found == arena::NONE && first == STD {
        return (0 - STD, words);
    }
    return (found, last);
}

// Bind one import, whose dependency is already bound.
rite bind_import(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], tome: int, item: int, node: int, exposed: int, from: int, last: int) {
    vessel start = tokens[nodes[item + tree::FIRST] * project::TOKEN + 1];
    vessel end = tokens[nodes[item + tree::LAST] * project::TOKEN + 2];
    vessel words = nodes[node + tree::DETAIL];
    vessel mut target = from;
    vessel mut word = last;
    // Without a base the last word is the first, and there is nothing to follow.
    while target != arena::NONE && !is_binding(&*rows, target) {
        vessel next = next_name(tokens, word);
        if next == -1 {
            break;
        }
        word = next;
        target = member(&*rows, &*links, target, name_at(tokens, word));
    }
    if target == arena::NONE || is_binding(&*rows, target) {
        report(&mut *rows, tome, start, end, words, target);
        return;
    }
    arena::add_reference(&mut *rows, arena::IMPORTS, tome, start, end, words, target);
    vessel alias = nodes[node + tree::CHILDREN];
    if alias != tree::NONE {
        word = nodes[alias + tree::DETAIL];
    }
    insert(&mut *rows, &mut *links, arena::IMPORT, tome, start, end, name_at(tokens, word), target, exposed);
}

// Report an import of a tome that is still being bound. The reckoning is the
// other imports of the cycle, in the order they were followed.
rite report_cycle(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], tomes: &Vec[int], items: &Vec[int], item: int, dependency: int) {
    vessel last = tomes.len() - 1;
    vessel start = tokens[nodes[item + tree::FIRST] * project::TOKEN + 1];
    vessel end = tokens[nodes[item + tree::LAST] * project::TOKEN + 2];
    vessel cycle = arena::add_lesion(&mut *rows, arena::NAMING, tomes[last], start, end, lesion::CIRCULAR_IMPORT, 0, 0);
    vessel mut inside = false;
    for i in 0..last {
        inside = inside || tomes[i] == dependency;
        if inside {
            vessel via = items[i];
            vessel via_start = tokens[nodes[via + tree::FIRST] * project::TOKEN + 1];
            vessel via_end = tokens[nodes[via + tree::LAST] * project::TOKEN + 2];
            arena::reckon(&mut *rows, cycle, tomes[i], via_start, via_end);
        }
    }
}

// Bind the imports of a tome after those of every tome it imports. The stack is
// a vector of tomes, the next item of each, and the import each one waits for.
rite bind_tome(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], first: int) {
    vessel mut tomes = Vec::new();
    vessel mut next = Vec::new();
    vessel mut items = Vec::new();
    tomes.push(first);
    next.push(0);
    items.push(tree::NONE);
    rows[first + arena::STATE] = ACTIVE;
    while tomes.len() > 0 {
        vessel top = tomes.len() - 1;
        vessel tome = tomes[top];
        vessel root = rows[tome + arena::ROOT];
        if next[top] == nodes[root + tree::COUNT] {
            rows[tome + arena::STATE] = DONE;
            tomes.pop();
            next.pop();
            items.pop();
            continue;
        }
        vessel item = nodes[root + tree::CHILDREN + next[top]];
        vessel mut node = item;
        vessel mut exposed = 0;
        while nodes[node] == tree::EXPOSE {
            exposed = 1;
            node = nodes[node + tree::CHILDREN];
        }
        if nodes[node] != tree::IMPORT {
            next[top] = next[top] + 1;
            continue;
        }
        vessel (from, last) = base(tokens, &*rows, &*links, tome, nodes[node + tree::DETAIL]);
        if from > 0 && rows[from + arena::STATE] == arena::NONE {
            // This item comes up again once the dependency is done.
            rows[from + arena::STATE] = ACTIVE;
            items[top] = item;
            tomes.push(from);
            next.push(0);
            items.push(tree::NONE);
            continue;
        }
        next[top] = next[top] + 1;
        if from > 0 && rows[from + arena::STATE] == ACTIVE {
            report_cycle(tokens, nodes, &mut *rows, &tomes, &items, item, from);
        } else {
            bind_import(tokens, nodes, &mut *rows, &mut *links, tome, item, node, exposed, from, last);
        }
    }
}

/// Bind the imports of every tome. All names must be declared.
expose rite bind(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) {
    vessel mut tome = rows[arena::TOMES];
    while tome != arena::NONE {
        if rows[tome + arena::STATE] == arena::NONE {
            bind_tome(tokens, nodes, &mut *rows, &mut *links, tome);
        }
        tome = rows[tome + arena::NEXT];
    }
}
