// Checks the values of design tokens, which are literals.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft expressions;
graft facts;
graft faults;
graft names;
graft pairs;
graft project;
graft tree;
graft types;

// The tissue of a field of a text style, or `NONE`.
rite field_type(nodes: &Vec[int], rows: &Vec[int], name: int, value: int) -> int {
    if name == names::FONT {
        return types::leaf(rows, types::STR);
    } else if name == names::SIZE {
        return types::leaf(rows, types::LENGTH);
    } else if name == names::WEIGHT || name == names::LEADING && nodes[value] == tree::INT {
        return types::leaf(rows, types::INT);
    } else if name == names::LEADING {
        return types::leaf(rows, types::FLOAT);
    }
    return types::NONE;
}

rite is_repeated(tokens: &Vec[int], nodes: &Vec[int], node: int, first: int, index: int) -> bool {
    vessel name = project::name(tokens, nodes, nodes[node + tree::CHILDREN + index]);
    for i in first..index {
        if project::name(tokens, nodes, nodes[node + tree::CHILDREN + i]) == name {
            return true;
        }
    }
    return false;
}

rite check_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], expected: int, value: int, span: int) {
    vessel sort = nodes[value];
    if rows[expected] == types::TEXT_STYLE && sort == tree::RECORD {
        for i in 0..nodes[value + tree::COUNT] {
            vessel field = nodes[value + tree::CHILDREN + i];
            vessel name = project::name(tokens, nodes, field);
            vessel inner = nodes[field + tree::CHILDREN];
            vessel ty = field_type(nodes, &*rows, name, inner);
            if is_repeated(tokens, nodes, value, 0, i) {
                facts::refuse(&mut *rows, span, faults::REPEATED_STYLE, name, 0, arena::NONE);
            } else if ty == types::NONE {
                facts::refuse(&mut *rows, span, faults::UNKNOWN_STYLE, name, 0, arena::NONE);
            } else {
                check_value(tokens, nodes, &mut *rows, &mut *links, ty, inner, span);
            }
        }
    } else if expressions::literal_kind(sort) != types::NONE {
        vessel actual = expressions::expr(tokens, nodes, &mut *rows, &mut *links, value, span, types::NONE);
        pairs::check(&mut *rows, &mut *links, expected, actual, span, arena::NONE);
    } else {
        facts::refuse(&mut *rows, span, faults::TOKEN_VALUE, expected, 0, arena::NONE);
    }
}

/// Check the value of a design token and those of its appearances.
expose rite check(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int) {
    vessel symbol = facts::note(&*rows, node, facts::TARGET);
    vessel expected = rows[symbol + arena::TYPE];
    if expected == types::NONE {
        return;
    }
    vessel span = rows[symbol + arena::INNER];
    vessel kind = rows[expected];
    if kind != types::COLOR && kind != types::LENGTH && kind != types::DURATION && kind != types::TEXT_STYLE {
        facts::refuse(&mut *rows, span, faults::NOT_TOKEN, expected, 0, arena::NONE);
        return;
    }
    check_value(tokens, nodes, &mut *rows, &mut *links, expected, nodes[node + tree::CHILDREN + 1], span);
    for i in 2..nodes[node + tree::COUNT] {
        vessel variant = nodes[node + tree::CHILDREN + i];
        vessel place = facts::span_of(tokens, nodes, &mut *rows, variant);
        if is_repeated(tokens, nodes, node, 2, i) {
            vessel name = project::name(tokens, nodes, variant);
            facts::refuse(&mut *rows, place, faults::REPEATED_APPEARANCE, name, 0, arena::NONE);
        }
        check_value(tokens, nodes, &mut *rows, &mut *links, expected, nodes[variant + tree::CHILDREN], place);
    }
}
