// The Necrosis compiler, written in Necrosis. For now it only writes its stages
// as text, in the format of `necrosis dump`.

graft std::collections::Vec;
graft std::env;
graft std::fmt;
graft std::io;
graft dump;
graft symbols;

rite write(paths: &Vec[str], stage: str) -> Result[void, str] {
    for i in 1..paths.len() {
        if stage == "symbols" {
            symbols::write(paths[i])?;
            continue;
        }
        vessel text = io::read_to_string(paths[i])?;
        io::println(fmt::format("file {}", paths[i]));
        dump::file(&text, stage == "tree");
    }
    return Ok(());
}

rite main() -> int {
    vessel arguments = env::args();
    if arguments.len() < 2 || arguments[0] != "tokens" && arguments[0] != "tree" && arguments[0] != "symbols" {
        io::eprintln("usage: necrosis tokens|tree|symbols FILE...");
        return 2;
    }
    match write(&arguments, arguments[0]) {
        Ok(_) => {
            return 0;
        },
        Err(problem) => {
            io::eprintln(problem);
            return 1;
        },
    }
}
