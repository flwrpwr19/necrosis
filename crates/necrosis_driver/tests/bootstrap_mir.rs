//! Compare the Necrosis-written reader with the Rust MIR boundary.

use std::{
    fmt::Write as _,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

const DRIVER: &str = env!("CARGO_BIN_EXE_necrosis");

#[test]
fn bootstrap_reader_agrees_on_generated_and_malformed_mir() {
    let work = tempfile::tempdir().unwrap();
    let root = work.path();
    let (bootstrap, reader) = build_bootstrap_reader(root);

    let cases = [
        (
            "fib",
            include_str!("../../necrosis_syntax/tests/cases/positive/fib.nc"),
        ),
        (
            "filter",
            include_str!("../../necrosis_syntax/tests/cases/positive/filter.nc"),
        ),
        (
            "result",
            include_str!("../../necrosis_syntax/tests/cases/positive/result.nc"),
        ),
        (
            "native",
            r#"
            graft std::collections::Vec;
            extern "C" rite external(n: int) -> int;
            rite revise(value: &mut int) { *value = *value + 1; }
            rite main() {
                vessel mut n = 4;
                revise(&mut n);
                vessel mut values: ~Vec[int] = ~Vec::new();
                values.push(n);
                vessel copy = values[0];
                if copy > 0 { io::println("雪"); }
                match copy { 0 => io::println(0), _ => io::println(external(copy)), }
            }
            "#,
        ),
    ];
    let sample = root.join("sample.mir");
    for (name, source) in cases {
        let path = root.join(format!("{name}.nc"));
        fs::write(&path, source).unwrap();
        let mir = export(&path);
        agree(root, &reader, &sample, &mir);
    }
    let self_mir = export(&bootstrap);
    agree(root, &reader, &sample, &self_mir);

    let long_name = "雪".repeat(8192);
    let long_line = format!(
        "mir 1\nrite 0 0 void 0:0:1\nname {long_name}\nlocals\ntemps\nblock\n  return\nend\n"
    );
    agree(root, &reader, &sample, &long_line);

    verify_switches(root, &reader, &sample);
    verify_calls(root, &reader, &sample);
    verify_intrinsics(root, &reader, &sample);
    verify_input_intrinsics(root, &reader, &sample);
    verify_frame_borrow_returns(root, &reader, &sample);
    verify_borrow_calls(root, &reader, &sample);
    verify_record_reference_writes(root, &reader, &sample);
    verify_record_field_borrows(root, &reader, &sample);
    verify_record_borrow_calls(root, &reader, &sample);
    verify_tissues(root, &reader, &sample);
    verify_references_and_owners(root, &reader, &sample);
    verify_externs(root, &reader, &sample);
    verify_local_initialization(root, &reader, &sample);
    verify_owned_temporaries(root, &reader, &sample);
    verify_releases(root, &reader, &sample);
    verify_collection_references(root, &reader, &sample);
    verify_flow(root, &reader, &sample);
    reject_malformed(&reader, &sample, &export(&root.join("fib.nc")));
    verify_source_rebuild(root, &bootstrap, &reader);
    verify_source_matches(root, &reader);
    verify_c_emission(root, &reader);
    verify_c_culture_emission(root, &reader);
    verify_c_reference_emission(root, &reader);
    verify_c_string_emission(root, &reader, &sample);
    verify_c_import_emission(root, &reader);
    verify_c_aggregate_emission(root, &reader);
    verify_c_owner_emission(root, &reader);
    verify_c_collection_reference_emission(root, &reader);
    verify_c_input_emission(root, &reader);
    verify_c_self_emission(root, &bootstrap, &reader, &self_mir);
    verify_source_seed(root, &reader);
    verify_source_types_and_loans(root, &reader);
    verify_source_modules(root, &reader);
}

fn build_bootstrap_reader(root: &Path) -> (PathBuf, PathBuf) {
    let bootstrap = root.join("bootstrap");
    fs::create_dir_all(bootstrap.join("src")).unwrap();
    for (path, source) in [
        (
            "Necrosis.toml",
            include_str!("../../../bootstrap/Necrosis.toml"),
        ),
        (
            "src/main.nc",
            include_str!("../../../bootstrap/src/main.nc"),
        ),
        (
            "src/stream.c",
            include_str!("../../../bootstrap/src/stream.c"),
        ),
        (
            "src/runtime.h",
            include_str!("../../../bootstrap/src/runtime.h"),
        ),
        (
            "src/source.c",
            include_str!("../../../bootstrap/src/source.c"),
        ),
        (
            "src/flow.nc",
            include_str!("../../../bootstrap/src/flow.nc"),
        ),
    ] {
        fs::write(bootstrap.join(path), source).unwrap();
    }
    let built = Command::new(DRIVER)
        .args(["build", "--release"])
        .arg(&bootstrap)
        .output()
        .unwrap();
    success(&built);
    let reader = bootstrap.join("target/release/mir-reader");
    (bootstrap, reader)
}

fn verify_switches(root: &Path, reader: &Path, sample: &Path) {
    let mut cases = String::new();
    for key in 0..64 {
        write!(cases, " {key} 1").unwrap();
    }
    let wide_switch = format!(
        "mir 1\nrite 0 0 void 0:0:1\nname main\nlocals\ntemps\nblock\n  switch 0 1{cases}\nblock\n  return\nend\n"
    );
    agree(root, reader, sample, &wide_switch);
    rejects(
        reader,
        sample,
        [
            (
                wide_switch.replacen(" 0 1 1 1", " 0 1 0 1", 1),
                "invalid or duplicate switch key",
            ),
            (
                wide_switch.replacen("switch 0", "switch true", 1),
                "invalid or duplicate switch key",
            ),
        ],
    );
}

fn verify_c_emission(root: &Path, reader: &Path) {
    let source = root.join("scalar.nc");
    fs::write(
        &source,
        r"
        rite main() {
            io::println(fib(10));
            vessel minimum = -9223372036854775807 - 1;
            io::println(minimum / -1);
            io::println(minimum % -1);
            io::println(minimum + -1);
            io::println(-7 / 3);
            io::println(-7 % 3);
            io::println(-7 < 3);
            io::println(!(3 != 3));
            vessel negative_zero = negate(0.0);
            io::println(negative_zero);
            io::println(float_math(5.5, 2.0));
            vessel nan = 0.0 / 0.0;
            io::println(nan == nan);
            io::println(nan != nan);
            io::println(nan < 1.0);
            io::println(negative_zero == 0.0);
            io::println((1.0 / 0.0) > 1.0);
            io::println('A');
            io::println('é');
            io::println('界');
            io::println(character('🦠'));
            io::println('界' < '🦠');
            io::println('é' == 'é');
            vessel mut n = 2;
            while n > 0 { n = n - 1; }
            match n - 1 { -1 => io::println(77), _ => io::println(0), }
        }
        rite fib(n: int) -> int {
            if n <= 1 { return n; }
            return fib(n - 1) + fib(n - 2);
        }
        rite negate(n: float) -> float { return -n; }
        rite float_math(a: float, b: float) -> float {
            return (a % b + b * 2.0 - 0.5) / 2.0;
        }
        rite character(c: char) -> char { return c; }
        ",
    )
    .unwrap();
    let mir = export(&source);
    compare_native_output(root, reader, &source, &mir, 0);

    let source = root.join("result.nc");
    compare_native_output(root, reader, &source, &export(&source), 0);

    let unsupported = mir.replacen("name main\n", "name other\n", 1);
    assert_ne!(mir, unsupported);
    success(&read(reader, &unsupported));
    let rejected = run_reader(reader, &unsupported, true);
    assert!(!rejected.status.success());
    assert!(rejected.stdout.is_empty());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("missing main"));
}

/// Runs every standard library culture as an ordinary rite.
fn verify_c_culture_emission(root: &Path, reader: &Path) {
    let cultures = include_str!("fixtures/std_cultures.nc");
    let mut text = String::new();
    let mut calls = String::new();
    for line in cultures.lines() {
        if let Some(name) = line
            .strip_prefix("culture ")
            .and_then(|line| line.strip_suffix(" {"))
        {
            writeln!(text, "rite {name}() {{").unwrap();
            writeln!(calls, "    {name}();\n    io::println(\"{name}\");").unwrap();
        } else {
            writeln!(text, "{line}").unwrap();
        }
    }
    assert_eq!(calls.lines().count(), 2 * 84);
    writeln!(text, "rite main() {{\n{calls}}}").unwrap();
    let source = root.join("cultures.nc");
    fs::write(&source, text).unwrap();
    compare_native_output(root, reader, &source, &export(&source), 0);
}

fn compare_native_output(root: &Path, reader: &Path, source: &Path, mir: &str, exit: i32) {
    let lowered = run_reader(reader, mir, true);
    success(&lowered);
    let c_source = root.join("scalar.c");
    let executable = root.join("scalar");
    fs::write(&c_source, lowered.stdout).unwrap();
    compile_c(&[&c_source], &executable);
    let generated = Command::new(&executable)
        .current_dir(root)
        .env("NECROSIS_DEBUG_LEAKS", "1")
        .output()
        .unwrap();
    let incumbent = Command::new(DRIVER)
        .current_dir(root)
        .args(["run", "--release"])
        .arg(source)
        .output()
        .unwrap();
    assert_eq!(generated.status.code(), Some(exit));
    assert_eq!(incumbent.status.code(), Some(exit));
    assert_eq!(generated.stdout, incumbent.stdout);
    assert_eq!(generated.stderr, incumbent.stderr);
}

