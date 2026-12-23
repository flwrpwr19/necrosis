// Writes each stage as text, in the format of `necrosis dump`.

graft std::collections::Vec;
graft std::fmt;
graft std::io;
graft kind;
graft lesion;
graft lexer;
graft outline;
graft parser;
graft tree;

rite span(start: int, end: int) -> str {
    return fmt::format("{} {}", start, end);
}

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

// The start and end of each token.
rite places(tokens: &Vec[int]) -> Vec[int] {
    vessel mut found = Vec::new();
    for i in 0..tokens.len() / 3 {
        found.push(tokens[i * 3 + 1]);
        found.push(tokens[i * 3 + 2]);
    }
    return found;
}

rite print_node(text: &str, places: &Vec[int], nodes: &Vec[int], node: int, depth: int) {
    outline::print_label(text, places, nodes, node, depth);
    io::println("");
    if node != tree::NONE {
        for i in 0..nodes[node + tree::COUNT] {
            print_node(text, places, nodes, nodes[node + tree::CHILDREN + i], depth + 1);
        }
    }
}

rite print_tree(text: &str, tokens: &Vec[int], nodes: &Vec[int]) {
    vessel root = nodes[tree::ROOT];
    vessel starts = places(tokens);
    for i in 0..nodes[root + tree::COUNT] {
        print_node(text, &starts, nodes, nodes[root + tree::CHILDREN + i], 0);
    }
}

rite print_faults(text: &str, tokens: &Vec[int], nodes: &Vec[int]) {
    vessel mut entry = nodes[tree::FIRST_FAULT];
    while entry != tree::NONE {
        vessel at = nodes[entry + 1] * 3;
        io::println(lesion::syntactic(span(tokens[at + 1], tokens[at + 2]), text, nodes[entry], nodes[entry + 2], tokens[at], tokens[at + 1], tokens[at + 2]));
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
        tokens = parser::syntax_tokens(&kinds, &starts, &ends);
        parser::parse(text, &tokens, &mut nodes);
        print_tree(text, &tokens, &nodes);
    } else {
        print_tokens(text, &kinds, &starts, &ends);
    }
    for i in 0..faults.len() {
        io::println(lesion::lexical(span(fault_starts[i], fault_ends[i]), text, faults[i], fault_starts[i], fault_ends[i]));
    }
    print_faults(text, &tokens, &nodes);
}
