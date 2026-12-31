// Lowers a checked program to MIR.
//
// The rites that need no types of their own come first, in the order of the source.
// Every other rite is lowered once for each set of types and callbacks that it is
// called with. A result of `None` means that the program cannot be lowered, and the
// header of the code says why. An expression without a value gives `NONE`.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft bounds;
graft facts;
graft kind;
graft mir;
graft names;
graft project;
graft shapes;
graft slots;
graft solver;
graft tissues;
graft tree;
graft types;
graft unsupported;

rite child(nodes: &Vec[int], node: int, index: int) -> int {
    return nodes[node + tree::CHILDREN + index];
}

rite is_unary(tokens: &Vec[int], nodes: &Vec[int], node: int, operator: int) -> bool {
    return nodes[node] == tree::UNARY && project::is_kind(tokens, nodes[node + tree::DETAIL], operator);
}

/* ------------------------------------------------------------- types of expressions */

// The type of an expression as the source has it.
rite type_of(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel mut ty = facts::note(&*rows, node, facts::TYPE);
    if ty == types::NONE && nodes[node] == tree::IDENT {
        vessel local = slots::find(&*links, project::name(tokens, nodes, node));
        if local != mir::NONE {
            ty = code[local + mir::TYPE];
        }
    }
    if ty == types::NONE {
        return mir::fail(&mut *code, span, unsupported::NO_TYPE, 0);
    }
    return Some(solver::normalize(&mut *rows, &mut *links, ty));
}

// The type of an expression in this instance. A shared borrow of an owner is already
// the value that it owns, so `*` leads from it to that value and not to an owner.
rite native(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    if is_unary(tokens, nodes, node, kind::STAR) {
        vessel borrowed = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 0), span)?;
        if shapes::is_shared(&*rows, borrowed) && rows[rows[borrowed + types::PARTS]] == types::OWNED {
            return Some(rows[rows[borrowed + types::PARTS] + types::PARTS]);
        }
    }
    vessel ty = type_of(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    return Some(concrete(&mut *rows, &mut *links, &*code, ty, span));
}

rite concrete(rows: &mut Vec[int], links: &mut Map[int, int], code: &Vec[int], ty: int, span: int) -> int {
    vessel plain = solver::normalize(&mut *rows, &mut *links, ty);
    vessel home = shapes::home(&*rows, code, span);
    return shapes::apply(&mut *rows, &mut *links, code, plain, home);
}

rite held(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    return shapes::scalar(&*rows, &mut *code, ty, span);
}

// What a call or a choice gives, which is `NOTHING` for `void`.
rite outcome(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    return shapes::outcome(&mut *rows, &mut *links, &mut *code, ty, span);
}