fn verify_c_reference_emission(root: &Path, reader: &Path) {
    let source = root.join("scalar-references.nc");
    fs::write(
        &source,
        r"
        rite forward(value: &'a mut int) -> &'a mut int { return value; }
        rite bump(value: &mut int) { *value = *value + 1; }
        rite toggle(value: &mut bool) { *value = !*value; }
        rite negate(value: &mut float) { *value = -*value; }
        rite change(value: &mut char) { *value = '🦠'; }

        rite main() {
            vessel mut count = 41;
            {
                vessel alias = forward(&mut count);
                io::println(*alias);
                bump(alias);
            };
            io::println(count);
            vessel mut flag = false;
            toggle(&mut flag);
            io::println(flag);
            vessel mut zero = 0.0;
            negate(&mut zero);
            io::println(zero);
            vessel mut glyph = '界';
            change(&mut glyph);
            io::println(glyph);
        }
        ",
    )
    .unwrap();
    compare_native_output(root, reader, &source, &export(&source), 0);

    let escaping = "mir 1\nrite 0 1 mut_int_ref 0:0:1\nname escape\nlocals int\ntemps mut_int_ref\nblock\n  at 0:0:1 borrow_local 0 0\n  return %0\nend\n";
    let rejected = run_reader(reader, escaping, true);
    assert!(!rejected.status.success());
    assert!(rejected.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&rejected.stderr).contains("borrows a local in the current frame")
    );
}

fn verify_c_string_emission(root: &Path, reader: &Path, sample: &Path) {
    let source = root.join("strings.nc");
    fs::write(
        &source,
        r#"
        rite join(left: str, right: str) -> str { return left ++ right; }
        rite change(value: &mut str) { *value = *value ++ "尾"; }
        rite main() {
            vessel mut value = join("a\0", "é🦠");
            io::println(value);
            io::println(value.len());
            io::println(value == "a\0é🦠");
            io::println(value != "a\0é界");
            io::println("a\0" != "a");
            change(&mut value);
            io::println(value);
            io::println("" ++ "");
            io::println("\"\\?,} /*");
            io::eprintln("stderr\0");
            panic("panic é\0");
        }
        "#,
    )
    .unwrap();
    compare_native_output(root, reader, &source, &export(&source), 1);

    let literal = "mir 1\nrite 0 0 void 0:0:1\nname main\nlocals\ntemps str\nblock\n  at 0:0:1 string 0 -6869\n  return\nend\n";
    success(&read(reader, literal));
    rejects(
        reader,
        sample,
        ["-0", "-ff", "-c080", "-eda080", "-f4908080", "6869"].map(|token| {
            (
                literal.replace("-6869", token),
                "invalid UTF-8 string literal encoding",
            )
        }),
    );
}

fn verify_c_import_emission(root: &Path, reader: &Path) {
    let project = root.join("c-imports");
    fs::create_dir(&project).unwrap();
    fs::write(
        project.join("Necrosis.toml"),
        "[native]\nsources = [\"bridge.c\"]\n",
    )
    .unwrap();
    let source = project.join("main.nc");
    fs::write(
        &source,
        r#"
        extern "C" rite bridge_set(n: int);
        extern "C" rite bridge_get() -> int;
        extern "C" rite bridge_subtract(left: int, right: int) -> int;
        extern "C" rite nec_double(n: int) -> int { return n * 2; }
        extern "C" rite nec_note(n: int) { io::println(n); }
        rite main() {
            bridge_set(-9223372036854775807 - 1);
            io::println(bridge_get());
            io::println(bridge_subtract(-12, 4));
        }
        "#,
    )
    .unwrap();
    let bridge = project.join("bridge.c");
    fs::write(
        &bridge,
        "#include <stdint.h>\nstatic int64_t saved;\nvoid bridge_set(int64_t n) { saved = n; }\n\
         int64_t bridge_get(void) { return saved; }\n\
         extern int64_t nec_double(int64_t);\n\
         extern void nec_note(int64_t);\n\
         int64_t bridge_subtract(int64_t left, int64_t right) {\n\
             nec_note(left); return nec_double(left - right);\n\
         }\n",
    )
    .unwrap();
    let mir = export(&source);
    let program = mir.parse::<necrosis_ir::Program>().unwrap();
    assert_eq!(program.to_string(), mir);
    assert_eq!(
        program
            .functions
            .iter()
            .filter(|function| function.c_export)
            .count(),
        2
    );
    let emitted = run_reader(reader, &mir, true);
    success(&emitted);
    let generated = project.join("generated.c");
    let executable = project.join("generated");
    fs::write(&generated, emitted.stdout).unwrap();
    compile_c(&[&generated, &bridge], &executable);
    let actual = Command::new(executable).output().unwrap();
    let source_text = fs::read_to_string(&source).unwrap();
    let seed = run_bootstrap(reader, &source_text, true, true, false);
    success(&seed);
    let seed_c = project.join("source-generated.c");
    let seed_executable = project.join("source-generated");
    fs::write(&seed_c, seed.stdout).unwrap();
    compile_c(&[&seed_c, &project.join("bridge.c")], &seed_executable);
    let seed_output = Command::new(seed_executable).output().unwrap();
    success(&seed_output);
    assert_eq!(seed_output.stdout, actual.stdout);
    let rust = Command::new(DRIVER)
        .arg("run")
        .arg("--release")
        .arg(&project)
        .output()
        .unwrap();
    success(&actual);
    success(&rust);
    assert_eq!(actual.stdout, b"-9223372036854775808\n-12\n-32\n");
    assert_eq!(actual.stdout, rust.stdout);
    for invalid in [
        mir.replace("name nec_double", "name nec_note"),
        mir.replace("name nec_double", "name malloc"),
    ] {
        assert!(invalid.parse::<necrosis_ir::Program>().is_err());
        let output = run_reader(reader, &invalid, true);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("C export name"));
    }
    let invalid = mir.replace("name bridge_set", "name bridge.set");
    assert_ne!(mir, invalid);
    let rejected = run_reader(reader, &invalid, true);
    assert!(!rejected.status.success());
    assert!(rejected.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&rejected.stderr).contains("invalid or reserved external C symbol")
    );
}

fn verify_c_aggregate_emission(root: &Path, reader: &Path) {
    let source = root.join("aggregates.nc");
    fs::write(
        &source,
        r#"
        graft std::collections::Vec;
        tissue Entry { item: Option[Result[float, str]], label: str, }
        rite make(mode: int) -> Entry {
            vessel item: Option[Result[float, str]] = match mode {
                0 => Some(Ok(1.25)),
                1 => Some(Err("bad\0input")),
                _ => None,
            };
            return Entry { item: item, label: "entry" };
        }
        rite show(value: Entry) {
            io::println(value.label);
            match value.item {
                Some(Ok(n)) => io::println(n),
                Some(Err(message)) => io::println(message),
                None => io::println(false),
            }
        }
        rite main() -> Result[int, str] {
            show(make(0));
            show(make(1));
            show(make(2));
            vessel mut numbers: Vec[int] = Vec::new();
            for n in 0..10 { numbers.push(n); }
            io::println(numbers[8]);
            io::println(numbers.len());
            match numbers.pop() { Some(n) => io::println(n), None => panic("empty"), }
            match numbers.get(-1) { Some(_) => panic("negative index"), None => io::println(false), }
            vessel mut flags: Vec[Option[bool]] = Vec::new();
            flags.push(None);
            flags.push(Some(true));
            match flags.pop() { Some(Some(flag)) => io::println(flag), _ => panic("wrong flag"), }
            match flags.pop() { Some(None) => io::println(false), _ => panic("wrong absence"), }
            vessel mut words: Vec[str] = Vec::new();
            words.push("é\0");
            io::println(words[0]);
            return Err("entry failed");
        }
        "#,
    )
    .unwrap();
    compare_native_output(root, reader, &source, &export(&source), 1);
}

fn verify_c_owner_emission(root: &Path, reader: &Path) {
    let source = root.join("owners.nc");
    fs::write(
        &source,
        r#"
        graft std::collections::Vec;
        tissue Wrapped { label: str, }
        rite consume(item: ~Wrapped, outcome: ~Result[int, str]) {
            io::println(item.label);
            match *outcome { Ok(n) => io::println(n), Err(_) => panic("missing"), }
        }
        tissue View { item: &mut int, }
        rite bump(value: View) { *value.item = *value.item + 1; }
        rite move_vector(value: ~Vec[int]) -> ~Vec[int] { return value; }
        rite inspect(value: ~int, text: ~str) {
            io::println(*value);
            io::println(*text);
        }
        rite main() -> int {
            vessel mut seed = 5;
            bump(View { item: &mut seed });
            vessel mut values: Vec[int] = Vec::new();
            values.push(seed);
            io::println(values.len());
            vessel mut owner = move_vector(~values);
            for n in 0..20 { owner.push(n); }
            io::println(owner[0]);
            io::println(owner.len());
            match owner.pop() { Some(n) => io::println(n), None => panic("missing"), }
            owner.push(99);
            vessel snapshot = *owner;
            io::println(snapshot.len());
            vessel mut flags: ~Vec[bool] = ~Vec::new();
            flags.push(true);
            match flags.get(0) { Some(flag) => io::println(*flag), None => panic("missing"), }
            inspect(~seed, ~"owner\0");
            consume(~(Wrapped { label: "owned record" }), ~Ok(7));
            return -214;
        }
        "#,
    )
    .unwrap();
    compare_native_output(root, reader, &source, &export(&source), 42);
}

fn compile_c(sources: &[&Path], executable: &Path) {
    success(
        &Command::new("clang")
            .args(["-std=c11", "-O2", "-Werror"])
            .args(sources)
            .args(["-lm", "-o"])
            .arg(executable)
            .output()
            .unwrap(),
    );
}

