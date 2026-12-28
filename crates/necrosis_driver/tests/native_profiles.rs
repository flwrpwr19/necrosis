mod cache_folder;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use cache_folder::entries;

fn necrosis(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .args(args)
        .current_dir(root)
        .env("NECROSIS_CACHE_DIR", root.join("cache"))
        .output()
        .unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn profiles_and_named_entries_build_independent_artifacts() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(
        root.join("src/default.nc"),
        "rite main() { io::println(19); }",
    )
    .unwrap();
    fs::write(
        root.join("src/other.nc"),
        "rite main() { io::println(9223372036854775807 + 1); }",
    )
    .unwrap();
    fs::write(
        root.join("Necrosis.toml"),
        r#"[project]
name = "sample"
[[bin]]
name = "other"
path = "src/other.nc"
[[bin]]
name = "sample"
path = "src/default.nc"
"#,
    )
    .unwrap();

    let default = necrosis(root, &["run"]);
    assert_success(&default);
    assert_eq!(default.stdout, b"19\n");

    assert_success(&necrosis(root, &["build", "--bin", "other"]));
    let debug = Command::new(root.join("target/debug/other"))
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&debug.stderr).contains("E299"));

    let built = entries(&root.join("cache")).len();
    // Each profile has objects of its own for the two tomes. The runtime serves both.
    assert_success(&necrosis(root, &["build", "--release", "--bin", "other"]));
    let release = necrosis(root, &["run", "--bin", "other", "--release"]);
    assert_success(&release);
    assert_eq!(release.stdout, b"-9223372036854775808\n");
    assert!(root.join("target/release/other").is_file());
    assert_eq!(entries(&root.join("cache")).len(), built + 2);
    let debug = Command::new(root.join("target/debug/other"))
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&debug.stderr).contains("E299"));
}

#[test]
fn unknown_duplicate_and_escaping_binary_targets_fail() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join("main.nc"), "rite main() {}").unwrap();
    let bin = "[[bin]]\nname = \"app\"\npath = \"main.nc\"\n";
    for (manifest, name, message) in [
        (bin.to_string(), "missing", "unknown binary target"),
        (bin.repeat(2), "app", "duplicate binary target"),
        (
            bin.replace("main.nc", "../outside.nc"),
            "app",
            "within the project",
        ),
    ] {
        fs::write(root.join("Necrosis.toml"), manifest).unwrap();
        let failed = necrosis(root, &["run", "--bin", name]);
        assert!(!failed.status.success());
        assert!(String::from_utf8_lossy(&failed.stderr).contains(message));
    }
    assert!(!root.join("target").exists());
}

#[test]
fn release_profile_reaches_c_linked_builds() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(
        root.join("main.nc"),
        r#"extern "C" rite maximum() -> int;
rite main() { io::println(maximum() + 1); }"#,
    )
    .unwrap();
    fs::write(
        root.join("maximum.c"),
        "#include <stdint.h>\nint64_t maximum(void) { return INT64_MAX; }\n",
    )
    .unwrap();
    fs::write(
        root.join("Necrosis.toml"),
        "[project]\nname = \"app\"\n[native]\nsources = [\"maximum.c\"]\n",
    )
    .unwrap();
    let output = necrosis(root, &["run", "--release", "--bin", "app"]);
    assert_success(&output);
    assert_eq!(output.stdout, b"-9223372036854775808\n");
}

#[test]
fn signed_boundaries_follow_the_selected_profile() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    for (operation, arguments, expected) in [
        ("a + b", "9223372036854775807, 1", i64::MIN),
        ("a - b", "-9223372036854775808, 1", i64::MAX),
        ("a * b", "-9223372036854775808, -1", i64::MIN),
        ("a / b", "-9223372036854775808, -1", i64::MIN),
        ("-a", "-9223372036854775808, 0", i64::MIN),
    ] {
        let source = format!("rite boundary(a: int, b: int) -> int {{ return {operation}; }} rite main() {{ io::println(boundary({arguments})); }}");
        fs::write(root.join("main.nc"), source).unwrap();
        let debug = necrosis(root, &["run"]);
        assert!(!debug.status.success(), "{operation}");
        assert!(
            String::from_utf8_lossy(&debug.stderr).contains("E299"),
            "{debug:?}"
        );
        let release = necrosis(root, &["run", "--release"]);
        assert_success(&release);
        assert_eq!(
            release.stdout,
            format!("{expected}\n").as_bytes(),
            "{operation}"
        );
    }
}

#[test]
fn zero_divisors_report_a_runtime_lesion_in_both_profiles() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    for op in ["/", "%"] {
        fs::write(root.join("main.nc"), format!("rite value(b: int) -> int {{ return 12 {op} b; }} rite main() {{ io::println(value(0)); }}")).unwrap();
        for args in [&["run"][..], &["run", "--release"]] {
            let output = necrosis(root, args);
            assert!(!output.status.success());
            assert!(
                String::from_utf8_lossy(&output.stderr).contains("division by zero"),
                "{output:?}"
            );
        }
    }
}
