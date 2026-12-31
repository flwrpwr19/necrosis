// Every name of a project once, so that names compare as integers.

graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;
graft arena;

/// The id of the empty text, which no declaration has.
expose fossil NO_NAME: int = 0;
expose fossil STD: int = 1;
expose fossil INTRINSIC: int = 2;
expose fossil IO: int = 3;
expose fossil SELF_TYPE: int = 4;
/// The variant `None`.
expose fossil NOTHING: int = 5;
// Keywords that can stand for a name.
expose fossil TOKEN: int = 6;
expose fossil AMBIENT: int = 7;

// The names that the checker knows. Those of the types without parts are in the
// order of their kinds.
expose fossil INT: int = 8;
expose fossil FLOAT: int = 9;
expose fossil BOOL: int = 10;
expose fossil CHAR: int = 11;
expose fossil STR: int = 12;
expose fossil VOID: int = 13;
expose fossil NEVER: int = 14;
expose fossil COLOR: int = 15;
expose fossil LENGTH: int = 16;
expose fossil DURATION: int = 17;
expose fossil TEXT_STYLE: int = 18;
expose fossil ORD: int = 19;
expose fossil EQ: int = 20;
expose fossil COPY: int = 21;
expose fossil ASSERT_EQ: int = 22;
expose fossil PANIC: int = 23;
expose fossil PULSE: int = 24;
expose fossil RESULT: int = 25;
expose fossil OPTION: int = 26;
expose fossil OK: int = 27;
expose fossil ERR: int = 28;
expose fossil SOME: int = 29;
expose fossil PRINTLN: int = 30;
expose fossil EPRINTLN: int = 31;
expose fossil PRINT: int = 32;
expose fossil READ_LINE: int = 33;
expose fossil READ_ALL: int = 34;
expose fossil READ_TO_STRING: int = 35;
expose fossil WRITE: int = 36;
expose fossil ARGS: int = 37;
expose fossil FORMAT: int = 38;
expose fossil DISPLAY: int = 39;
expose fossil VEC: int = 40;
expose fossil MAP: int = 41;
expose fossil SET: int = 42;
expose fossil QUEUE: int = 43;
expose fossil VEC_NEW: int = 44;
expose fossil MAP_NEW: int = 45;
expose fossil SET_NEW: int = 46;
expose fossil QUEUE_NEW: int = 47;
expose fossil UI_SPAWN: int = 48;
expose fossil UI_SHOW: int = 49;
expose fossil PUSH: int = 50;
expose fossil POP: int = 51;
expose fossil GET: int = 52;
expose fossil INSERT: int = 53;
expose fossil CONTAINS: int = 54;
expose fossil PEEK: int = 55;
expose fossil LEN: int = 56;
expose fossil IS_EMPTY: int = 57;
expose fossil UPPERCASE: int = 58;
expose fossil TRIM: int = 59;
expose fossil PARSE: int = 60;
expose fossil SPLIT: int = 61;
expose fossil BYTE_AT: int = 62;
expose fossil SLICE: int = 63;
expose fossil SELF: int = 64;
expose fossil ITEM: int = 65;
expose fossil ITERATOR: int = 66;
expose fossil NEXT: int = 67;
expose fossil MAIN: int = 68;
expose fossil TRUE: int = 69;
expose fossil FALSE: int = 70;
expose fossil FONT: int = 71;
expose fossil SIZE: int = 72;
expose fossil WEIGHT: int = 73;
expose fossil LEADING: int = 74;
expose fossil STATIC: int = 75;
expose fossil WRITE_BYTES: int = 76;
expose fossil READ_BYTES: int = 77;
expose fossil TO_FLOAT: int = 78;
expose fossil TO_INT: int = 79;
expose fossil FROM_BYTES: int = 80;

/// The id of a name, which is its place in `names`.
expose rite intern(ids: &mut Map[str, int], names: &mut Vec[str], text: str) -> int {
    return match ids.get(text) {
        Some(id) => *id,
        None => {
            vessel id = names.len();
            ids.insert(text, id);
            names.push(text);
            id
        },
    };
}