fn verify_c_collection_reference_emission(root: &Path, reader: &Path) {
    let source = root.join("collection-references.nc");
    fs::write(
        &source,
        r#"
        graft std::collections::Vec;
        rite fill(values: &mut Vec[int], limit: int) {
            for n in 0..limit { values.push(n * n); }
            values[0] = 100 + values.len();
        }
        rite append(words: &mut ~Vec[str], word: str) {
            words.push(word);
            words[0] = word ++ "!";
        }
        rite replace(words: &mut ~Vec[str]) {
            vessel mut fresh: ~Vec[str] = ~Vec::new();
            fresh.push("fresh");
            *words = fresh;
        }
        rite main() {
            vessel mut numbers: Vec[int] = Vec::new();
            fill(&mut numbers, 6);
            for n in numbers { io::println(n); }
            vessel mut words: ~Vec[str] = ~Vec::new();
            append(&mut words, "one");
            append(&mut words, "two");
            io::println(words[0]);
            io::println(words[1]);
            replace(&mut words);
            io::println(words[0]);
            io::println(words.len());
            io::println("abc" < "abd");
            io::println("abc" < "ab");
            io::println("abc" <= "abc");
            io::println("é" > "z");
            io::println("" >= "a");
            vessel mut flags: Vec[bool] = Vec::new();
            flags.push(true);
            flags[0] = false;
            io::println(flags[0]);
            flags[1] = true;
        }
        "#,
    )
    .unwrap();
    compare_native_output(root, reader, &source, &export(&source), 1);
}

fn verify_c_input_emission(root: &Path, reader: &Path) {
    let source = root.join("input.nc");
    fs::write(
        &source,
        r#"
        graft std::collections::Vec;
        rite main() {
            for argument in std::env::args() { io::println(argument); }
            match std::io::read_all() {
                Ok(text) => {
                    io::println(text.len());
                    match std::str::byte_at(&text, 1) {
                        Some(byte) => io::println(byte),
                        None => io::println("short"),
                    }
                    match std::str::byte_at(&text, 0 - 1) {
                        Some(byte) => io::println(byte),
                        None => io::println("negative"),
                    }
                },
                Err(message) => io::println(message),
            }
        }
        "#,
    )
    .unwrap();
    let lowered = run_reader(reader, &export(&source), true);
    success(&lowered);
    let c_source = root.join("input.c");
    let executable = root.join("input");
    fs::write(&c_source, lowered.stdout).unwrap();
    compile_c(&[&c_source], &executable);
    let long = "界".repeat(9000);
    let inputs = [
        (&b""[..], "0\nshort\nnegative\n".to_owned()),
        ("é\0".as_bytes(), "3\n169\nnegative\n".to_owned()),
        (long.as_bytes(), "27000\n149\nnegative\n".to_owned()),
        (b"\xff", "standard input is not valid UTF-8\n".to_owned()),
    ];
    for (input, expected) in inputs {
        let mut emitted = Command::new(&executable);
        emitted.args(["first", "二"]);
        let mut incumbent = Command::new(DRIVER);
        incumbent
            .arg("run")
            .arg(&source)
            .args(["--", "first", "二"]);
        for mut command in [emitted, incumbent] {
            let output = with_input(&mut command, input);
            success(&output);
            assert_eq!(
                String::from_utf8(output.stdout).unwrap(),
                format!("first\n二\n{expected}")
            );
        }
    }
}

fn with_input(command: &mut Command, input: &[u8]) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn verify_c_self_emission(root: &Path, bootstrap: &Path, seed: &Path, mir: &str) {
    let support = bootstrap.join("src/stream.c");
    let frontend = bootstrap.join("src/source.c");
    let c_source = root.join("bootstrap-generated.c");
    let first = root.join("bootstrap-first");
    let second = root.join("bootstrap-second");
    let seed_c = run_reader(seed, mir, true);
    success(&seed_c);
    fs::write(&c_source, &seed_c.stdout).unwrap();
    compile_c(&[&c_source, &support, &frontend], &first);

    let first_c = run_reader(&first, mir, true);
    success(&first_c);
    assert!(
        first_c.stdout == seed_c.stdout,
        "first generation changed C output"
    );
    fs::write(&c_source, &first_c.stdout).unwrap();
    compile_c(&[&c_source, &support, &frontend], &second);

    let second_c = run_reader(&second, mir, true);
    success(&second_c);
    assert!(
        second_c.stdout == seed_c.stdout,
        "second generation changed C output"
    );
    let fixture = export(&root.join("fib.nc"));
    let seed_check = read(seed, &fixture);
    let second_check = read(&second, &fixture);
    success(&seed_check);
    success(&second_check);
    assert_eq!(seed_check.stdout, second_check.stdout);
    let source = fs::read_to_string(root.join("fib.nc")).unwrap();
    let seed_c = run_bootstrap(seed, &source, true, true, false);
    let rebuilt_c = run_bootstrap(&second, &source, true, true, false);
    success(&seed_c);
    success(&rebuilt_c);
    assert!(
        seed_c.stdout == rebuilt_c.stdout,
        "rebuilt compiler changed source output"
    );
    let c_source = root.join("source-fib.c");
    fs::write(&c_source, rebuilt_c.stdout).unwrap();
    let executable = root.join("source-fib");
    compile_c(&[&c_source], &executable);
    let ran = Command::new(executable).output().unwrap();
    success(&ran);
    assert_eq!(ran.stdout, b"0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n");
}

fn verify_source_rebuild(root: &Path, bootstrap: &Path, seed: &Path) {
    let modules = bootstrap.join("src");
    let input = fs::read_to_string(modules.join("main.nc")).unwrap();
    let checked_mir = run_bootstrap_from(seed, &input, true, false, true, Some(&modules));
    success(&checked_mir);
    let checked_mir = String::from_utf8(checked_mir.stdout).unwrap();
    agree(root, seed, &root.join("source-rebuild.mir"), &checked_mir);

    let native_c = run_bootstrap_from(seed, &input, true, true, false, Some(&modules));
    success(&native_c);
    let source = root.join("source-rebuild.c");
    fs::write(&source, &native_c.stdout).unwrap();
    let support = modules.join("stream.c");
    let frontend = modules.join("source.c");
    let mut compiler = seed.to_path_buf();
    for stage in 1..=2 {
        compiler = root.join(format!("source-stage-{stage}"));
        compile_c(&[&source, &support, &frontend], &compiler);
        let emitted = run_bootstrap_from(&compiler, &input, true, true, false, Some(&modules));
        success(&emitted);
        assert!(
            emitted.stdout == native_c.stdout,
            "source rebuild drifted at stage {stage}"
        );
    }

    let fib = fs::read_to_string(root.join("fib.nc")).unwrap();
    let emitted = run_bootstrap(&compiler, &fib, true, true, false);
    success(&emitted);
    let seed_fib = run_bootstrap(seed, &fib, true, true, false);
    success(&seed_fib);
    assert_eq!(emitted.stdout, seed_fib.stdout);
    fs::write(&source, &emitted.stdout).unwrap();
    let executable = root.join("source-rebuild-fib");
    compile_c(&[&source], &executable);
    let ran = Command::new(executable).output().unwrap();
    success(&ran);
    assert_eq!(ran.stdout, b"0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n");
}

fn verify_source_matches(root: &Path, reader: &Path) {
    let source = r#"
        graft std::io;
        rite classify(n: int) -> int {
            return match n {
                -9223372036854775808 => 1,
                0 => return 2,
                1 => { vessel offset = 6; offset * 7 },
                2 => panic("unexpected match input"),
                other => match other < 0 { true => -other, false => other, },
            };
        }
        rite next(value: &mut int) -> int {
            *value = *value + 1;
            return *value;
        }
        rite choose(flag: bool) -> int {
            match flag { false => return 6, true => return 7, }
        }
        rite main() {
            vessel mut calls = 0;
            vessel label = match next(&mut calls) { 1 => "yes", _ => "no", };
            io::println(label);
            io::println(calls);
            io::println(classify(-9223372036854775808));
            io::println(classify(0));
            io::println(classify(1));
            io::println(classify(-8));
            io::println(classify(9));
            io::println(choose(false));
            io::println(choose(true));
            for n in 0..4 {
                match n {
                    0 => { continue; },
                    2 => { break; },
                    _ => io::println(n),
                }
            }
        }
    "#;
    let mir = run_bootstrap(reader, source, true, false, true);
    success(&mir);
    let mir = String::from_utf8(mir.stdout).unwrap();
    agree(root, reader, &root.join("source-match.mir"), &mir);
    assert!(mir
        .lines()
        .any(|line| line.trim_start().starts_with("switch %")));
    let path = root.join("source-match.nc");
    fs::write(&path, source).unwrap();
    compare_native_output(root, reader, &path, &mir, 0);

    for (invalid, expected) in [
        (
            "rite main() { match 0 { 0 => {}, } }",
            "match is not exhaustive",
        ),
        (
            "rite main() { match true { false => {}, } }",
            "match is not exhaustive",
        ),
        (
            "rite main() { match 0 { 0 => {}, -0 => {}, _ => {}, } }",
            "duplicate match pattern",
        ),
        (
            "rite main() { match true { true => {}, true => {}, _ => {}, } }",
            "duplicate match pattern",
        ),
        (
            "rite main() { match 0 { _ => {}, 0 => {}, } }",
            "unreachable match arm",
        ),
        (
            "rite main() { match true { 0 => {}, _ => {}, } }",
            "tissue mismatch",
        ),
        (
            "rite main() { vessel value = match 0 { 0 => 1, _ => false, }; }",
            "tissue mismatch",
        ),
        (
            "rite main() { match 0 { binding => {}, } io::println(binding); }",
            "unknown local name",
        ),
    ] {
        let rejected = run_bootstrap(reader, invalid, true, true, false);
        assert!(!rejected.status.success(), "{invalid}");
        assert!(rejected.stdout.is_empty(), "{invalid}");
        let stderr = String::from_utf8_lossy(&rejected.stderr);
        assert!(stderr.contains(expected), "{invalid} produced {stderr}");
    }
}

