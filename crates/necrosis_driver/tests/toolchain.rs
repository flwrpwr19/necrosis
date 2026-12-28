use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn cli(project: &Path, args: &[&str]) -> Output {
    command(project, args).output().unwrap()
}

/// `cli` with a cache folder of its own.
fn cli_in(cache: &Path, project: &Path, args: &[&str]) -> Output {
    command(project, args)
        .env("NECROSIS_CACHE_DIR", cache)
        .output()
        .unwrap()
}

fn command(project: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_necrosis"));
    command.current_dir(project).args(args);
    command
}

fn success(project: &Path, args: &[&str]) -> Output {
    let output = cli(project, args);
    assert!(output.status.success(), "{args:?}: {output:?}");
    output
}

fn success_in(cache: &Path, project: &Path, args: &[&str]) -> Output {
    let output = cli_in(cache, project, args);
    assert!(output.status.success(), "{args:?}: {output:?}");
    output
}

#[test]
fn formatter_check_agrees_with_write_and_ignores_target() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("target")).unwrap();
    fs::write(root.join("target/generated.nc"), "broken !").unwrap();
    let input = "rite main(){io::println(\"hello\");}";
    fs::write(root.join("main.nc"), input).unwrap();
    let check = cli(root, &["necrotize", "--check"]);
    assert!(!check.status.success());
    assert_eq!(fs::read_to_string(root.join("main.nc")).unwrap(), input);
    let changed = success(root, &["fmt"]);
    assert_eq!(check.stdout, changed.stdout);
    assert!(success(root, &["fmt", "--check"]).stdout.is_empty());
    assert_eq!(success(root, &["run"]).stdout, b"hello\n");
}

#[test]
fn a_git_library_is_importable_and_its_cultures_stay_private() {
    let temp = tempfile::tempdir().unwrap();
    // A checkout that an earlier run left in a shared cache would hide a failure.
    let cache = temp.path().join("cache");
    let lib = temp.path().join("arithmetic");
    let app = temp.path().join("app");
    fs::create_dir_all(lib.join("src")).unwrap();
    fs::write(
        lib.join("Necrosis.toml"),
        "[project]\nname='arithmetic'\nversion='1.0.0'\n[native]\nsources=['native.c']\n",
    )
    .unwrap();
    fs::write(
        lib.join("native.c"),
        "#include <stdint.h>\nint64_t count_samples(void) { return 42; }",
    )
    .unwrap();
    fs::write(
        lib.join("src/detail.nc"),
        r#"extern "C" rite count_samples() -> int; expose rite value() -> int { return count_samples(); }"#,
    )
    .unwrap();
    fs::write(lib.join("src/lib.nc"), "graft detail::value; expose rite answer() -> int { return value(); }\nculture broken { assert_eq(1, 2); }\nrite main() {}").unwrap();
    for args in [
        vec!["init", "-q"],
        vec!["add", "."],
        vec![
            "-c",
            "user.name=Tests",
            "-c",
            "user.email=tests@example.invalid",
            "-c",
            "commit.gpgSign=false",
            "commit",
            "-qm",
            "library",
        ],
        vec!["-c", "tag.gpgSign=false", "tag", "v1.0.0"],
    ] {
        let output = Command::new("git")
            .current_dir(&lib)
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    success(&lib, &["check"]);
    success(temp.path(), &["new", "app"]);
    fs::write(
        app.join("src/detail.nc"),
        "expose rite value() -> int { return 99; }",
    )
    .unwrap();
    fs::write(app.join("src/main.nc"), "graft arithmetic::answer; rite main() { assert_eq(answer(), 42); } culture linked { assert_eq(answer(), 42); }").unwrap();
    success_in(&cache, &app, &["add", "../arithmetic", "--version", "^1"]);
    let lock = fs::read(app.join("Necrosis.lock")).unwrap();
    success_in(&cache, &app, &["check"]);
    success_in(&cache, &app, &["run"]);
    fs::rename(&lib, temp.path().join("offline")).unwrap();
    assert_eq!(
        success_in(&cache, &app, &["culture", "--lib"]).stdout,
        b"culture: 1 passed, 0 lesions\n"
    );
    assert_eq!(lock, fs::read(app.join("Necrosis.lock")).unwrap());
    success_in(&cache, &app, &["debride", "remove", "arithmetic"]);
    assert!(!cli_in(&cache, &app, &["check"]).status.success());
    assert!(cache.join("pkg").is_dir());
}
