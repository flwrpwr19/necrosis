//! Run complete programs as printed in the current specification.

use std::{fs, process::Command};

const SPEC: &str = include_str!("../../../necrosis-spec-v0.3.md");

#[test]
fn complete_programs_run_as_printed() {
    let programs: Vec<_> = SPEC
        .split("```necrosis\n")
        .skip(1)
        .filter_map(|example| {
            let (source, following) = example.split_once("\n```").unwrap();
            source.contains("rite main(").then_some((source, following))
        })
        .collect();
    let expectations = [
        ("mutable collection reference", "first\n"),
        ("ownership", "hello\n"),
        ("copy", "2\n3\n"),
        ("floating-point Result", "2\n0\n"),
        ("string parser", "42\n"),
        ("formatting", "{count: 42}\n"),
        ("arguments", ""),
        ("counter surface", "data-nc-press="),
        ("hello surface", "Hello, necrosis"),
        ("C interoperation", "42\n"),
        ("hello world", "Hello, necrosis\n"),
        ("hello surface", "Hello, necrosis"),
        ("Fibonacci", "0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n"),
        ("reactive counter", "data-nc-press="),
        ("generic filter", "2\n4\n6\n8\n10\n"),
        ("error propagation", "success\n"),
    ];
    assert_eq!(programs.len(), expectations.len());
    for ((source, following), (title, expected)) in programs.into_iter().zip(expectations) {
        exercise(title, source, following, expected);
    }
}

fn exercise(title: &str, source: &str, following: &str, expected: &str) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("example.nc"), source).unwrap();
    fs::write(root.join("input.txt"), "Field notes é\n").unwrap();
    let web = source.contains("ui::show");
    let mut command = Command::new(env!("CARGO_BIN_EXE_necrosis"));
    command.current_dir(root);
    if web {
        command.args(["build", "--web", "example.nc"]);
    } else if title == "C interoperation" {
        let c = following
            .split_once("```c\n")
            .unwrap()
            .1
            .split_once("\n```")
            .unwrap()
            .0;
        fs::write(root.join("helper.c"), c).unwrap();
        fs::write(
            root.join("Necrosis.toml"),
            "[native]\nsources = [\"helper.c\"]\n",
        )
        .unwrap();
        command.args(["run", "."]);
    } else {
        command.args(["run", "example.nc"]);
    }
    let result = command.output().unwrap();
    assert!(
        result.status.success(),
        "{title}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        result.stderr.is_empty(),
        "{title}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    if web {
        let html = fs::read_to_string(root.join("target/web/index.html")).unwrap();
        assert!(html.contains(expected), "{title} missing {expected}");
    } else {
        assert_eq!(result.stdout, expected.as_bytes(), "{title}");
    }
    if title == "error propagation" {
        assert_eq!(
            fs::read_to_string(root.join("output.txt")).unwrap(),
            "FIELD NOTES É\n"
        );
    }
}
