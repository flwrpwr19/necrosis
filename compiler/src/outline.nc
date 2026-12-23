// Writes one line for each node of a tree. A place is the start and the end of a token.

graft std::collections::Vec;
graft std::fmt;
graft std::io;
graft lexer;
graft literal;
graft tree;

rite token_text(text: &str, places: &Vec[int], at: int) -> str {
    return lexer::piece(text, places[at * 2], places[at * 2 + 1]);
}

rite print_path(text: &str, places: &Vec[int], node_kind: int, first: int) {
    vessel mut separator = "::";
    if node_kind == tree::TOKEN || node_kind == tree::PROPERTY || node_kind == tree::STYLE {
        separator = ".";
    }
    vessel mut at = first;
    io::print(token_text(text, places, at));
    while token_text(text, places, at + 1) == separator {
        io::print(separator);
        io::print(token_text(text, places, at + 2));
        at = at + 2;
    }
}

rite print_literal(text: &str, node_kind: int, start: int, end: int) {
    if node_kind == tree::INT {
        vessel value = literal::integer(text, start, end);
        if value == literal::MIN_MAGNITUDE {
            io::print("-9223372036854775808");
        } else {
            io::print(value);
        }
    } else if node_kind == tree::FLOAT {
        io::print(literal::decimal(text, start, end));
    } else if node_kind == tree::LENGTH {
        io::print(literal::decimal(text, start, end - 2));
        io::print("px");
    } else if node_kind == tree::DURATION {
        io::print(literal::decimal(text, start, end - 2));
        io::print("ms");
    } else if node_kind == tree::COLOR {
        io::print(literal::color(text, start, end));
    } else {
        literal::print_quoted(text, start, end);
    }
}

/// Print a node without its children, and without the end of the line.
expose rite print_label(text: &str, places: &Vec[int], nodes: &Vec[int], node: int, depth: int) {
    for _ in 0..depth {
        io::print("  ");
    }
    if node == tree::NONE {
        io::print("None");
        return;
    }
    vessel node_kind = nodes[node];
    io::print(tree::name(node_kind));
    if node_kind <= tree::PROPERTY {
        io::print(fmt::format(" {} {}", places[nodes[node + tree::FIRST] * 2], places[nodes[node + tree::LAST] * 2 + 1]));
    }
    if node_kind >= tree::RITE && node_kind <= tree::CHAR {
        vessel detail = nodes[node + tree::DETAIL];
        io::print(" ");
        if node_kind >= tree::INT {
            print_literal(text, node_kind, places[detail * 2], places[detail * 2 + 1]);
        } else if node_kind >= tree::IMPORT && node_kind <= tree::NAMED {
            print_path(text, places, node_kind, detail);
        } else {
            io::print(token_text(text, places, detail));
        }
    }
}
