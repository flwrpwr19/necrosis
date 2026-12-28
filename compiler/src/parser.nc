// Recursive descent with precedence climbing. The order of every check follows
// crates/necrosis_syntax/src/parser.rs, because lesions are reported in it.
//
// Each rite takes the source, its tokens and the tree under construction, whose
// header holds the cursor. It returns a node, or None after recording a fault.
// Nodes of an abandoned construct stay in the vector, but nothing refers to them.

graft std::collections::Vec;
graft kind;
graft lesion;
graft lexer;
graft literal;
graft tree;

// Bound the recursion before native stack space becomes a concern.
fossil MAX_DEPTH: int = 96;
fossil MAX_CHAIN: int = 128;

/* ------------------------------------------------------------------ cursor */

rite kind_at(tokens: &Vec[int], index: int) -> int {
    if index * 3 >= tokens.len() {
        return kind::EOF;
    }
    return tokens[index * 3];
}

rite peek(tokens: &Vec[int], p: &Vec[int]) -> int {
    return kind_at(tokens, p[tree::POSITION]);
}

rite peek_next(tokens: &Vec[int], p: &Vec[int]) -> int {
    return kind_at(tokens, p[tree::POSITION] + 1);
}

rite is_word(text: &str, tokens: &Vec[int], index: int, word: str) -> bool {
    if kind_at(tokens, index) != kind::IDENT {
        return false;
    }
    vessel start = tokens[index * 3 + 1];
    vessel end = tokens[index * 3 + 2];
    return end - start == word.len() && lexer::piece(text, start, end) == word;
}

rite at_word(text: &str, tokens: &Vec[int], p: &Vec[int], word: str) -> bool {
    return is_word(text, tokens, p[tree::POSITION], word);
}

// True while a list closed by this kind can hold another part.
rite inside(tokens: &Vec[int], p: &Vec[int], closing: int) -> bool {
    vessel next = peek(tokens, p);
    return next != closing && next != kind::EOF;
}

// EOF is always the last token and is never consumed.
rite bump(p: &mut Vec[int]) -> int {
    vessel at = p[tree::POSITION];
    p[tree::POSITION] = at + 1;
    return at;
}

rite eat(tokens: &Vec[int], p: &mut Vec[int], wanted: int) -> bool {
    if kind_at(tokens, p[tree::POSITION]) != wanted {
        return false;
    }
    bump(&mut *p);
    return true;
}

rite fail(p: &mut Vec[int], fault: int) -> Option[int] {
    vessel at = p[tree::POSITION];
    tree::add_fault(&mut *p, fault, at, 0);
    return None;
}

rite expect(tokens: &Vec[int], p: &mut Vec[int], wanted: int) -> Option[int] {
    vessel at = p[tree::POSITION];
    if kind_at(tokens, at) != wanted {
        tree::add_fault(&mut *p, lesion::EXPECTED_TOKEN, at, wanted);
        return None;
    }
    return Some(bump(&mut *p));
}

rite expect_ident(tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    if kind_at(tokens, p[tree::POSITION]) != kind::IDENT {
        return fail(&mut *p, lesion::EXPECTED_IDENTIFIER);
    }
    return Some(bump(&mut *p));
}

// Names joined by a separator. Returns the token of the first one.
rite expect_path(tokens: &Vec[int], p: &mut Vec[int], separator: int) -> Option[int] {
    vessel first = expect_ident(tokens, &mut *p)?;
    while eat(tokens, &mut *p, separator) {
        expect_ident(tokens, &mut *p)?;
    }
    return Some(first);
}

rite enter(p: &mut Vec[int]) -> Option[int] {
    vessel depth = p[tree::DEPTH];
    if depth >= MAX_DEPTH {
        return fail(&mut *p, lesion::NESTING_LIMIT);
    }
    p[tree::DEPTH] = depth + 1;
    return Some(depth);
}

rite leave(p: &mut Vec[int], result: Option[int]) -> Option[int] {
    p[tree::DEPTH] = p[tree::DEPTH] - 1;
    return result;
}

/* ------------------------------------------------------------------- nodes */

// A node from its first token up to the last one consumed.
rite close(p: &mut Vec[int], node_kind: int, first: int, detail: int, children: &Vec[int]) -> int {
    vessel last = p[tree::POSITION] - 1;
    return tree::add(&mut *p, node_kind, first, last, detail, children);
}

rite leaf(p: &mut Vec[int], node_kind: int, first: int) -> int {
    vessel children = Vec::new();
    return close(&mut *p, node_kind, first, first, &children);
}

rite wrap(p: &mut Vec[int], node_kind: int, first: int, detail: int, child: int) -> int {
    vessel mut children = Vec::new();
    children.push(child);
    return close(&mut *p, node_kind, first, detail, &children);
}

rite join(p: &mut Vec[int], node_kind: int, first: int, detail: int, left: int, right: int) -> int {
    vessel mut children = Vec::new();
    children.push(left);
    children.push(right);
    return close(&mut *p, node_kind, first, detail, &children);
}

rite list(p: &mut Vec[int], first: int, children: &Vec[int]) -> int {
    if children.len() == 0 {
        return tree::NONE;
    }
    return close(&mut *p, tree::LIST, first, first, children);
}

/* ---------------------------------------------------------------- recovery */

rite starts_item(found: int) -> bool {
    return found == kind::RITE || found == kind::CULTURE || found == kind::EXTERN || found == kind::TISSUE || found == kind::GRAFT || found == kind::IMPL || found == kind::EXPOSE || found == kind::FOSSIL || found == kind::VESSEL || found == kind::TOKEN || found == kind::SURFACE;
}

rite starts_statement(found: int) -> bool {
    return found == kind::VESSEL || found == kind::FOSSIL || found == kind::RETURN || found == kind::IF || found == kind::WHILE || found == kind::FOR || found == kind::MATCH || found == kind::BREAK || found == kind::CONTINUE;
}

rite synchronize_tome(text: &str, tokens: &Vec[int], p: &mut Vec[int]) {
    while true {
        vessel at = p[tree::POSITION];
        vessel next = kind_at(tokens, at);
        if next == kind::EOF || starts_item(next) || is_word(text, tokens, at, "derive") {
            return;
        }
        bump(&mut *p);
    }
}

// A block that reaches one of these is missing its closing brace. A `rite` only
// counts when it has a name, because a closure has none.
rite starts_tome_only_item(tokens: &Vec[int], p: &Vec[int]) -> bool {
    vessel next = peek(tokens, p);
    if next == kind::RITE {
        return peek_next(tokens, p) == kind::IDENT;
    }
    return starts_item(next) && next != kind::FOSSIL && next != kind::VESSEL && next != kind::TOKEN;
}

rite synchronize_statement(tokens: &Vec[int], p: &mut Vec[int]) {
    while true {
        vessel next = kind_at(tokens, p[tree::POSITION]);
        if next == kind::EOF || next == kind::RBRACE || starts_statement(next) || starts_tome_only_item(tokens, &*p) {
            return;
        }
        bump(&mut *p);
        if next == kind::SEMI {
            return;
        }
    }
}

/* ------------------------------------------------------------------- items */

