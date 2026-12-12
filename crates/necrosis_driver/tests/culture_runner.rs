use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(root)
        .arg("culture")
        .args(args)
        .output()
        .unwrap()
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("src")).unwrap();
    fs::create_dir(dir.path().join("tests")).unwrap();
    fs::write(dir.path().join("src/view.nc"), "culture same {}").unwrap();
    fs::write(
        dir.path().join("tests/view.nc"),
        "culture same {}\nculture broken { io::eprintln(\"<broken>&\"); assert_eq(0, 1); }",
    )
    .unwrap();
    dir
}

#[test]
fn list_names_are_qualified_sorted_and_filterable() {
    let dir = project();
    let result = run(dir.path(), &["--list", "--filter", "same"]);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(result.stdout, b"tests::view::same\nview::same\n");
    let result = run(dir.path(), &["--list", "--lib"]);
    assert_eq!(result.stdout, b"view::same\n");
}

#[test]
fn exact_selection_keeps_one_of_two_identically_named_cases() {
    let dir = project();
    let result = run(
        dir.path(),
        &[
            "--filter",
            "view::same",
            "--exact",
            "--timings",
            "--junit",
            "reports/result.xml",
        ],
    );
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8(result.stdout)
        .unwrap()
        .contains("culture: 1 passed, 0 lesions"));
    assert!(String::from_utf8(result.stderr)
        .unwrap()
        .contains("view::same"));
    let report = fs::read_to_string(dir.path().join("reports/result.xml")).unwrap();
    assert!(report.contains("tests=\"1\""));
    assert!(report.contains("classname=\"view\" name=\"same\""));
}

#[test]
fn report_captures_failure_output_and_replaces_a_previous_report() {
    let dir = project();
    let result = run(dir.path(), &["--junit", "suite.xml"]);
    assert_eq!(result.status.code(), Some(1));
    let report = fs::read_to_string(dir.path().join("suite.xml")).unwrap();
    assert!(report.contains("failures=\"1\""));
    assert!(report.contains("&lt;broken&gt;&amp;"));
    let result = run(
        dir.path(),
        &["--filter", "no_matches", "--junit", "suite.xml"],
    );
    assert!(result.status.success());
    let report = fs::read_to_string(dir.path().join("suite.xml")).unwrap();
    assert!(report.contains("tests=\"0\""));
    assert!(!report.contains("broken"));
}

#[test]
fn verification_failure_replaces_an_old_green_report() {
    let dir = project();
    fs::write(dir.path().join("suite.xml"), "old report").unwrap();
    fs::write(dir.path().join("src/view.nc"), "rite {").unwrap();
    let result = run(dir.path(), &["--junit", "suite.xml"]);
    assert!(!result.status.success());
    assert!(fs::read_to_string(dir.path().join("suite.xml"))
        .unwrap()
        .contains("errors=\"1\""));
}

#[test]
fn fixtures_are_fresh_for_each_test_and_leave_the_original_untouched() {
    let dir = project();
    fs::create_dir_all(dir.path().join("fixtures/data")).unwrap();
    fs::write(dir.path().join("fixtures/data/key"), "original").unwrap();
    let body = r#"{ match io::read_to_string("data/key") { Ok(value) => assert_eq(value, "original"), Err(_) => assert_eq(1, 0), } io::write("data/key", "changed"); }"#;
    fs::write(
        dir.path().join("src/view.nc"),
        format!("culture first {body}\nculture second {body}"),
    )
    .unwrap();
    let result = run(dir.path(), &["--lib", "--fixtures", "fixtures"]);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(result.stdout, b"culture: 2 passed, 0 lesions\n");
    assert_eq!(
        fs::read_to_string(dir.path().join("fixtures/data/key")).unwrap(),
        "original"
    );
}
