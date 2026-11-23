use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn new_scaffolds_a_checkable_project_and_refuses_to_overwrite() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    assert!(run(root, &["new", "example"]).status.success());

    let project = root.join("example");
    let manifest = fs::read_to_string(project.join("Necrosis.toml")).unwrap();
    assert!(manifest.contains("name = \"example\""));
    for path in ["src/main.nc", "assets/.gitkeep", "tests/.gitkeep"] {
        assert!(project.join(path).is_file());
    }
    let check = run(&project, &["check", "."]);
    assert!(check.status.success(), "{}", stderr(&check));
    assert_eq!(stdout(&check), "0 lesions, 1 tome\n");

    let repeat = run(root, &["new", "example"]);
    assert_eq!(repeat.status.code(), Some(1));
    assert!(stderr(&repeat).contains("E901"));
    assert_eq!(
        fs::read_to_string(project.join("Necrosis.toml")).unwrap(),
        manifest
    );
}

#[test]
fn check_renders_sorted_diagnostics_and_returns_failure() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("nested")).unwrap();
    fs::write(root.join("nested/z.nc"), "rite z() { vessel x = ; }").unwrap();
    fs::write(root.join("a.nc"), "rite a() { vessel x = ; }").unwrap();
    fs::write(root.join("ignored.txt"), "@").unwrap();
    let failed = run(root, &["check", ".", "--no-color"]);
    assert_eq!(failed.status.code(), Some(1));
    let reports = stderr(&failed);
    let first = reports.find("ERROR [lesion: ./a.nc:1:").unwrap();
    let last = reports.find("ERROR [lesion: ./nested/z.nc:1:").unwrap();
    assert!(first < last);
    assert!(!reports.contains('\x1b'));
    assert_eq!(stdout(&failed), "2 lesions, 2 tomes\n");

    let single = run(root, &["check", "a.nc"]);
    assert_eq!(single.status.code(), Some(1));
    assert_eq!(stdout(&single), "1 lesion, 1 tome\n");
    assert!(stderr(&single).contains("ERROR [lesion: a.nc:1:"));
}

#[test]
fn check_accepts_the_spec_corpus() {
    let corpus =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../necrosis_syntax/tests/cases/positive");
    let checked = run(&corpus, &["check", "."]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "0 lesions, 6 tomes\n");
}

#[test]
fn build_and_run_check_sources_and_clean_only_removes_target() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join("main.nc"), "rite main() {}").unwrap();

    let built = run(root, &["build"]);
    assert!(built.status.success(), "{}", stderr(&built));
    assert_eq!(
        stdout(&built),
        "0 lesions, 1 tome\nbuild: codegen lands in Phase 3 (first pulse)\n"
    );
    let ran = run(root, &["run"]);
    assert!(ran.status.success(), "{}", stderr(&ran));
    assert_eq!(stdout(&ran), "0 lesions, 1 tome\n");
    assert!(!root.join("target").exists());

    fs::create_dir(root.join("target")).unwrap();
    fs::write(root.join("target/artifact"), "").unwrap();
    assert!(run(root, &["clean"]).status.success());
    assert!(!root.join("target").exists());
    assert!(root.join("main.nc").is_file());
    assert!(run(root, &["clean"]).status.success());

    fs::write(root.join("main.nc"), "rite main( {").unwrap();
    for command in ["build", "run"] {
        let failed = run(root, &[command]);
        assert_eq!(failed.status.code(), Some(1));
        assert!(stderr(&failed).contains("ERROR [lesion:"));
        assert!(!stdout(&failed).contains("codegen"));
    }
}

#[test]
fn check_reports_resolution_type_and_ownership_errors() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    for (source, code) in [
        ("rite main() { missing; }", "E101"),
        ("rite main() { vessel x: int = true; }", "E201"),
        (
            "rite main() { vessel mut x = 1; vessel r = &mut x; x = 2; vessel _use = *r; }",
            "E305",
        ),
        (
            "rite take(x: ~str) {} rite main() { vessel x = ~\"x\"; take(x); take(x); }",
            "E301",
        ),
    ] {
        fs::write(root.join("main.nc"), source).unwrap();
        let failed = run(root, &["check", "main.nc", "--no-color"]);
        assert_eq!(failed.status.code(), Some(1), "{code}: {}", stderr(&failed));
        assert!(stderr(&failed).contains(code), "{}", stderr(&failed));
        if code == "E301" {
            assert!(stderr(&failed).contains("reckoning:"));
        }
        let syntax = run(root, &["check", "--syntax-only", "main.nc"]);
        assert!(syntax.status.success(), "{}", stderr(&syntax));
        assert_eq!(stdout(&syntax), "0 lesions, 1 tome\n");
    }
}

#[test]
fn check_resolves_nested_tomes_under_the_project_source_directory() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir_all(root.join("src/util")).unwrap();
    fs::write(
        root.join("src/util/math.nc"),
        "expose rite add(x: int) -> int { return x + 1; }",
    )
    .unwrap();
    fs::write(
        root.join("src/main.nc"),
        "graft util::math::add; rite main() -> int { return add(2); }",
    )
    .unwrap();
    let checked = run(root, &["check", "."]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "0 lesions, 2 tomes\n");
    assert!(stderr(&checked).is_empty(), "{}", stderr(&checked));
}

#[test]
fn check_discloses_partial_semantic_coverage() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join("view.nc"), "surface View { Text(\"hello\") }").unwrap();
    let checked = run(root, &["check", "view.nc"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert!(
        stderr(&checked).contains("semantic check incomplete"),
        "{}",
        stderr(&checked)
    );
    let syntax = run(root, &["check", "view.nc", "--syntax-only"]);
    assert!(syntax.status.success(), "{}", stderr(&syntax));
    assert!(stderr(&syntax).is_empty(), "{}", stderr(&syntax));
}