rite is_void(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> bool {
    return match native(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span) {
        Some(ty) => rows[ty] == types::VOID,
        None => false,
    };
}

/* ------------------------------------------------------------------------ operands */

rite is_ended(code: &Vec[int]) -> bool {
    return code[mir::CURRENT] == mir::NONE;
}

// A value for each expression, but none when the expression ends the block.
rite operand(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel value = expression(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    if value != mir::NONE || is_ended(&*code) {
        return Some(value);
    } else if is_void(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span) {
        return Some(mir::constant(&mut *code, mir::INT, 0));
    }
    return mir::fail(&mut *code, span, unsupported::NO_VALUE, 0);
}

rite required(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel value = operand(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    if value == mir::NONE {
        return mir::fail(&mut *code, span, unsupported::NO_VALUE, 0);
    }
    return Some(value);
}

// The values of the children from this one on.
rite required_from(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, first: int, span: int, found: &mut Vec[int]) -> Option[int] {
    for i in first..nodes[node + tree::COUNT] {
        vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, i), span)?;
        found.push(value);
    }
    return Some(found.len());
}

rite expression(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel value = evaluate(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    if value != mir::NONE && is_void(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span) {
        return Some(mir::NONE);
    }
    return Some(value);
}

rite evaluate(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel sort = nodes[node];
    if sort == tree::IDENT {
        vessel local = slots::find(&*links, project::name(tokens, nodes, node));
        if local != mir::NONE {
            return Some(slots::load(&mut *code, local, span));
        }
        return named_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::PATH {
        return named_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::INT || sort == tree::FLOAT || sort == tree::CHAR || sort == tree::BOOL || sort == tree::STR {
        vessel tome = rows[span + arena::PLACE];
        return fossil_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, tome, span);
    } else if sort == tree::BINARY {
        return operation(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::UNARY || sort == tree::MUT_BORROW {
        return prefixed(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::METHOD {
        if facts::note(&*rows, node, facts::TARGET) != arena::NONE {
            return method_call(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
        }
        return collection_method(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::CALL {
        return call(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::INDEX {
        return element(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::FIELD_ACCESS {
        return record_field(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::STRUCT {
        return record(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::ARRAY {
        return array(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::TUPLE {
        return tuple(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::TRY {
        return propagate(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::BLOCK {
        return body(tokens, nodes, &mut *rows, &mut *links, &mut *code, node);
    } else if sort == tree::IF || sort == tree::MATCH {
        vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
        vessel mut gives = tissues::NOTHING;
        if rows[ty] != types::NEVER {
            gives = shapes::outcome(&mut *rows, &mut *links, &mut *code, ty, span)?;
        }
        if sort == tree::IF {
            return conditional(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, gives, span);
        }
        return choice(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, gives, span);
    } else if sort == tree::RETURN_VALUE {
        vessel value = expression(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 0), span)?;
        if !is_ended(&*code) {
            mir::finish(&mut *code, mir::RETURN, value, mir::NONE, mir::NONE);
        }
        return Some(mir::NONE);
    }
    return mir::fail(&mut *code, span, unsupported::EXPRESSION, 0);
}

// A path that is no local: a variant, or a fossil.
rite named_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel target = facts::target(tokens, &*rows, &*links, nodes[node + tree::DETAIL], span);
    if target == 0 - names::NOTHING {
        return Some(slots::intrinsic(&mut *code, span, mir::RT_OPTION_NONE, tissues::OPTION, 0, 0, 0));
    } else if target > 0 && rows[target] == arena::VARIANT {
        vessel ordinal = rows[target + arena::ORDINAL];
        return variant(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, nodes[node + tree::COUNT], ordinal, span);
    } else if target > 0 && rows[target] == arena::SYMBOL && rows[target + arena::SORT] == tree::FOSSIL {
        vessel value = child(nodes, rows[target + arena::NODE], 1);
        vessel tome = rows[target + arena::PLACE];
        return fossil_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, value, tome, span);
    }
    return mir::fail(&mut *code, span, unsupported::VALUE, 0);
}

/* ------------------------------------------------------------------------ literals */

fossil LEAST: int = -9223372036854775808;

rite integer_of(rows: &Vec[int], node: int) -> int {
    vessel value = facts::note(rows, node, facts::MARK);
    if value == -1 {
        return LEAST;
    }
    return value;
}

// A literal from the text of a tome. A fossil can come from another one.
rite fossil_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, tome: int, span: int) -> Option[int] {
    vessel sort = nodes[node];
    if sort == tree::INT {
        vessel number = integer_of(&*rows, node);
        return Some(mir::constant(&mut *code, mir::INT, number));
    } else if sort == tree::FLOAT {
        return Some(mir::constant(&mut *code, mir::FLOAT, facts::note(&*rows, node, facts::MARK)));
    } else if sort == tree::CHAR {
        return Some(mir::constant(&mut *code, mir::CHAR, facts::note(&*rows, node, facts::MARK)));
    } else if sort == tree::BOOL {
        vessel mut number = 0;
        if project::is_kind(tokens, nodes[node + tree::DETAIL], kind::TRUE) {
            number = 1;
        }
        return Some(mir::constant(&mut *code, mir::BOOL, number));
    } else if sort == tree::STR {
        vessel (start, end) = project::token_place(tokens, nodes[node + tree::DETAIL]);
        return Some(slots::string(&mut *code, span, mir::QUOTED, rows[tome + arena::ID], start + 1, end - 1));
    } else if is_unary(tokens, nodes, node, kind::MINUS) {
        vessel inner = child(nodes, node, 0);
        if nodes[inner] == tree::FLOAT {
            return Some(mir::constant(&mut *code, mir::FLOAT, -1 - facts::note(&*rows, inner, facts::MARK)));
        } else if nodes[inner] == tree::INT && integer_of(&*rows, inner) != LEAST {
            return Some(mir::constant(&mut *code, mir::INT, 0 - integer_of(&*rows, inner)));
        }
        return mir::fail(&mut *code, span, unsupported::NEGATION, 0);
    }
    return mir::fail(&mut *code, span, unsupported::FOSSIL, 0);
}

/* ----------------------------------------------------------------------- operators */

rite operator_of(operator: int) -> int {
    return match operator {
        38 => mir::ADD,
        39 => mir::SUB,
        40 => mir::MUL,
        41 => mir::DIV,
        42 => mir::REM,
        45 => mir::EQ,
        46 => mir::NE,
        47 => mir::LT,
        48 => mir::GT,
        49 => mir::LE,
        50 => mir::GE,
        54 => mir::AND,
        73 => mir::OR,
        74 => mir::XOR,
        75 => mir::SHL,
        76 => mir::SHR,
        _ => mir::NONE,
    };
}

rite operation(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel written = 0 - project::name_at(tokens, nodes[node + tree::DETAIL]);
    vessel left_node = child(nodes, node, 0);
    vessel right_node = child(nodes, node, 1);
    if written == kind::ASSIGN {
        vessel value = operand(tokens, nodes, &mut *rows, &mut *links, &mut *code, right_node, span)?;
        if value != mir::NONE {
            assign(tokens, nodes, &mut *rows, &mut *links, &mut *code, left_node, value, span)?;
        }
        return Some(value);
    } else if written == kind::AND_AND || written == kind::OR_OR {
        return shortened(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, written == kind::AND_AND, span);
    } else if written == kind::PLUS_PLUS {
        vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
        if rows[ty] != types::STR {
            return mir::fail(&mut *code, span, unsupported::CONCATENATION, 0);
        }
        vessel left = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, left_node, span)?;
        vessel right = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, right_node, span)?;
        return Some(slots::intrinsic(&mut *code, span, mir::RT_STR_CONCAT, tissues::STR, left, right, 0));
    }
    vessel operator = operator_of(written);
    if operator == mir::EQ || operator == mir::NE {
        vessel compared = held(tokens, nodes, &mut *rows, &mut *links, &mut *code, left_node, span)?;
        if compared > tissues::STR {
            return mir::fail(&mut *code, span, unsupported::EQUALITY, 0);
        }
    }
    vessel left = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, left_node, span)?;
    vessel right = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, right_node, span)?;
    vessel gives = held(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    return Some(slots::binary(&mut *code, span, operator, gives, left, right));
}

// `&&` and `||` only look at their right side when the left one does not decide.
rite shortened(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, is_and: bool, span: int) -> Option[int] {
    vessel left = expression(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 0), span)?;
    if is_ended(&*code) {
        return Some(mir::NONE);
    } else if left == mir::NONE {
        return mir::fail(&mut *code, span, unsupported::LOGICAL, 0);
    }
    vessel output = slots::slot(&mut *code, tissues::BOOL);
    vessel rest = mir::add_block(&mut *code);
    vessel skip = mir::add_block(&mut *code);
    vessel after = mir::add_block(&mut *code);
    vessel mut decided = 1;
    if is_and {
        decided = 0;
        mir::finish(&mut *code, mir::BRANCH, left, rest, skip);
    } else {
        mir::finish(&mut *code, mir::BRANCH, left, skip, rest);
    }
    code[mir::CURRENT] = skip;
    vessel known = mir::constant(&mut *code, mir::BOOL, decided);
    slots::store(&mut *code, output, known, span);
    mir::jump(&mut *code, after);
    code[mir::CURRENT] = rest;
    vessel right = expression(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 1), span)?;
    vessel mut ends = Vec::new();
    end_branch(&mut *code, output, right, span, &mut ends)?;
    if ends.len() == 1 {
        mir::end_block(&mut *code, ends[0], mir::JUMP, mir::NONE, after, mir::NONE);
    }
    code[mir::CURRENT] = after;
    return Some(slots::load(&mut *code, output, span));
}

rite prefixed(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel inner = child(nodes, node, 0);
    if nodes[node] == tree::MUT_BORROW {
        return borrow(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, span);
    } else if is_unary(tokens, nodes, node, kind::TILDE) {
        return own(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if is_unary(tokens, nodes, node, kind::MINUS) || is_unary(tokens, nodes, node, kind::BANG) {
        vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, span)?;
        vessel gives = held(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
        vessel mut operator = mir::NOT;
        if is_unary(tokens, nodes, node, kind::MINUS) {
            operator = mir::NEG;
        }
        return Some(slots::make(&mut *code, span, mir::UNARY, gives, operator, value));
    }
    vessel is_shared = is_unary(tokens, nodes, node, kind::AMP);
    if is_shared {
        held(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    }
    if tissues::is_owner(held(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, span)?) {
        return read_owned(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, span);
    } else if is_shared {
        return required(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, span);
    }
    return dereference(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, span);
}

/* -------------------------------------------------------------------------- owners */

rite is_empty_collection(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], node: int, span: int) -> bool {
    if nodes[node] != tree::CALL || nodes[node + tree::COUNT] != 1 || nodes[child(nodes, node, 0)] != tree::PATH {
        return false;
    }
    vessel target = facts::target(tokens, &*rows, &*links, nodes[child(nodes, node, 0) + tree::DETAIL], span);
    return target == 0 - names::VEC_NEW || target == 0 - names::MAP_NEW || target == 0 - names::SET_NEW || target == 0 - names::QUEUE_NEW;
}

rite own(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel inner = child(nodes, node, 0);
    vessel owner = tissues::owner_of(held(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, span)?);
    vessel mut value = mir::NONE;
    if !is_empty_collection(tokens, nodes, &mut *rows, &mut *links, inner, span) {
        value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, span)?;
    }
    return allocate(&mut *code, owner, value, span);
}

rite allocate(code: &mut Vec[int], owner: int, value: int, span: int) -> Option[int] {
    if !tissues::is_owner(owner) {
        return mir::fail(&mut *code, span, unsupported::NOT_OWNED, 0);
    }
    vessel owned = tissues::owned_value(owner);
    vessel mut target = mir::RT_OWN_COLLECTION;
    if owned <= tissues::BOOL {
        target = mir::RT_OWN_BITS;
    } else if owned == tissues::STR {
        target = mir::RT_OWN_STR;
    } else if tissues::is_vector(owned) {
        target = mir::RT_OWN_VECTOR;
    } else if !tissues::is_collection(owned) {
        target = mir::RT_OWN_AGGREGATE;
    }
    return Some(slots::intrinsic(&mut *code, span, target, owner, value, 0, 0));
}

rite read_owned(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel owner = held(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    if !tissues::is_owner(owner) {
        return mir::fail(&mut *code, span, unsupported::NO_OWNER_READ, 0);
    }
    vessel place = owner_place(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    return Some(slots::make(&mut *code, span, mir::READ_OWNED, tissues::owned_value(owner), place, mir::NONE));
}

rite refers_to_owner(held_as: int) -> bool {
    return tissues::is_reference(held_as) && tissues::is_owner(tissues::referent(held_as));
}

// Where an owner is: its slot, its temporary, or the negative of a reference to it.
rite owner_place(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel mut reference = tree::NONE;
    if is_unary(tokens, nodes, node, kind::STAR) && refers_to_owner(held(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 0), span)?) {
        reference = child(nodes, node, 0);
    } else if refers_to_owner(held(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?) {
        reference = node;
    }
    if reference == tree::NONE && nodes[node] == tree::IDENT {
        return local_of(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    }
    vessel mut source = node;
    if reference != tree::NONE {
        source = reference;
    }
    vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, source, span)?;
    if code[value + mir::KIND] != mir::TEMP {
        return mir::fail(&mut *code, span, unsupported::NO_OWNER, 0);
    } else if reference != tree::NONE {
        return Some(0 - value);
    }
    return Some(value);
}

rite local_of(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel name = project::name(tokens, nodes, node);
    vessel local = slots::find(&*links, name);
    if local == mir::NONE {
        return mir::fail(&mut *code, span, unsupported::NO_LOCAL, name);
    }
    return Some(local);
}

// An expression without its outer `*`.
rite below_star(tokens: &Vec[int], nodes: &Vec[int], node: int) -> int {
    if is_unary(tokens, nodes, node, kind::STAR) {
        return child(nodes, node, 0);
    }
    return node;
}

// What the owner that a receiver leads to owns, or `NOTHING`.
rite owned_receiver(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], receiver: int, span: int) -> Option[int] {
    vessel mut found = held(tokens, nodes, &mut *rows, &mut *links, &mut *code, below_star(tokens, nodes, receiver), span)?;
    if tissues::is_reference(found) {
        found = tissues::referent(found);
    }
    if tissues::is_owner(found) {
        return Some(tissues::owned_value(found));
    }
    return Some(tissues::NOTHING);
}

/* ------------------------------------------------------------------------- borrows */

rite reference_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    if !tissues::is_reference(held(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?) {
        return mir::fail(&mut *code, span, unsupported::NOT_REFERENCE, 0);
    }
    return required(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
}

rite borrow(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    if is_unary(tokens, nodes, node, kind::STAR) {
        return reference_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 0), span);
    } else if nodes[node] != tree::IDENT {
        return mir::fail(&mut *code, span, unsupported::BORROW, 0);
    }
    vessel local = local_of(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    return borrow_slot(&mut *code, local, span);
}

rite borrow_slot(code: &mut Vec[int], local: int, span: int) -> Option[int] {
    vessel reference = tissues::reference_to(slots::tissue_of(&*code, local));
    if reference == tissues::NOTHING {
        return mir::fail(&mut *code, span, unsupported::BORROW_KIND, 0);
    }
    return Some(slots::make(&mut *code, span, mir::BORROW_LOCAL, reference, local, mir::NONE));
}

// The value that an expression refers to, or its own value.
rite dereference(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel found = held(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    if !tissues::is_reference(found) {
        return Some(value);
    }
    vessel inner = tissues::referent(found);
    if tissues::is_owner(inner) {
        return mir::fail(&mut *code, span, unsupported::MOVED_OWNER, 0);
    }
    return Some(slots::make(&mut *code, span, mir::LOAD_REF, inner, value, mir::NONE));
}

rite assign(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, value: int, span: int) -> Option[int] {
    vessel sort = nodes[node];
    if sort == tree::IDENT {
        vessel local = local_of(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
        slots::store(&mut *code, local, value, span);
    } else if is_unary(tokens, nodes, node, kind::STAR) {
        vessel inner = child(nodes, node, 0);
        vessel owner = held(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, span)?;
        if tissues::is_owner(owner) {
            vessel replacement = allocate(&mut *code, owner, value, span)?;
            return assign(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, replacement, span);
        }
        vessel reference = reference_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, span)?;
        mir::emit(&mut *code, span, mir::STORE_REF, mir::NONE, reference, value);
    } else if sort == tree::FIELD_ACCESS {
        return replace_field(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 0), project::name(tokens, nodes, node), value, span);
    } else if sort == tree::INDEX {
        return replace_element(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 0), child(nodes, node, 1), value, span);
    } else {
        return mir::fail(&mut *code, span, unsupported::ASSIGNMENT, 0);
    }
    return Some(mir::NONE);
}

/* ---------------------------------------------------------------------- statements */

rite bind(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], name: int, span: int) -> Option[int] {
    vessel symbol = facts::local_symbol(&*rows, &*links, span, name);
    if symbol == arena::NONE || rows[symbol + arena::TYPE] == types::NONE {
        return mir::fail(&mut *code, span, unsupported::NO_LOCAL_TYPE, 0);
    }
    vessel written = rows[symbol + arena::TYPE];
    vessel ty = solver::normalize(&mut *rows, &mut *links, written);
    vessel actual = concrete(&mut *rows, &mut *links, &*code, ty, span);
    vessel kept = shapes::held(&mut *rows, &mut *links, &mut *code, actual, span)?;
    vessel local = slots::slot(&mut *code, kept);
    code[local + mir::TYPE] = ty;
    slots::declare(&mut *links, &mut *code, name, local);
    return Some(local);
}

rite bind_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], name: int, value: int, span: int) -> Option[int] {
    vessel local = bind(tokens, nodes, &mut *rows, &mut *links, &mut *code, name, span)?;
    slots::store(&mut *code, local, value, span);
    return Some(local);
}

rite body(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int) -> Option[int] {
    slots::open_names(&mut *code);
    slots::open_owners(&mut *code);
    for i in 1..nodes[node + tree::COUNT] {
        if is_ended(&*code) {
            break;
        }
        vessel written = child(nodes, node, i);
        vessel span = facts::span_of(tokens, nodes, &mut *rows, written);
        statement(tokens, nodes, &mut *rows, &mut *links, &mut *code, written, span)?;
    }
    vessel tail = child(nodes, node, 0);
    vessel mut value = mir::NONE;
    if tail != tree::NONE && !is_ended(&*code) {
        vessel span = facts::span_of(tokens, nodes, &mut *rows, tail);
        value = expression(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, tail, 0), span)?;
    }
    slots::close_names(&mut *links, &mut *code);
    vessel place = facts::span_of(tokens, nodes, &mut *rows, node);
    slots::close_owners(&mut *code, value, place);
    return Some(value);
}

rite statement(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel sort = nodes[node];
    if sort == tree::EXPRESSION {
        return expression(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 0), span);
    } else if sort == tree::VESSEL || sort == tree::MUT_VESSEL {
        if child(nodes, node, 1) == tree::NONE {
            return mir::fail(&mut *code, span, unsupported::UNINITIALIZED, 0);
        }
        vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 1), span)?;
        return bind_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, project::name(tokens, nodes, node), value, span);
    } else if sort == tree::UNPACK || sort == tree::MUT_UNPACK {
        vessel source = child(nodes, node, 2);
        vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, source, span)?;
        vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, source, span)?;
        vessel otherwise = mir::add(&mut *code, 1);
        return unpack(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 0), ty, value, otherwise, span);
    } else if sort == tree::CONTROL {
        vessel inner = child(nodes, node, 0);
        if nodes[inner] == tree::IF {
            return conditional(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, tissues::NOTHING, span);
        }
        return choice(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, tissues::NOTHING, span);
    } else if sort == tree::RETURN {
        vessel mut value = mir::NONE;
        if child(nodes, node, 0) != tree::NONE {
            value = expression(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 0), span)?;
        }
        if !is_ended(&*code) {
            mir::finish(&mut *code, mir::RETURN, value, mir::NONE, mir::NONE);
        }
        return Some(mir::NONE);
    } else if sort == tree::WHILE {
        return while_loop(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::FOR {
        return for_loop(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if sort == tree::BREAK && child(nodes, node, 0) == tree::NONE || sort == tree::CONTINUE {
        if code[mir::LOOP] == mir::NONE {
            if sort == tree::BREAK {
                return mir::fail(&mut *code, span, unsupported::BREAK, 0);
            }
            return mir::fail(&mut *code, span, unsupported::CONTINUE, 0);
        }
        slots::leave(&mut *code, sort == tree::CONTINUE, span);
        return Some(mir::NONE);
    }
    return mir::fail(&mut *code, span, unsupported::STATEMENT, 0);
}

/* ------------------------------------------------------------------------- choices */

// Store what a branch gives, and leave its end open.
rite end_branch(code: &mut Vec[int], output: int, value: int, span: int, ends: &mut Vec[int]) -> Option[int] {
    if is_ended(&*code) {
        return Some(mir::NONE);
    }
    if output != mir::NONE {
        if value == mir::NONE {
            return mir::fail(&mut *code, span, unsupported::BRANCH, 0);
        }
        slots::store(&mut *code, output, value, span);
    }
    ends.push(code[mir::CURRENT]);
    code[mir::CURRENT] = mir::NONE;
    return Some(mir::NONE);
}

rite output_slot(code: &mut Vec[int], gives: int) -> int {
    if gives == tissues::NOTHING {
        return mir::NONE;
    }
    return slots::slot(&mut *code, gives);
}

rite join(code: &mut Vec[int], output: int, ends: &Vec[int], span: int) -> int {
    slots::join(&mut *code, ends);
    if output == mir::NONE || is_ended(&*code) {
        return mir::NONE;
    }
    return slots::load(&mut *code, output, span);
}

rite conditional(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, gives: int, span: int) -> Option[int] {
    vessel condition = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 0), span)?;
    vessel output = output_slot(&mut *code, gives);
    vessel yes = mir::add_block(&mut *code);
    vessel no = mir::add_block(&mut *code);
    mir::finish(&mut *code, mir::BRANCH, condition, yes, no);
    vessel mut ends = Vec::new();
    code[mir::CURRENT] = yes;
    vessel first = body(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 1))?;
    end_branch(&mut *code, output, first, span, &mut ends)?;
    code[mir::CURRENT] = no;
    vessel other = child(nodes, node, 2);
    vessel mut second = mir::NONE;
    if other != tree::NONE && nodes[other] == tree::IF {
        second = conditional(tokens, nodes, &mut *rows, &mut *links, &mut *code, other, gives, span)?;
    } else if other != tree::NONE {
        second = expression(tokens, nodes, &mut *rows, &mut *links, &mut *code, other, span)?;
    }
    end_branch(&mut *code, output, second, span, &mut ends)?;
    return Some(join(&mut *code, output, &ends, span));
}

/* --------------------------------------------------------------------------- loops */

rite while_loop(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel test = mir::add_block(&mut *code);
    mir::jump(&mut *code, test);
    code[mir::CURRENT] = test;
    vessel condition = expression(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 0), span)?;
    if is_ended(&*code) {
        return Some(mir::NONE);
    } else if condition == mir::NONE {
        return mir::fail(&mut *code, span, unsupported::CONDITION, 0);
    }
    vessel inside = mir::add_block(&mut *code);
    vessel exit = mir::add_block(&mut *code);
    mir::finish(&mut *code, mir::BRANCH, condition, inside, exit);
    code[mir::CURRENT] = inside;
    slots::open_loop(&mut *code, exit, test);
    body(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 1))?;
    slots::close_loop(&mut *code);
    if !is_ended(&*code) {
        mir::jump(&mut *code, test);
    }
    code[mir::CURRENT] = exit;
    return Some(mir::NONE);
}

rite for_loop(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel iterable = child(nodes, node, 0);
    if rows[span + facts::ITERATOR] != arena::NONE {
        return iterator_loop(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if nodes[iterable] == tree::RANGE {
        return range_loop(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if nodes[iterable] == tree::RANGE_INCLUSIVE {
        return mir::fail(&mut *code, span, unsupported::RANGE, 0);
    }
    return collection_loop(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
}

// The slot of what a loop goes over. Its place is the one of the block.
rite bind_item(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int) -> Option[int] {
    vessel place = facts::span_of(tokens, nodes, &mut *rows, child(nodes, node, 1));
    return bind(tokens, nodes, &mut *rows, &mut *links, &mut *code, project::name(tokens, nodes, node), place);
}

// The number of a counted loop goes up by one before its next turn.
rite next_turn(code: &mut Vec[int], cursor: int, test: int, exit: int, span: int) {
    vessel again = slots::close_loop(&mut *code);
    if again != mir::NONE {
        if !is_ended(&*code) {
            mir::jump(&mut *code, again);
        }
        code[mir::CURRENT] = again;
    }
    if !is_ended(&*code) {
        vessel at = slots::load(&mut *code, cursor, span);
        vessel one = mir::constant(&mut *code, mir::INT, 1);
        vessel after = slots::binary(&mut *code, span, mir::ADD, tissues::INT, at, one);
        slots::store(&mut *code, cursor, after, span);
        mir::jump(&mut *code, test);
    }
    code[mir::CURRENT] = exit;
}

rite range_loop(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel iterable = child(nodes, node, 0);
    vessel start = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, iterable, 0), span)?;
    vessel end = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, iterable, 1), span)?;
    slots::open_names(&mut *code);
    vessel cursor = bind_item(tokens, nodes, &mut *rows, &mut *links, &mut *code, node)?;
    slots::store(&mut *code, cursor, start, span);
    vessel test = mir::add_block(&mut *code);
    vessel inside = mir::add_block(&mut *code);
    vessel exit = mir::add_block(&mut *code);
    mir::jump(&mut *code, test);
    code[mir::CURRENT] = test;
    vessel at = slots::load(&mut *code, cursor, span);
    vessel goes_on = slots::binary(&mut *code, span, mir::LT, tissues::BOOL, at, end);
    mir::finish(&mut *code, mir::BRANCH, goes_on, inside, exit);
    code[mir::CURRENT] = inside;
    slots::open_loop(&mut *code, exit, mir::NONE);
    body(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 1))?;
    next_turn(&mut *code, cursor, test, exit, span);
    slots::close_names(&mut *links, &mut *code);
    return Some(mir::NONE);
}

rite collection_loop(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel iterable = child(nodes, node, 0);
    slots::open_owners(&mut *code);
    vessel held_as = collection(tokens, nodes, &mut *rows, &mut *links, &mut *code, iterable, span)?;
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, iterable, span)?;
    if shapes::is_exclusive(&*rows, ty) {
        return mir::fail(&mut *code, span, unsupported::MUTABLE_LOOP, 0);
    }
    vessel item = tissues::element(held_as);
    vessel value = dereference(tokens, nodes, &mut *rows, &mut *links, &mut *code, iterable, span)?;
    vessel end = slots::intrinsic(&mut *code, span, vector_intrinsic(item, mir::VEC_OP_LEN), tissues::INT, value, 0, 0);
    vessel items = slots::slot(&mut *code, held_as);
    slots::store(&mut *code, items, value, span);
    vessel cursor = slots::slot(&mut *code, tissues::INT);
    vessel zero = mir::constant(&mut *code, mir::INT, 0);
    slots::store(&mut *code, cursor, zero, span);
    vessel test = mir::add_block(&mut *code);
    vessel inside = mir::add_block(&mut *code);
    vessel exit = mir::add_block(&mut *code);
    mir::jump(&mut *code, test);
    code[mir::CURRENT] = test;
    vessel at = slots::load(&mut *code, cursor, span);
    vessel goes_on = slots::binary(&mut *code, span, mir::LT, tissues::BOOL, at, end);
    mir::finish(&mut *code, mir::BRANCH, goes_on, inside, exit);
    code[mir::CURRENT] = inside;
    slots::open_names(&mut *code);
    vessel local = bind_item(tokens, nodes, &mut *rows, &mut *links, &mut *code, node)?;
    vessel iterated = slots::load(&mut *code, items, span);
    vessel gives = shapes::element(&*rows, &mut *code, ty, held_as, span)?;
    vessel found = slots::intrinsic(&mut *code, span, vector_intrinsic(item, mir::VEC_OP_INDEX), gives, iterated, at, 0);
    slots::store(&mut *code, local, found, span);
    slots::open_loop(&mut *code, exit, mir::NONE);
    body(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 1))?;
    slots::close_names(&mut *links, &mut *code);
    next_turn(&mut *code, cursor, test, exit, span);
    slots::close_owners(&mut *code, mir::NONE, span);
    return Some(mir::NONE);
}

rite iterator_loop(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel iterable = child(nodes, node, 0);
    vessel method = rows[span + facts::ITERATOR];
    if rows[method + bounds::METHOD_NUMBER] == 0 {
        return mir::fail(&mut *code, span, unsupported::ITERATOR, 0);
    }
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, iterable, span)?;
    vessel target = method_instance(tokens, nodes, &mut *rows, &mut *links, &mut *code, method, ty, tree::NONE, span)?;
    slots::open_owners(&mut *code);
    vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, iterable, span)?;
    vessel iterator = slots::slot(&mut *code, tissues::RECORD);
    slots::store(&mut *code, iterator, value, span);
    vessel reference = borrow_slot(&mut *code, iterator, span)?;
    vessel test = mir::add_block(&mut *code);
    mir::jump(&mut *code, test);
    code[mir::CURRENT] = test;
    vessel mut arguments = Vec::new();
    arguments.push(reference);
    vessel next = slots::call(&mut *code, span, mir::CALL_RITE, target, tissues::OPTION, &arguments);
    vessel exit = check_variant(&mut *code, mir::RT_OPTION_IS_SOME, next, span);
    slots::open_names(&mut *code);
    vessel local = bind_item(tokens, nodes, &mut *rows, &mut *links, &mut *code, node)?;
    vessel item = slots::tissue_of(&*code, local);
    vessel found = slots::intrinsic(&mut *code, span, mir::RT_OPTION_PAYLOAD, item, next, 0, 0);
    slots::store(&mut *code, local, found, span);
    slots::open_loop(&mut *code, exit, test);
    body(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 1))?;
    slots::close_names(&mut *links, &mut *code);
    slots::close_loop(&mut *code);
    if !is_ended(&*code) {
        mir::jump(&mut *code, test);
    }
    code[mir::CURRENT] = exit;
    slots::close_owners(&mut *code, mir::NONE, span);
    return Some(mir::NONE);
}