fn verify_source_types_and_loans(root: &Path, reader: &Path) {
    let source = r#"
        graft std::io;
        graft std::fmt;
        rite main() {
            vessel mut number = 1;
            update(&mut number, 41);
            io::println(number);
            vessel mut glyph = '雪';
            set(&mut glyph);
            io::println(glyph == LETTER);
            io::println('a' < LETTER);
            vessel mut n = -0.0;
            assign(&mut n);
            io::println(n % 2.0 == 1.5);
            io::println(-n == -3.5);
            io::println(rounded() == 3.5);
            vessel mut title = "old";
            rename(&mut title);
            io::eprintln(fmt::format("{{{}}} {} {}", title, number, true));
            io::println(fmt::format("{{}}"));
            io::println("{{}}");
            vessel LETTER = 'x';
            io::println(LETTER == 'x');
        }
        rite rounded() -> float { return FRACTION + 3.0; }
        rite update(value: &mut int, by: int) { add(&mut *value, by); }
        rite add(value: &mut int, by: int) { *value = *value + by; }
        rite set(value: &mut char) { *value = LETTER; }
        rite assign(value: &mut float) { *value = rounded(); }
        rite rename(value: &mut str) { *value = TEXT; }
        fossil LETTER: char = '🦠';
        fossil FRACTION: float = 0.5;
        fossil TEXT: str = "necrosis";
    "#;
    let path = root.join("source-scalars.nc");
    fs::write(&path, source).unwrap();
    let c = run_bootstrap(reader, source, true, true, false);
    success(&c);
    let c_path = root.join("source-scalars.c");
    let executable = root.join("source-scalars");
    fs::write(&c_path, c.stdout).unwrap();
    compile_c(&[&c_path], &executable);
    let actual = Command::new(executable).output().unwrap();
    let expected = Command::new(DRIVER)
        .args(["run", "--release"])
        .arg(path)
        .output()
        .unwrap();
    success(&expected);
    success(&actual);
    assert_eq!(actual.stdout, expected.stdout);
    assert_eq!(actual.stderr, expected.stderr);
    verify_source_rejections(reader);
}

fn verify_source_rejections(reader: &Path) {
    for (source, message) in [
        ("rite main() { io::println('ab'); }", "one Unicode scalar"),
        ("rite main() { io::println(1.2__3); }", "invalid decimal separator"),
        ("fossil INVALID: bool = 1; rite main() {}", "fossil tissue mismatch"),
        ("rite main() { panic(\"{} {}\", 1); }", "missing format argument"),
        ("rite main() { fmt::format(\"{}\", 1.0); }", "format argument must have tissue"),
        ("rite main() { vessel n = 1; take(&mut n); } rite take(n: &mut int) {}", "mutable vessel"),
        ("rite main() { vessel mut n = 1; take(&mut n, &mut n); } rite take(n: &mut int, m: &mut int) {}", "already mutably borrowed"),
        ("rite main() { vessel mut n = 1; take(&mut n, read(&mut n)); } rite take(n: &mut int, v: int) {} rite read(n: &mut int) -> int { return *n; }", "already mutably borrowed"),
        ("rite main() { vessel mut n = 1; take(&mut n, n); } rite take(n: &mut int, v: int) {}", "already mutably borrowed"),
        ("rite main() {} rite escape(n: &mut int) -> int { return n; }", "requires dereference"),
    ] {
        let rejected = run_bootstrap(reader, source, true, true, false);
        assert!(!rejected.status.success(), "{source}");
        assert!(rejected.stdout.is_empty(), "{source}");
        let stderr = String::from_utf8_lossy(&rejected.stderr);
        assert!(stderr.contains(message), "{source} produced {stderr}");
    }
}

fn verify_source_modules(root: &Path, reader: &Path) {
    let directory = root.join("seed-modules");
    fs::create_dir(&directory).unwrap();
    // Use an unimported same-name declaration in the root and the helper's
    // private namespace to ensure lookups are keyed by both name and module.
    fs::write(
        directory.join("helpers.nc"),
        "expose rite twice(n: int) -> int { return n * 2; } expose fossil OFFSET: int = 2;
         rite scale() -> int { return 0; }",
    )
    .unwrap();
    fs::write(
        directory.join("math.nc"),
        "graft helpers::twice; graft helpers::OFFSET; expose rite scale(n: int) -> int { return twice(n) + OFFSET; }
         rite private() -> int { return 0; }",
    )
    .unwrap();
    let source = "graft math::scale; graft helpers::OFFSET; rite twice() -> int { return 0; }
                  rite main() -> int { return scale(20) + twice() + OFFSET - 2; }";
    let emitted = run_bootstrap_from(reader, source, true, true, false, Some(&directory));
    success(&emitted);
    let c_path = root.join("source-modules.c");
    let executable = root.join("source-modules");
    fs::write(&c_path, emitted.stdout).unwrap();
    compile_c(&[&c_path], &executable);
    assert_eq!(Command::new(executable).status().unwrap().code(), Some(42));

    for (source, expected) in [
        (
            "graft math::private; rite main() {}",
            "requires an exposed declaration",
        ),
        (
            "graft missing::rite_name; rite main() {}",
            "could not open module",
        ),
        (
            "graft math::scale; graft math::scale; rite main() {}",
            "duplicate graft name",
        ),
        (
            "graft math::scale; rite scale() {} rite main() {}",
            "graft conflicts",
        ),
    ] {
        let rejected = run_bootstrap_from(reader, source, true, true, false, Some(&directory));
        assert!(!rejected.status.success(), "{source}");
        assert!(rejected.stdout.is_empty(), "{source}");
        let stderr = String::from_utf8_lossy(&rejected.stderr);
        assert!(stderr.contains(expected), "{source} produced {stderr}");
    }
}

fn verify_source_seed(root: &Path, reader: &Path) {
    let text = r#"
        graft std::io;
        /* A nested /* block */ comment. */
        rite main() -> int {
            io::println(false && probe());
            io::println(true || probe());
            io::println(true && probe());
            io::println(false || probe());
            vessel mut total: int = 0;
            for n in -2..6 {
                if n < 0 { continue; }
                if n == 4 { break; }
                vessel mut step = 0;
                while step < 4 {
                    step = step + 1;
                    if step == 1 { continue; }
                    if step == 3 { break; }
                    total = total + n;
                }
            }
            if total < 4 { io::println(0); }
            else if total == 6 { io::println(classify(total)); }
            else { io::println(2); }
            io::println(-9223372036854775808);
            return 42;
        }
        rite probe() -> bool {
            io::println("probe");
            return true;
        }
        rite classify(value: int) -> str {
            if value > 0 { return "é\0" ++ "🦠"; }
            else { return "no"; }
        }
    "#;
    let path = root.join("source-seed.nc");
    fs::write(&path, text).unwrap();
    let mir = run_bootstrap(reader, text, true, false, true);
    success(&mir);
    let parsed = String::from_utf8(mir.stdout)
        .unwrap()
        .parse::<necrosis_ir::Program>()
        .unwrap();
    assert_eq!(parsed.functions.len(), 3);

    let c = run_bootstrap(reader, text, true, true, false);
    success(&c);
    let c_file = root.join("source-seed.c");
    fs::write(&c_file, c.stdout).unwrap();
    let executable = root.join("source-seed");
    compile_c(&[&c_file], &executable);
    let actual = Command::new(executable).output().unwrap();
    let expected = Command::new(DRIVER)
        .args(["run", "--release"])
        .arg(path)
        .output()
        .unwrap();
    assert_eq!(actual.status.code(), Some(42));
    assert_eq!(actual.status.code(), expected.status.code());
    assert_eq!(actual.stdout, expected.stdout);
    assert_eq!(actual.stderr, expected.stderr);

    for (invalid, message) in [
        ("rite main() { vessel n = 1; n = 2; }", "immutable vessel"),
        (
            "rite main() { io::println(missing); }",
            "unknown local name",
        ),
        ("rite main() { io::println(1 + true); }", "tissue mismatch"),
        ("rite main() { fake(); }", "unknown rite"),
        ("rite main() { break; }", "outside a loop"),
        (
            "rite main() { io::println(9223372036854775808); }",
            "literal is out of range",
        ),
        ("rite main() { /* open", "unterminated block comment"),
        ("rite main() { io::println(1);", "unterminated rite body"),
    ] {
        let rejected = run_bootstrap(reader, invalid, true, true, false);
        assert!(!rejected.status.success());
        assert!(rejected.stdout.is_empty());
        assert!(String::from_utf8_lossy(&rejected.stderr).contains(message));
    }
}

fn verify_flow(root: &Path, reader: &Path, sample: &Path) {
    let prefix = "mir 1\nrite 0 0 int 0:0:1\nname main\nlocals\ntemps int\n";
    let out_of_order = format!(
        "{prefix}block\n  jump 2\nblock\n  return %0\nblock\n  at 0:0:1 add 0 1 2\n  jump 1\nend\n"
    );
    agree(root, reader, sample, &out_of_order);
    let loop_body = format!(
        "{prefix}block\n  at 0:0:1 add 0 1 2\n  jump 1\nblock\n  branch true 2 3\nblock\n  jump 1\nblock\n  return %0\nend\n"
    );
    agree(root, reader, sample, &loop_body);
    rejects(reader, sample, [
        (format!("{prefix}block\n  branch true 1 2\nblock\n  at 0:0:1 add 0 1 2\n  jump 3\nblock\n  jump 3\nblock\n  return %0\nend\n"),
         "not available on every path"),
        (format!("{prefix}block\n  at 0:0:1 add 0 %0 1\n  return %0\nend\n"),
         "not available on every path"),
        (format!("{prefix}block\n  jump 1\nblock\n  branch true 2 3\nblock\n  at 0:0:1 add 0 1 2\n  jump 1\nblock\n  return %0\nend\n"),
         "not available on every path"),
        (out_of_order.replace("jump 2", "jump 1"), "unreachable block"),
    ]);
}