/// The tokens to parse. Documentation is not syntax, so the parser never sees it.
expose rite syntax_tokens(kinds: &Vec[int], starts: &Vec[int], ends: &Vec[int]) -> Vec[int] {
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

/// Parse one file. The root is a list of items, and the faults are in the header.
expose rite parse(text: &str, tokens: &Vec[int], p: &mut Vec[int]) {
    vessel mut items = Vec::new();
    while kind_at(tokens, p[tree::POSITION]) != kind::EOF {
        vessel before = p[tree::POSITION];
        match parse_item(text, tokens, &mut *p) {
            Some(item) => {
                items.push(item);
            },
            None => {
                if p[tree::POSITION] == before {
                    bump(&mut *p);
                }
                synchronize_tome(text, tokens, &mut *p);
            },
        }
    }
    vessel end = p[tree::POSITION];
    vessel root = tree::add(&mut *p, tree::LIST, 0, end, 0, &items);
    p[tree::ROOT] = root;
}

rite parse_item(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    enter(&mut *p)?;
    vessel result = parse_item_inner(text, tokens, &mut *p);
    return leave(&mut *p, result);
}

rite parse_item_inner(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel first = p[tree::POSITION];
    vessel next = kind_at(tokens, first);
    if next == kind::RITE {
        return parse_rite(text, tokens, &mut *p, first, false);
    }
    if next == kind::CULTURE {
        return parse_culture(text, tokens, &mut *p);
    }
    if next == kind::EXTERN {
        bump(&mut *p);
        if kind_at(tokens, first + 1) != kind::STR || lexer::piece(text, tokens[first * 3 + 4], tokens[first * 3 + 5]) != "\"C\"" {
            return fail(&mut *p, lesion::EXPECTED_C);
        }
        bump(&mut *p);
        return parse_rite(text, tokens, &mut *p, first, true);
    }
    if next == kind::TISSUE {
        return parse_tissue(text, tokens, &mut *p);
    }
    if is_word(text, tokens, first, "derive") {
        bump(&mut *p);
        if !is_word(text, tokens, first + 1, "Copy") {
            return fail(&mut *p, lesion::EXPECTED_COPY);
        }
        bump(&mut *p);
        expect(tokens, &mut *p, kind::FOR)?;
        vessel copied = parse_type(text, tokens, &mut *p)?;
        expect(tokens, &mut *p, kind::SEMI)?;
        return Some(wrap(&mut *p, tree::DERIVE_COPY, first, first, copied));
    }
    if next == kind::GRAFT {
        return parse_graft(text, tokens, &mut *p);
    }
    if next == kind::IMPL {
        return parse_impl(text, tokens, &mut *p);
    }
    if next == kind::EXPOSE {
        bump(&mut *p);
        vessel item = parse_item(text, tokens, &mut *p)?;
        return Some(wrap(&mut *p, tree::EXPOSE, first, first, item));
    }
    if next == kind::FOSSIL {
        return parse_constant(text, tokens, &mut *p, tree::FOSSIL);
    }
    if next == kind::VESSEL {
        return parse_vessel(text, tokens, &mut *p);
    }
    if next == kind::TOKEN {
        return parse_design_token(text, tokens, &mut *p);
    }
    if next == kind::SURFACE {
        return parse_surface(text, tokens, &mut *p);
    }
    return fail(&mut *p, lesion::EXPECTED_ITEM);
}

rite parse_rite(text: &str, tokens: &Vec[int], p: &mut Vec[int], first: int, foreign: bool) -> Option[int] {
    vessel mut children = Vec::new();
    expect(tokens, &mut *p, kind::RITE)?;
    vessel name = expect_ident(tokens, &mut *p)?;
    children.push(parse_generics(text, tokens, &mut *p)?);
    children.push(parse_params(text, tokens, &mut *p)?);
    children.push(parse_result(text, tokens, &mut *p)?);
    if foreign && eat(tokens, &mut *p, kind::SEMI) {
        children.push(tree::NONE);
    } else {
        children.push(parse_block(text, tokens, &mut *p, false)?);
    }
    if foreign {
        return Some(close(&mut *p, tree::EXTERN_C, first, name, &children));
    }
    return Some(close(&mut *p, tree::RITE, first, name, &children));
}

rite parse_culture(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel first = bump(&mut *p);
    vessel name = expect_ident(tokens, &mut *p)?;
    vessel body = parse_block(text, tokens, &mut *p, false)?;
    return Some(wrap(&mut *p, tree::CULTURE, first, name, body));
}

// `-> tissue`, when there is one.
rite parse_result(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    if eat(tokens, &mut *p, kind::ARROW) {
        return parse_type(text, tokens, &mut *p);
    }
    return Some(tree::NONE);
}

rite parse_tissue(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut children = Vec::new();
    vessel first = bump(&mut *p);
    vessel name = expect_ident(tokens, &mut *p)?;
    children.push(parse_generics(text, tokens, &mut *p)?);
    if eat(tokens, &mut *p, kind::ASSIGN) {
        children.push(parse_type(text, tokens, &mut *p)?);
        expect(tokens, &mut *p, kind::SEMI)?;
        return Some(close(&mut *p, tree::TYPE_ALIAS, first, name, &children));
    }

    expect(tokens, &mut *p, kind::LBRACE)?;
    vessel after = peek_next(tokens, &*p);
    if peek(tokens, &*p) == kind::IDENT && (after == kind::COMMA || after == kind::LPAREN || after == kind::RBRACE) {
        while inside(tokens, &*p, kind::RBRACE) {
            children.push(parse_variant(text, tokens, &mut *p)?);
            if !eat(tokens, &mut *p, kind::COMMA) {
                break;
            }
        }
        expect(tokens, &mut *p, kind::RBRACE)?;
        return Some(close(&mut *p, tree::ENUM, first, name, &children));
    }
    while inside(tokens, &*p, kind::RBRACE) {
        vessel field = expect_ident(tokens, &mut *p)?;
        expect(tokens, &mut *p, kind::COLON)?;
        vessel field_type = parse_type(text, tokens, &mut *p)?;
        expect(tokens, &mut *p, kind::COMMA)?;
        children.push(wrap(&mut *p, tree::FIELD, field, field, field_type));
    }
    expect(tokens, &mut *p, kind::RBRACE)?;
    return Some(close(&mut *p, tree::TISSUE, first, name, &children));
}

rite parse_variant(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut payload = Vec::new();
    vessel name = expect_ident(tokens, &mut *p)?;
    if eat(tokens, &mut *p, kind::LPAREN) {
        while inside(tokens, &*p, kind::RPAREN) {
            payload.push(parse_type(text, tokens, &mut *p)?);
            if !eat(tokens, &mut *p, kind::COMMA) {
                break;
            }
        }
        expect(tokens, &mut *p, kind::RPAREN)?;
    }
    return Some(close(&mut *p, tree::VARIANT, name, name, &payload));
}

// `graft path [as name];` or the declaration of a graft.
rite parse_graft(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel first = bump(&mut *p);
    vessel name = expect_ident(tokens, &mut *p)?;
    if peek(tokens, &*p) != kind::LBRACE && peek(tokens, &*p) != kind::LBRACK {
        while eat(tokens, &mut *p, kind::PATH_SEP) {
            expect_ident(tokens, &mut *p)?;
        }
        vessel mut alias = tree::NONE;
        if eat(tokens, &mut *p, kind::AS) {
            vessel renamed = expect_ident(tokens, &mut *p)?;
            alias = leaf(&mut *p, tree::NAME, renamed);
        }
        expect(tokens, &mut *p, kind::SEMI)?;
        return Some(wrap(&mut *p, tree::IMPORT, first, name, alias));
    }

    vessel mut children = Vec::new();
    vessel mut associated = Vec::new();
    children.push(parse_generics(text, tokens, &mut *p)?);
    children.push(tree::NONE);
    vessel body = expect(tokens, &mut *p, kind::LBRACE)?;
    while inside(tokens, &*p, kind::RBRACE) {
        if eat(tokens, &mut *p, kind::TISSUE) {
            vessel associated_name = expect_ident(tokens, &mut *p)?;
            associated.push(leaf(&mut *p, tree::NAME, associated_name));
            expect(tokens, &mut *p, kind::SEMI)?;
        } else {
            vessel rite_first = expect(tokens, &mut *p, kind::RITE)?;
            vessel rite_name = expect_ident(tokens, &mut *p)?;
            vessel params = parse_params(text, tokens, &mut *p)?;
            vessel result = parse_result(text, tokens, &mut *p)?;
            expect(tokens, &mut *p, kind::SEMI)?;
            children.push(join(&mut *p, tree::GRAFT_RITE, rite_first, rite_name, params, result));
        }
    }
    expect(tokens, &mut *p, kind::RBRACE)?;
    children[1] = list(&mut *p, body, &associated);
    return Some(close(&mut *p, tree::GRAFT, first, name, &children));
}

rite parse_impl(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut children = Vec::new();
    vessel mut associated = Vec::new();
    vessel first = bump(&mut *p);
    children.push(parse_generics(text, tokens, &mut *p)?);
    vessel target = parse_type(text, tokens, &mut *p)?;
    vessel has_graft = eat(tokens, &mut *p, kind::FOR);
    if has_graft {
        children.push(target);
        children.push(parse_type(text, tokens, &mut *p)?);
    } else {
        children.push(tree::NONE);
        children.push(target);
    }
    children.push(tree::NONE);

    vessel body = expect(tokens, &mut *p, kind::LBRACE)?;
    while inside(tokens, &*p, kind::RBRACE) {
        vessel at = p[tree::POSITION];
        if has_graft && eat(tokens, &mut *p, kind::TISSUE) {
            vessel name = expect_ident(tokens, &mut *p)?;
            expect(tokens, &mut *p, kind::ASSIGN)?;
            vessel aliased = parse_type(text, tokens, &mut *p)?;
            expect(tokens, &mut *p, kind::SEMI)?;
            associated.push(join(&mut *p, tree::TYPE_ALIAS, at, name, tree::NONE, aliased));
        } else {
            children.push(parse_rite(text, tokens, &mut *p, at, false)?);
        }
    }
    expect(tokens, &mut *p, kind::RBRACE)?;
    children[3] = list(&mut *p, body, &associated);
    return Some(close(&mut *p, tree::IMPL, first, first, &children));
}

// `name: tissue`, `self`, `&self` or `&mut self`, between parentheses.
rite parse_params(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut params = Vec::new();
    vessel open = expect(tokens, &mut *p, kind::LPAREN)?;
    if peek(tokens, &*p) != kind::RPAREN {
        while true {
            vessel first = p[tree::POSITION];
            vessel mut receiver = tree::SELF_TYPE;
            if params.len() == 0 {
                if eat(tokens, &mut *p, kind::AMP_MUT) {
                    receiver = tree::MUT_REF;
                } else if eat(tokens, &mut *p, kind::AMP) {
                    receiver = tree::REF;
                    if eat(tokens, &mut *p, kind::MUT) {
                        receiver = tree::MUT_REF;
                    }
                }
            }
            vessel name = expect_ident(tokens, &mut *p)?;
            vessel mut param_type = tree::NONE;
            if params.len() == 0 && peek(tokens, &*p) != kind::COLON && is_word(text, tokens, name, "self") {
                param_type = leaf(&mut *p, tree::SELF_TYPE, name);
                if receiver != tree::SELF_TYPE {
                    param_type = wrap(&mut *p, receiver, first, first, param_type);
                }
            } else {
                if receiver != tree::SELF_TYPE {
                    return fail(&mut *p, lesion::BORROWED_PARAMETER);
                }
                expect(tokens, &mut *p, kind::COLON)?;
                param_type = parse_type(text, tokens, &mut *p)?;
            }
            params.push(wrap(&mut *p, tree::PARAM, first, name, param_type));
            if !eat(tokens, &mut *p, kind::COMMA) {
                break;
            }
        }
    }
    expect(tokens, &mut *p, kind::RPAREN)?;
    return Some(list(&mut *p, open, &params));
}

// `[T, U: Bound]`, when there is one.
rite parse_generics(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut params = Vec::new();
    vessel open = p[tree::POSITION];
    if !eat(tokens, &mut *p, kind::LBRACK) {
        return Some(tree::NONE);
    }
    if peek(tokens, &*p) != kind::RBRACK {
        while true {
            vessel name = expect_ident(tokens, &mut *p)?;
            vessel mut bound = tree::NONE;
            if eat(tokens, &mut *p, kind::COLON) {
                bound = parse_type(text, tokens, &mut *p)?;
            }
            params.push(wrap(&mut *p, tree::GENERIC, name, name, bound));
            if !eat(tokens, &mut *p, kind::COMMA) {
                break;
            }
        }
    }
    expect(tokens, &mut *p, kind::RBRACK)?;
    return Some(list(&mut *p, open, &params));
}

// `fossil name: tissue = value;`, and `derived`, which has the same shape.
rite parse_constant(text: &str, tokens: &Vec[int], p: &mut Vec[int], node_kind: int) -> Option[int] {
    vessel first = bump(&mut *p);
    vessel name = expect_ident(tokens, &mut *p)?;
    expect(tokens, &mut *p, kind::COLON)?;
    vessel declared = parse_type(text, tokens, &mut *p)?;
    expect(tokens, &mut *p, kind::ASSIGN)?;
    vessel value = parse_expr(text, tokens, &mut *p, true)?;
    expect(tokens, &mut *p, kind::SEMI)?;
    return Some(join(&mut *p, node_kind, first, name, declared, value));
}

rite parse_vessel(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel first = bump(&mut *p);
    vessel mut node_kind = tree::VESSEL;
    if eat(tokens, &mut *p, kind::MUT) {
        node_kind = tree::MUT_VESSEL;
    }
    vessel name = expect_ident(tokens, &mut *p)?;
    vessel mut declared = tree::NONE;
    if eat(tokens, &mut *p, kind::COLON) {
        declared = parse_type(text, tokens, &mut *p)?;
    }
    vessel mut value = tree::NONE;
    if eat(tokens, &mut *p, kind::ASSIGN) {
        value = parse_expr(text, tokens, &mut *p, true)?;
    }
    expect(tokens, &mut *p, kind::SEMI)?;
    return Some(join(&mut *p, node_kind, first, name, declared, value));
}

/* ----------------------------------------------------------------- tissues */

rite parse_type(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    enter(&mut *p)?;
    vessel result = parse_type_inner(text, tokens, &mut *p);
    return leave(&mut *p, result);
}

rite parse_type_inner(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel first = p[tree::POSITION];
    vessel next = kind_at(tokens, first);
    if next == kind::AMP || next == kind::AMP_MUT {
        return parse_reference(text, tokens, &mut *p);
    }
    if next == kind::TILDE {
        bump(&mut *p);
        vessel inner = parse_type(text, tokens, &mut *p)?;
        return Some(wrap(&mut *p, tree::OWNED, first, first, inner));
    }
    if next == kind::LBRACK {
        bump(&mut *p);
        vessel element = parse_type(text, tokens, &mut *p)?;
        if eat(tokens, &mut *p, kind::SEMI) {
            vessel size = parse_expr(text, tokens, &mut *p, true)?;
            expect(tokens, &mut *p, kind::RBRACK)?;
            return Some(join(&mut *p, tree::ARRAY_TYPE, first, first, element, size));
        }
        expect(tokens, &mut *p, kind::RBRACK)?;
        return Some(wrap(&mut *p, tree::SLICE, first, first, element));
    }
    if next == kind::LPAREN {
        return parse_tuple_type(text, tokens, &mut *p);
    }
    if is_word(text, tokens, first, "fn") {
        return parse_fn_type(text, tokens, &mut *p);
    }

    vessel mut arguments = Vec::new();
    vessel path = expect_path(tokens, &mut *p, kind::PATH_SEP)?;
    if eat(tokens, &mut *p, kind::LBRACK) {
        if peek(tokens, &*p) != kind::RBRACK {
            arguments.push(parse_type(text, tokens, &mut *p)?);
            while eat(tokens, &mut *p, kind::COMMA) {
                arguments.push(parse_type(text, tokens, &mut *p)?);
            }
        }
        expect(tokens, &mut *p, kind::RBRACK)?;
    }
    return Some(close(&mut *p, tree::NAMED, first, path, &arguments));
}

rite parse_reference(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel first = bump(&mut *p);
    vessel lifetime = p[tree::POSITION];
    vessel has_lifetime = eat(tokens, &mut *p, kind::LIFETIME);
    vessel mutable = kind_at(tokens, first) == kind::AMP_MUT || eat(tokens, &mut *p, kind::MUT);
    vessel inner = parse_type(text, tokens, &mut *p)?;
    if has_lifetime && mutable {
        return Some(wrap(&mut *p, tree::MUT_REGION_REF, first, lifetime, inner));
    }
    if has_lifetime {
        return Some(wrap(&mut *p, tree::REGION_REF, first, lifetime, inner));
    }
    if mutable {
        return Some(wrap(&mut *p, tree::MUT_REF, first, first, inner));
    }
    return Some(wrap(&mut *p, tree::REF, first, first, inner));
}

rite parse_tuple_type(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut parts = Vec::new();
    vessel first = bump(&mut *p);
    if eat(tokens, &mut *p, kind::RPAREN) {
        return Some(leaf(&mut *p, tree::UNIT, first));
    }
    parts.push(parse_type(text, tokens, &mut *p)?);
    while eat(tokens, &mut *p, kind::COMMA) {
        if peek(tokens, &*p) == kind::RPAREN {
            break;
        }
        parts.push(parse_type(text, tokens, &mut *p)?);
    }
    expect(tokens, &mut *p, kind::RPAREN)?;
    return Some(close(&mut *p, tree::TUPLE_TYPE, first, first, &parts));
}

rite parse_fn_type(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut children = Vec::new();
    children.push(tree::NONE);
    vessel first = bump(&mut *p);
    expect(tokens, &mut *p, kind::LPAREN)?;
    while inside(tokens, &*p, kind::RPAREN) {
        children.push(parse_type(text, tokens, &mut *p)?);
        if !eat(tokens, &mut *p, kind::COMMA) {
            break;
        }
    }
    expect(tokens, &mut *p, kind::RPAREN)?;
    children[0] = parse_result(text, tokens, &mut *p)?;
    return Some(close(&mut *p, tree::FN, first, first, &children));
}

/* ---------------------------------------------------------------- surfaces */

rite parse_design_token(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut children = Vec::new();
    vessel first = bump(&mut *p);
    vessel path = expect_path(tokens, &mut *p, kind::DOT)?;
    expect(tokens, &mut *p, kind::COLON)?;
    children.push(parse_type(text, tokens, &mut *p)?);
    expect(tokens, &mut *p, kind::ASSIGN)?;
    children.push(parse_token_value(text, tokens, &mut *p, false)?);

    if eat(tokens, &mut *p, kind::LBRACE) {
        while inside(tokens, &*p, kind::RBRACE) {
            vessel variant = expect_ident(tokens, &mut *p)?;
            expect(tokens, &mut *p, kind::ASSIGN)?;
            vessel value = parse_token_value(text, tokens, &mut *p, true)?;
            expect(tokens, &mut *p, kind::SEMI)?;
            children.push(wrap(&mut *p, tree::TOKEN_VARIANT, variant, variant, value));
        }
        expect(tokens, &mut *p, kind::RBRACE)?;
    }
    // The semicolon is optional after a list of variants.
    if children.len() == 2 {
        expect(tokens, &mut *p, kind::SEMI)?;
    } else {
        eat(tokens, &mut *p, kind::SEMI);
    }
    return Some(close(&mut *p, tree::TOKEN, first, path, &children));
}

// An expression or a record without a name.
rite parse_token_value(text: &str, tokens: &Vec[int], p: &mut Vec[int], allow_struct: bool) -> Option[int] {
    vessel first = p[tree::POSITION];
    if eat(tokens, &mut *p, kind::LBRACE) {
        return parse_fields(text, tokens, &mut *p, tree::RECORD, first);
    }
    return parse_expr(text, tokens, &mut *p, allow_struct);
}

rite parse_surface(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel first = bump(&mut *p);
    vessel name = expect_ident(tokens, &mut *p)?;
    vessel mut params = tree::NONE;
    if peek(tokens, &*p) == kind::LPAREN {
        params = parse_params(text, tokens, &mut *p)?;
    }
    vessel body = parse_surface_body(text, tokens, &mut *p)?;
    return Some(join(&mut *p, tree::SURFACE, first, name, params, body));
}

rite parse_surface_body(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    enter(&mut *p)?;
    vessel result = parse_surface_body_inner(text, tokens, &mut *p);
    return leave(&mut *p, result);
}

rite parse_surface_body_inner(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut items = Vec::new();
    vessel first = expect(tokens, &mut *p, kind::LBRACE)?;
    while inside(tokens, &*p, kind::RBRACE) {
        items.push(parse_surface_item(text, tokens, &mut *p)?);
    }
    expect(tokens, &mut *p, kind::RBRACE)?;
    return Some(close(&mut *p, tree::SURFACE_BODY, first, first, &items));
}

rite parse_surface_item(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel first = p[tree::POSITION];
    vessel next = kind_at(tokens, first);
    if next == kind::DERIVED {
        return parse_constant(text, tokens, &mut *p, tree::DERIVED);
    }
    if next == kind::VESSEL {
        return parse_vessel(text, tokens, &mut *p);
    }
    if next == kind::AMBIENT {
        return parse_ambient(text, tokens, &mut *p);
    }
    if next == kind::WHEN {
        bump(&mut *p);
        vessel condition = parse_expr(text, tokens, &mut *p, false)?;
        vessel body = parse_surface_body(text, tokens, &mut *p)?;
        return Some(join(&mut *p, tree::WHEN, first, first, condition, body));
    }
    if next != kind::IDENT {
        return fail(&mut *p, lesion::EXPECTED_SURFACE_ITEM);
    }

    vessel after = kind_at(tokens, first + 1);
    if after != kind::DOT && after != kind::COLON {
        return parse_element(text, tokens, &mut *p);
    }
    vessel path = expect_path(tokens, &mut *p, kind::DOT)?;
    expect(tokens, &mut *p, kind::COLON)?;
    vessel value = parse_expr(text, tokens, &mut *p, true)?;
    if !eat(tokens, &mut *p, kind::COMMA) && peek(tokens, &*p) != kind::RBRACE {
        expect(tokens, &mut *p, kind::SEMI)?;
    }
    return Some(wrap(&mut *p, tree::PROPERTY, first, path, value));
}

rite parse_ambient(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut children = Vec::new();
    vessel first = bump(&mut *p);
    vessel name = expect_ident(tokens, &mut *p)?;
    expect(tokens, &mut *p, kind::COLON)?;
    children.push(parse_type(text, tokens, &mut *p)?);
    expect(tokens, &mut *p, kind::ASSIGN)?;
    children.push(parse_expr(text, tokens, &mut *p, false)?);
    children.push(parse_surface_body(text, tokens, &mut *p)?);
    return Some(close(&mut *p, tree::AMBIENT, first, name, &children));
}

rite parse_element(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut children = Vec::new();
    vessel mut arguments = Vec::new();
    vessel name = bump(&mut *p);
    if eat(tokens, &mut *p, kind::LPAREN) {
        while inside(tokens, &*p, kind::RPAREN) {
            if peek(tokens, &*p) == kind::IDENT && peek_next(tokens, &*p) == kind::COLON {
                vessel argument = bump(&mut *p);
                bump(&mut *p);
                vessel value = parse_expr(text, tokens, &mut *p, true)?;
                arguments.push(wrap(&mut *p, tree::NAMED_ARGUMENT, argument, argument, value));
            } else {
                arguments.push(parse_expr(text, tokens, &mut *p, true)?);
            }
            if !eat(tokens, &mut *p, kind::COMMA) {
                break;
            }
        }
        expect(tokens, &mut *p, kind::RPAREN)?;
    }
    children.push(list(&mut *p, name + 1, &arguments));
    if at_word(text, tokens, &*p, "style") {
        bump(&mut *p);
        vessel path = expect_path(tokens, &mut *p, kind::DOT)?;
        children.push(leaf(&mut *p, tree::STYLE, path));
    } else {
        children.push(tree::NONE);
    }
    if peek(tokens, &*p) == kind::LBRACE {
        children.push(parse_surface_body(text, tokens, &mut *p)?);
    } else {
        children.push(tree::NONE);
    }
    return Some(close(&mut *p, tree::ELEMENT, name, name, &children));
}

/* -------------------------------------------------------------- statements */

rite parse_block(text: &str, tokens: &Vec[int], p: &mut Vec[int], allow_tail: bool) -> Option[int] {
    enter(&mut *p)?;
    vessel result = parse_block_inner(text, tokens, &mut *p, allow_tail);
    return leave(&mut *p, result);
}

rite parse_block_inner(text: &str, tokens: &Vec[int], p: &mut Vec[int], allow_tail: bool) -> Option[int] {
    vessel mut children = Vec::new();
    children.push(tree::NONE);
    vessel first = expect(tokens, &mut *p, kind::LBRACE)?;
    while inside(tokens, &*p, kind::RBRACE) && !starts_tome_only_item(tokens, &*p) {
        vessel before = p[tree::POSITION];
        match parse_statement(text, tokens, &mut *p, allow_tail) {
            Some(part) => {
                if p[part] == tree::TAIL {
                    children[0] = part;
                    break;
                }
                children.push(part);
            },
            None => {
                if p[tree::POSITION] == before && kind_at(tokens, before) != kind::RBRACE {
                    bump(&mut *p);
                }
                synchronize_statement(tokens, &mut *p);
            },
        }
    }
    expect(tokens, &mut *p, kind::RBRACE)?;
    return Some(close(&mut *p, tree::BLOCK, first, first, &children));
}

// A statement, or the expression that gives the block its value.
rite parse_statement(text: &str, tokens: &Vec[int], p: &mut Vec[int], allow_tail: bool) -> Option[int] {
    vessel first = p[tree::POSITION];
    vessel next = kind_at(tokens, first);
    if next == kind::VESSEL {
        vessel after = kind_at(tokens, first + 1);
        if after == kind::LPAREN || after == kind::MUT && kind_at(tokens, first + 2) == kind::LPAREN {
            return parse_unpack(text, tokens, &mut *p);
        }
        return parse_vessel(text, tokens, &mut *p);
    }
    if next == kind::FOSSIL {
        return parse_constant(text, tokens, &mut *p, tree::FOSSIL);
    }
    if next == kind::RETURN {
        return parse_exit(text, tokens, &mut *p, tree::RETURN);
    }
    if next == kind::BREAK {
        return parse_exit(text, tokens, &mut *p, tree::BREAK);
    }
    if next == kind::CONTINUE {
        bump(&mut *p);
        expect(tokens, &mut *p, kind::SEMI)?;
        return Some(leaf(&mut *p, tree::CONTINUE, first));
    }
    if next == kind::WHILE {
        bump(&mut *p);
        vessel condition = parse_expr(text, tokens, &mut *p, false)?;
        vessel body = parse_block(text, tokens, &mut *p, false)?;
        return Some(join(&mut *p, tree::WHILE, first, first, condition, body));
    }
    if next == kind::FOR {
        bump(&mut *p);
        vessel binding = expect_ident(tokens, &mut *p)?;
        expect(tokens, &mut *p, kind::IN)?;
        vessel iterable = parse_expr(text, tokens, &mut *p, false)?;
        vessel body = parse_block(text, tokens, &mut *p, false)?;
        return Some(join(&mut *p, tree::FOR, first, binding, iterable, body));
    }

    vessel mut value = tree::NONE;
    vessel mut statement = tree::CONTROL;
    if next == kind::IF {
        value = parse_if(text, tokens, &mut *p)?;
    } else if next == kind::MATCH {
        value = parse_match(text, tokens, &mut *p)?;
    } else {
        value = parse_expr(text, tokens, &mut *p, true)?;
        statement = tree::EXPRESSION;
    }
    if allow_tail && peek(tokens, &*p) == kind::RBRACE {
        return Some(wrap(&mut *p, tree::TAIL, first, first, value));
    }
    if statement == tree::EXPRESSION {
        expect(tokens, &mut *p, kind::SEMI)?;
    } else {
        eat(tokens, &mut *p, kind::SEMI);
    }
    return Some(wrap(&mut *p, statement, first, first, value));
}

// `return;` or `break;`, with an optional value.
rite parse_exit(text: &str, tokens: &Vec[int], p: &mut Vec[int], node_kind: int) -> Option[int] {
    vessel first = bump(&mut *p);
    vessel mut value = tree::NONE;
    if peek(tokens, &*p) != kind::SEMI {
        value = parse_expr(text, tokens, &mut *p, true)?;
    }
    expect(tokens, &mut *p, kind::SEMI)?;
    return Some(wrap(&mut *p, node_kind, first, first, value));
}

rite parse_unpack(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut children = Vec::new();
    vessel first = bump(&mut *p);
    vessel mut node_kind = tree::UNPACK;
    if eat(tokens, &mut *p, kind::MUT) {
        node_kind = tree::MUT_UNPACK;
    }
    children.push(parse_vessel_tuple(text, tokens, &mut *p)?);
    if eat(tokens, &mut *p, kind::COLON) {
        children.push(parse_type(text, tokens, &mut *p)?);
    } else {
        children.push(tree::NONE);
    }
    expect(tokens, &mut *p, kind::ASSIGN)?;
    children.push(parse_expr(text, tokens, &mut *p, true)?);
    expect(tokens, &mut *p, kind::SEMI)?;
    return Some(close(&mut *p, node_kind, first, first, &children));
}

rite parse_vessel_tuple(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    enter(&mut *p)?;
    vessel result = parse_vessel_tuple_inner(text, tokens, &mut *p);
    return leave(&mut *p, result);
}

// A tuple of names, `_` and nested tuples: the only shapes that cannot fail to match.
rite parse_vessel_tuple_inner(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut parts = Vec::new();
    vessel first = expect(tokens, &mut *p, kind::LPAREN)?;
    while inside(tokens, &*p, kind::RPAREN) {
        if peek(tokens, &*p) == kind::LPAREN {
            parts.push(parse_vessel_tuple(text, tokens, &mut *p)?);
        } else {
            vessel name = expect_ident(tokens, &mut *p)?;
            if is_word(text, tokens, name, "_") {
                parts.push(leaf(&mut *p, tree::WILDCARD, name));
            } else {
                parts.push(leaf(&mut *p, tree::BINDING, name));
            }
        }
        if !eat(tokens, &mut *p, kind::COMMA) {
            break;
        }
    }
    expect(tokens, &mut *p, kind::RPAREN)?;
    if parts.len() < 2 {
        return fail(&mut *p, lesion::SHORT_VESSEL_TUPLE);
    }
    return Some(close(&mut *p, tree::TUPLE_PATTERN, first, first, &parts));
}

/* ------------------------------------------------------------- expressions */

// Without struct literals, `{` after a name opens the body of an `if` or a loop.
rite parse_expr(text: &str, tokens: &Vec[int], p: &mut Vec[int], allow_struct: bool) -> Option[int] {
    return parse_binary(text, tokens, &mut *p, 0, allow_struct);
}

// How tightly an operator binds, or -1 for any other token.
rite precedence(operator: int) -> int {
    if operator < kind::PLUS || operator > kind::SHR {
        return -1;
    }
    if operator == kind::STAR || operator == kind::SLASH || operator == kind::PERCENT {
        return 12;
    }
    if operator == kind::PLUS || operator == kind::MINUS || operator == kind::PLUS_PLUS {
        return 11;
    }
    if operator == kind::SHL || operator == kind::SHR {
        return 10;
    }
    // At the start of an operand this is a reference, which `parse_prefix` takes.
    if operator == kind::AMP {
        return 9;
    }
    if operator == kind::CARET {
        return 8;
    }
    if operator == kind::PIPE {
        return 7;
    }
    if operator >= kind::LT && operator <= kind::GE {
        return 6;
    }
    if operator == kind::EQ || operator == kind::NEQ {
        return 5;
    }
    if operator == kind::AND_AND {
        return 4;
    }
    if operator == kind::OR_OR {
        return 3;
    }
    if operator == kind::DOT_DOT || operator == kind::DOT_DOT_EQ {
        return 2;
    }
    if operator == kind::ASSIGN {
        return 1;
    }
    return -1;
}

rite parse_binary(text: &str, tokens: &Vec[int], p: &mut Vec[int], minimum: int, allow_struct: bool) -> Option[int] {
    enter(&mut *p)?;
    vessel result = parse_binary_inner(text, tokens, &mut *p, minimum, allow_struct);
    return leave(&mut *p, result);
}

rite parse_binary_inner(text: &str, tokens: &Vec[int], p: &mut Vec[int], minimum: int, allow_struct: bool) -> Option[int] {
    vessel first = p[tree::POSITION];
    vessel mut left = parse_prefix(text, tokens, &mut *p, allow_struct)?;
    vessel mut chain = 0;
    while true {
        vessel operator = kind_at(tokens, p[tree::POSITION]);
        vessel binding = precedence(operator);
        if binding < 0 || binding < minimum {
            break;
        }
        if chain >= MAX_CHAIN {
            return fail(&mut *p, lesion::CHAIN_LIMIT);
        }
        chain = chain + 1;
        vessel at = bump(&mut *p);
        vessel mut right_minimum = binding + 1;
        if operator == kind::ASSIGN {
            right_minimum = binding;
        }
        vessel right = parse_binary(text, tokens, &mut *p, right_minimum, allow_struct)?;
        vessel mut node_kind = tree::BINARY;
        if operator == kind::DOT_DOT {
            node_kind = tree::RANGE;
        } else if operator == kind::DOT_DOT_EQ {
            node_kind = tree::RANGE_INCLUSIVE;
        }
        left = join(&mut *p, node_kind, first, at, left, right);
    }
    return Some(left);
}

rite parse_prefix(text: &str, tokens: &Vec[int], p: &mut Vec[int], allow_struct: bool) -> Option[int] {
    enter(&mut *p)?;
    vessel result = parse_prefix_inner(text, tokens, &mut *p, allow_struct);
    return leave(&mut *p, result);
}

rite parse_prefix_inner(text: &str, tokens: &Vec[int], p: &mut Vec[int], allow_struct: bool) -> Option[int] {
    vessel first = p[tree::POSITION];
    vessel next = kind_at(tokens, first);
    if next != kind::BANG && next != kind::MINUS && next != kind::AMP && next != kind::AMP_MUT && next != kind::STAR && next != kind::TILDE {
        return parse_postfix(text, tokens, &mut *p, allow_struct);
    }
    bump(&mut *p);
    if next == kind::MINUS && at_min_integer(text, tokens, &*p) {
        vessel magnitude = bump(&mut *p);
        return Some(leaf(&mut *p, tree::INT, magnitude));
    }
    vessel mut node_kind = tree::UNARY;
    if next == kind::AMP_MUT || next == kind::AMP && eat(tokens, &mut *p, kind::MUT) {
        node_kind = tree::MUT_BORROW;
    }
    vessel operand = parse_prefix(text, tokens, &mut *p, allow_struct)?;
    return Some(wrap(&mut *p, node_kind, first, first, operand));
}

// After a minus sign, this one magnitude is valid although it does not fit an int.
rite at_min_integer(text: &str, tokens: &Vec[int], p: &Vec[int]) -> bool {
    vessel at = p[tree::POSITION];
    if kind_at(tokens, at) != kind::INT {
        return false;
    }
    return literal::integer(text, tokens[at * 3 + 1], tokens[at * 3 + 2]) == literal::MIN_MAGNITUDE;
}

rite parse_postfix(text: &str, tokens: &Vec[int], p: &mut Vec[int], allow_struct: bool) -> Option[int] {
    vessel first = p[tree::POSITION];
    vessel mut value = parse_primary(text, tokens, &mut *p, allow_struct)?;
    vessel mut chain = 0;
    while true {
        vessel next = kind_at(tokens, p[tree::POSITION]);
        if next != kind::DOT && next != kind::LBRACK && next != kind::LPAREN && next != kind::QUESTION {
            break;
        }
        if chain >= MAX_CHAIN {
            return fail(&mut *p, lesion::CHAIN_LIMIT);
        }
        chain = chain + 1;
        vessel at = bump(&mut *p);
        if next == kind::DOT {
            vessel name = expect_ident(tokens, &mut *p)?;
            if eat(tokens, &mut *p, kind::LPAREN) {
                value = parse_arguments(text, tokens, &mut *p, tree::METHOD, first, name, value)?;
            } else {
                value = wrap(&mut *p, tree::FIELD_ACCESS, first, name, value);
            }
        } else if next == kind::LBRACK {
            vessel index = parse_expr(text, tokens, &mut *p, true)?;
            expect(tokens, &mut *p, kind::RBRACK)?;
            value = join(&mut *p, tree::INDEX, first, at, value, index);
        } else if next == kind::LPAREN {
            value = parse_arguments(text, tokens, &mut *p, tree::CALL, first, at, value)?;
        } else {
            value = wrap(&mut *p, tree::TRY, first, at, value);
        }
    }
    return Some(value);
}

// The rest of a call: a node with the called value and then every argument.
rite parse_arguments(text: &str, tokens: &Vec[int], p: &mut Vec[int], node_kind: int, first: int, detail: int, called: int) -> Option[int] {
    vessel mut children = Vec::new();
    children.push(called);
    parse_expr_list(text, tokens, &mut *p, kind::RPAREN, &mut children)?;
    return Some(close(&mut *p, node_kind, first, detail, &children));
}

rite parse_expr_list(text: &str, tokens: &Vec[int], p: &mut Vec[int], closing: int, items: &mut Vec[int]) -> Option[int] {
    if peek(tokens, &*p) != closing {
        items.push(parse_expr(text, tokens, &mut *p, true)?);
        while eat(tokens, &mut *p, kind::COMMA) {
            items.push(parse_expr(text, tokens, &mut *p, true)?);
        }
    }
    return expect(tokens, &mut *p, closing);
}

rite parse_literal(text: &str, tokens: &Vec[int], p: &mut Vec[int], next: int) -> Option[int] {
    vessel at = p[tree::POSITION];
    vessel start = tokens[at * 3 + 1];
    vessel end = tokens[at * 3 + 2];
    vessel mut node_kind = tree::BOOL;
    vessel mut fault = literal::VALID;
    if next == kind::INT {
        node_kind = tree::INT;
        if literal::integer(text, start, end) < 0 {
            fault = lesion::NUMBER_RANGE;
        }
    } else if next == kind::FLOAT {
        node_kind = tree::FLOAT;
    } else if next == kind::LENGTH {
        node_kind = tree::LENGTH;
    } else if next == kind::DURATION {
        node_kind = tree::DURATION;
    } else if next == kind::COLOR {
        node_kind = tree::COLOR;
    } else if next == kind::STR || next == kind::CHAR {
        node_kind = tree::STR;
        if next == kind::CHAR {
            node_kind = tree::CHAR;
        }
        vessel problem = literal::check_quoted(text, start, end, next == kind::CHAR);
        if problem == literal::UNKNOWN_ESCAPE {
            fault = lesion::BAD_ESCAPE;
        } else if problem == literal::NOT_ONE_CHARACTER {
            fault = lesion::BAD_CHARACTER;
        }
    }
    if fault != literal::VALID {
        fail(&mut *p, fault);
        bump(&mut *p);
        return None;
    }
    bump(&mut *p);
    return Some(leaf(&mut *p, node_kind, at));
}

rite is_literal(found: int) -> bool {
    return found >= kind::INT && found <= kind::CHAR || found >= kind::COLOR && found <= kind::DURATION || found == kind::TRUE || found == kind::FALSE;
}

rite parse_primary(text: &str, tokens: &Vec[int], p: &mut Vec[int], allow_struct: bool) -> Option[int] {
    vessel first = p[tree::POSITION];
    vessel next = kind_at(tokens, first);
    if next == kind::IDENT || next == kind::TOKEN || next == kind::AMBIENT {
        return parse_named(text, tokens, &mut *p, allow_struct);
    }
    if is_literal(next) {
        return parse_literal(text, tokens, &mut *p, next);
    }
    if next == kind::LPAREN {
        return parse_parenthesized(text, tokens, &mut *p);
    }
    if next == kind::LBRACK {
        vessel mut items = Vec::new();
        bump(&mut *p);
        parse_expr_list(text, tokens, &mut *p, kind::RBRACK, &mut items)?;
        return Some(close(&mut *p, tree::ARRAY, first, first, &items));
    }
    if next == kind::LBRACE {
        return parse_block(text, tokens, &mut *p, true);
    }
    if next == kind::IF {
        return parse_if(text, tokens, &mut *p);
    }
    if next == kind::MATCH {
        return parse_match(text, tokens, &mut *p);
    }
    if next == kind::RITE {
        bump(&mut *p);
        vessel params = parse_params(text, tokens, &mut *p)?;
        vessel body = parse_block(text, tokens, &mut *p, true)?;
        return Some(join(&mut *p, tree::CLOSURE, first, first, params, body));
    }
    return fail(&mut *p, lesion::EXPECTED_EXPRESSION);
}

// `()`, a tuple, or an expression in parentheses, which leaves no node.
rite parse_parenthesized(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut items = Vec::new();
    vessel mut is_tuple = false;
    vessel first = bump(&mut *p);
    if eat(tokens, &mut *p, kind::RPAREN) {
        return Some(leaf(&mut *p, tree::TUPLE, first));
    }
    items.push(parse_expr(text, tokens, &mut *p, true)?);
    while eat(tokens, &mut *p, kind::COMMA) {
        is_tuple = true;
        if peek(tokens, &*p) == kind::RPAREN {
            break;
        }
        items.push(parse_expr(text, tokens, &mut *p, true)?);
    }
    expect(tokens, &mut *p, kind::RPAREN)?;
    if is_tuple {
        return Some(close(&mut *p, tree::TUPLE, first, first, &items));
    }
    return Some(items[0]);
}

// `token` and `ambient` are also names here.
rite parse_named(text: &str, tokens: &Vec[int], p: &mut Vec[int], allow_struct: bool) -> Option[int] {
    vessel name = bump(&mut *p);
    if allow_struct && eat(tokens, &mut *p, kind::LBRACE) {
        return parse_fields(text, tokens, &mut *p, tree::STRUCT, name);
    }
    if is_word(text, tokens, name, "_") {
        return Some(leaf(&mut *p, tree::UNDERSCORE, name));
    }
    if peek(tokens, &*p) != kind::PATH_SEP {
        return Some(leaf(&mut *p, tree::IDENT, name));
    }
    while eat(tokens, &mut *p, kind::PATH_SEP) {
        expect_ident(tokens, &mut *p)?;
    }
    return Some(leaf(&mut *p, tree::PATH, name));
}

// The fields and closing brace of a struct literal or a record.
rite parse_fields(text: &str, tokens: &Vec[int], p: &mut Vec[int], node_kind: int, first: int) -> Option[int] {
    vessel mut fields = Vec::new();
    while inside(tokens, &*p, kind::RBRACE) {
        vessel name = expect_ident(tokens, &mut *p)?;
        expect(tokens, &mut *p, kind::COLON)?;
        vessel value = parse_expr(text, tokens, &mut *p, true)?;
        fields.push(wrap(&mut *p, tree::FIELD_VALUE, name, name, value));
        if !eat(tokens, &mut *p, kind::COMMA) {
            break;
        }
    }
    expect(tokens, &mut *p, kind::RBRACE)?;
    return Some(close(&mut *p, node_kind, first, first, &fields));
}

rite parse_if(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    enter(&mut *p)?;
    vessel result = parse_if_inner(text, tokens, &mut *p);
    return leave(&mut *p, result);
}

rite parse_if_inner(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut children = Vec::new();
    vessel first = bump(&mut *p);
    children.push(parse_expr(text, tokens, &mut *p, false)?);
    children.push(parse_block(text, tokens, &mut *p, true)?);
    if !eat(tokens, &mut *p, kind::ELSE) {
        children.push(tree::NONE);
    } else if peek(tokens, &*p) == kind::IF {
        children.push(parse_if(text, tokens, &mut *p)?);
    } else {
        children.push(parse_block(text, tokens, &mut *p, true)?);
    }
    return Some(close(&mut *p, tree::IF, first, first, &children));
}

rite parse_match(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut children = Vec::new();
    vessel first = bump(&mut *p);
    children.push(parse_expr(text, tokens, &mut *p, false)?);
    expect(tokens, &mut *p, kind::LBRACE)?;
    while inside(tokens, &*p, kind::RBRACE) {
        match parse_arm(text, tokens, &mut *p) {
            Some(arm) => {
                children.push(arm);
            },
            None => {
                // Resume after the next comma.
                while inside(tokens, &*p, kind::RBRACE) && !eat(tokens, &mut *p, kind::COMMA) {
                    bump(&mut *p);
                }
            },
        }
    }
    expect(tokens, &mut *p, kind::RBRACE)?;
    return Some(close(&mut *p, tree::MATCH, first, first, &children));
}

rite parse_arm(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel first = p[tree::POSITION];
    vessel pattern = parse_pattern(text, tokens, &mut *p)?;
    expect(tokens, &mut *p, kind::FAT_ARROW)?;
    vessel at = p[tree::POSITION];
    vessel returns = eat(tokens, &mut *p, kind::RETURN);
    vessel mut body = parse_expr(text, tokens, &mut *p, true)?;
    if returns {
        body = wrap(&mut *p, tree::RETURN_VALUE, at, at, body);
    }
    expect(tokens, &mut *p, kind::COMMA)?;
    return Some(join(&mut *p, tree::ARM, first, first, pattern, body));
}

/* ---------------------------------------------------------------- patterns */

rite parse_pattern(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    enter(&mut *p)?;
    vessel result = parse_pattern_inner(text, tokens, &mut *p);
    return leave(&mut *p, result);
}

rite parse_pattern_inner(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel first = p[tree::POSITION];
    vessel next = kind_at(tokens, first);
    if next == kind::IDENT {
        return parse_named_pattern(text, tokens, &mut *p);
    }
    if is_literal(next) && next != kind::LENGTH && next != kind::DURATION {
        vessel value = parse_literal(text, tokens, &mut *p, next)?;
        return Some(wrap(&mut *p, tree::LITERAL_PATTERN, first, first, value));
    }
    if next == kind::MINUS {
        bump(&mut *p);
        if at_min_integer(text, tokens, &*p) {
            vessel magnitude = bump(&mut *p);
            vessel value = leaf(&mut *p, tree::INT, magnitude);
            return Some(wrap(&mut *p, tree::LITERAL_PATTERN, first, first, value));
        }
        vessel number = peek(tokens, &*p);
        if number != kind::INT && number != kind::FLOAT {
            return fail(&mut *p, lesion::EXPECTED_NUMBER);
        }
        vessel value = parse_literal(text, tokens, &mut *p, number)?;
        vessel negated = wrap(&mut *p, tree::UNARY, first, first, value);
        return Some(wrap(&mut *p, tree::LITERAL_PATTERN, first, first, negated));
    }
    if next != kind::LPAREN {
        return fail(&mut *p, lesion::EXPECTED_PATTERN);
    }

    vessel mut parts = Vec::new();
    vessel mut is_tuple = false;
    bump(&mut *p);
    if eat(tokens, &mut *p, kind::RPAREN) {
        return Some(leaf(&mut *p, tree::TUPLE_PATTERN, first));
    }
    parts.push(parse_pattern(text, tokens, &mut *p)?);
    while eat(tokens, &mut *p, kind::COMMA) {
        is_tuple = true;
        if peek(tokens, &*p) == kind::RPAREN {
            break;
        }
        parts.push(parse_pattern(text, tokens, &mut *p)?);
    }
    expect(tokens, &mut *p, kind::RPAREN)?;
    if is_tuple {
        return Some(close(&mut *p, tree::TUPLE_PATTERN, first, first, &parts));
    }
    return Some(parts[0]);
}

rite parse_named_pattern(text: &str, tokens: &Vec[int], p: &mut Vec[int]) -> Option[int] {
    vessel mut children = Vec::new();
    vessel path = bump(&mut *p);
    if is_word(text, tokens, path, "_") {
        return Some(leaf(&mut *p, tree::WILDCARD, path));
    }
    while eat(tokens, &mut *p, kind::PATH_SEP) {
        expect_ident(tokens, &mut *p)?;
    }
    vessel is_name = p[tree::POSITION] == path + 1;
    if eat(tokens, &mut *p, kind::LBRACE) {
        while inside(tokens, &*p, kind::RBRACE) {
            vessel name = expect_ident(tokens, &mut *p)?;
            vessel mut value = tree::NONE;
            if eat(tokens, &mut *p, kind::COLON) {
                value = parse_pattern(text, tokens, &mut *p)?;
            } else {
                value = leaf(&mut *p, tree::BINDING, name);
            }
            children.push(wrap(&mut *p, tree::FIELD_PATTERN, name, name, value));
            if !eat(tokens, &mut *p, kind::COMMA) {
                break;
            }
        }
        expect(tokens, &mut *p, kind::RBRACE)?;
        return Some(close(&mut *p, tree::STRUCT_PATTERN, path, path, &children));
    }
    if eat(tokens, &mut *p, kind::LPAREN) {
        while inside(tokens, &*p, kind::RPAREN) {
            children.push(parse_pattern(text, tokens, &mut *p)?);
            if !eat(tokens, &mut *p, kind::COMMA) {
                break;
            }
        }
        expect(tokens, &mut *p, kind::RPAREN)?;
    } else if is_name {
        return Some(leaf(&mut *p, tree::IDENT_PATTERN, path));
    }
    return Some(close(&mut *p, tree::VARIANT_PATTERN, path, path, &children));
}