/* --------------------------------------------------------------------------- calls */

// A rite that the instance has for a parameter: the callback before it, its name, and
// its number.
fossil CALLBACK_NAME: int = 1;
fossil CALLBACK_NUMBER: int = 2;

// The number of a callback by its name, or -1.
rite callback(code: &Vec[int], name: int) -> int {
    vessel mut row = code[mir::CALLBACKS];
    while row != mir::NONE {
        if code[row + CALLBACK_NAME] == name {
            return code[row + CALLBACK_NUMBER];
        }
        row = code[row];
    }
    return -1;
}

rite call(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel callee = child(nodes, node, 0);
    vessel sort = nodes[callee];
    if sort != tree::IDENT && sort != tree::PATH {
        return mir::fail(&mut *code, span, unsupported::INDIRECT, 0);
    }
    vessel mut arguments = Vec::new();
    if sort == tree::IDENT {
        vessel name = project::name(tokens, nodes, callee);
        vessel number = callback(&*code, name);
        if number != -1 && slots::find(&*links, name) == mir::NONE {
            required_from(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, 1, span, &mut arguments)?;
            vessel gives = outcome(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
            return Some(slots::call(&mut *code, span, mir::CALL_RITE, number, gives, &arguments));
        }
    }
    vessel target = facts::target(tokens, &*rows, &*links, nodes[callee + tree::DETAIL], span);
    if target < 0 {
        return builtin_call(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, 0 - target, span);
    } else if target != 0 && rows[target] == arena::VARIANT {
        vessel ordinal = rows[target + arena::ORDINAL];
        return variant(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, 1, ordinal, span);
    } else if target == 0 || rows[target] != arena::SYMBOL || rows[target + arena::TYPE] == types::NONE || rows[rows[target + arena::TYPE]] != types::FUNCTION {
        return mir::fail(&mut *code, span, unsupported::CALLEE, 0);
    }
    vessel result = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    vessel number = rite_instance(tokens, nodes, &mut *rows, &mut *links, &mut *code, target, node, result, span, &mut arguments)?;
    vessel gives = shapes::outcome(&mut *rows, &mut *links, &mut *code, result, span)?;
    return Some(slots::call(&mut *code, span, mir::CALL_RITE, number, gives, &arguments));
}

rite builtin_intrinsic(name: int) -> int {
    if name == names::PRINTLN {
        return mir::RT_PRINTLN;
    } else if name == names::EPRINTLN {
        return mir::RT_EPRINTLN;
    } else if name == names::PRINT {
        return mir::RT_PRINT;
    } else if name == names::DISPLAY {
        return mir::RT_DISPLAY;
    } else if name == names::ERR {
        return mir::RT_RESULT_ERR;
    } else if name == names::READ_TO_STRING {
        return mir::RT_READ_TO_STRING;
    } else if name == names::READ_LINE {
        return mir::RT_READ_LINE;
    } else if name == names::READ_ALL {
        return mir::RT_READ_ALL;
    } else if name == names::ARGS {
        return mir::RT_ARGS;
    } else if name == names::FROM_BYTES {
        return mir::RT_STR_FROM_BYTES;
    } else if name == names::WRITE {
        return mir::RT_WRITE;
    } else if name == names::WRITE_BYTES {
        return mir::RT_WRITE_BYTES;
    } else if name == names::READ_BYTES {
        return mir::RT_READ_BYTES;
    } else if name == names::ASSERT_EQ {
        return mir::RT_ASSERT_EQ;
    } else if name == names::MAP_NEW {
        return mir::RT_MAP_NEW;
    } else if name == names::SET_NEW {
        return mir::RT_SET_NEW;
    } else if name == names::QUEUE_NEW {
        return mir::RT_QUEUE_NEW;
    }
    return mir::NONE;
}

rite builtin_call(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, name: int, span: int) -> Option[int] {
    if name == names::PANIC {
        return panic_call(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if name == names::FORMAT {
        return format(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    } else if name == names::OK {
        return wrap(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, mir::RT_RESULT_OK, tissues::RESULT, span);
    } else if name == names::SOME {
        return wrap(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, mir::RT_OPTION_SOME, tissues::OPTION, span);
    }
    vessel mut target = builtin_intrinsic(name);
    if name == names::VEC_NEW {
        target = vector_intrinsic(tissues::element(collection(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?), NEW);
    } else if target == mir::NONE {
        return mir::fail(&mut *code, span, unsupported::BUILTIN, 0);
    }
    vessel mut arguments = Vec::new();
    if target <= mir::RT_PRINT || target == mir::RT_DISPLAY {
        for i in 1..nodes[node + tree::COUNT] {
            vessel shown = shown_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, i), target, span)?;
            arguments.push(shown);
        }
    } else {
        required_from(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, 1, span, &mut arguments)?;
    }
    // The runtime appends to the vector itself, so it gets what the reference names.
    if target == mir::RT_READ_BYTES {
        vessel found = slots::tissue_of(&*code, arguments[1]);
        arguments[1] = slots::make(&mut *code, span, mir::LOAD_REF, tissues::referent(found), arguments[1], mir::NONE);
    }
    vessel gives = outcome(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    return Some(slots::call(&mut *code, span, mir::CALL, target, gives, &arguments));
}

// Only `println` has a form for each tissue that has a text.
rite shown_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, target: int, span: int) -> Option[int] {
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    if rows[ty] == types::VOID {
        return mir::fail(&mut *code, span, unsupported::VOID_TEXT, 0);
    }
    vessel found = shapes::scalar(&*rows, &mut *code, ty, span)?;
    if tissues::is_owner(found) && tissues::owned_value(found) == tissues::STR {
        return read_owned(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
    }
    vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    if (target == mir::RT_EPRINTLN || target == mir::RT_PRINT) && found != tissues::STR {
        return Some(slots::intrinsic(&mut *code, span, mir::RT_DISPLAY, tissues::STR, value, 0, 0));
    }
    return Some(value);
}

rite panic_call(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel mut message = mir::NONE;
    if nodes[node + tree::COUNT] == 2 {
        message = expression(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 1), span)?;
    } else {
        message = format(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    }
    if message != mir::NONE {
        mir::finish(&mut *code, mir::PANIC, message, mir::NONE, mir::NONE);
    }
    return Some(mir::NONE);
}

/* ------------------------------------------------------------------------- formats */

// A part of a template between two placeholders, as a text.
rite template_part(code: &mut Vec[int], rows: &Vec[int], parts: int, index: int, span: int) -> int {
    vessel start = rows[parts + index * 2];
    vessel end = rows[parts + index * 2 + 1];
    return slots::string(&mut *code, span, mir::TEMPLATE, rows[rows[span + arena::PLACE] + arena::ID], start, end);
}

rite push_part(code: &mut Vec[int], rows: &Vec[int], parts: int, index: int, pieces: int, span: int) {
    if rows[parts + index * 2] != rows[parts + index * 2 + 1] {
        vessel piece = template_part(&mut *code, rows, parts, index, span);
        slots::intrinsic(&mut *code, span, mir::RT_STR_VEC_PUSH, tissues::NOTHING, pieces, piece, 0);
    }
}

rite format(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel parts = facts::note(&*rows, child(nodes, node, 1), facts::TARGET);
    vessel count = nodes[node + tree::COUNT] - 2;
    if count == 0 {
        return Some(template_part(&mut *code, &*rows, parts, 0, span));
    }
    vessel pieces = slots::intrinsic(&mut *code, span, mir::RT_STR_VEC_NEW, tissues::VECTOR + tissues::STR, 0, 0, 0);
    for i in 0..count {
        push_part(&mut *code, &*rows, parts, i, pieces, span);
        vessel value = expression(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, i + 2), span)?;
        if value == mir::NONE {
            if is_ended(&*code) {
                return Some(mir::NONE);
            }
            return mir::fail(&mut *code, span, unsupported::FORMAT_VALUE, 0);
        }
        vessel shown = slots::intrinsic(&mut *code, span, mir::RT_DISPLAY, tissues::STR, value, 0, 0);
        slots::intrinsic(&mut *code, span, mir::RT_STR_VEC_PUSH, tissues::NOTHING, pieces, shown, 0);
    }
    push_part(&mut *code, &*rows, parts, count, pieces, span);
    return Some(slots::intrinsic(&mut *code, span, mir::RT_FORMAT_JOIN, tissues::STR, pieces, 0, 0));
}

/* ----------------------------------------------------------------------- instances */

// Whether a rite needs an instance for its types or its callbacks.
rite specializes(rows: &Vec[int], code: &mut Vec[int], symbol: int, span: int) -> Option[bool] {
    vessel signature = rows[symbol + arena::TYPE];
    if signature == types::NONE || rows[signature] != types::FUNCTION {
        mir::fail(&mut *code, span, unsupported::NO_SYMBOL_TYPE, 0)?;
    }
    if facts::generic_count(rows, symbol) > 0 {
        return Some(true);
    }
    for i in 0..rows[signature + types::COUNT] - 1 {
        if rows[rows[signature + types::PARTS + i]] == types::FUNCTION {
            return Some(true);
        }
    }
    return Some(false);
}

rite add_instance(code: &mut Vec[int], source: int, number: int, witness: int, callbacks: &Vec[int], swaps: &Vec[int]) -> int {
    vessel row = mir::add(&mut *code, shapes::DETAILS);
    code[row + shapes::SOURCE] = source;
    code[row + shapes::NUMBER] = number;
    code[row + shapes::WITNESS] = witness;
    code[row + shapes::CALLBACK_COUNT] = callbacks.len();
    code[row + shapes::SWAP_COUNT] = swaps.len() / 2;
    for i in 0..callbacks.len() {
        code.push(callbacks[i]);
    }
    for i in 0..swaps.len() {
        code.push(swaps[i]);
    }
    return row;
}

rite has_callbacks(code: &Vec[int], row: int, callbacks: &Vec[int]) -> bool {
    if code[row + shapes::CALLBACK_COUNT] != callbacks.len() {
        return false;
    }
    for i in 0..callbacks.len() {
        if code[row + shapes::DETAILS + i] != callbacks[i] {
            return false;
        }
    }
    return true;
}

// Whether an instance with these callbacks also has these types.
rite has_types(code: &Vec[int], row: int, witness: int, callbacks: &Vec[int], swaps: &Vec[int]) -> bool {
    if code[row + shapes::WITNESS] != witness || code[row + shapes::SWAP_COUNT] * 2 != swaps.len() {
        return false;
    }
    vessel first = row + shapes::DETAILS + callbacks.len();
    for i in 0..swaps.len() {
        if code[first + i] != swaps[i] {
            return false;
        }
    }
    return true;
}

// A generic rite that leads back to itself with new types would need instances without
// end. These limits are far above what other programs need. The second is for one rite
// with the same callbacks.
fossil MAX_TYPE_PARTS: int = 256;
fossil MAX_INSTANCES: int = 1024;

// The number of a rite with these callbacks and types. The first request adds it.
rite request(rows: &Vec[int], links: &mut Map[int, int], code: &mut Vec[int], source: int, callbacks: &Vec[int], swaps: &Vec[int], span: int) -> Option[int] {
    vessel mut witness = arena::NONE;
    if swaps.len() > 0 {
        witness = shapes::home(rows, &*code, span);
    }
    vessel latest = arena::find(&*links, source + arena::INSTANCES_OF, 1);
    vessel mut row = latest;
    vessel mut count = 0;
    while row != mir::NONE {
        if has_callbacks(&*code, row, callbacks) {
            if has_types(&*code, row, witness, callbacks, swaps) {
                return Some(code[row + shapes::NUMBER]);
            }
            count = count + 1;
        }
        row = code[row + shapes::EARLIER];
    }
    vessel mut left = MAX_TYPE_PARTS;
    for i in 0..swaps.len() / 2 {
        if left >= 0 {
            left = shapes::spend(rows, swaps[i * 2 + 1], left);
        }
    }
    if left < 0 {
        return mir::fail(&mut *code, span, unsupported::LARGE_TYPES, rows[source + arena::NAME]);
    } else if count == MAX_INSTANCES {
        return mir::fail(&mut *code, span, unsupported::MANY_INSTANCES, rows[source + arena::NAME]);
    }
    vessel number = code[mir::FIRST_INSTANCE];
    code[mir::FIRST_INSTANCE] = number + 1;
    row = add_instance(&mut *code, source, number, witness, callbacks, swaps);
    code[row + shapes::EARLIER] = latest;
    mir::append(&mut *code, mir::INSTANCES, row);
    arena::link(&mut *links, source + arena::INSTANCES_OF, 1, row);
    return Some(number);
}

// The rite that an argument names for a parameter that is called.
rite rite_argument(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    if nodes[node] == tree::IDENT {
        vessel name = project::name(tokens, nodes, node);
        if slots::find(&*links, name) != mir::NONE {
            return mir::fail(&mut *code, span, unsupported::CALLBACK, 0);
        }
        vessel number = callback(&*code, name);
        if number != -1 {
            return Some(number);
        }
    } else if nodes[node] != tree::PATH {
        return mir::fail(&mut *code, span, unsupported::CALLBACK, 0);
    }
    vessel target = facts::target(tokens, &*rows, &*links, nodes[node + tree::DETAIL], span);
    if target <= 0 || rows[target] != arena::SYMBOL {
        return mir::fail(&mut *code, span, unsupported::CALLBACK, 0);
    } else if specializes(&*rows, &mut *code, target, span)? {
        return mir::fail(&mut *code, span, unsupported::CONCRETE_CALLBACK, 0);
    }
    return Some(rows[target + arena::SYMBOL_ID]);
}

// A reference to an owner cannot stand for a reference to what it owns.
rite check_borrows(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], signature: int, node: int, span: int) -> Option[int] {
    for i in 0..rows[signature + types::COUNT] - 1 {
        vessel parameter = rows[signature + types::PARTS + i];
        if i + 1 < nodes[node + tree::COUNT] && shapes::is_exclusive(&*rows, parameter) {
            vessel found = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, i + 1), span)?;
            vessel wanted = rows[rows[parameter + types::PARTS]];
            if shapes::is_exclusive(&*rows, found) && rows[rows[found + types::PARTS]] == types::OWNED && wanted != types::OWNED && wanted != types::PARAMETER {
                return mir::fail(&mut *code, span, unsupported::OWNER_BORROW, 0);
            }
        }
    }
    return Some(mir::NONE);
}