fn verify_calls(root: &Path, reader: &Path, sample: &Path) {
    let forward = "mir 1\nrite 10 0 int 0:0:1\nname main\nlocals\ntemps int\nblock\n  at 0:0:1 call 0 @9000000000 7\n  return %0\nend\nrite 9000000000 1 int 0:0:1\nname target\nlocals int\ntemps int\nblock\n  at 0:0:1 call 0 @10\n  return %0\nend\n";
    agree(root, reader, sample, forward);
    let (entry, target) = forward
        .strip_prefix("mir 1\n")
        .unwrap()
        .split_once("rite 9000000000")
        .unwrap();
    let unsorted = format!("mir 1\nrite 9000000000{target}{entry}");
    agree(root, reader, sample, &unsorted);
    let unsorted_duplicate = format!("{unsorted}{entry}");
    rejects(
        reader,
        sample,
        [(unsorted_duplicate, "duplicate rite symbol")],
    );
    fs::write(sample, forward).unwrap();
    let file = Command::new(reader)
        .stdin(fs::File::open(sample).unwrap())
        .output()
        .unwrap();
    success(&file);
    assert_eq!(file.stdout, b"MIR structure accepted\n2\n2\n");
    let calls = [
        (
            forward.replace("@9000000000 7", "@9000000001 7"),
            "unknown rite",
        ),
        (
            forward.replace("@9000000000 7", "@9000000000"),
            "wrong rite argument count",
        ),
        (
            forward.replace("@9000000000 7", "@9000000000 true"),
            "argument tissue mismatch",
        ),
        (
            forward.replace("call 0 @9000000000", "call _ @9000000000"),
            "call result",
        ),
        (
            forward.replacen("temps int", "temps bool", 1),
            "tissue mismatch",
        ),
        (
            forward.replace("rite 9000000000 1", "rite 10 1"),
            "duplicate rite symbol",
        ),
    ];
    rejects(reader, sample, calls);
}

fn verify_frame_borrow_returns(root: &Path, reader: &Path, sample: &Path) {
    let direct = "mir 1
rite 0 1 mut_int_ref 0:0:1
name borrow
locals int
temps mut_int_ref
block
  at 0:0:1 borrow_local 0 0
  return %0
end
";
    let joins = "mir 1
rite 0 2 mut_int_ref 0:0:1
name relay
locals mut_int_ref int mut_int_ref
temps mut_int_ref mut_int_ref mut_int_ref
block
  at 0:0:1 load 0 0
  branch true 1 2
block
  at 0:0:1 borrow_local 1 1
  at 0:0:1 store 2 %1
  at 0:0:1 store 2 %0
  jump 3
block
  at 0:0:1 store 2 %0
  jump 3
block
  at 0:0:1 load 2 2
  return %2
end
";
    let with_loop = joins.replace("  return %2", "  branch false 1 4\nblock\n  return %2");
    let bypass = joins.replace(
        "  at 0:0:1 store 2 %1\n  at 0:0:1 store 2 %0",
        "  at 0:0:1 store 2 %1",
    );
    let backedge = with_loop.replace("branch true 1 2", "jump 2").replace(
        "  at 0:0:1 store 2 %1\n  at 0:0:1 store 2 %0",
        "  at 0:0:1 store 2 %1",
    );
    let copies = bypass
        .replace(
            "temps mut_int_ref mut_int_ref mut_int_ref",
            "temps mut_int_ref mut_int_ref mut_int_ref mut_int_ref",
        )
        .replace(
            "  return %2",
            "  at 0:0:1 store 0 %2\n  at 0:0:1 load 3 0\n  return %3",
        );
    for valid in [joins, &with_loop] {
        agree(root, reader, sample, valid);
    }
    let escape = "return value borrows a local in the current frame";
    rejects(
        reader,
        sample,
        [
            (direct.into(), escape),
            (bypass, escape),
            (backedge, escape),
            (copies, escape),
        ],
    );
}

fn verify_borrow_calls(root: &Path, reader: &Path, sample: &Path) {
    let entry = "rite 0 2 mut_int_ref 0:0:1
name entry
locals mut_int_ref int
temps mut_int_ref mut_int_ref mut_int_ref
block
  at 0:0:1 load 0 0
  at 0:0:1 borrow_local 1 1
  at 0:0:1 call 2 @9000000000 %0 %1
  return %2
end
";
    let relay = "rite 9000000000 2 mut_int_ref 0:0:1
name relay
locals mut_int_ref mut_int_ref
temps mut_int_ref mut_int_ref mut_int_ref
block
  at 0:0:1 load 0 0
  at 0:0:1 load 1 1
  at 0:0:1 call 2 @2 %1 %0
  return %2
end
";
    let recur = "rite 2 2 mut_int_ref 0:0:1
name recur
locals mut_int_ref mut_int_ref mut_int_ref
temps mut_int_ref mut_int_ref mut_int_ref mut_int_ref
block
  at 0:0:1 load 0 0
  at 0:0:1 load 1 1
  branch true 1 2
block
  at 0:0:1 store 2 %1
  jump 3
block
  at 0:0:1 call 2 @9000000000 %1 %0
  at 0:0:1 store 2 %2
  jump 3
block
  at 0:0:1 load 3 2
  return %3
end
";
    let forward = format!("mir 1\n{entry}{relay}{recur}");
    let reverse = format!("mir 1\n{recur}{relay}{entry}");
    let cyclic_only = recur
        .replace("at 0:0:1 store 2 %1", "jump 2")
        .replace("  jump 2\n  jump 3", "  jump 2");
    let no_base = format!("mir 1\n{entry}{relay}{cyclic_only}").replace("%0 %1", "%1 %0");
    for valid in [&forward, &reverse, &no_base] {
        agree(root, reader, sample, valid);
    }

    let unsafe_forward = forward.replace("@9000000000 %0 %1", "@9000000000 %1 %0");
    rejects(
        reader,
        sample,
        [
            (
                unsafe_forward.clone(),
                "return value borrows a local in the current frame",
            ),
            (
                forward.replace("store 2 %1", "store 2 %0"),
                "return value borrows a local in the current frame",
            ),
        ],
    );
    // Regular-file replay must honor a nonzero starting offset and retain the
    // original return-line location when the caller is verified a second time.
    fs::write(sample, format!("prefix\n{unsafe_forward}")).unwrap();
    let mut input = fs::File::open(sample).unwrap();
    std::io::Seek::seek(&mut input, std::io::SeekFrom::Start(7)).unwrap();
    let result = Command::new(reader).stdin(input).output().unwrap();
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("MIR line 10: return value borrows a local"),
        "{stderr}"
    );
}

fn verify_record_reference_writes(root: &Path, reader: &Path, sample: &Path) {
    let writes = "mir 1
rite 0 2 void 0:0:1
name write_refs
locals local_record int local_record
temps mut_int_ref local_record local_record local_record local_record
block
  at 0:0:1 borrow_local 0 1
  at 0:0:1 load 1 0
  branch true 1 2
block
  at 0:0:1 call 2 record_new 1
  at 0:0:1 store 2 %1
  at 0:0:1 store 2 %2
  jump 3
block
  at 0:0:1 call 3 record_new 1
  at 0:0:1 store 2 %3
  jump 3
block
  at 0:0:1 load 4 2
  at 0:0:1 call _ record_set %4 0 %0
  return
end
";
    let alloc = "rite 1 0 local_record 0:0:1
name allocate
locals
temps local_record
block
  at 0:0:1 call 0 record_new 1
  return %0
end
";
    let looped = writes.replace("  return\nend", "  branch false 2 4\nblock\n  return\nend");
    for valid in [writes, &looped] {
        agree(root, reader, sample, valid);
    }
    let foreign = "stack references can only initialize a record created in the current rite";
    let returned = writes.replace("call 3 record_new 1", "call 3 @1") + alloc;
    rejects(
        reader,
        sample,
        [
            (writes.replace("  at 0:0:1 store 2 %2\n", ""), foreign),
            (writes.replace("record_set %4", "record_set %1"), foreign),
            (looped.replace("store 2 %3", "store 2 %1"), foreign),
            (returned, foreign),
        ],
    );
}

fn verify_record_field_borrows(root: &Path, reader: &Path, sample: &Path) {
    let projected = "mir 1
rite 0 3 mut_int_ref 0:0:1
name project
locals mut_int_ref int int local_record
temps mut_int_ref mut_int_ref local_record local_record int mut_int_ref
block
  at 0:0:1 load 0 0
  at 0:0:1 borrow_local 1 1
  at 0:0:1 call 2 record_new 2
  at 0:0:1 store 3 %2
  at 0:0:1 load 3 3
  at 0:0:1 load 4 2
  at 0:0:1 call _ record_set %2 0 %0
  at 0:0:1 call _ record_set %3 1 %1
  at 0:0:1 call 5 record_get %2 0
  return %5
end
";
    let later = projected.replace(
        "  at 0:0:1 call _ record_set %3 1 %1\n  at 0:0:1 call 5 record_get %2 0",
        "  at 0:0:1 call 5 record_get %2 0\n  at 0:0:1 call _ record_set %3 0 %1",
    );
    let looped = later
        .replace(
            "  at 0:0:1 call 5 record_get %2 0",
            "  jump 1\nblock\n  at 0:0:1 call 5 record_get %2 0",
        )
        .replace("  return %5", "  branch false 1 2\nblock\n  return %5");
    let branching = projected.replace(
        "  at 0:0:1 call _ record_set %3 1 %1",
        "  branch true 1 2\nblock\n  at 0:0:1 call _ record_set %3 0 %1\n  jump 2\nblock",
    );
    let returns_record = projected
        .replace("rite 0 3 mut_int_ref", "rite 0 3 local_record")
        .replace("return %5", "return %2");
    let distinct = projected
        .replace("at 0:0:1 load 3 3", "at 0:0:1 call 3 record_new 2")
        .replace("record_set %3 1 %1", "record_set %3 0 %1");
    let safe_record = returns_record.replace("record_set %3 1 %1", "record_set %3 1 %0");
    let caller = "mir 1
rite 9 1 mut_int_ref 0:0:1
name caller
locals int
temps mut_int_ref mut_int_ref
block
  at 0:0:1 borrow_local 0 0
  at 0:0:1 call 1 @0 %0 0 0
  return %1
end
";
    let forwarded = format!("{caller}{}", projected.strip_prefix("mir 1\n").unwrap());
    let escape = "return value borrows a local in the current frame";
    for valid in [projected, &later, &distinct, &safe_record] {
        agree(root, reader, sample, valid);
    }
    rejects(
        reader,
        sample,
        [
            (
                projected.replace("record_get %2 0", "record_get %2 1"),
                escape,
            ),
            (
                projected.replace("record_get %2 0", "record_get %2 %4"),
                escape,
            ),
            (
                projected.replace("record_set %3 1", "record_set %3 %4"),
                escape,
            ),
            (looped, escape),
            (branching, escape),
            (returns_record, escape),
            (forwarded, escape),
        ],
    );
}

