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
    vessel prelude = "int float bool char str void never Self Ord Eq Copy assert_eq panic pulse Result Option Ok Err Some None color length duration text_style std token".split(" ");
    for i in 0..prelude.len() {
        vessel name = intern(&mut *ids, &mut *names, prelude[i]);
        arena::link(&mut *links, arena::PRELUDE, name, 0 - name);
    }
    vessel tomes = "io env fmt collections ui math mem ops cmp text str option result iter";
    add_members(&mut *ids, &mut *names, &mut *links, "std", tomes);
    add_members(&mut *ids, &mut *names, &mut *links, "intrinsic", tomes);
    add_members(&mut *ids, &mut *names, &mut *links, "io", "println eprintln print read_line read_all read_to_string write");
    add_members(&mut *ids, &mut *names, &mut *links, "env", "args");
    add_members(&mut *ids, &mut *names, &mut *links, "fmt", "format display");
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
