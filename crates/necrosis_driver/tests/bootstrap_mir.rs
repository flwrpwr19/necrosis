//! Compare the Necrosis-written reader with the Rust MIR boundary.

use std::{
    fmt::Write as _,
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

const DRIVER: &str = env!("CARGO_BIN_EXE_necrosis");

#[test]
fn bootstrap_reader_agrees_on_generated_and_malformed_mir() {
    let work = tempfile::tempdir().unwrap();
    let root = work.path();
    let bootstrap = root.join("bootstrap");
    fs::create_dir_all(bootstrap.join("src")).unwrap();
    fs::write(
        bootstrap.join("Necrosis.toml"),
        include_str!("../../../bootstrap/Necrosis.toml"),
    )
    .unwrap();
    fs::write(
        bootstrap.join("src/main.nc"),
        include_str!("../../../bootstrap/src/main.nc"),
    )
    .unwrap();
    fs::write(
        bootstrap.join("src/stream.c"),
        include_str!("../../../bootstrap/src/stream.c"),
    )
    .unwrap();
    fs::write(
        bootstrap.join("src/flow.nc"),
        include_str!("../../../bootstrap/src/flow.nc"),
    )
    .unwrap();
    let built = Command::new(DRIVER)
        .args(["build", "--release"])
        .arg(&bootstrap)
        .output()
        .unwrap();
    success(&built);
    let reader = bootstrap.join("target/release/mir-reader");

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

    let mut cases = String::new();
    for key in 0..64 {
        write!(cases, " {key} 1").unwrap();
    }
    let wide_switch = format!(
        "mir 1\nrite 0 0 void 0:0:1\nname main\nlocals\ntemps\nblock\n  switch 0 1{cases}\nblock\n  return\nend\n"
    );
    agree(root, &reader, &sample, &wide_switch);

    verify_calls(root, &reader, &sample);
    verify_flow(root, &reader, &sample);
    reject_malformed(&reader, &sample, &export(&root.join("fib.nc")));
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
    let mut child = Command::new(reader)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(mir.as_bytes())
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
