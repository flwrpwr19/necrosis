use std::{fs, process::Command};

#[test]
fn release_folds_and_inlines_scalar_rites_without_erasing_traps() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("optimizer.nc");
    fs::write(
        &source,
        "rite twice(n: int) -> int { return n * 2; }
         rite main() {
             if twice(3) == 6 { io::println(twice(21)); }
             else { io::println(999); }
         }",
    )
    .unwrap();
    let build = |release| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_necrosis"));
        command
            .env("NECROSIS_DUMP_MIR", "1")
            .arg("build")
            .arg(&source);
        if release {
            command.arg("--release");
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        fs::read_to_string(dir.path().join("target/mir.dot")).unwrap()
    };
    let debug = build(false);
    assert!(debug.contains("Branch"));
    assert!(debug.contains("Int(999)"));
    let release = build(true);
    assert!(!release.contains("Branch"));
    assert!(!release.contains("Int(999)"));
    assert!(!release.contains("callee: Rite"));
    assert!(release.contains("Int(42)"));
    let executable = dir.path().join("target/release/optimizer");
    let result = Command::new(&executable).output().unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, b"42\n");

    fs::write(&source, "rite main() { vessel _dead = 4 / 0; }").unwrap();
    assert!(build(true).contains("op: Div"));
    assert!(!Command::new(executable).status().unwrap().success());
}