fn verify_record_borrow_calls(root: &Path, reader: &Path, sample: &Path) {
    let caller = "mir 1
rite 0 2 mut_int_ref 0:0:1
name caller
locals mut_int_ref int
temps mut_int_ref mut_int_ref local_record local_record local_record mut_int_ref
block
  at 0:0:1 load 0 0
  at 0:0:1 borrow_local 1 1
  at 0:0:1 call 2 @1 %0
  at 0:0:1 call 3 @2 %2
  at 0:0:1 call 4 @2 %3
  at 0:0:1 call 5 @3 %4
  return %5
end
";
    let make = "rite 1 1 local_record 0:0:1
name make
locals mut_int_ref
temps mut_int_ref local_record
block
  at 0:0:1 load 0 0
  at 0:0:1 call 1 record_new 1
  at 0:0:1 call _ record_set %1 0 %0
  return %1
end
";
    let relay = "rite 2 1 local_record 0:0:1
name relay
locals local_record
temps local_record
block
  at 0:0:1 load 0 0
  return %0
end
";
    let recursive = relay
        .replace("temps local_record", "temps local_record local_record")
        .replace(
            "  return %0",
            "  branch true 1 2\nblock\n  return %0\nblock\n  at 0:0:1 call 1 @2 %0\n  return %1",
        );
    let project = "rite 3 1 mut_int_ref 0:0:1
name project
locals local_record
temps local_record mut_int_ref
block
  at 0:0:1 load 0 0
  at 0:0:1 call 1 record_get %0 0
  return %1
end
";
    let forward = format!("{caller}{make}{relay}{project}");
    let recursive_chain = format!("{caller}{make}{recursive}{project}");
    let local = caller.replace(
        "call 2 @1 %0",
        "call 2 record_new 1\n  at 0:0:1 call _ record_set %2 0 %0",
    );
    let local_chain = format!("{local}{relay}{project}");
    let delayed = local
        .replace("  at 0:0:1 call _ record_set %2 0 %0\n", "")
        .replace(
            "  at 0:0:1 call 3 @2 %2",
            "  at 0:0:1 call 3 @2 %2\n  at 0:0:1 call _ record_set %2 0 %1",
        );
    let delayed_chain = format!("{delayed}{relay}{project}");
    for valid in [&forward, &local_chain, &delayed_chain, &recursive_chain] {
        agree(root, reader, sample, valid);
    }
    let escape = "return value borrows a local in the current frame";
    let foreign = "stack references can only initialize a record created in the current rite";
    rejects(
        reader,
        sample,
        [
            (forward.replace("@1 %0", "@1 %1"), escape),
            (recursive_chain.replace("@1 %0", "@1 %1"), escape),
            (
                local_chain.replace("record_set %2 0 %0", "record_set %2 0 %1"),
                escape,
            ),
            (
                forward
                    .replace("call 5 @3 %4", "call 5 record_get %4 0")
                    .replace("@1 %0", "@1 %1"),
                escape,
            ),
            (
                forward.replace(
                    "  return %5",
                    "  at 0:0:1 call _ record_set %4 0 %1\n  return %5",
                ),
                foreign,
            ),
        ],
    );
}

fn verify_intrinsics(root: &Path, reader: &Path, sample: &Path) {
    let calls = "mir 1
rite 0 0 void 0:0:1
name intrinsics
locals int
temps str int bool_vec bool map:bool:str owned:queue:str option owned_vec record result
block
  at 0:0:1 string 0 -6869
  at 0:0:1 call 1 str_len %0
  at 0:0:1 call _ assert_eq %1 2
  at 0:0:1 call 2 typed_vec_new
  at 0:0:1 call _ typed_vec_push %2 true
  at 0:0:1 call 3 typed_vec_index %2 0
  at 0:0:1 call 4 map_new
  at 0:0:1 call _ map_insert %4 %3 %0
  at 0:0:1 call 5 own_collection
  at 0:0:1 owned_collection _ %5 queue_push %0
  at 0:0:1 owned_collection 6 %5 queue_pop
  at 0:0:1 call 7 own_vector
  at 0:0:1 owned_vec _ %7 push %1
  at 0:0:1 call 8 record_new 1
  at 0:0:1 call _ record_set %8 0 %6
  at 0:0:1 call 9 result_ok %6
  at 0:0:1 drop_owned %5
  at 0:0:1 drop_owned %7
  return
end
";
    agree(root, reader, sample, calls);
    let bad_call = "invalid intrinsic signature";
    let bad_owner = "invalid owned operation signature";
    rejects(
        reader,
        sample,
        [
            (calls.replace("str_len %0", "unknown_builtin %0"), bad_call),
            (calls.replace("str_len %0", "str_len true"), bad_call),
            (calls.replace("str_len %0", "str_len %0 0"), bad_call),
            (calls.replace("call 1 str_len", "call _ str_len"), bad_call),
            (calls.replace("str_len %0", "str_trim %0"), bad_call),
            (
                calls.replace("assert_eq %1 2", "assert_eq %1 true"),
                bad_call,
            ),
            (
                calls.replace("typed_vec_push %2 true", "typed_vec_push %2 2"),
                bad_call,
            ),
            (
                calls.replace("map_insert %4 %3 %0", "map_insert %4 %0 %3"),
                bad_call,
            ),
            (
                calls.replace("own_collection\n", "own_collection %2\n"),
                bad_call,
            ),
            (calls.replace("own_vector\n", "own_vector %4\n"), bad_call),
            (
                calls.replace("record_set %8 0 %6", "record_set %8 false %6"),
                bad_call,
            ),
            (calls.replace("result_ok %6", "result_ok %8 2"), bad_call),
            (calls.replace("queue_push %0", "queue_push 3"), bad_owner),
            (calls.replace("queue_pop", "map_len"), bad_owner),
            (calls.replace("queue_pop", "queue_new"), bad_owner),
            (calls.replace("push %1", "push true"), bad_owner),
            (calls.replace("push %1", "push _"), bad_owner),
            (calls.replace("push %1", "pop %1"), bad_owner),
        ],
    );
}

fn verify_input_intrinsics(root: &Path, reader: &Path, sample: &Path) {
    let added = "mir 1
rite 0 0 bool 0:0:1
name added
locals
temps str option result str_vec handle bool_vec bool
block
  at 0:0:1 string 0 -6869
  at 0:0:1 call 1 str_byte_at %0 0
  at 0:0:1 call 2 read_all
  at 0:0:1 call 3 args
  at 0:0:1 call 4 vec_new
  at 0:0:1 call _ vec_set %4 0 7
  at 0:0:1 call 5 typed_vec_new
  at 0:0:1 call _ typed_vec_set %5 0 true
  at 0:0:1 lt 6 %0 %0
  return %6
end
";
    agree(root, reader, sample, added);
    let bad_call = "invalid intrinsic signature";
    rejects(
        reader,
        sample,
        [
            (added.replace("byte_at %0 0", "byte_at %0 %0"), bad_call),
            (added.replace("read_all", "read_all 1"), bad_call),
            (added.replace("args", "args %0"), bad_call),
            (
                added.replace("vec_set %4 0 7", "vec_set %4 0 true"),
                bad_call,
            ),
            (
                added.replace("vec_set %5 0 true", "vec_set %5 0 1"),
                bad_call,
            ),
            (
                added.replace("vec_set %5 0 true", "vec_set %5 true"),
                bad_call,
            ),
            (
                added.replace("lt 6 %0 %0", "lt 6 true true"),
                "invalid binary operand tissue",
            ),
        ],
    );
}