// The number of the rite that a call leads to, and the values that it takes.
rite rite_instance(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], symbol: int, node: int, result: int, span: int, arguments: &mut Vec[int]) -> Option[int] {
    vessel signature = rows[symbol + arena::TYPE];
    check_borrows(tokens, nodes, &mut *rows, &mut *links, &mut *code, signature, node, span)?;
    if !specializes(&*rows, &mut *code, symbol, span)? {
        required_from(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, 1, span, &mut *arguments)?;
        return Some(rows[symbol + arena::SYMBOL_ID]);
    }
    vessel last = rows[signature + types::COUNT] - 1;
    vessel mut callbacks = Vec::new();
    vessel mut swaps = Vec::new();
    vessel mut values = Vec::new();
    shapes::collect(&*rows, rows[signature + types::PARTS + last], result, &mut swaps);
    for i in 0..last {
        if i + 1 < nodes[node + tree::COUNT] {
            vessel argument = child(nodes, node, i + 1);
            vessel parameter = rows[signature + types::PARTS + i];
            vessel actual = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, argument, span)?;
            shapes::collect(&*rows, parameter, actual, &mut swaps);
            if rows[parameter] == types::FUNCTION {
                vessel number = rite_argument(tokens, nodes, &mut *rows, &mut *links, &mut *code, argument, span)?;
                callbacks.push(number);
            } else {
                values.push(argument);
            }
        }
    }
    // The instance comes before those that the arguments need.
    vessel number = request(&*rows, &mut *links, &mut *code, symbol, &callbacks, &swaps, span)?;
    for i in 0..values.len() {
        vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, values[i], span)?;
        arguments.push(value);
    }
    return Some(number);
}

// The number of a method for the types of its receiver and its arguments.
rite method_instance(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], method: int, actual: int, node: int, span: int) -> Option[int] {
    vessel signature = rows[method + bounds::SIGNATURE];
    vessel mut swaps = Vec::new();
    vessel receiver = facts::beneath(&*rows, rows[signature + types::PARTS]);
    shapes::collect(&*rows, receiver, facts::beneath(&*rows, actual), &mut swaps);
    if node != tree::NONE {
        for i in 1..rows[signature + types::COUNT] - 1 {
            if i < nodes[node + tree::COUNT] {
                vessel found = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, i), span)?;
                shapes::collect(&*rows, rows[signature + types::PARTS + i], found, &mut swaps);
            }
        }
    }
    vessel callbacks = Vec::new();
    return request(&*rows, &mut *links, &mut *code, method, &callbacks, &swaps, span);
}

