// The Necrosis compiler, written in Necrosis. For now it only writes its stages
// as text, in the format of `necrosis dump`.

graft std::collections::Vec;
graft std::env;
graft std::fmt;
graft std::io;
graft lesion;
graft kind;
graft lexer;

rite dump_tokens(text: &str) {
    vessel mut kinds = Vec::new();
    vessel mut starts = Vec::new();
    vessel mut ends = Vec::new();
    vessel mut faults = Vec::new();
    vessel mut fault_starts = Vec::new();
    vessel mut fault_ends = Vec::new();
    lexer::lex(text, &mut kinds, &mut starts, &mut ends, &mut faults, &mut fault_starts, &mut fault_ends);

    for i in 0..kinds.len() {
        io::print(fmt::format("{} {} {}", kind::name(kinds[i]), starts[i], ends[i]));
        vessel payload = lexer::payload(text, kinds[i], starts[i], ends[i]);
        if payload.len() != 0 {
            io::print(" ");
            io::print(payload);
        }
        io::println("");
    }
    for i in 0..faults.len() {
        io::println(lesion::lexical(text, faults[i], fault_starts[i], fault_ends[i]));
    }
}

rite dump(paths: &Vec[str]) -> Result[void, str] {
    for i in 1..paths.len() {
        vessel text = io::read_to_string(paths[i])?;
        io::println(fmt::format("file {}", paths[i]));
        dump_tokens(&text);
    }
    return Ok(());
}

rite main() -> int {
    vessel arguments = env::args();
    if arguments.len() < 2 || arguments[0] != "tokens" {
        io::eprintln("usage: necrosis tokens FILE...");
        return 2;
    }
    match dump(&arguments) {
        Ok(_) => {
            return 0;
        },
        Err(problem) => {
            io::eprintln(problem);
            return 1;
        },
    }
}