rite add_members(ids: &mut Map[str, int], names: &mut Vec[str], links: &mut Map[int, int], parent: str, members: str) {
    vessel owner = 0 - intern(&mut *ids, &mut *names, parent);
    vessel words = members.split(" ");
    for i in 0..words.len() {
        vessel name = intern(&mut *ids, &mut *names, words[i]);
        arena::link(&mut *links, owner, name, 0 - name);
    }
}

// The full name of this member keeps its parent.
rite add_rite(ids: &mut Map[str, int], names: &mut Vec[str], links: &mut Map[int, int], parent: str, member: str) {
    vessel owner = 0 - intern(&mut *ids, &mut *names, parent);
    vessel name = intern(&mut *ids, &mut *names, member);
    vessel whole = intern(&mut *ids, &mut *names, fmt::format("{}::{}", parent, member));
    arena::link(&mut *links, owner, name, 0 - whole);
}

/// Start the names of a project with those that the compiler supplies. A builtin
/// is the negative of its name, both as a target and as the owner of its members.
expose rite add_builtins(ids: &mut Map[str, int], names: &mut Vec[str], links: &mut Map[int, int]) {
    intern(&mut *ids, &mut *names, "");
    intern(&mut *ids, &mut *names, "std");
    intern(&mut *ids, &mut *names, "intrinsic");
    intern(&mut *ids, &mut *names, "io");
    intern(&mut *ids, &mut *names, "Self");
    intern(&mut *ids, &mut *names, "None");
    intern(&mut *ids, &mut *names, "token");
    intern(&mut *ids, &mut *names, "ambient");
    vessel known = "int float bool char str void never color length duration text_style Ord Eq Copy assert_eq panic pulse Result Option Ok Err Some println eprintln print read_line read_all read_to_string write args format display Vec Map Set Queue Vec::new Map::new Set::new Queue::new ui::spawn ui::show push pop get insert contains peek len is_empty uppercase trim parse split byte_at slice self Item Iterator next main true false font size weight leading 'static write_bytes read_bytes to_float to_int from_bytes".split(" ");
    for i in 0..known.len() {
        intern(&mut *ids, &mut *names, known[i]);
    }
    vessel prelude = "int float bool char str void never Self Ord Eq Copy assert_eq panic pulse Result Option Ok Err Some None color length duration text_style std token".split(" ");
    for i in 0..prelude.len() {
        vessel name = intern(&mut *ids, &mut *names, prelude[i]);
        arena::link(&mut *links, arena::PRELUDE, name, 0 - name);
    }
    vessel tomes = "io env fmt collections ui math mem ops cmp text str option result iter";
    add_members(&mut *ids, &mut *names, &mut *links, "std", tomes);
    add_members(&mut *ids, &mut *names, &mut *links, "intrinsic", tomes);
    add_members(&mut *ids, &mut *names, &mut *links, "io", "println eprintln print read_line read_all read_to_string write write_bytes read_bytes");
    add_members(&mut *ids, &mut *names, &mut *links, "env", "args");
    add_members(&mut *ids, &mut *names, &mut *links, "fmt", "format display from_bytes");
    add_members(&mut *ids, &mut *names, &mut *links, "option", "Option");
    add_members(&mut *ids, &mut *names, &mut *links, "result", "Result");
    add_members(&mut *ids, &mut *names, &mut *links, "Option", "Some None");
    add_members(&mut *ids, &mut *names, &mut *links, "Result", "Ok Err");
    add_members(&mut *ids, &mut *names, &mut *links, "collections", "Vec Map Set Queue");
    add_members(&mut *ids, &mut *names, &mut *links, "ui", "Text Button Row Column Grid Scroll Overlay Spacer Input List Dialog Heading Paragraph Link");
    add_rite(&mut *ids, &mut *names, &mut *links, "Vec", "new");
    add_rite(&mut *ids, &mut *names, &mut *links, "Map", "new");
    add_rite(&mut *ids, &mut *names, &mut *links, "Set", "new");
    add_rite(&mut *ids, &mut *names, &mut *links, "Queue", "new");
    add_rite(&mut *ids, &mut *names, &mut *links, "ui", "spawn");
    add_rite(&mut *ids, &mut *names, &mut *links, "ui", "show");
}