// The method that a bound leads to for this receiver.
rite witness_method(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, bound: int, actual: int, span: int) -> Option[int] {
    vessel mut arguments = facts::parts_of(&*rows, bound);
    for i in 0..arguments.len() {
        arguments[i] = concrete(&mut *rows, &mut *links, &*code, arguments[i], span);
    }
    vessel graft_symbol = rows[bound + types::DETAIL];
    vessel wanted = types::make(&mut *rows, &mut *links, types::GRAFT_BOUND, graft_symbol, 0, &arguments);
    vessel home = shapes::home(&*rows, &*code, span);
    vessel implementation = shapes::witness(&*rows, &*links, wanted, facts::beneath(&*rows, actual), home);
    vessel mut method = arena::NONE;
    if implementation != arena::NONE {
        method = arena::find(&*links, implementation + bounds::METHODS_OF, project::name(tokens, nodes, node));
    }
    if method == arena::NONE {
        return mir::fail(&mut *code, span, unsupported::UNIQUE_WITNESS, 0);
    }
    return Some(method);
}

rite method_call(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel receiver = child(nodes, node, 0);
    vessel actual = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, receiver, span)?;
    vessel mut method = facts::note(&*rows, node, facts::TARGET);
    vessel bound = facts::note(&*rows, node, facts::GRAFT);
    if bound != arena::NONE {
        method = witness_method(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, bound, actual, span)?;
    }
    if rows[method + bounds::METHOD_NUMBER] == 0 {
        return mir::fail(&mut *code, span, unsupported::WITNESS, 0);
    }
    vessel number = method_instance(tokens, nodes, &mut *rows, &mut *links, &mut *code, method, actual, node, span)?;
    vessel expected = rows[rows[method + bounds::SIGNATURE] + types::PARTS];
    vessel gives = outcome(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    vessel mut arguments = Vec::new();
    vessel mut value = mir::NONE;
    if shapes::is_exclusive(&*rows, expected) && !shapes::is_exclusive(&*rows, actual) {
        value = borrow(tokens, nodes, &mut *rows, &mut *links, &mut *code, receiver, span)?;
    } else if shapes::is_shared(&*rows, expected) {
        value = dereference(tokens, nodes, &mut *rows, &mut *links, &mut *code, receiver, span)?;
    } else {
        value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, receiver, span)?;
    }
    arguments.push(value);
    required_from(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, 1, span, &mut arguments)?;
    return Some(slots::call(&mut *code, span, mir::CALL_RITE, number, gives, &arguments));
}

/* ------------------------------------------------------------------------- results */

// A value that a record, an `Option` or a `Result` can hold.
rite payload_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    shapes::payload(&*rows, &mut *code, ty, span)?;
    return operand(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span);
}

rite wrap(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, target: int, gives: int, span: int) -> Option[int] {
    if nodes[node + tree::COUNT] != 2 {
        return mir::fail(&mut *code, span, unsupported::ONE_ARGUMENT, 0);
    }
    vessel value = payload_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 1), span)?;
    if value == mir::NONE {
        return Some(mir::NONE);
    }
    return Some(slots::intrinsic(&mut *code, span, target, gives, value, 0, 0));
}

// Go on where a test is true. The result is the block where it is not.
rite check_variant(code: &mut Vec[int], test: int, value: int, span: int) -> int {
    vessel found = slots::intrinsic(&mut *code, span, test, tissues::BOOL, value, 0, 0);
    vessel yes = mir::add_block(&mut *code);
    vessel no = mir::add_block(&mut *code);
    mir::finish(&mut *code, mir::BRANCH, found, yes, no);
    code[mir::CURRENT] = yes;
    return no;
}

rite propagate(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel inner = child(nodes, node, 0);
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, span)?;
    vessel mut test = mir::RT_RESULT_IS_OK;
    vessel mut take = mir::RT_RESULT_PAYLOAD;
    if rows[ty] == types::OPTION {
        test = mir::RT_OPTION_IS_SOME;
        take = mir::RT_OPTION_PAYLOAD;
    } else if rows[ty] != types::RESULT {
        return mir::fail(&mut *code, span, unsupported::PROPAGATION, 0);
    }
    vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, span)?;
    vessel no = check_variant(&mut *code, test, value, span);
    mir::end_block(&mut *code, no, mir::RETURN, value, mir::NONE, mir::NONE);
    vessel result = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    if rows[result] == types::VOID {
        return Some(mir::NONE);
    }
    vessel gives = shapes::payload(&*rows, &mut *code, result, span)?;
    return Some(slots::intrinsic(&mut *code, span, take, gives, value, 0, 0));
}

/* ------------------------------------------------------------------------- records */

rite pack(code: &mut Vec[int], found: &Vec[int], is_local: bool, span: int) -> int {
    vessel mut holds = tissues::RECORD;
    if is_local {
        holds = tissues::LOCAL_RECORD;
    }
    for i in 0..found.len() {
        if code[found[i] + mir::KIND] == mir::TEMP && tissues::is_reference(slots::tissue_of(&*code, found[i])) {
            holds = tissues::LOCAL_RECORD;
        }
    }
    vessel count = mir::constant(&mut *code, mir::INT, found.len());
    vessel made = slots::intrinsic(&mut *code, span, mir::RT_RECORD_NEW, holds, count, 0, 0);
    for i in 0..found.len() {
        vessel index = mir::constant(&mut *code, mir::INT, i);
        slots::intrinsic(&mut *code, span, mir::RT_RECORD_SET, tissues::NOTHING, made, index, found[i]);
    }
    return made;
}

rite take(code: &mut Vec[int], source: int, index: int, gives: int, span: int) -> int {
    vessel number = mir::constant(&mut *code, mir::INT, index);
    return slots::intrinsic(&mut *code, span, mir::RT_RECORD_GET, gives, source, number, 0);
}

// The variant of an enum, with the children from this one on as its payload.
rite variant(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, first: int, ordinal: int, span: int) -> Option[int] {
    vessel mut found = Vec::new();
    found.push(mir::constant(&mut *code, mir::INT, ordinal));
    for i in first..nodes[node + tree::COUNT] {
        vessel value = payload_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, i), span)?;
        if value == mir::NONE {
            return Some(mir::NONE);
        }
        found.push(value);
    }
    return Some(pack(&mut *code, &found, false, span));
}

rite place_of(fields: &Vec[int], name: int) -> int {
    for i in 0..fields.len() / 2 {
        if fields[i * 2] == name {
            return i;
        }
    }
    return -1;
}

rite record(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    vessel mut fields = Vec::new();
    vessel count = shapes::record_fields(&mut *rows, &mut *links, &mut *code, ty, span, &mut fields)?;
    vessel mut found = Vec::new();
    for _ in 0..count {
        found.push(mir::NONE);
    }
    for i in 0..nodes[node + tree::COUNT] {
        vessel written = child(nodes, node, i);
        vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, written, 0), span)?;
        vessel at = place_of(&fields, project::name(tokens, nodes, written));
        if at == -1 {
            return mir::fail(&mut *code, span, unsupported::NO_FIELD, 0);
        }
        found[at] = value;
    }
    for i in 0..count {
        if found[i] == mir::NONE {
            return mir::fail(&mut *code, span, unsupported::NO_FIELD, 0);
        }
    }
    return Some(pack(&mut *code, &found, false, span));
}

rite tuple(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel count = nodes[node + tree::COUNT];
    if count == 0 {
        return Some(mir::NONE);
    }
    vessel mut found = Vec::new();
    for i in 0..count {
        vessel item = child(nodes, node, i);
        vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, item, span)?;
        vessel mut value = mir::NONE;
        if shapes::is_exclusive(&*rows, ty) {
            value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, item, span)?;
        } else {
            value = payload_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, item, span)?;
        }
        if value == mir::NONE {
            return Some(mir::NONE);
        }
        found.push(value);
    }
    return Some(pack(&mut *code, &found, false, span));
}

rite take_field(rows: &Vec[int], code: &mut Vec[int], fields: &Vec[int], source: int, name: int, span: int) -> Option[int] {
    vessel at = place_of(fields, name);
    if at == -1 {
        return mir::fail(&mut *code, span, unsupported::NO_FIELD, 0);
    }
    vessel gives = shapes::field(rows, &mut *code, fields[at * 2 + 1], span)?;
    return Some(take(&mut *code, source, at, gives, span));
}

rite record_field(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel base = child(nodes, node, 0);
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?;
    vessel mut fields = Vec::new();
    shapes::record_fields(&mut *rows, &mut *links, &mut *code, ty, span, &mut fields)?;
    vessel mut source = mir::NONE;
    if owned_receiver(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)? == tissues::RECORD {
        source = read_owned(tokens, nodes, &mut *rows, &mut *links, &mut *code, below_star(tokens, nodes, base), span)?;
    } else {
        source = dereference(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?;
    }
    return take_field(&*rows, &mut *code, &fields, source, project::name(tokens, nodes, node), span);
}

// A record does not change: another one with the new field takes its place.
rite replace_field(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], base: int, name: int, value: int, span: int) -> Option[int] {
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?;
    vessel found = shapes::scalar(&*rows, &mut *code, ty, span)?;
    vessel is_through = tissues::is_reference(found) && tissues::referent(found) == tissues::RECORD;
    vessel mut fields = Vec::new();
    vessel count = shapes::record_fields(&mut *rows, &mut *links, &mut *code, ty, span, &mut fields)?;
    vessel is_owned = owned_receiver(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)? == tissues::RECORD;
    vessel owner_node = below_star(tokens, nodes, base);
    vessel mut owner = mir::NONE;
    if is_owned {
        owner = read_owned(tokens, nodes, &mut *rows, &mut *links, &mut *code, owner_node, span)?;
    } else {
        owner = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?;
    }
    vessel mut old = owner;
    if is_through {
        old = slots::make(&mut *code, span, mir::LOAD_REF, tissues::RECORD, owner, mir::NONE);
    }
    if place_of(&fields, name) == -1 {
        return mir::fail(&mut *code, span, unsupported::NO_FIELD, 0);
    }
    vessel mut parts = Vec::new();
    for i in 0..count {
        if fields[i * 2] == name {
            parts.push(value);
        } else {
            vessel kept = take_field(&*rows, &mut *code, &fields, old, fields[i * 2], span)?;
            parts.push(kept);
        }
    }
    vessel updated = pack(&mut *code, &parts, false, span);
    if is_through {
        mir::emit(&mut *code, span, mir::STORE_REF, mir::NONE, owner, updated);
        return Some(mir::NONE);
    } else if is_owned {
        vessel holder = tissues::owner_of(tissues::RECORD);
        vessel replacement = allocate(&mut *code, holder, updated, span)?;
        return assign(tokens, nodes, &mut *rows, &mut *links, &mut *code, owner_node, replacement, span);
    }
    return assign(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, updated, span);
}

/* --------------------------------------------------------------------- collections */

// The operation that makes a vector, before the ones on an owned vector.
fossil NEW: int = 0;

rite vector_intrinsic(item: int, operation: int) -> int {
    if item == tissues::INT {
        return match operation {
            0 => mir::RT_VEC_NEW,
            1 => mir::RT_LEN,
            2 => mir::RT_INDEX,
            3 => mir::RT_VEC_GET,
            4 => mir::RT_VEC_PUSH,
            5 => mir::RT_VEC_POP,
            _ => mir::RT_VEC_SET,
        };
    }
    vessel place = match operation {
        0 => 0,
        1 => 4,
        2 => 5,
        3 => 2,
        4 => 1,
        5 => 3,
        _ => 6,
    };
    if item == tissues::STR {
        return mir::RT_STR_VEC_NEW + place;
    }
    return mir::RT_TYPED_VEC_NEW + place;
}

// How a vector is held, below a reference to it.
rite collection(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel mut found = held(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    if tissues::is_reference(found) {
        found = tissues::referent(found);
    }
    if !tissues::is_vector(found) {
        return mir::fail(&mut *code, span, unsupported::NOT_COLLECTION, 0);
    }
    return Some(found);
}

rite array(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    if held(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)? == tissues::LOCAL_RECORD {
        vessel mut found = Vec::new();
        required_from(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, 0, span, &mut found)?;
        return Some(pack(&mut *code, &found, true, span));
    }
    vessel holds = collection(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, span)?;
    vessel item = tissues::element(holds);
    vessel made = slots::intrinsic(&mut *code, span, vector_intrinsic(item, NEW), holds, 0, 0, 0);
    for i in 0..nodes[node + tree::COUNT] {
        vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, i), span)?;
        slots::intrinsic(&mut *code, span, vector_intrinsic(item, mir::VEC_OP_PUSH), tissues::NOTHING, made, value, 0);
    }
    return Some(made);
}