fn verify_tissues(root: &Path, reader: &Path, sample: &Path) {
    let signature = "mir 1
rite 0 1 map:bool:str 0:0:1
name caller
locals map:bool:str
temps map:bool:str map:bool:str
block
  at 0:0:1 load 0 0
  at 0:0:1 call 1 @1 %0
  return %1
end
rite 1 1 map:bool:str 0:0:1
name callee
locals map:bool:str
temps map:bool:str
block
  at 0:0:1 load 0 0
  return %0
end
";
    agree(root, reader, sample, signature);
    // Only queue:int aliases its bare counterpart in the MIR reader.
    let alias = signature.replace("map:bool:str", "queue").replacen(
        "temps queue queue",
        "temps queue:int queue",
        1,
    );
    agree(root, reader, sample, &alias);

    // Cover the finite composite grammar without creating or retaining runtime collections.
    let mut slots = String::from("mir 1\nrite 0 0 void 0:0:1\nname grammar\nlocals");
    let keys = ["int", "bool", "char", "str"];
    let values = [
        "int", "str", "bool", "float", "char", "record", "option", "result",
    ];
    for key in keys {
        write!(slots, " set:{key} owned:set:{key}").unwrap();
        for value in values {
            write!(slots, " map:{key}:{value} owned:map:{key}:{value}").unwrap();
        }
    }
    for value in values {
        write!(slots, " queue:{value} owned:queue:{value}").unwrap();
    }
    slots.push_str("\ntemps\nblock\n  return\nend\n");
    agree(root, reader, sample, &slots);

    let mut bad = vec![
        (
            signature.replacen(
                "temps map:bool:str map:bool:str",
                "temps map:bool:str map:bool:int",
                1,
            ),
            "tissue mismatch",
        ),
        (
            signature.replacen("rite 0 1 map:bool:str", "rite 0 1 map:char:str", 1),
            "tissue mismatch",
        ),
        (
            signature.replacen("rite 0 1 map:bool:str", "rite 0 1 mistyped", 1),
            "invalid return tissue",
        ),
    ];
    for spelling in [
        "opaque",
        "map:int",
        "map:float:int",
        "map:int:void",
        "set:record",
        "queue:handle",
        "owned:record",
        "owned:owned:queue",
        "map:bool:str:int",
    ] {
        bad.push((
            signature.replacen("locals map:bool:str", &format!("locals {spelling}"), 1),
            "invalid slot tissue",
        ));
    }
    for (original, other) in [
        ("map:str:int", "map"),
        ("set:int", "set"),
        ("queue:bool", "queue:int"),
    ] {
        let (entry, target) = signature.split_once("rite 1 1").unwrap();
        let entry = entry.replace("map:bool:str", original);
        let target = target.replace("map:bool:str", other);
        bad.push((
            format!("{entry}rite 1 1{target}"),
            "argument tissue mismatch",
        ));
    }
    rejects(reader, sample, bad);
}

fn verify_references_and_owners(root: &Path, reader: &Path, sample: &Path) {
    let references = "mir 1
rite 0 1 int 0:0:1
name refs
locals int
temps mut_int_ref int
block
  at 0:0:1 borrow_local 0 0
  at 0:0:1 store_ref %0 12
  at 0:0:1 load_ref 1 %0
  return %1
end
";
    let owners = "mir 1
rite 0 1 queue:bool 0:0:1
name owners
locals owned:queue:bool
temps owned:queue:bool queue:bool
block
  at 0:0:1 take_owned 0 0
  at 0:0:1 read_owned 1 %0
  at 0:0:1 drop_owned %0
  at 0:0:1 drop_owned 0
  return %1
end
";
    agree(root, reader, sample, references);
    agree(root, reader, sample, owners);
    rejects(
        reader,
        sample,
        [
            (
                references.replace("borrow_local 0 0", "borrow_local 0 9"),
                "slot index out of range",
            ),
            (
                references.replace("temps mut_int_ref int", "temps mut_bool_ref int"),
                "tissue mismatch",
            ),
            (
                references.replace("store_ref %0 12", "store_ref %0 false"),
                "tissue mismatch",
            ),
            (
                references.replace("load_ref 1 %0", "load_ref 1 12"),
                "requires a mutable reference",
            ),
            (
                owners.replace("take_owned 0 0", "load 0 0"),
                "owned locals require",
            ),
            (
                owners.replace("read_owned 1 %0", "read_owned 1 %bad"),
                "invalid integer",
            ),
            (
                owners.replace("drop_owned %0", "drop_owned %1"),
                "requires an owned slot",
            ),
            (
                owners.replace(
                    "temps owned:queue:bool queue:bool",
                    "temps owned:queue:bool queue:int",
                ),
                "tissue mismatch",
            ),
            (
                owners.replace(
                    "  at 0:0:1 take_owned 0 0\n  at 0:0:1 read_owned 1 %0",
                    "  at 0:0:1 read_owned 1 %0\n  at 0:0:1 take_owned 0 0",
                ),
                "not available on every path",
            ),
        ],
    );
}

fn verify_externs(root: &Path, reader: &Path, sample: &Path) {
    let external =
        "mir 1\nrite 0 1 int 0:0:1\nname external\nlocals int\ntemps\nblock\n  extern\nend\n";
    agree(root, reader, sample, external);
    rejects(
        reader,
        sample,
        [
            (
                external.replace("locals int", "locals bool"),
                "tissue mismatch",
            ),
            (
                external.replace("locals int", "locals int int"),
                "external C rite requires",
            ),
            (
                external.replace("temps", "temps int"),
                "external C rite requires",
            ),
            (
                external.replace("  extern", "  at 0:0:1 store 0 1\n  extern"),
                "external C rite requires",
            ),
            (
                external.replace("  extern", "  extern\nblock\n  return %0"),
                "cannot have more blocks",
            ),
        ],
    );
}

fn verify_local_initialization(root: &Path, reader: &Path, sample: &Path) {
    let diamond = "mir 1
rite 0 0 int 0:0:1
name diamond
locals int
temps int
block
  branch true 1 2
block
  at 0:0:1 store 0 11
  jump 3
block
  at 0:0:1 store 0 22
  jump 3
block
  at 0:0:1 load 0 0
  return %0
end
";
    let cycle = diamond.replace("  return %0", "  branch false 2 4\nblock\n  return %0");
    let parameter = diamond
        .replace("rite 0 0 int", "rite 0 1 int")
        .replace("  at 0:0:1 store 0 11\n", "");
    let owners = "mir 1
rite 0 1 int 0:0:1
name owners
locals owned_int
temps owned_int int
block
  at 0:0:1 take_owned 0 0
  at 0:0:1 store 0 %0
  at 0:0:1 read_owned 1 0
  return %1
end
";
    for valid in [diamond, &cycle, &parameter, owners] {
        agree(root, reader, sample, valid);
    }
    let missing = "not initialized on every path";
    rejects(reader, sample, [
        (diamond.replace("  at 0:0:1 store 0 22\n", ""), missing),
        (cycle.replace("  at 0:0:1 store 0 11\n", ""), missing),
        (diamond.replace("  at 0:0:1 load 0 0", "  at 0:0:1 load 0 0\n  at 0:0:1 store 0 33")
            .replace("  at 0:0:1 store 0 11\n", "").replace("  at 0:0:1 store 0 22\n", ""), missing),
        (owners.replace("  at 0:0:1 store 0 %0\n", ""), missing),
        (owners.replace("  at 0:0:1 store 0 %0\n", "  jump 1\nblock\n"), missing),
        (owners.replace("  at 0:0:1 read_owned", "  at 0:0:1 drop_owned 0\n  at 0:0:1 read_owned"), missing),
        ("mir 1\nrite 0 0 void 0:0:1\nname borrow\nlocals int\ntemps mut_int_ref\nblock\n  at 0:0:1 borrow_local 0 0\n  return\nend\n".into(), missing),
    ]);
}

fn verify_owned_temporaries(root: &Path, reader: &Path, sample: &Path) {
    let single = "mir 1
rite 0 0 int 0:0:1
name main
locals owned_int
temps owned_int int
block
  at 0:0:1 call 0 own_bits 7
  at 0:0:1 read_owned 1 %0
  at 0:0:1 drop_owned %0
  return %1
end
";
    let sink = "rite 1 2 void 0:0:1
name sink
locals owned_int owned_int
temps
block
  at 0:0:1 drop_owned 0
  at 0:0:1 drop_owned 1
  return
end
";
    let call = single
        .replace("temps owned_int int", "temps owned_int int owned_int")
        .replace(
            "  at 0:0:1 drop_owned %0",
            "  at 0:0:1 call 2 own_bits 8\n  at 0:0:1 call _ @1 %0 %2",
        )
        + sink;
    let repeat = single
        .replace("block\n", "block\n  jump 1\nblock\n")
        .replace("  return %1", "  branch true 1 2\nblock\n  return %1");
    let join = single.replace(
        "  at 0:0:1 read_owned 1 %0",
        "  branch true 1 2\nblock\n  at 0:0:1 drop_owned %0\n  jump 3\nblock\n  jump 3\nblock\n  at 0:0:1 read_owned 1 %0",
    );
    let store = single.replace("drop_owned %0", "store 0 %0");
    let drop_twice = single.replace("  return %1", "  at 0:0:1 drop_owned %0\n  return %1");
    for valid in [single, &call, &repeat, &store, &drop_twice] {
        agree(root, reader, sample, valid);
    }
    let moved = "owned temporary 0 is not available on every path";
    rejects(
        reader,
        sample,
        [
            (join, moved),
            (
                single.replace(
                    "  at 0:0:1 read_owned 1 %0",
                    "  at 0:0:1 drop_owned %0\n  at 0:0:1 read_owned 1 %0",
                ),
                moved,
            ),
            (
                single.replace(
                    "  at 0:0:1 read_owned 1 %0",
                    "  at 0:0:1 store 0 %0\n  at 0:0:1 read_owned 1 %0",
                ),
                moved,
            ),
            (
                repeat.replace(
                    "  jump 1\nblock\n  at 0:0:1 call 0 own_bits 7",
                    "  at 0:0:1 call 0 own_bits 7\n  jump 1\nblock",
                ),
                moved,
            ),
            (
                call.replace("call _ @1 %0 %2", "call _ @1 %0 %0"),
                "owner is moved more than once",
            ),
            (
                call.replace("  at 0:0:1 read_owned 1 %0\n", "")
                    .replace("  return %1", "  at 0:0:1 read_owned 1 %0\n  return %1"),
                moved,
            ),
        ],
    );
}

