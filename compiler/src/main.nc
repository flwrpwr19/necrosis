// The Necrosis compiler, written in Necrosis. It writes its stages as text, in the
// format of `necrosis dump`, and native code for some programs.

graft std::collections::Vec;
graft std::env;
graft std::fmt;
graft std::io;
graft dump;
graft symbols;
graft typing;

rite write(paths: &Vec[str], stage: str) -> Result[void, str] {
    for i in 1..paths.len() {
        if stage == "symbols" {
            symbols::write(paths[i])?;
            continue;
        }
        if stage == "types" || stage == "ownership" || stage == "mir" {
            typing::write(paths[i], stage, "", true)?;
            continue;
        }
        vessel text = io::read_to_string(paths[i])?;
        io::println(fmt::format("file {}", paths[i]));
        dump::file(&text, stage == "tree");
    }
    return Ok(());
}

rite is_native(arguments: &Vec[str]) -> bool {
    return arguments.len() > 0 && arguments[0] == "native" && (arguments.len() == 3 || arguments.len() == 4 && arguments[3] == "--release");
}

rite run(arguments: &Vec[str]) -> Result[void, str] {
    if is_native(arguments) {
        return typing::write(arguments[1], "native", arguments[2], arguments.len() == 3);
    }
    return write(arguments, arguments[0]);
}

rite main() -> int {
    vessel arguments = env::args();
    if !is_native(&arguments) && (arguments.len() < 2 || arguments[0] != "tokens" && arguments[0] != "tree" && arguments[0] != "symbols" && arguments[0] != "types" && arguments[0] != "ownership" && arguments[0] != "mir") {
        io::eprintln("usage: necrosis tokens|tree|symbols|types|ownership|mir FILE...");
        io::eprintln("       necrosis native MANIFEST OUTPUT [--release]");
        return 2;
    }
    match run(&arguments) {
        Ok(_) => {
            return 0;
        },
        Err(problem) => {
            io::eprintln(problem);
            return 1;
        },
    }
}