// What an operation on a vector gives, where `item` is an element that comes out.
rite vector_result(item: int, operation: int) -> int {
    if operation == mir::VEC_OP_LEN {
        return tissues::INT;
    } else if operation == mir::VEC_OP_INDEX {
        return item;
    } else if operation == mir::VEC_OP_GET || operation == mir::VEC_OP_POP {
        return tissues::OPTION;
    }
    return tissues::NOTHING;
}

// An operation on an owned vector takes the children from this one on.
rite owned_vector(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], receiver: int, node: int, holds: int, operation: int, span: int) -> Option[int] {
    vessel place = owner_place(tokens, nodes, &mut *rows, &mut *links, &mut *code, below_star(tokens, nodes, receiver), span)?;
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, receiver, span)?;
    vessel item = shapes::element(&*rows, &mut *code, ty, holds, span)?;
    vessel gives = vector_result(item, operation);
    vessel mut out = mir::NONE;
    if gives != tissues::NOTHING {
        out = slots::temp(&mut *code, gives);
    }
    vessel mut arguments = Vec::new();
    required_from(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, 1, span, &mut arguments)?;
    emit_owned(&mut *code, span, mir::OWNED_VECTOR, out, place, operation, &arguments);
    return Some(out);
}

rite emit_owned(code: &mut Vec[int], span: int, sort: int, out: int, place: int, operation: int, arguments: &Vec[int]) {
    vessel row = mir::emit(&mut *code, span, sort, out, place, operation);
    for i in 0..arguments.len() {
        mir::add_value(&mut *code, row, arguments[i]);
    }
}

rite check_index(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], index: int, span: int) -> Option[int] {
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, index, span)?;
    if !shapes::is_integer(&*rows, ty) {
        return mir::fail(&mut *code, span, unsupported::INDEX, 0);
    }
    return Some(ty);
}

rite element(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel base = child(nodes, node, 0);
    vessel index = child(nodes, node, 1);
    vessel owned = owned_receiver(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?;
    if tissues::is_vector(owned) {
        return owned_vector(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, node, owned, mir::VEC_OP_INDEX, span);
    }
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?;
    if rows[ty] == types::ARRAY && shapes::is_exclusive(&*rows, rows[ty + types::PARTS]) {
        vessel gives = shapes::scalar(&*rows, &mut *code, rows[ty + types::PARTS], span)?;
        vessel source = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?;
        vessel at = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, index, span)?;
        return Some(slots::intrinsic(&mut *code, span, mir::RT_RECORD_GET, gives, source, at, 0));
    }
    vessel holds = collection(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?;
    check_index(tokens, nodes, &mut *rows, &mut *links, &mut *code, index, span)?;
    vessel source = dereference(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?;
    vessel at = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, index, span)?;
    vessel gives = shapes::element(&*rows, &mut *code, ty, holds, span)?;
    return Some(slots::intrinsic(&mut *code, span, vector_intrinsic(tissues::element(holds), mir::VEC_OP_INDEX), gives, source, at, 0));
}

rite replace_element(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], base: int, index: int, value: int, span: int) -> Option[int] {
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?;
    if rows[facts::beneath(&*rows, ty)] != types::VEC {
        return replace_slot(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, index, value, ty, span);
    }
    check_index(tokens, nodes, &mut *rows, &mut *links, &mut *code, index, span)?;
    vessel owned = owned_receiver(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?;
    if tissues::is_vector(owned) {
        vessel place = owner_place(tokens, nodes, &mut *rows, &mut *links, &mut *code, below_star(tokens, nodes, base), span)?;
        vessel mut arguments = Vec::new();
        vessel at = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, index, span)?;
        arguments.push(at);
        arguments.push(value);
        emit_owned(&mut *code, span, mir::OWNED_VECTOR, mir::NONE, place, mir::VEC_OP_SET, &arguments);
        return Some(mir::NONE);
    }
    vessel item = tissues::element(collection(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?);
    vessel source = dereference(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?;
    vessel at = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, index, span)?;
    return Some(slots::intrinsic(&mut *code, span, vector_intrinsic(item, mir::VEC_OP_SET), tissues::NOTHING, source, at, value));
}

fossil MAX_SLOTS: int = 4096;

// An array of references is a record: another one takes its place.
rite replace_slot(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], base: int, index: int, value: int, ty: int, span: int) -> Option[int] {
    if rows[ty] != types::ARRAY || nodes[index] != tree::INT {
        return mir::fail(&mut *code, span, unsupported::SLOT, 0);
    }
    vessel item = rows[ty + types::PARTS];
    if !shapes::is_exclusive(&*rows, item) {
        return mir::fail(&mut *code, span, unsupported::REFERENCE_SLOT, 0);
    }
    vessel at = integer_of(&*rows, index);
    vessel count = rows[ty + types::DETAIL];
    if at < 0 || at >= count {
        return mir::fail(&mut *code, span, unsupported::BOUNDS, 0);
    } else if count > MAX_SLOTS {
        return mir::fail(&mut *code, span, unsupported::LARGE_ARRAY, 0);
    }
    vessel gives = shapes::scalar(&*rows, &mut *code, item, span)?;
    vessel old = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, span)?;
    vessel mut parts = Vec::new();
    for i in 0..count {
        if i == at {
            parts.push(value);
        } else {
            parts.push(take(&mut *code, old, i, gives, span));
        }
    }
    vessel updated = pack(&mut *code, &parts, false, span);
    return assign(tokens, nodes, &mut *rows, &mut *links, &mut *code, base, updated, span);
}

rite vector_operation(name: int, count: int) -> int {
    if name == names::PUSH && count == 1 {
        return mir::VEC_OP_PUSH;
    } else if name == names::GET && count == 1 {
        return mir::VEC_OP_GET;
    } else if name == names::POP && count == 0 {
        return mir::VEC_OP_POP;
    } else if (name == names::LEN || name == names::IS_EMPTY) && count == 0 {
        return mir::VEC_OP_LEN;
    }
    return mir::NONE;
}

// The intrinsic of a method of a map, a set, a queue or a text, and what it gives. The
// intrinsic is `NONE` when there is no such method.
rite method_intrinsic(holds: int, name: int, count: int) -> (int, int) {
    vessel is_length = (name == names::LEN || name == names::IS_EMPTY) && count == 0;
    if tissues::is_map(holds) {
        if is_length {
            return (mir::RT_MAP_LEN, tissues::INT);
        } else if name == names::INSERT && count == 2 {
            return (mir::RT_MAP_INSERT, tissues::NOTHING);
        } else if name == names::GET && count == 1 {
            return (mir::RT_MAP_GET, tissues::OPTION);
        }
    } else if tissues::is_set(holds) {
        if is_length {
            return (mir::RT_SET_LEN, tissues::INT);
        } else if name == names::INSERT && count == 1 {
            return (mir::RT_SET_INSERT, tissues::BOOL);
        } else if name == names::CONTAINS && count == 1 {
            return (mir::RT_SET_CONTAINS, tissues::BOOL);
        }
    } else if tissues::is_queue(holds) {
        if is_length {
            return (mir::RT_QUEUE_LEN, tissues::INT);
        } else if name == names::PUSH && count == 1 {
            return (mir::RT_QUEUE_PUSH, tissues::NOTHING);
        } else if name == names::POP && count == 0 {
            return (mir::RT_QUEUE_POP, tissues::OPTION);
        } else if name == names::PEEK && count == 0 {
            return (mir::RT_QUEUE_PEEK, tissues::OPTION);
        }
    } else if holds == tissues::STR {
        if is_length {
            return (mir::RT_STR_LEN, tissues::INT);
        } else if name == names::UPPERCASE && count == 0 {
            return (mir::RT_STR_UPPERCASE, tissues::STR);
        } else if name == names::TRIM && count == 0 {
            return (mir::RT_STR_TRIM, tissues::STR);
        } else if name == names::SLICE && count == 2 {
            return (mir::RT_STR_SLICE, tissues::OPTION);
        } else if name == names::BYTE_AT && count == 1 {
            return (mir::RT_STR_BYTE_AT, tissues::OPTION);
        } else if name == names::PARSE && count == 0 {
            return (mir::RT_STR_PARSE, tissues::OPTION);
        } else if name == names::SPLIT && count == 1 {
            return (mir::RT_STR_SPLIT, tissues::VECTOR + tissues::STR);
        }
    }
    return (mir::NONE, tissues::NOTHING);
}

// `is_empty` compares the length with zero.
rite length_or_empty(code: &mut Vec[int], name: int, value: int, span: int) -> int {
    if name != names::IS_EMPTY {
        return value;
    }
    vessel zero = mir::constant(&mut *code, mir::INT, 0);
    return slots::binary(&mut *code, span, mir::EQ, tissues::BOOL, value, zero);
}

// The operation of a method that turns a number into another kind, and what that gives.
rite conversion_of(holds: int, name: int, count: int) -> (int, int) {
    if count != 0 {
        return (mir::NONE, tissues::NOTHING);
    }
    if holds == tissues::INT && name == names::TO_FLOAT {
        return (mir::TO_FLOAT, tissues::FLOAT);
    } else if holds == tissues::FLOAT && name == names::TO_INT {
        return (mir::TO_INT, tissues::INT);
    }
    return (mir::NONE, tissues::NOTHING);
}

rite collection_method(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel receiver = child(nodes, node, 0);
    vessel name = project::name(tokens, nodes, node);
    vessel count = nodes[node + tree::COUNT] - 1;
    vessel owned = owned_receiver(tokens, nodes, &mut *rows, &mut *links, &mut *code, receiver, span)?;
    if tissues::is_vector(owned) {
        vessel operation = vector_operation(name, count);
        if operation == mir::NONE {
            return mir::fail(&mut *code, span, unsupported::OWNED_METHOD, 0);
        }
        vessel value = owned_vector(tokens, nodes, &mut *rows, &mut *links, &mut *code, receiver, node, owned, operation, span)?;
        return Some(length_or_empty(&mut *code, name, value, span));
    }
    vessel mut ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, receiver, span)?;
    if rows[ty] == types::REF {
        ty = rows[ty + types::PARTS];
    }
    vessel mut holds = shapes::scalar(&*rows, &mut *code, ty, span)?;
    if tissues::is_owner(holds) {
        holds = tissues::owned_value(holds);
    }
    vessel (conversion, converted) = conversion_of(holds, name, count);
    if conversion != mir::NONE {
        vessel mut input = mir::NONE;
        if owned != tissues::NOTHING {
            vessel place = owner_place(tokens, nodes, &mut *rows, &mut *links, &mut *code, below_star(tokens, nodes, receiver), span)?;
            input = slots::make(&mut *code, span, mir::READ_OWNED, owned, place, mir::NONE);
        } else {
            input = dereference(tokens, nodes, &mut *rows, &mut *links, &mut *code, receiver, span)?;
        }
        return Some(slots::make(&mut *code, span, mir::UNARY, converted, conversion, input));
    }
    vessel mut (target, gives) = method_intrinsic(holds, name, count);
    if tissues::is_vector(holds) {
        vessel operation = vector_operation(name, count);
        if operation != mir::NONE {
            target = vector_intrinsic(tissues::element(holds), operation);
            gives = vector_result(tissues::element(holds), operation);
        }
    }
    if target == mir::NONE {
        return mir::fail(&mut *code, span, unsupported::METHOD, 0);
    }
    vessel mut arguments = Vec::new();
    if owned != tissues::NOTHING && owned != tissues::STR {
        vessel place = owner_place(tokens, nodes, &mut *rows, &mut *links, &mut *code, below_star(tokens, nodes, receiver), span)?;
        required_from(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, 1, span, &mut arguments)?;
        vessel mut out = mir::NONE;
        if gives != tissues::NOTHING {
            out = slots::temp(&mut *code, gives);
        }
        emit_owned(&mut *code, span, mir::OWNED_COLLECTION, out, place, target, &arguments);
        return Some(length_or_empty(&mut *code, name, out, span));
    }
    vessel found = held(tokens, nodes, &mut *rows, &mut *links, &mut *code, receiver, span)?;
    vessel mut source = mir::NONE;
    if tissues::is_owner(found) && tissues::owned_value(found) == tissues::STR {
        source = read_owned(tokens, nodes, &mut *rows, &mut *links, &mut *code, receiver, span)?;
    } else {
        source = dereference(tokens, nodes, &mut *rows, &mut *links, &mut *code, receiver, span)?;
    }
    arguments.push(source);
    required_from(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, 1, span, &mut arguments)?;
    vessel value = slots::call(&mut *code, span, mir::CALL, target, gives, &arguments);
    return Some(length_or_empty(&mut *code, name, value, span));
}

/* ------------------------------------------------------------------------- matches */

rite is_enum(rows: &Vec[int], ty: int) -> bool {
    return rows[ty] == types::NAMED && rows[rows[ty + types::DETAIL] + arena::SORT] == tree::ENUM;
}

