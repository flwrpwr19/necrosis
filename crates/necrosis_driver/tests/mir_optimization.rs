use std::{fs, path::Path, process::Command};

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

/// The MIR that a release build gives to its backend.
fn released(source: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("optimizer.nc");
    fs::write(&path, source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .env("NECROSIS_DUMP_MIR", "1")
        .args(["build", "--release"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read_to_string(dir.path().join("target/mir.dot")).unwrap()
}

#[test]
fn release_inlines_a_small_rite_with_branches() {
    let points = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/points.nc");
    let mir = released(&fs::read_to_string(points).unwrap());
    assert!(!mir.contains("callee: Rite"), "{mir}");
}

#[test]
fn release_keeps_calls_that_cannot_be_inlined() {
    let main = "rite main() {";
    for source in [
        format!(
            "rite sum(n: int) -> int {{ if n == 0 {{ return 0; }} return n + sum(n - 1); }}
             {main} io::println(sum(4)); }}"
        ),
        format!(
            "rite size(cells: ~Vec[int]) -> int {{ return cells.len(); }}
             {main} vessel cells: ~Vec[int] = ~Vec::new(); io::println(size(cells)); }}"
        ),
        format!(
            "rite grow(n: &mut int) {{ if *n > 0 {{ *n = *n + 1; }} }}
             {main} vessel mut n = 1; grow(&mut n); io::println(n); }}"
        ),
    ] {
        let mir = released(&format!(
            "graft std::io;\ngraft std::collections::Vec;\n{source}"
        ));
        assert!(mir.contains("callee: Rite"), "{source}");
    }
}

#[test]
fn release_checks_a_range_before_its_loop() {
    let matrix = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/matrix.nc");
    let mir = released(&fs::read_to_string(matrix).unwrap());
    let count = |name: &str| mir.matches(&format!("Intrinsic({name})")).count();
    // The inner loop reads twice and writes once, and the last loop reads once.
    assert_eq!((count("VecRead"), count("VecWrite")), (3, 1), "{mir}");
    // Those loops exist with their checks too, and `scale` is read outside of them.
    let checked = (count("TypedVecIndex"), count("TypedVecSet"));
    assert_eq!(checked, (4, 1), "{mir}");
}

#[test]
fn release_checks_each_index_of_a_loop_that_changes_more_than_elements() {
    for body in [
        "cells[i] = i; cells.push(i);",
        "cells[i] = i; cells.pop();",
        "cells[i] = depth(i);",
        "cells[i] = i; cells = Vec::new();",
        "cells[i * i] = i;",
    ] {
        let mir = released(&format!(
            "graft std::io;
             graft std::collections::Vec;
             rite depth(n: int) -> int {{ if n == 0 {{ return 0; }} return depth(n - 1); }}
             rite main() {{
                 vessel mut cells: Vec[int] = Vec::new();
                 cells.push(0);
                 for i in 0..1 {{ {body} }}
                 io::println(cells.len());
             }}"
        ));
        assert!(!mir.contains("VecRead"), "{body}");
        assert!(!mir.contains("VecWrite"), "{body}");
    }
}
