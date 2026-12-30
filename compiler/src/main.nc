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
fossil RUNTIME_SOURCES: str = "edbef5fdfe973682";

/// The exit code when objects have something that our linker does not know.
fossil NOT_LINKED: int = 3;

/// The exit code when the output cannot be written.
fossil NOT_WRITTEN: int = 4;

/// What native code is for.
tissue Options {
    processor: int,
    purpose: int,
    // The runtime that it has to fit, or nothing.
    runtime: str,
}

rite write(paths: &Vec[str], stage: str) -> Result[void, str] {
    // Only the stage `native` fills it.
    vessel mut unused = Vec::new();
    for i in 1..paths.len() {
        if stage == "symbols" {
            symbols::write(paths[i])?;
            continue;
        }
        if stage == "types" || stage == "ownership" || stage == "mir" {
            typing::write(paths[i], stage, &mut unused, machine::ARM64_MACOS, machine::CHECKED)?;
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

// The options after `native MANIFEST OUTPUT`, if all of the arguments are known. The objects
// to link with that of the project are added to `links`.
rite native_options(arguments: &Vec[str], links: &mut Vec[str]) -> Option[Options] {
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
        } else if arguments[at] == "--link" && at + 1 < arguments.len() {
            at = at + 1;
            links.push(arguments[at]);
        } else {
            processor = -1;
        }
        if processor == -1 {
            return None;
        }
        at = at + 1;
    }
    // Only programs for macOS can be linked, and the runtime is a part of one.
    if links.len() > 0 && (processor != machine::ARM64_MACOS || purpose == machine::RUNTIME) {
        return None;
    }
    return Some(Options { processor: processor, purpose: purpose, runtime: runtime });
}

rite is_stage(name: str) -> bool {
    return name == "tokens" || name == "tree" || name == "symbols" || name == "types" || name == "ownership" || name == "mir";
}

// Add the object files from the one at `first` on to `objects`, and where each one stops to
// `ends`.
rite read_objects(paths: &Vec[str], first: int, objects: &mut Vec[int], ends: &mut Vec[int]) -> Result[void, str] {
    for i in first..paths.len() {
        match io::read_bytes(paths[i], &mut *objects) {
            Ok(_) => {},
            Err(reason) => {
                return Err(fmt::format("{}: {}", paths[i], reason));
            },
        }
        ends.push(objects.len());
    }
    return Ok(());
}

// Write the file at `output`, and return the exit code.
rite write_output(output: str, bytes: &Vec[int]) -> int {
    match io::write_bytes(output, bytes) {
        Ok(_) => {
            return 0;
        },
        Err(reason) => {
            io::eprintln(reason);
            return NOT_WRITTEN;
        },
    }
}

// Link these objects to a program at `output`, and return the exit code. The error says why
// they cannot be linked, and then `output` stays as it is.
rite link_to(output: str, objects: &Vec[int], ends: &Vec[int]) -> Result[int, str] {
    vessel mut out = Vec::new();
    link::program(objects, ends, &mut out)?;
    return Ok(write_output(output, &out));
}

// Say why objects cannot be linked, and return the exit code for that.
rite not_linked(reason: str) -> int {
    io::eprintln("cannot link: " ++ reason);
    return NOT_LINKED;
}

// Link the objects after `link OUTPUT`, and return the exit code.
rite link_objects(arguments: &Vec[str]) -> Result[int, str] {
    vessel mut objects = Vec::new();
    vessel mut ends = Vec::new();
    read_objects(arguments, 2, &mut objects, &mut ends)?;
    match link_to(arguments[1], &objects, &ends) {
        Ok(code) => {
            return Ok(code);
        },
        Err(reason) => {
            return Ok(not_linked(reason));
        },
    }
}

// Write the object of the project after `native`, or the program that it is linked to, and
// return the exit code. The object is also written if it cannot be linked.
rite write_native(manifest: str, output: str, options: &Options, links: &Vec[str]) -> Result[int, str] {
    vessel mut objects = Vec::new();
    typing::write(manifest, "native", &mut objects, options.processor, options.purpose)?;
    if links.len() == 0 {
        return Ok(write_output(output, &objects));
    }
    vessel size = objects.len();
    vessel mut ends = Vec::new();
    ends.push(size);
    read_objects(links, 0, &mut objects, &mut ends)?;
    match link_to(output, &objects, &ends) {
        Ok(code) => {
            return Ok(code);
        },
        Err(reason) => {
            vessel mut object = Vec::new();
            for i in 0..size {
                object.push(objects[i]);
            }
            vessel code = write_output(output, &object);
            if code != 0 {
                return Ok(code);
            }
            return Ok(not_linked(reason));
        },
    }
}

// Runs the command, and returns the exit code.
rite run(arguments: &Vec[str]) -> Result[int, str] {
    vessel mut links = Vec::new();
    match native_options(arguments, &mut links) {
        Some(options) => {
            if options.runtime != "" && options.runtime != RUNTIME_SOURCES {
                io::eprintln(fmt::format("this compiler is for the runtime {}, not {}", RUNTIME_SOURCES, options.runtime));
                return Ok(2);
            }
            return write_native(arguments[1], arguments[2], &options, &links);
        },
        None => {},
    }
    if arguments.len() >= 3 && arguments[0] == "link" {
        return link_objects(arguments);
    }
    if arguments.len() < 2 || !is_stage(arguments[0]) {
        io::eprintln("usage: necrosis tokens|tree|symbols|types|ownership|mir FILE...");
        io::eprintln("       necrosis native MANIFEST OUTPUT [--release|--runtime] [--target TARGET] [--fits RUNTIME] [--link OBJECT]...");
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
