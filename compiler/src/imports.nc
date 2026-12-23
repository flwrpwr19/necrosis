// Declares the names of every tome. Follows crates/necrosis_resolve/src/resolve.rs,
// because lesions at the same place are reported in the order they are found.

graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;
graft arena;
graft kind;
graft lesion;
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
rite insert(rows: &mut Vec[int], links: &mut Map[int, int], tome: int, start: int, end: int, name: int, target: int, exposed: int) -> bool {
    vessel earlier = arena::find(&*links, tome, name);
    if earlier != arena::NONE {
        vessel duplicate = arena::add_lesion(&mut *rows, arena::NAMING, tome, start, end, lesion::DUPLICATE_DECLARATION, name, 0);
        vessel earlier_start = rows[earlier + arena::START];
        vessel earlier_end = rows[earlier + arena::END];
        arena::reckon(&mut *rows, duplicate, tome, earlier_start, earlier_end);
        return false;
    }
    vessel binding = arena::add_binding(&mut *rows, tome, start, end, name, target, exposed);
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
    if insert(&mut *rows, &mut *links, tome, start, end, name, symbol, exposed) && sort == tree::ENUM {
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