rite choice(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, gives: int, span: int) -> Option[int] {
    vessel scrutinee = child(nodes, node, 0);
    vessel ty = native(tokens, nodes, &mut *rows, &mut *links, &mut *code, scrutinee, span)?;
    vessel sort = rows[ty];
    if sort == types::INT || sort == types::BOOL {
        return scalar_choice(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, gives, sort == types::BOOL, span);
    } else if sort == types::NAMED {
        if !is_enum(&*rows, ty) {
            vessel mut fields = Vec::new();
            shapes::record_fields(&mut *rows, &mut *links, &mut *code, ty, span, &mut fields)?;
        }
    } else if sort != types::OPTION && sort != types::RESULT && sort != types::TUPLE && sort != types::VOID && sort != types::FLOAT && sort != types::CHAR && sort != types::STR {
        return mir::fail(&mut *code, span, unsupported::SCRUTINEE, 0);
    }
    vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, scrutinee, span)?;
    vessel output = output_slot(&mut *code, gives);
    vessel mut ends = Vec::new();
    vessel mut index = 1;
    while index < nodes[node + tree::COUNT] && !is_ended(&*code) {
        vessel arm = child(nodes, node, index);
        vessel place = facts::span_of(tokens, nodes, &mut *rows, arm);
        // The block of the next arm, once a pattern can fail.
        vessel otherwise = mir::add(&mut *code, 1);
        slots::open_names(&mut *code);
        slots::open_owners(&mut *code);
        unpack(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, arm, 0), ty, value, otherwise, place)?;
        end_arm(tokens, nodes, &mut *rows, &mut *links, &mut *code, arm, output, place, &mut ends)?;
        code[mir::CURRENT] = code[otherwise];
        index = index + 1;
    }
    if !is_ended(&*code) {
        vessel message = slots::make(&mut *code, span, mir::STRING, tissues::STR, mir::INVALID_MATCH, mir::NONE);
        mir::finish(&mut *code, mir::PANIC, message, mir::NONE, mir::NONE);
    }
    return Some(join(&mut *code, output, &ends, span));
}

// The value of an arm, after its pattern.
rite end_arm(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], arm: int, output: int, place: int, ends: &mut Vec[int]) -> Option[int] {
    vessel value = expression(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, arm, 1), place)?;
    slots::close_names(&mut *links, &mut *code);
    slots::close_owners(&mut *code, value, place);
    return end_branch(&mut *code, output, value, place, &mut *ends);
}

// The number that a literal pattern stands for.
rite pattern_number(tokens: &Vec[int], nodes: &Vec[int], rows: &Vec[int], code: &mut Vec[int], literal_node: int, fault: int, span: int) -> Option[int] {
    if nodes[literal_node] == tree::INT {
        return Some(integer_of(rows, literal_node));
    } else if nodes[literal_node] == tree::BOOL {
        if project::is_kind(tokens, nodes[literal_node + tree::DETAIL], kind::TRUE) {
            return Some(1);
        }
        return Some(0);
    } else if is_unary(tokens, nodes, literal_node, kind::MINUS) {
        vessel inner = child(nodes, literal_node, 0);
        if nodes[inner] == tree::INT && integer_of(rows, inner) != LEAST {
            return Some(0 - integer_of(rows, inner));
        }
    }
    return mir::fail(&mut *code, span, fault, 0);
}

rite place_among(keys: &Vec[int], key: int) -> bool {
    for i in 0..keys.len() {
        if keys[i] == key {
            return true;
        }
    }
    return false;
}

// A choice by an integer or a truth value is one switch.
rite scalar_choice(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, gives: int, is_bool: bool, span: int) -> Option[int] {
    vessel value = required(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, node, 0), span)?;
    vessel mut keys = Vec::new();
    vessel mut arms = Vec::new();
    vessel mut blocks = Vec::new();
    vessel mut otherwise = mir::NONE;
    vessel mut index = 1;
    while index < nodes[node + tree::COUNT] && otherwise == mir::NONE {
        vessel arm = child(nodes, node, index);
        index = index + 1;
        vessel pattern = child(nodes, arm, 0);
        vessel sort = nodes[pattern];
        vessel mut has_key = false;
        if sort == tree::LITERAL_PATTERN {
            vessel place = facts::span_of(tokens, nodes, &mut *rows, arm);
            vessel key = pattern_number(tokens, nodes, &*rows, &mut *code, child(nodes, pattern, 0), unsupported::SWITCH, place)?;
            if place_among(&keys, key) {
                continue;
            }
            keys.push(key);
            has_key = true;
        } else if sort != tree::WILDCARD && sort != tree::IDENT_PATTERN && sort != tree::BINDING {
            vessel place = facts::span_of(tokens, nodes, &mut *rows, arm);
            return mir::fail(&mut *code, place, unsupported::SCALAR_PATTERN, 0);
        }
        vessel block = mir::add_block(&mut *code);
        arms.push(arm);
        blocks.push(block);
        // The second truth value needs no test.
        if !has_key || is_bool && keys.len() == 2 {
            otherwise = block;
        }
    }
    if otherwise == mir::NONE {
        return mir::fail(&mut *code, span, unsupported::FALLBACK, 0);
    }
    vessel cases = mir::add(&mut *code, blocks.len() * 2 - 1);
    code[cases] = blocks.len() - 1;
    for i in 0..blocks.len() - 1 {
        code[cases + 1 + i * 2] = keys[i];
        code[cases + 2 + i * 2] = blocks[i];
    }
    vessel here = code[mir::CURRENT];
    code[here + mir::CASES] = cases;
    mir::finish(&mut *code, mir::SWITCH, value, otherwise, mir::NONE);
    vessel output = output_slot(&mut *code, gives);
    vessel mut ends = Vec::new();
    for i in 0..blocks.len() {
        vessel pattern = child(nodes, arms[i], 0);
        vessel place = facts::span_of(tokens, nodes, &mut *rows, arms[i]);
        code[mir::CURRENT] = blocks[i];
        slots::open_names(&mut *code);
        slots::open_owners(&mut *code);
        if nodes[pattern] == tree::IDENT_PATTERN || nodes[pattern] == tree::BINDING {
            bind_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, project::name(tokens, nodes, pattern), value, place)?;
        }
        end_arm(tokens, nodes, &mut *rows, &mut *links, &mut *code, arms[i], output, place, &mut ends)?;
    }
    return Some(join(&mut *code, output, &ends, span));
}

/* ------------------------------------------------------------------------ patterns */

// Go on where a test has this result. Every pattern of an arm fails into one block.
rite demand(code: &mut Vec[int], test: int, wanted: bool, otherwise: int) {
    vessel matched = mir::add_block(&mut *code);
    if code[otherwise] == mir::NONE {
        vessel rejected = mir::add_block(&mut *code);
        code[otherwise] = rejected;
    }
    vessel rejected = code[otherwise];
    if wanted {
        mir::finish(&mut *code, mir::BRANCH, test, matched, rejected);
    } else {
        mir::finish(&mut *code, mir::BRANCH, test, rejected, matched);
    }
    code[mir::CURRENT] = matched;
}

// Whether a pattern has nothing to look at.
rite is_blank(nodes: &Vec[int], pattern: int) -> bool {
    return nodes[pattern] == tree::WILDCARD || nodes[pattern] == tree::TUPLE_PATTERN && nodes[pattern + tree::COUNT] == 0;
}

// Test a value against a pattern, and bind the names in it.
rite unpack(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], pattern: int, ty: int, value: int, otherwise: int, span: int) -> Option[int] {
    vessel sort = nodes[pattern];
    if sort == tree::WILDCARD {
        return Some(mir::NONE);
    } else if sort == tree::IDENT_PATTERN {
        vessel target = facts::target(tokens, &*rows, &*links, nodes[pattern + tree::DETAIL], span);
        if target > 0 && rows[target] == arena::VARIANT {
            return unpack_enum(tokens, nodes, &mut *rows, &mut *links, &mut *code, pattern, target, ty, value, otherwise, span);
        } else if target == 0 - names::NOTHING && rows[ty] == types::OPTION {
            return unpack_builtin(tokens, nodes, &mut *rows, &mut *links, &mut *code, pattern, names::NOTHING, ty, value, otherwise, span);
        }
        return bind_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, project::name(tokens, nodes, pattern), value, span);
    } else if sort == tree::BINDING {
        return bind_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, project::name(tokens, nodes, pattern), value, span);
    } else if sort == tree::LITERAL_PATTERN {
        vessel expected = pattern_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, pattern, 0), span)?;
        vessel same = slots::binary(&mut *code, span, mir::EQ, tissues::BOOL, value, expected);
        demand(&mut *code, same, true, otherwise);
        return Some(mir::NONE);
    } else if sort == tree::VARIANT_PATTERN {
        vessel target = facts::target(tokens, &*rows, &*links, nodes[pattern + tree::DETAIL], span);
        if target > 0 && rows[target] == arena::VARIANT {
            return unpack_enum(tokens, nodes, &mut *rows, &mut *links, &mut *code, pattern, target, ty, value, otherwise, span);
        } else if target < 0 {
            return unpack_builtin(tokens, nodes, &mut *rows, &mut *links, &mut *code, pattern, 0 - target, ty, value, otherwise, span);
        }
        return mir::fail(&mut *code, span, unsupported::VARIANT, 0);
    } else if sort == tree::STRUCT_PATTERN {
        return unpack_record(tokens, nodes, &mut *rows, &mut *links, &mut *code, pattern, ty, value, otherwise, span);
    }
    return unpack_tuple(tokens, nodes, &mut *rows, &mut *links, &mut *code, pattern, ty, value, otherwise, span);
}

rite pattern_value(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], node: int, span: int) -> Option[int] {
    vessel sort = nodes[node];
    if sort == tree::STR || sort == tree::BOOL || sort == tree::CHAR || sort == tree::FLOAT || sort == tree::UNARY && nodes[child(nodes, node, 0)] == tree::FLOAT {
        vessel tome = rows[span + arena::PLACE];
        return fossil_value(tokens, nodes, &mut *rows, &mut *links, &mut *code, node, tome, span);
    }
    vessel number = pattern_number(tokens, nodes, &*rows, &mut *code, node, unsupported::LITERAL, span)?;
    return Some(mir::constant(&mut *code, mir::INT, number));
}

rite unpack_record(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], pattern: int, ty: int, value: int, otherwise: int, span: int) -> Option[int] {
    vessel mut fields = Vec::new();
    shapes::record_fields(&mut *rows, &mut *links, &mut *code, ty, span, &mut fields)?;
    for i in 0..nodes[pattern + tree::COUNT] {
        vessel written = child(nodes, pattern, i);
        vessel inner = child(nodes, written, 0);
        if nodes[inner] != tree::WILDCARD {
            vessel name = project::name(tokens, nodes, written);
            vessel found = take_field(&*rows, &mut *code, &fields, value, name, span)?;
            unpack(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, fields[place_of(&fields, name) * 2 + 1], found, otherwise, span)?;
        }
    }
    return Some(mir::NONE);
}

rite unpack_tuple(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], pattern: int, ty: int, value: int, otherwise: int, span: int) -> Option[int] {
    vessel count = nodes[pattern + tree::COUNT];
    if rows[ty] == types::VOID && count == 0 {
        return Some(mir::NONE);
    } else if rows[ty] != types::TUPLE {
        return mir::fail(&mut *code, span, unsupported::NOT_TUPLE, 0);
    } else if rows[ty + types::COUNT] != count {
        return mir::fail(&mut *code, span, unsupported::TUPLE_COUNT, 0);
    }
    for i in 0..count {
        vessel inner = child(nodes, pattern, i);
        if nodes[inner] != tree::WILDCARD {
            vessel item = rows[ty + types::PARTS + i];
            vessel gives = shapes::part(&*rows, &mut *code, item, span)?;
            vessel found = take(&mut *code, value, i, gives, span);
            unpack(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, item, found, otherwise, span)?;
        }
    }
    return Some(mir::NONE);
}

