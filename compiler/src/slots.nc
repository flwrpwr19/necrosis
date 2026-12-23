// The slots, temporaries, owners and names of the rite that is being lowered.

graft std::collections::Map;
graft std::collections::Vec;
graft arena;
graft mir;
graft tissues;

/* ---------------------------------------------------------------- owners */

// The owners of a scope: the scope around it, its latest owner, and how deep it is.
// An owner has the one before it and its slot or temporary.
fossil LATEST: int = 1;
fossil DEPTH: int = 2;
fossil OWNER: int = 1;

expose rite open_owners(code: &mut Vec[int]) {
    vessel around = code[mir::OWNERS];
    vessel depth = depth_of(&*code);
    vessel scope = mir::add(&mut *code, DEPTH + 1);
    code[scope] = around;
    code[scope + DEPTH] = depth + 1;
    code[mir::OWNERS] = scope;
}

/// How many scopes of owners are open.
expose rite depth_of(code: &Vec[int]) -> int {
    vessel scope = code[mir::OWNERS];
    if scope == mir::NONE {
        return 0;
    }
    return code[scope + DEPTH];
}

rite add_owner(code: &mut Vec[int], scope: int, place: int) {
    vessel row = mir::add(&mut *code, OWNER + 1);
    code[row] = code[scope + LATEST];
    code[row + OWNER] = place;
    code[scope + LATEST] = row;
}

rite is_counted_slot(code: &Vec[int], place: int) -> bool {
    return code[place + mir::KIND] == mir::LOCAL && tissues::is_counted(code[place + mir::TISSUE]);
}

rite drop_place(code: &mut Vec[int], place: int, span: int) {
    if is_counted_slot(&*code, place) {
        mir::emit(&mut *code, span, mir::RELEASE, mir::NONE, place, mir::NONE);
    } else {
        mir::emit(&mut *code, span, mir::DROP_OWNED, mir::NONE, place, mir::NONE);
    }
}

/// Close a scope of owners. The value it gives goes on to the scope around it.
expose rite close_owners(code: &mut Vec[int], value: int, span: int) {
    vessel scope = code[mir::OWNERS];
    vessel around = code[scope];
    code[mir::OWNERS] = around;
    if code[mir::CURRENT] == mir::NONE {
        return;
    }
    // A return releases the slots by itself.
    vessel returns = code[scope + DEPTH] == 2;
    vessel mut row = code[scope + LATEST];
    while row != mir::NONE {
        vessel place = code[row + OWNER];
        if place == value {
            add_owner(&mut *code, around, place);
        } else if !(returns && is_counted_slot(&*code, place)) {
            drop_place(&mut *code, place, span);
        }
        row = code[row];
    }
}

/// Drop the owners of the scopes deeper than this, which stay open.
expose rite drop_owners(code: &mut Vec[int], depth: int, span: int) {
    vessel mut scope = code[mir::OWNERS];
    while scope != mir::NONE && code[scope + DEPTH] > depth {
        vessel mut row = code[scope + LATEST];
        while row != mir::NONE {
            vessel place = code[row + OWNER];
            drop_place(&mut *code, place, span);
            row = code[row];
        }
        scope = code[scope];
    }
}

rite track(code: &mut Vec[int], place: int) {
    if tissues::is_owner(code[place + mir::TISSUE]) || is_counted_slot(&*code, place) {
        vessel scope = code[mir::OWNERS];
        add_owner(&mut *code, scope, place);
    }
}

/* ------------------------------------------------------------ slots and temporaries */

rite add_place(code: &mut Vec[int], kind: int, list: int, count: int, tissue_kind: int) -> int {
    vessel number = code[count];
    code[count] = number + 1;
    vessel place = mir::constant(&mut *code, kind, number);
    code[place + mir::TISSUE] = tissue_kind;
    mir::append(&mut *code, list, place);
    track(&mut *code, place);
    return place;
}

expose rite temp(code: &mut Vec[int], tissue_kind: int) -> int {
    return add_place(&mut *code, mir::TEMP, mir::TEMPS, mir::TEMP_COUNT, tissue_kind);
}

expose rite slot(code: &mut Vec[int], tissue_kind: int) -> int {
    return add_place(&mut *code, mir::LOCAL, mir::LOCALS, mir::LOCAL_COUNT, tissue_kind);
}

expose rite tissue_of(code: &Vec[int], place: int) -> int {
    return code[place + mir::TISSUE];
}

expose rite load(code: &mut Vec[int], place: int, span: int) -> int {
    vessel held = tissue_of(&*code, place);
    vessel out = temp(&mut *code, held);
    vessel mut operation = mir::LOAD;
    if tissues::is_owner(held) {
        operation = mir::TAKE_OWNED;
    }
    mir::emit(&mut *code, span, operation, out, place, mir::NONE);
    return out;
}

expose rite store(code: &mut Vec[int], place: int, value: int, span: int) {
    mir::emit(&mut *code, span, mir::STORE, mir::NONE, place, value);
}

/// An instruction that makes a temporary of its operands.
expose rite make(code: &mut Vec[int], span: int, operation: int, tissue_kind: int, first: int, second: int) -> int {
    vessel out = temp(&mut *code, tissue_kind);
    mir::emit(&mut *code, span, operation, out, first, second);
    return out;
}

