// The Necrosis compiler, written in Necrosis. It writes its stages as text, in the
// format of `necrosis dump`, and native code. It also links programs.

graft std::collections::Vec;
graft std::env;
graft std::fmt;
graft std::io;
graft dump;
graft link;
graft machine;
graft symbols;
graft typing;

/// Stands for the sources of the runtime that the native code is made for, as it knows how
/// the runtime lays out its values. When these change, look at whether the code still fits
/// them. A test in `crates/necrosis_codegen/src/own.rs` then gives the new value.
fossil RUNTIME_SOURCES: str = "0c9c63987cdc0be1";

/// What native code is for.
tissue Options {
    processor: int,
    purpose: int,
    // The runtime that it has to fit, or nothing.
    runtime: str,
}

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

// The options after `native MANIFEST OUTPUT`, if all of the arguments are known.
rite native_options(arguments: &Vec[str]) -> Option[Options] {
    if arguments.len() < 3 || arguments[0] != "native" {
        return None;
    }
    vessel mut processor = machine::ARM64_MACOS;
    vessel mut purpose = machine::CHECKED;
    vessel mut runtime = "";
    vessel mut at = 3;
    while at < arguments.len() {
        if arguments[at] == "--release" {
            purpose = machine::RELEASE;
        } else if arguments[at] == "--runtime" {
            purpose = machine::RUNTIME;
        } else if arguments[at] == "--target" && at + 1 < arguments.len() {
            at = at + 1;
            processor = processor_of(arguments[at]);
        } else if arguments[at] == "--fits" && at + 1 < arguments.len() && arguments[at + 1] != "" {
            at = at + 1;
            runtime = arguments[at];
        } else {
            processor = -1;
        }
        if processor == -1 {
            return None;
        }
        at = at + 1;
    }
    return Some(Options { processor: processor, purpose: purpose, runtime: runtime });
}

rite is_stage(name: str) -> bool {
    return name == "tokens" || name == "tree" || name == "symbols" || name == "types" || name == "ownership" || name == "mir";
}

// Link the objects after `link OUTPUT` to a program. The output is written last, so that
// it stays as it is if the objects cannot be linked. The exit code is 3 then.
rite link_objects(arguments: &Vec[str]) -> Result[int, str] {
    vessel mut objects = Vec::new();
    vessel mut ends = Vec::new();
    for i in 2..arguments.len() {
        match io::read_bytes(arguments[i], &mut objects) {
            Ok(_) => {},
            Err(reason) => {
                return Err(fmt::format("{}: {}", arguments[i], reason));
            },
        }
        ends.push(objects.len());
    }
    vessel mut out = Vec::new();
    match link::program(&objects, &ends, &mut out) {
        Ok(_) => {},
        Err(reason) => {
            io::eprintln("cannot link: " ++ reason);
            return Ok(3);
        },
    }
    io::write_bytes(arguments[1], &out)?;
    return Ok(0);
}

// Runs the command, and returns the exit code.
rite run(arguments: &Vec[str]) -> Result[int, str] {
    match native_options(arguments) {
        Some(options) => {
            if options.runtime != "" && options.runtime != RUNTIME_SOURCES {
                io::eprintln(fmt::format("this compiler is for the runtime {}, not {}", RUNTIME_SOURCES, options.runtime));
                return Ok(2);
            }
            typing::write(arguments[1], "native", arguments[2], options.processor, options.purpose)?;
            return Ok(0);
        },
        None => {},
    }
    if arguments.len() >= 3 && arguments[0] == "link" {
        return link_objects(arguments);
    }
    if arguments.len() < 2 || !is_stage(arguments[0]) {
        io::eprintln("usage: necrosis tokens|tree|symbols|types|ownership|mir FILE...");
        io::eprintln("       necrosis native MANIFEST OUTPUT [--release|--runtime] [--target TARGET] [--fits RUNTIME]");
        io::eprintln("       necrosis link OUTPUT OBJECT...");
        io::eprintln("targets: aarch64-apple-darwin x86_64-unknown-linux-gnu");
        return Ok(2);
    }
    write(arguments, arguments[0])?;
    return Ok(0);
}

rite main() -> int {
    vessel arguments = env::args();
    match run(&arguments) {
        Ok(code) => {
            return code;
        },
        Err(problem) => {
            io::eprintln(problem);
            return 1;
        },
    }
}
