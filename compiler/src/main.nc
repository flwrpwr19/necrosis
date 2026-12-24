// The Necrosis compiler, written in Necrosis. It writes its stages as text, in the
// format of `necrosis dump`, and native code.

graft std::collections::Vec;
graft std::env;
graft std::fmt;
graft std::io;
graft dump;
graft machine;
graft symbols;
graft typing;

rite write(paths: &Vec[str], stage: str) -> Result[void, str] {
    for i in 1..paths.len() {
        if stage == "symbols" {
            symbols::write(paths[i])?;
            continue;
        }
        if stage == "types" || stage == "ownership" || stage == "mir" {
            typing::write(paths[i], stage, "", machine::ARM64_MACOS, machine::CHECKED)?;
            continue;
        }
        vessel text = io::read_to_string(paths[i])?;
        io::println(fmt::format("file {}", paths[i]));
        dump::file(&text, stage == "tree");
    }
    return Ok(());
}

// The processor and system with this name, or -1.
rite processor_of(target: str) -> int {
    return match target {
        "aarch64-apple-darwin" => machine::ARM64_MACOS,
        "x86_64-unknown-linux-gnu" => machine::X64_LINUX,
        _ => -1,
    };
}

// The target after `native MANIFEST OUTPUT` and what the code is for, if all of the
// arguments are known.
rite native_options(arguments: &Vec[str]) -> Option[(int, int)] {
    if arguments.len() < 3 || arguments[0] != "native" {
        return None;
    }
    vessel mut processor = machine::ARM64_MACOS;
    vessel mut purpose = machine::CHECKED;
    vessel mut at = 3;
    while at < arguments.len() {
        if arguments[at] == "--release" {
            purpose = machine::RELEASE;
        } else if arguments[at] == "--runtime" {
            purpose = machine::RUNTIME;
        } else if arguments[at] == "--target" && at + 1 < arguments.len() {
            at = at + 1;
            processor = processor_of(arguments[at]);
        } else {
            processor = -1;
        }
        if processor == -1 {
            return None;
        }
        at = at + 1;
    }
    return Some((processor, purpose));
}

rite is_stage(name: str) -> bool {
    return name == "tokens" || name == "tree" || name == "symbols" || name == "types" || name == "ownership" || name == "mir";
}

rite run(arguments: &Vec[str]) -> Result[bool, str] {
    vessel (processor, purpose) = match native_options(arguments) {
        Some(options) => options,
        None => (-1, machine::CHECKED),
    };
    if processor != -1 {
        typing::write(arguments[1], "native", arguments[2], processor, purpose)?;
        return Ok(true);
    }
    if arguments.len() < 2 || !is_stage(arguments[0]) {
        return Ok(false);
    }
    write(arguments, arguments[0])?;
    return Ok(true);
}

rite main() -> int {
    vessel arguments = env::args();
    match run(&arguments) {
        Ok(is_known) => {
            if is_known {
                return 0;
            }
            io::eprintln("usage: necrosis tokens|tree|symbols|types|ownership|mir FILE...");
            io::eprintln("       necrosis native MANIFEST OUTPUT [--release|--runtime] [--target TARGET]");
            io::eprintln("targets: aarch64-apple-darwin x86_64-unknown-linux-gnu");
            return 2;
        },
        Err(problem) => {
            io::eprintln(problem);
            return 1;
        },
    }
}