fn verify_releases(root: &Path, reader: &Path, sample: &Path) {
    let single = "mir 1
rite 0 1 str 0:0:1
name release
locals str
temps str str
block
  at 0:0:1 load 0 0
  at 0:0:1 release 0
  at 0:0:1 store 0 %0
  at 0:0:1 load 1 0
  at 0:0:1 release 0
  at 0:0:1 release 0
  return %1
end
";
    agree(root, reader, sample, single);
    for tissue in [
        "record",
        "option",
        "result",
        "handle",
        "str_vec",
        "bool_vec",
        "map:int:str",
        "set",
        "queue:bool",
    ] {
        let mir = single
            .replace("void", tissue)
            .replace("rite 0 1 str", &format!("rite 0 1 {tissue}"))
            .replace("locals str", &format!("locals {tissue}"))
            .replace("temps str str", &format!("temps {tissue} {tissue}"));
        agree(root, reader, sample, &mir);
    }
    let uncounted = "release requires a counted local";
    let slot = |tissue: &str| {
        format!("mir 1\nrite 0 1 void 0:0:1\nname slot\nlocals {tissue}\ntemps\nblock\n  at 0:0:1 release 0\n  return\nend\n")
    };
    rejects(
        reader,
        sample,
        [
            (
                single.replace("  at 0:0:1 store 0 %0\n", ""),
                "not initialized on every path",
            ),
            (slot("int"), uncounted),
            (slot("owned_str"), uncounted),
            (slot("mut_str_ref"), uncounted),
            (slot("mut_ref:handle"), uncounted),
            (slot("owned:queue:bool"), uncounted),
            (single.replace("release 0", "release %0"), "invalid integer"),
            (
                single.replace("release 0", "release 0 1"),
                "wrong instruction arity",
            ),
        ],
    );
}

fn verify_collection_references(root: &Path, reader: &Path, sample: &Path) {
    let collections = [
        "handle",
        "str_vec",
        "bool_vec",
        "record_vec",
        "map",
        "map:int:str",
        "set",
        "set:char",
        "queue",
        "queue:float",
    ];
    let owners = [
        "owned_vec",
        "owned_str_vec",
        "owned_result_vec",
        "owned:map:bool:record",
        "owned:set:str",
        "owned:queue",
    ];
    for tissue in collections.into_iter().chain(owners) {
        let mir = format!("mir 1\nrite 0 1 void 0:0:1\nname referent\nlocals {tissue} mut_ref:{tissue}\ntemps mut_ref:{tissue}\nblock\n  at 0:0:1 borrow_local 0 0\n  at 0:0:1 store 1 %0\n  return\nend\n");
        agree(root, reader, sample, &mir);
    }
    let invalid = [
        "mut_ref:int",
        "mut_ref:str",
        "mut_ref:record",
        "mut_ref:owned_int",
        "mut_ref:option",
        "mut_ref:mut_ref:handle",
        "owned:mut_ref:handle",
        "mut_ref:",
    ]
    .map(|tissue| {
        let mir = format!(
            "mir 1\nrite 0 1 void 0:0:1\nname bad\nlocals {tissue}\ntemps\nblock\n  return\nend\n"
        );
        (mir, "invalid slot tissue")
    });
    rejects(reader, sample, invalid);

    let vectors = "mir 1
rite 0 2 str 0:0:1
name through
locals mut_ref:str_vec mut_ref:owned_str_vec
temps mut_ref:str_vec str_vec mut_ref:owned_str_vec str owned_str_vec
block
  at 0:0:1 load 0 0
  at 0:0:1 load_ref 1 %0
  at 0:0:1 string 3 -6869
  at 0:0:1 call _ str_vec_set %1 0 %3
  at 0:0:1 load 2 1
  at 0:0:1 owned_vec _ *%2 push %3
  at 0:0:1 owned_vec _ *%2 set 0 %3
  at 0:0:1 call 4 own_vector
  at 0:0:1 store_ref %2 %4
  return %3
end
";
    let owned = "invalid owned operation signature";
    agree(root, reader, sample, vectors);
    rejects(
        reader,
        sample,
        [
            (vectors.replace("*%2 push", "*%0 push"), "requires an owned slot"),
            (vectors.replace("*%2 push", "*%3 push"), "requires an owned slot"),
            (vectors.replace("*%2 push", "*%9 push"), "slot index out of range"),
            (vectors.replace("*%2 push", "*2 push"), "invalid integer"),
            (vectors.replace("set 0 %3", "set 0"), owned),
            (vectors.replace("set 0 %3", "set %3 0"), owned),
            (vectors.replace("set 0 %3", "set _ %3"), owned),
            (vectors.replace("push %3", "push %3 %3"), owned),
            (vectors.replace("str_vec_set %1 0 %3", "str_vec_set %1 0 1"), "invalid intrinsic signature"),
            (vectors.replace("return %3", "at 0:0:1 drop_owned *%2\n  return %3"), "only be dropped by its own slot"),
            (vectors.replace("temps mut_ref:str_vec str_vec mut_ref:owned_str_vec str owned_str_vec", "temps mut_ref:str_vec str_vec mut_ref:owned_str_vec str owned_str_vec owned_str_vec")
                .replace("  return %3", "  at 0:0:1 load_ref 5 %2\n  return %3"), "requires read_owned"),
            (vectors.replace("  return %3", "  at 0:0:1 store_ref %2 %4\n  return %3"), "not available on every path"),
        ],
    );
}

fn reject_malformed(reader: &Path, sample: &Path, original: &str) {
    let malformed = [
        (
            original.replacen("mir 1", "mir 2", 1),
            "expected MIR format version 1",
        ),
        (
            original.replacen("mir 1", "mir 1\0", 1),
            "invalid UTF-8 or NUL byte",
        ),
        (original.trim_end_matches("end\n").into(), "unexpected end"),
        (
            original.replacen("load ", "missing_opcode ", 1),
            "unknown instruction",
        ),
        (
            "mir 1\nrite 0 0 void 0:0:1\nname main\nlocals\ntemps\nblock\n  jump 9\nend\n".into(),
            "block target out of range",
        ),
    ];
    let template = "mir 1\nrite 0 0 int 0:0:1\nname main\nlocals\ntemps int\nblock\n  at 0:0:1 add 0 1 2\n  return %0\nend\n";
    let typed = [
        (
            template.replace("add 0 1 2", "add 0 true 2"),
            "tissue mismatch",
        ),
        (
            template.replace("add 0 1 2", "add 0 1 true"),
            "tissue mismatch",
        ),
        (
            template.replace("return %0", "return false"),
            "tissue mismatch",
        ),
        (
            template.replace("return %0", "return %9"),
            "slot index out of range",
        ),
        (
            template.replace("return %0", "at 0:0:1 add 0 1 2\n  return %0"),
            "defined more than once",
        ),
        (
            template.replace("  at 0:0:1 add 0 1 2\n", ""),
            "temporary has no definition",
        ),
        (
            template.replace("add 0 1 2", "load 0 9"),
            "slot index out of range",
        ),
        (
            template.replace("add 0 1 2", "add 0 char:d800 2"),
            "invalid operand",
        ),
    ];
    rejects(reader, sample, malformed.into_iter().chain(typed));
}

fn rejects<'a>(reader: &Path, sample: &Path, cases: impl IntoIterator<Item = (String, &'a str)>) {
    for (invalid, expected) in cases {
        fs::write(sample, &invalid).unwrap();
        let verified = Command::new(DRIVER)
            .args(["mir", "--verify"])
            .arg(sample)
            .output()
            .unwrap();
        assert!(!verified.status.success(), "{invalid}");
        let result = read(reader, &invalid);
        assert!(!result.status.success(), "{invalid}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains("MIR line") && stderr.contains(expected),
            "expected {expected}, got {stderr} for {invalid}"
        );
    }
}

fn export(path: &Path) -> String {
    let output = Command::new(DRIVER).arg("mir").arg(path).output().unwrap();
    success(&output);
    String::from_utf8(output.stdout).unwrap()
}

fn agree(root: &Path, reader: &Path, sample: &Path, mir: &str) {
    assert!(
        !root.join("target").exists(),
        "MIR export must not build an executable"
    );
    fs::write(sample, mir).unwrap();
    success(
        &Command::new(DRIVER)
            .args(["mir", "--verify"])
            .arg(sample)
            .output()
            .unwrap(),
    );
    let checked = read(reader, mir);
    success(&checked);
    let rites = mir.lines().filter(|line| line.starts_with("rite ")).count();
    let blocks = mir.lines().filter(|line| *line == "block").count();
    assert_eq!(
        checked.stdout,
        format!("MIR structure accepted\n{rites}\n{blocks}\n").as_bytes()
    );
}

fn read(reader: &Path, mir: &str) -> Output {
    run_reader(reader, mir, false)
}

fn run_reader(reader: &Path, mir: &str, emit_c: bool) -> Output {
    run_bootstrap(reader, mir, false, emit_c, false)
}

fn run_bootstrap(reader: &Path, input: &str, source: bool, emit_c: bool, emit_mir: bool) -> Output {
    run_bootstrap_from(reader, input, source, emit_c, emit_mir, None)
}

fn run_bootstrap_from(
    reader: &Path,
    input: &str,
    source: bool,
    emit_c: bool,
    emit_mir: bool,
    modules: Option<&Path>,
) -> Output {
    let mut child = Command::new(reader)
        .env(
            "NECROSIS_BOOTSTRAP_MODULE_DIR",
            modules.unwrap_or_else(|| Path::new("")),
        )
        .env("NECROSIS_BOOTSTRAP_SOURCE", if source { "1" } else { "0" })
        .env("NECROSIS_BOOTSTRAP_EMIT_C", if emit_c { "1" } else { "0" })
        .env(
            "NECROSIS_BOOTSTRAP_EMIT_MIR",
            if emit_mir { "1" } else { "0" },
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
