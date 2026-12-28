#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]

mod cache_folder;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use cache_folder::entries;

/// Projects beside each other, and a cache that only they use.
struct Fixture {
    root: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        Self {
            root: tempfile::tempdir().unwrap(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn cache(&self) -> PathBuf {
        self.path("cache")
    }

    fn project(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let project = self.path(name);
        for (file, text) in files {
            let file = project.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        project
    }

    fn command(&self, project: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_necrosis"));
        command
            .current_dir(project)
            .env("NECROSIS_CACHE_DIR", self.cache())
            .arg("--no-color")
            .args(args);
        command
    }

    fn run(&self, project: &Path, args: &[&str]) -> String {
        printed(&self.command(project, args).output().unwrap())
    }
}

fn printed(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn a_second_project_reuses_the_runtime_and_the_library() {
    let fixture = Fixture::new();
    // A tome of the library holds the rites of it that a program uses, so both use the same.
    let a = fixture.project(
        "a",
        &[(
            "src/main.nc",
            r#"rite main() { vessel text = "abc"; io::println(std::str::len(&text)); }"#,
        )],
    );
    let b = fixture.project(
        "b",
        &[(
            "src/main.nc",
            r#"rite main() { vessel text = "defgh"; io::println(std::str::len(&text) * 2); }"#,
        )],
    );
    assert_eq!(fixture.run(&a, &["run"]), "3\n");
    let first = entries(&fixture.cache());
    assert_eq!(first.len(), 3, "the program, the library and the runtime");
    assert_eq!(fixture.run(&b, &["run"]), "10\n");
    assert_eq!(entries(&fixture.cache()).len(), first.len() + 1);
}

#[test]
fn projects_with_the_same_names_get_their_own_code() {
    let main = "graft part; rite main() { io::println(part::value()); }";
    let programs = [
        ("expose rite value() -> int { return 7; }", "7\n"),
        (
            r#"expose rite value() -> str { return "seven"; }"#,
            "seven\n",
        ),
    ];
    let mut profiles = vec![vec!["run", "."], vec!["run", ".", "--release"]];
    if std::env::var_os("NECROSIS_TEST_LLVM").is_some() {
        profiles.push(vec!["run", ".", "--release", "--backend", "llvm"]);
    }
    for args in profiles {
        for order in [[0, 1], [1, 0]] {
            let fixture = Fixture::new();
            for index in order {
                let (part, expected) = programs[index];
                let files = [("src/main.nc", main), ("src/part.nc", part)];
                let project = fixture.project(&index.to_string(), &files);
                assert_eq!(fixture.run(&project, &args), expected, "{args:?} {order:?}");
            }
        }
    }
}

#[test]
fn a_tome_that_calls_a_main_follows_the_choice_of_the_entry() {
    let fixture = Fixture::new();
    let project = fixture.project(
        "project",
        &[
            (
                "Necrosis.toml",
                r#"[project]
name = "one"
[[bin]]
name = "one"
path = "src/one.nc"
[[bin]]
name = "two"
path = "src/two.nc"
"#,
            ),
            ("src/one.nc", "expose rite main() { io::println(1); }"),
            (
                "src/again.nc",
                "graft one; expose rite again() { one::main(); }",
            ),
            (
                "src/two.nc",
                "graft again::again; rite main() { io::println(2); again(); }",
            ),
        ],
    );
    for (name, expected) in [("one", "1\n"), ("two", "2\n1\n"), ("one", "1\n")] {
        assert_eq!(fixture.run(&project, &["run", "--bin", name]), expected);
    }
}

#[test]
fn a_program_is_the_same_with_and_without_a_cache() {
    let fixture = Fixture::new();
    let project = fixture.project(
        "project",
        &[
            (
                "src/main.nc",
                "graft part::value; rite main() { io::println(value()); }",
            ),
            ("src/part.nc", "expose rite value() -> int { return 7; }"),
        ],
    );
    let build = |cache: &Path| {
        let mut command = fixture.command(&project, &["build"]);
        printed(&command.env("NECROSIS_CACHE_DIR", cache).output().unwrap());
        fs::read(project.join("target/debug/project")).unwrap()
    };
    let empty = build(&fixture.cache());
    assert_eq!(entries(&fixture.cache()).len(), 3);
    let full = build(&fixture.cache());
    let file = fixture.path("file");
    fs::write(&file, "").unwrap();
    let none = build(&file.join("cache"));
    assert!(empty == full, "a full cache changes the program");
    assert!(empty == none, "a missing cache changes the program");
}

#[test]
fn a_relative_folder_is_refused() {
    let fixture = Fixture::new();
    let project = fixture.project("project", &[("src/main.nc", "rite main() {}")]);
    let output = fixture
        .command(&project, &["build"])
        .env("NECROSIS_CACHE_DIR", "cache")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(
        message.contains("NECROSIS_CACHE_DIR must be an absolute path"),
        "{message}"
    );
}

#[test]
fn damage_does_no_harm() {
    let fixture = Fixture::new();
    let project = fixture.project(
        "project",
        &[("src/main.nc", "rite main() { io::println(7); }")],
    );
    assert_eq!(fixture.run(&project, &["run"]), "7\n");
    let whole = entries(&fixture.cache());
    assert_eq!(whole.len(), 2);
    for entry in &whole {
        let bytes = fs::read(entry).unwrap();
        fs::write(entry, &bytes[..bytes.len() / 2]).unwrap();
    }
    assert_eq!(fixture.run(&project, &["run"]), "7\n");
    assert_eq!(entries(&fixture.cache()), whole);
}

#[test]
fn two_builds_at_once() {
    let fixture = Fixture::new();
    let builds = ["1", "2"].map(|value| {
        let main = format!("rite main() {{ io::println({value}); }}");
        let project = fixture.project(value, &[("src/main.nc", &main)]);
        let build = fixture
            .command(&project, &["run"])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        (value, build)
    });
    for (value, build) in builds {
        let output = build.wait_with_output().unwrap();
        assert_eq!(printed(&output), format!("{value}\n"));
    }
    assert_eq!(entries(&fixture.cache()).len(), 3);
}

#[test]
fn an_updated_c_compiler_builds_the_runtime_again() {
    let fixture = Fixture::new();
    let project = fixture.project(
        "project",
        &[("src/main.nc", "rite main() { io::println(7); }")],
    );
    let compiler = fixture.path("cc");
    let build = |script: &str| {
        fs::write(&compiler, script).unwrap();
        fs::set_permissions(&compiler, fs::Permissions::from_mode(0o700)).unwrap();
        let mut command = fixture.command(&project, &["run"]);
        let output = command.env("CC", &compiler).output().unwrap();
        assert_eq!(printed(&output), "7\n");
        entries(&fixture.cache()).len()
    };
    let first = build("#!/bin/sh\nexec cc \"$@\"\n");
    assert_eq!(first, 2);
    assert_eq!(build("#!/bin/sh\n# updated\nexec cc \"$@\"\n"), first + 1);
}

#[test]
fn a_program_with_c_reuses_the_runtime() {
    let fixture = Fixture::new();
    let mut runtime = None;
    for value in ["1", "2"] {
        let c = format!("#include <stdint.h>\nint64_t value(void) {{ return {value}; }}\n");
        let project = fixture.project(
            value,
            &[
                (
                    "Necrosis.toml",
                    "[project]\nname = \"app\"\n[native]\nsources = [\"value.c\"]\n",
                ),
                ("value.c", &c),
                (
                    "src/main.nc",
                    r#"extern "C" rite value() -> int; rite main() { io::println(value()); }"#,
                ),
            ],
        );
        assert_eq!(fixture.run(&project, &["run"]), format!("{value}\n"));
        let entries = entries(&fixture.cache());
        assert_eq!(entries.len(), 1);
        let written = fs::metadata(&entries[0]).unwrap().modified().unwrap();
        assert_eq!(*runtime.get_or_insert(written), written);
    }
}