expose rite binary(code: &mut Vec[int], span: int, operator: int, tissue_kind: int, left: int, right: int) -> int {
    vessel out = temp(&mut *code, tissue_kind);
    vessel row = mir::emit(&mut *code, span, mir::BINARY, out, operator, mir::NONE);
    mir::add_value(&mut *code, row, left);
    mir::add_value(&mut *code, row, right);
    return out;
}

/// Call a rite or an intrinsic. The result is `NONE` when it gives nothing.
expose rite call(code: &mut Vec[int], span: int, operation: int, target: int, tissue_kind: int, arguments: &Vec[int]) -> int {
    vessel mut out = mir::NONE;
    if tissue_kind != tissues::NOTHING {
        out = temp(&mut *code, tissue_kind);
    }
    vessel row = mir::emit(&mut *code, span, operation, out, target, mir::NONE);
    for i in 0..arguments.len() {
        mir::add_value(&mut *code, row, arguments[i]);
    }
    return out;
}

/// Call an intrinsic with up to three values. The ones that are `NONE` do not count.
expose rite intrinsic(code: &mut Vec[int], span: int, target: int, tissue_kind: int, first: int, second: int, third: int) -> int {
    vessel mut arguments = Vec::new();
    if first != mir::NONE {
        arguments.push(first);
    }
    if second != mir::NONE {
        arguments.push(second);
    }
    if third != mir::NONE {
        arguments.push(third);
    }
    return call(&mut *code, span, mir::CALL, target, tissue_kind, &arguments);
}

/// A text, or a part of it, as it is written in a tome.
expose rite string(code: &mut Vec[int], span: int, written: int, tome: int, start: int, end: int) -> int {
    vessel out = temp(&mut *code, tissues::STR);
    vessel row = mir::emit(&mut *code, span, mir::STRING, out, written, tome);
    mir::add_value(&mut *code, row, start);
    mir::add_value(&mut *code, row, end);
    return out;
}

/* ------------------------------------------------------------------------- names */

// A name in scope: the one before it, its name, its slot, and the one that it hides.
// A scope starts with a row that has no name.
fossil NAME: int = 1;
fossil SLOT: int = 2;
fossil HIDES: int = 3;

expose rite open_names(code: &mut Vec[int]) {
    add_name(&mut *code, mir::NONE, mir::NONE, mir::NONE);
}

rite add_name(code: &mut Vec[int], name: int, place: int, hidden: int) {
    vessel row = mir::add(&mut *code, HIDES + 1);
    code[row] = code[mir::NAMES];
    code[row + NAME] = name;
    code[row + SLOT] = place;
    code[row + HIDES] = hidden;
    code[mir::NAMES] = row;
}

expose rite declare(links: &mut Map[int, int], code: &mut Vec[int], name: int, place: int) {
    vessel hidden = find(&*links, name);
    add_name(&mut *code, name, place, hidden);
    arena::link(&mut *links, arena::VISIBLE, name, place);
}

expose rite close_names(links: &mut Map[int, int], code: &mut Vec[int]) {
    vessel mut row = code[mir::NAMES];
    while code[row + SLOT] != mir::NONE {
        arena::link(&mut *links, arena::VISIBLE, code[row + NAME], code[row + HIDES]);
        row = code[row];
    }
    code[mir::NAMES] = code[row];
}

/// The slot of a local, or `NONE`.
expose rite find(links: &Map[int, int], name: int) -> int {
    return arena::find(links, arena::VISIBLE, name);
}

/* ----------------------------------------------------------------- loops and ends */

// A loop: the one around it, where it ends, where it goes on, and how many scopes of
// owners were open at its start.
fossil EXIT: int = 1;
fossil AGAIN: int = 2;
fossil OUTSIDE: int = 3;

/// Start a loop. A block to go on with can be left open.
expose rite open_loop(code: &mut Vec[int], exit: int, again: int) {
    vessel around = code[mir::LOOP];
    vessel depth = depth_of(&*code);
    vessel row = mir::add(&mut *code, OUTSIDE + 1);
    code[row] = around;
    code[row + EXIT] = exit;
    code[row + AGAIN] = again;
    code[row + OUTSIDE] = depth;
    code[mir::LOOP] = row;
}

/// End a loop. The result is the block that it goes on with, if there is one.
expose rite close_loop(code: &mut Vec[int]) -> int {
    vessel row = code[mir::LOOP];
    code[mir::LOOP] = code[row];
    return code[row + AGAIN];
}

/// Leave the innermost loop, or start its next turn.
expose rite leave(code: &mut Vec[int], goes_on: bool, span: int) {
    vessel row = code[mir::LOOP];
    vessel mut to = code[row + EXIT];
    if goes_on {
        to = code[row + AGAIN];
        if to == mir::NONE {
            to = mir::add_block(&mut *code);
            code[row + AGAIN] = to;
        }
    }
    vessel depth = code[row + OUTSIDE];
    drop_owners(&mut *code, depth, span);
    mir::jump(&mut *code, to);
}

/// Go on where several blocks end. Without any, nothing comes after them.
expose rite join(code: &mut Vec[int], ends: &Vec[int]) {
    vessel count = ends.len();
    if count == 0 {
        code[mir::CURRENT] = mir::NONE;
        return;
    } else if count == 1 {
        code[mir::CURRENT] = ends[0];
        return;
    }
    vessel after = mir::add_block(&mut *code);
    for i in 0..count {
        mir::end_block(&mut *code, ends[i], mir::JUMP, mir::NONE, after, mir::NONE);
    }
    code[mir::CURRENT] = after;
}
