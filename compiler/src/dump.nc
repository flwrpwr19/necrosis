// Writes each stage as text, in the format of `necrosis dump`.

graft std::collections::Vec;
graft std::fmt;
graft std::io;
graft kind;
graft lesion;
graft lexer;
graft literal;
graft parser;
graft tree;

rite print_tokens(text: &str, kinds: &Vec[int], starts: &Vec[int], ends: &Vec[int]) {
    for i in 0..kinds.len() {
        io::print(fmt::format("{} {} {}", kind::name(kinds[i]), starts[i], ends[i]));
        vessel payload = lexer::payload(text, kinds[i], starts[i], ends[i]);
        if payload.len() != 0 {
            io::print(" ");
            io::print(payload);
        }
        io::println("");
    }
}

rite print_token(text: &str, tokens: &Vec[int], token_index: int) {
    io::print(lexer::piece(text, tokens[token_index * 3 + 1], tokens[token_index * 3 + 2]));
}

rite print_path(text: &str, tokens: &Vec[int], node_kind: int, first: int) {
    vessel mut separator = kind::PATH_SEP;
    if node_kind == tree::TOKEN || node_kind == tree::PROPERTY || node_kind == tree::STYLE {
        separator = kind::DOT;
    }
    vessel mut at = first;
    print_token(text, tokens, at);
    while tokens[at * 3 + 3] == separator {
        print_token(text, tokens, at + 1);
        print_token(text, tokens, at + 2);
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
        literal::print_decimal(text, start, end);
    } else if node_kind == tree::LENGTH {
        literal::print_decimal(text, start, end - 2);
        io::print("px");
    } else if node_kind == tree::DURATION {
        literal::print_decimal(text, start, end - 2);
        io::print("ms");
    } else if node_kind == tree::COLOR {
        io::print(literal::color(text, start, end));
    } else {
        literal::print_quoted(text, start, end);
    }
}

rite print_node(text: &str, tokens: &Vec[int], nodes: &Vec[int], node: int, depth: int) {
    for _ in 0..depth {
        io::print("  ");
    }
    vessel node_kind = nodes[node];
    if node == tree::NONE {
        io::println("None");
        return;
    }
    io::print(tree::name(node_kind));
    if node_kind <= tree::PROPERTY {
        vessel start = tokens[nodes[node + tree::FIRST] * 3 + 1];
        vessel end = tokens[nodes[node + tree::LAST] * 3 + 2];
        io::print(fmt::format(" {} {}", start, end));
    }
    if node_kind >= tree::RITE && node_kind <= tree::CHAR {
        vessel detail = nodes[node + tree::DETAIL];
        io::print(" ");
        if node_kind >= tree::INT {
            print_literal(text, node_kind, tokens[detail * 3 + 1], tokens[detail * 3 + 2]);
        } else if node_kind >= tree::IMPORT && node_kind <= tree::NAMED {
            print_path(text, tokens, node_kind, detail);
        } else {
            print_token(text, tokens, detail);
        }
    }
    io::println("");
    for i in 0..nodes[node + tree::COUNT] {
        print_node(text, tokens, nodes, nodes[node + tree::CHILDREN + i], depth + 1);
    }
}

// Documentation is not syntax, so the parser never sees it.
rite syntax_tokens(kinds: &Vec[int], starts: &Vec[int], ends: &Vec[int]) -> Vec[int] {
    vessel mut tokens = Vec::new();
    for i in 0..kinds.len() {
        if kinds[i] != kind::DOC {
            tokens.push(kinds[i]);
            tokens.push(starts[i]);
            tokens.push(ends[i]);
        }
    }
    return tokens;
}

rite print_tree(text: &str, tokens: &Vec[int], nodes: &Vec[int]) {
    vessel root = nodes[tree::ROOT];
    for i in 0..nodes[root + tree::COUNT] {
        print_node(text, tokens, nodes, nodes[root + tree::CHILDREN + i], 0);
    }
}

rite print_faults(text: &str, tokens: &Vec[int], nodes: &Vec[int]) {
    vessel mut entry = nodes[tree::FIRST_FAULT];
    while entry != tree::NONE {
        vessel at = nodes[entry + 1] * 3;
        io::println(lesion::syntactic(text, nodes[entry], nodes[entry + 2], tokens[at], tokens[at + 1], tokens[at + 2]));
        entry = nodes[entry + 3];
    }
}

/// Write the tokens of one file, or its tree, and then its lesions.
expose rite file(text: &str, as_tree: bool) {
    vessel mut kinds = Vec::new();
    vessel mut starts = Vec::new();
    vessel mut ends = Vec::new();
    vessel mut faults = Vec::new();
    vessel mut fault_starts = Vec::new();
    vessel mut fault_ends = Vec::new();
    lexer::lex(text, &mut kinds, &mut starts, &mut ends, &mut faults, &mut fault_starts, &mut fault_ends);

    vessel mut tokens = Vec::new();
    vessel mut nodes = tree::create();
    if as_tree {
        tokens = syntax_tokens(&kinds, &starts, &ends);
        parser::parse(text, &tokens, &mut nodes);
        print_tree(text, &tokens, &nodes);
    } else {
        print_tokens(text, &kinds, &starts, &ends);
    }
    for i in 0..faults.len() {
        io::println(lesion::lexical(text, faults[i], fault_starts[i], fault_ends[i]));
    }
    print_faults(text, &tokens, &nodes);
}