// The variants of `Option` and `Result`.
rite unpack_builtin(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], pattern: int, name: int, ty: int, value: int, otherwise: int, span: int) -> Option[int] {
    vessel mut count = 0;
    if nodes[pattern] == tree::VARIANT_PATTERN {
        count = nodes[pattern + tree::COUNT];
    }
    if count > 1 {
        return mir::fail(&mut *code, span, unsupported::ONE_PAYLOAD, 0);
    }
    vessel mut test = mir::RT_OPTION_IS_SOME;
    vessel mut wanted = true;
    vessel mut take_payload = mir::NONE;
    vessel mut item = types::NONE;
    if rows[ty] == types::OPTION && name == names::SOME {
        take_payload = mir::RT_OPTION_PAYLOAD;
        item = rows[ty + types::PARTS];
    } else if rows[ty] == types::OPTION && name == names::NOTHING {
        wanted = false;
    } else if rows[ty] == types::RESULT && name == names::OK {
        test = mir::RT_RESULT_IS_OK;
        take_payload = mir::RT_RESULT_PAYLOAD;
        item = rows[ty + types::PARTS];
    } else if rows[ty] == types::RESULT && name == names::ERR && holds_text(&*rows, rows[ty + types::PARTS + 1]) {
        test = mir::RT_RESULT_IS_OK;
        wanted = false;
        take_payload = mir::RT_RESULT_ERROR;
        item = rows[ty + types::PARTS + 1];
    } else {
        return mir::fail(&mut *code, span, unsupported::VARIANT, 0);
    }
    vessel found = slots::intrinsic(&mut *code, span, test, tissues::BOOL, value, 0, 0);
    demand(&mut *code, found, wanted, otherwise);
    if count == 0 || is_blank(nodes, child(nodes, pattern, 0)) {
        return Some(mir::NONE);
    } else if take_payload == mir::NONE {
        return mir::fail(&mut *code, span, unsupported::NO_PAYLOAD, 0);
    }
    vessel mut gives = tissues::STR;
    if take_payload != mir::RT_RESULT_ERROR {
        gives = shapes::payload(&*rows, &mut *code, item, span)?;
    }
    vessel inner = slots::intrinsic(&mut *code, span, take_payload, gives, value, 0, 0);
    return unpack(tokens, nodes, &mut *rows, &mut *links, &mut *code, child(nodes, pattern, 0), item, inner, otherwise, span);
}

rite holds_text(rows: &Vec[int], ty: int) -> bool {
    return rows[ty] == types::STR || rows[ty] == types::VAR;
}

rite unpack_enum(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], pattern: int, target: int, ty: int, value: int, otherwise: int, span: int) -> Option[int] {
    if rows[ty] != types::NAMED || rows[ty + types::DETAIL] != rows[target + arena::ENUM] {
        return mir::fail(&mut *code, span, unsupported::OTHER_ENUM, 0);
    }
    vessel payload = rows[target + arena::PAYLOAD];
    if payload == types::NONE {
        return mir::fail(&mut *code, span, unsupported::NO_LAYOUT, 0);
    }
    vessel arguments = facts::parts_of(&*rows, ty);
    vessel owner = rows[ty + types::DETAIL];
    vessel swaps = facts::generic_swaps(&mut *rows, &mut *links, owner, &arguments);
    vessel plain = solver::normalize(&mut *rows, &mut *links, payload);
    vessel actual = types::substitute(&mut *rows, &mut *links, plain, &swaps);
    vessel mut count = 0;
    if nodes[pattern] == tree::VARIANT_PATTERN {
        count = nodes[pattern + tree::COUNT];
    }
    if rows[actual + types::COUNT] != count {
        return mir::fail(&mut *code, span, unsupported::PAYLOAD_COUNT, 0);
    }
    vessel found = take(&mut *code, value, 0, tissues::INT, span);
    vessel ordinal = mir::constant(&mut *code, mir::INT, rows[target + arena::ORDINAL]);
    vessel same = slots::binary(&mut *code, span, mir::EQ, tissues::BOOL, found, ordinal);
    demand(&mut *code, same, true, otherwise);
    for i in 0..count {
        vessel inner = child(nodes, pattern, i);
        if !is_blank(nodes, inner) {
            vessel item = rows[actual + types::PARTS + i];
            vessel gives = shapes::payload(&*rows, &mut *code, item, span)?;
            vessel part = take(&mut *code, value, i + 1, gives, span);
            unpack(tokens, nodes, &mut *rows, &mut *links, &mut *code, inner, item, part, otherwise, span)?;
        }
    }
    return Some(mir::NONE);
}

/* --------------------------------------------------------------------------- rites */

// Lower the rite of an instance.
rite lower_rite(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], instance: int) -> Option[int] {
    vessel source = code[instance + shapes::SOURCE];
    vessel mut node = tree::NONE;
    vessel mut written = types::NONE;
    if rows[source] == arena::METHOD {
        node = rows[source + bounds::METHOD_NODE];
        written = rows[source + bounds::SIGNATURE];
    } else {
        node = rows[source + arena::NODE];
        written = rows[source + arena::TYPE];
    }
    rows[arena::HOME] = rows[source + arena::PLACE];
    vessel signature = solver::normalize(&mut *rows, &mut *links, written);
    vessel span = facts::span_of(tokens, nodes, &mut *rows, node);
    start(&mut *code, instance);
    vessel last = rows[signature + types::PARTS + rows[signature + types::COUNT] - 1];
    vessel result = concrete(&mut *rows, &mut *links, &*code, last, span);
    vessel gives = shapes::outcome(&mut *rows, &mut *links, &mut *code, result, span)?;
    vessel entry = mir::add_block(&mut *code);
    code[mir::CURRENT] = entry;
    slots::open_names(&mut *code);
    slots::open_owners(&mut *code);
    vessel mut count = 0;
    vessel mut block = child(nodes, node, 0);
    if nodes[node] != tree::CULTURE {
        count = parameters(tokens, nodes, &mut *rows, &mut *links, &mut *code, instance, child(nodes, node, 1))?;
        block = child(nodes, node, 3);
    }
    if block == tree::NONE {
        mir::finish(&mut *code, mir::EXTERN, mir::NONE, mir::NONE, mir::NONE);
    } else {
        vessel value = body(tokens, nodes, &mut *rows, &mut *links, &mut *code, block)?;
        if !is_ended(&*code) {
            mir::finish(&mut *code, mir::RETURN, value, mir::NONE, mir::NONE);
        }
    }
    slots::close_names(&mut *links, &mut *code);
    vessel mut row = code[mir::BLOCKS];
    while row != mir::NONE {
        if code[row + mir::END] == mir::NONE {
            return mir::fail(&mut *code, span, unsupported::NO_TERMINATOR, 0);
        }
        row = code[row + mir::NEXT];
    }
    vessel function = mir::add(&mut *code, mir::FUNCTION_SIZE);
    code[function + mir::SYMBOL] = code[instance + shapes::NUMBER];
    code[function + mir::PARAMETERS] = count;
    code[function + mir::RESULT] = gives;
    code[function + mir::PLACE] = span;
    code[function + mir::NAME] = project::name(tokens, nodes, node);
    code[function + mir::FIRST_LOCAL] = code[mir::LOCALS];
    code[function + mir::FIRST_TEMP] = code[mir::TEMPS];
    code[function + mir::FIRST_BLOCK] = code[mir::BLOCKS];
    if nodes[node] == tree::EXTERN_C {
        code[function + mir::IS_C] = 1;
    }
    mir::append(&mut *code, mir::FUNCTIONS, function);
    return Some(function);
}

// Forget the rite before this one.
rite start(code: &mut Vec[int], instance: int) {
    for at in mir::CURRENT..mir::INSTANCE {
        code[at] = mir::NONE;
    }
    code[mir::INSTANCE] = instance;
    code[mir::CALLBACKS] = mir::NONE;
}

// Bind the parameters. One that is a rite has no slot, but the number of a callback.
rite parameters(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], instance: int, list: int) -> Option[int] {
    vessel mut count = 0;
    vessel mut callbacks = 0;
    for i in 0..nodes[list + tree::COUNT] {
        vessel parameter = child(nodes, list, i);
        vessel span = facts::span_of(tokens, nodes, &mut *rows, parameter);
        vessel name = project::name(tokens, nodes, parameter);
        vessel symbol = facts::local_symbol(&*rows, &*links, span, name);
        if symbol == arena::NONE || rows[symbol + arena::TYPE] == types::NONE {
            return mir::fail(&mut *code, span, unsupported::NO_PARAMETER_TYPE, 0);
        }
        vessel ty = solver::head(&*rows, rows[symbol + arena::TYPE]);
        if rows[ty] != types::FUNCTION {
            bind(tokens, nodes, &mut *rows, &mut *links, &mut *code, name, span)?;
            count = count + 1;
        } else if callbacks == code[instance + shapes::CALLBACK_COUNT] {
            return mir::fail(&mut *code, span, unsupported::CALLBACK, 0);
        } else {
            vessel row = mir::add(&mut *code, CALLBACK_NUMBER + 1);
            code[row] = code[mir::CALLBACKS];
            code[row + CALLBACK_NAME] = name;
            code[row + CALLBACK_NUMBER] = code[instance + shapes::DETAILS + callbacks];
            code[mir::CALLBACKS] = row;
            callbacks = callbacks + 1;
        }
    }
    return Some(count);
}

/* --------------------------------------------------------------------- the program */

rite is_plain_item(sort: int) -> bool {
    return sort == tree::FOSSIL || sort == tree::IMPORT || sort == tree::GRAFT || sort == tree::TYPE_ALIAS || sort == tree::TOKEN || sort == tree::TISSUE || sort == tree::ENUM || sort == tree::DERIVE_COPY;
}

// Number the methods of an implementation, and find where their text is.
rite number_methods(nodes: &Vec[int], rows: &mut Vec[int], item: int, first: int) -> int {
    vessel mut number = first;
    for i in 4..nodes[item + tree::COUNT] {
        vessel node = child(nodes, item, i);
        vessel method = facts::note(&*rows, node, facts::TARGET);
        if method != arena::NONE {
            rows[method + bounds::METHOD_NODE] = node;
            rows[method + bounds::METHOD_NUMBER] = number;
        }
        number = number + 1;
    }
    return number;
}

// Find the rites of a tome. One of the standard library only counts when it is used.
rite find_rites(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int], tome: int, first: int, rites: &mut Vec[int]) -> Option[int] {
    vessel mut number = first;
    vessel root = rows[tome + arena::ROOT];
    rows[arena::HOME] = tome;
    for i in 0..nodes[root + tree::COUNT] {
        vessel mut item = child(nodes, root, i);
        if nodes[item] == tree::EXPOSE {
            item = child(nodes, item, 0);
        }
        vessel sort = nodes[item];
        if sort == tree::RITE || sort == tree::CULTURE || sort == tree::EXTERN_C {
            vessel symbol = facts::note(&*rows, item, facts::TARGET);
            if rows[tome + arena::ORIGIN] != arena::STD || arena::find(&*links, symbol + arena::INSTANCES_OF, 2) == 1 {
                rites.push(symbol);
            }
        } else if sort == tree::IMPL {
            number = number_methods(nodes, &mut *rows, item, number);
        } else if !is_plain_item(sort) {
            vessel span = facts::span_of(tokens, nodes, &mut *rows, item);
            return mir::fail(&mut *code, span, unsupported::BAD_ITEM, 0);
        }
    }
    return Some(number);
}

rite lower_all(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int]) -> Option[int] {
    vessel mut used = rows[arena::USES];
    while used != arena::NONE {
        vessel target = rows[used + arena::TARGET];
        if target > 0 && rows[target] == arena::SYMBOL {
            arena::link(&mut *links, target + arena::INSTANCES_OF, 2, 1);
        }
        used = rows[used + arena::NEXT];
    }
    vessel mut rites = Vec::new();
    vessel mut number = rows[arena::SYMBOL_COUNT];
    vessel mut tome = rows[arena::TOMES];
    while tome != arena::NONE {
        number = find_rites(tokens, nodes, &mut *rows, &mut *links, &mut *code, tome, number, &mut rites)?;
        tome = rows[tome + arena::NEXT];
    }
    code[mir::FIRST_INSTANCE] = number;
    vessel nothing = Vec::new();
    for i in 0..rites.len() {
        if !specializes(&*rows, &mut *code, rites[i], rows[rites[i] + arena::INNER])? {
            vessel instance = add_instance(&mut *code, rites[i], rows[rites[i] + arena::SYMBOL_ID], arena::NONE, &nothing, &nothing);
            lower_rite(tokens, nodes, &mut *rows, &mut *links, &mut *code, instance)?;
        }
    }
    vessel mut instance = code[mir::INSTANCES];
    while instance != mir::NONE {
        lower_rite(tokens, nodes, &mut *rows, &mut *links, &mut *code, instance)?;
        instance = code[instance + mir::NEXT];
    }
    return Some(mir::NONE);
}

/// Lower a program that has no lesions. The result is whether MIR can hold it.
expose rite lower(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int], code: &mut Vec[int]) -> bool {
    return match lower_all(tokens, nodes, &mut *rows, &mut *links, &mut *code) {
        Some(_) => true,
        None => false,
    };
}
