#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]

mod emitted_c;

use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn native_standard_library_cultures() {
    let project = tempfile::tempdir().unwrap();
    let filename = "std_cultures.nc";
    fs::write(
        project.path().join(filename),
        include_str!("fixtures/std_cultures.nc"),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(project.path())
        .args(["test", filename, "--no-color"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"culture: 84 passed, 0 lesions\n");
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn standard_io_keeps_stdout_stderr_and_utf8_lines_distinct() {
    let project = tempfile::tempdir().unwrap();
    fs::write(
        project.path().join("main.nc"),
        r"rite main() {
            match io::read_line() {
                Ok(line) => io::println(line.trim().uppercase()),
                Err(error) => io::eprintln(error),
            }
            match io::read_line() {
                Ok(line) => io::eprintln(line.trim()),
                Err(error) => io::eprintln(error),
            }
        }",
    )
    .unwrap();
    let mut process = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(project.path())
        .args(["run", "main.nc", "--no-color"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    process
        .stdin
        .take()
        .unwrap()
        .write_all(" straße \ndiagnostic\n".as_bytes())
        .unwrap();
    let output = process.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, b"STRASSE\n");
    assert_eq!(output.stderr, b"diagnostic\n");
}

#[test]
fn bundled_tomes_resolve_through_direct_paths_and_graft_aliases() {
    let project = tempfile::tempdir().unwrap();
    fs::write(
        project.path().join("main.nc"),
        r#"graft std as library;
        graft std::str::split as words;
        graft std::option::Option as Maybe;
        rite main() {
            vessel input = "first,second";
            vessel parts = words(&input, ",");
            vessel first: Maybe[str] = std::str::slice(&input, 0, 5);
            match first {
                Some(value) => library::io::println(library::str::uppercase(&value)),
                None => io::eprintln("missing"),
            }
            io::println(parts[1]);
        }"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(project.path())
        .args(["run", "main.nc", "--no-color"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, b"FIRST\nsecond\n");
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn a_program_reads_its_arguments_and_all_of_standard_input() {
    let project = tempfile::tempdir().unwrap();
    fs::write(
        project.path().join("main.nc"),
        r"graft std::env::args as given;
        rite main() {
            vessel arguments = given();
            io::println(arguments.len());
            for argument in arguments { io::println(argument); }
            match io::read_all() {
                Ok(text) => io::println(text.len()),
                Err(message) => io::println(message),
            }
        }",
    )
    .unwrap();
    let long = "é\n".repeat(40_000);
    for (args, input, expected) in [
        (&[][..], &b""[..], "0\n0\n"),
        (
            &["--", "--release", "", "é"],
            long.as_bytes(),
            "3\n--release\n\né\n120000\n",
        ),
        (
            &["--", "x"],
            b"ok\xff",
            "1\nx\nstandard input is not valid UTF-8\n",
        ),
    ] {
        let mut command = if let Some(reader) = emitted_c::reader() {
            let mut command = emitted_c::build(&reader, project.path(), &[]);
            command.args(args.iter().skip(1));
            command
        } else {
            let mut command = Command::new(env!("CARGO_BIN_EXE_necrosis"));
            command
                .current_dir(project.path())
                .env("NECROSIS_DEBUG_LEAKS", "1")
                .args(["run", "main.nc", "--no-color"])
                .args(args);
            command
        };
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
        assert!(output.stderr.is_empty(), "{output:?}");
    }
}

#[test]
fn a_program_writes_bytes_that_are_not_text() {
    let project = tempfile::tempdir().unwrap();
    fs::write(
        project.path().join("main.nc"),
        r#"graft std::collections::Vec;
        graft std::io::write_bytes;
        rite report(path: str, bytes: &Vec[int]) {
            match write_bytes(path, bytes) {
                Ok(_) => io::println("written"),
                Err(message) => io::println(message),
            }
        }
        rite main() {
            vessel mut bytes: Vec[int] = Vec::new();
            report("empty", &bytes);
            bytes.push(0);
            bytes.push(255);
            bytes.push(10);
            report("bytes", &bytes);
            bytes.push(256);
            report("bytes", &bytes);
            bytes.pop();
            bytes.push(-1);
            report("bytes", &bytes);
            report("missing/bytes", &Vec::new());
        }"#,
    )
    .unwrap();
    let output = if let Some(reader) = emitted_c::reader() {
        emitted_c::build(&reader, project.path(), &[])
            .current_dir(project.path())
            .output()
    } else {
        Command::new(env!("CARGO_BIN_EXE_necrosis"))
            .current_dir(project.path())
            .env("NECROSIS_DEBUG_LEAKS", "1")
            .args(["run", "main.nc", "--no-color"])
            .output()
    }
    .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "written\nwritten\nbyte 256 is outside 0 to 255\nbyte -1 is outside 0 to 255\n\
         No such file or directory\n"
    );
    assert!(output.stderr.is_empty(), "{output:?}");
    assert_eq!(fs::read(project.path().join("empty")).unwrap(), b"");
    assert_eq!(fs::read(project.path().join("bytes")).unwrap(), b"\0\xff\n");
}

const READS: &str = r#"graft std::collections::Vec;
graft std::fmt::format;
graft std::io::read_bytes;
graft std::io::read_to_string;
graft std::io::write_bytes;
rite read(path: str, bytes: &mut Vec[int]) {
    match read_bytes(path, bytes) {
        Ok(_) => io::println("read"),
        Err(message) => io::println(message),
    }
}
rite list(bytes: &Vec[int]) {
    vessel mut line = format("{}:", bytes.len());
    for i in 0..bytes.len() {
        line = line ++ format(" {}", bytes[i]);
    }
    io::println(line);
}
rite total(bytes: &Vec[int]) -> int {
    vessel mut sum = 0;
    for i in 0..bytes.len() {
        sum = sum + bytes[i];
    }
    return sum;
}
// Writes by index after the read has moved the items.
rite bumped(bytes: &mut Vec[int]) -> int {
    for i in 0..4 {
        if i == 1 {
            read_bytes("four", &mut *bytes);
        }
        bytes[i] = bytes[i] + 1;
    }
    return total(&*bytes);
}
rite four() -> Vec[int] {
    vessel mut bytes = Vec::new();
    for i in 1..5 {
        bytes.push(i);
    }
    return bytes;
}
rite main() {
    vessel mut written = Vec::new();
    written.push(0);
    written.push(255);
    written.push(10);
    written.push(128);
    write_bytes("four", &written);
    write_bytes("empty", &Vec::new());

    vessel mut bytes: Vec[int] = Vec::new();
    read("empty", &mut bytes);
    read("/dev/null", &mut bytes);
    list(&bytes);
    read("four", &mut bytes);
    list(&bytes);
    read("four", &mut bytes);
    list(&bytes);
    read("missing", &mut bytes);
    match read_to_string("missing") {
        Ok(text) => io::println(text),
        Err(message) => io::println(message),
    }
    read(".", &mut bytes);
    bytes.push(-1);
    list(&bytes);

    vessel mut grown = Vec::new();
    grown.push(1);
    vessel mut at = 0;
    vessel mut sum = 0;
    while at < grown.len() {
        if at == 0 {
            read("four", &mut grown);
        }
        sum = sum + grown[at];
        at = at + 1;
    }
    io::println(sum);

    vessel mut referred = four();
    io::println(bumped(&mut referred));
    vessel mut local = four();
    for i in 0..4 {
        if i == 1 {
            read_bytes("four", &mut local);
        }
        local[i] = local[i] + 1;
    }
    io::println(total(&local));

    vessel mut piped = Vec::new();
    piped.push(7);
    read("/dev/stdin", &mut piped);
    io::println(piped.len());
    io::println(total(&piped));
}"#;

#[test]
fn reads_the_bytes_of_a_file() {
    let project = tempfile::tempdir().unwrap();
    fs::write(project.path().join("main.nc"), READS).unwrap();
    let input: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
    let sum: u64 = 7 + input.iter().map(|byte| u64::from(*byte)).sum::<u64>();
    let expected = format!(
        "read\nread\n0:\nread\n4: 0 255 10 128\nread\n8: 0 255 10 128 0 255 10 128\n\
         No such file or directory\nNo such file or directory\nIs a directory\n\
         9: 0 255 10 128 0 255 10 128 -1\nread\n394\n407\n407\nread\n100001\n{sum}\n"
    );
    for mode in [&[][..], &["--release"][..]] {
        let mut command = if let Some(reader) = emitted_c::reader() {
            emitted_c::build(&reader, project.path(), &[])
        } else {
            let mut command = Command::new(env!("CARGO_BIN_EXE_necrosis"));
            command
                .env("NECROSIS_DEBUG_LEAKS", "1")
                .args(["run", "main.nc", "--no-color"])
                .args(mode);
            command
        };
        let mut child = command
            .current_dir(project.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A program that does not build closes the pipe early.
        let _ = child.stdin.take().unwrap().write_all(&input);
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{mode:?} {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{mode:?}"
        );
        assert!(output.stderr.is_empty(), "{mode:?} {output:?}");
    }
}

#[test]
fn an_owned_vector_cannot_be_read_into_as_it_cannot_be_passed_on() {
    let project = tempfile::tempdir().unwrap();
    let mut lesions = Vec::new();
    for call in ["add(&mut bytes);", "io::read_bytes(\"a\", &mut bytes);"] {
        fs::write(
            project.path().join("main.nc"),
            format!(
                "graft std::collections::Vec; graft std::io;\n\
                 rite add(bytes: &mut Vec[int]) {{ bytes.push(1); }}\n\
                 rite main() {{\n\
                 vessel mut plain = Vec::new(); plain.push(1);\n\
                 vessel mut bytes: ~Vec[int] = ~plain;\n\
                 {call}\n\
                 io::println(bytes.len()); }}\n"
            ),
        )
        .unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
            .current_dir(project.path())
            .args(["build", "main.nc", "--no-color"])
            .output()
            .unwrap();
        assert!(!output.status.success(), "{output:?}");
        let text = String::from_utf8_lossy(&output.stderr).into_owned();
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].contains("E904"), "{text}");
        lesions.push(lines[1].to_string());
    }
    assert_eq!(lesions[0], lesions[1]);
}

#[test]
fn bootstrap_intrinsic_names_are_private_to_bundled_tomes() {
    let project = tempfile::tempdir().unwrap();
    fs::write(
        project.path().join("main.nc"),
        "graft intrinsic::io; rite main() {}",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(project.path())
        .args(["check", "main.nc", "--no-color"])
        .output()
        .unwrap();
    assert!(!output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("unresolved name `intrinsic::io`"));
}
