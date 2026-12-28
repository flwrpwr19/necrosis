#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]

mod cache_folder;

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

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
        self.command_of(Path::new(env!("CARGO_BIN_EXE_necrosis")), project, args)
    }

    fn command_of(&self, driver: &Path, project: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(driver);
        command
            .current_dir(project)
            .env("NECROSIS_CACHE_DIR", self.cache())
            .env_remove("NECROSIS_CACHE_LIMIT_GB")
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
        command.env("NECROSIS_CACHE_DIR", cache);
        // The CI sets `CC` to a script that adds sanitizers and debug information. Those put
        // the name of the temporary folder into the program, so no two builds are the same.
        printed(&command.env_remove("CC").output().unwrap());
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
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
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

/// Puts a copy of the driver at `path`, as an update does. Each `age` in seconds gives it another
/// time.
fn install_driver(path: &Path, age: u64) {
    let new = path.with_extension("new");
    fs::copy(env!("CARGO_BIN_EXE_necrosis"), &new).unwrap();
    let time = std::time::SystemTime::now() - Duration::from_secs(age);
    let file = fs::File::options().write(true).open(&new).unwrap();
    file.set_modified(time).unwrap();
    drop(file);
    fs::rename(new, path).unwrap();
}

#[test]
fn a_driver_that_is_replaced_between_cultures_keeps_its_identity() {
    let fixture = Fixture::new();
    // The first culture says that it runs, and then waits for the other driver.
    let wait = r#"#include <stdint.h>
#include <stdio.h>
#include <unistd.h>
int64_t wait_for_driver(void) {
    fclose(fopen("running", "w"));
    for (int turn = 0; turn < 6000; turn++) {
        if (access("replaced", F_OK) == 0) return 1;
        usleep(10000);
    }
    return 0;
}
"#;
    let project = fixture.project(
        "project",
        &[
            (
                "Necrosis.toml",
                "[project]\nname = \"app\"\n[native]\nsources = [\"wait.c\"]\n",
            ),
            ("wait.c", wait),
            (
                "src/main.nc",
                r#"extern "C" rite wait_for_driver() -> int;
rite main() {}
culture a_waits { assert_eq(wait_for_driver(), 1); }
culture b_follows {}
"#,
            ),
        ],
    );
    let driver = fixture.path("necrosis");
    install_driver(&driver, 2000);
    let mut old = fixture
        .command_of(&driver, &project, &["culture"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    while !project.join("running").exists() {
        let running = old.try_wait().unwrap().is_none();
        assert!(running, "{:?}", old.wait_with_output());
        std::thread::sleep(Duration::from_millis(10));
    }
    install_driver(&driver, 1000);
    fs::write(project.join("replaced"), "").unwrap();
    printed(&old.wait_with_output().unwrap());
    let count = || entries(&fixture.cache()).len();
    assert_eq!(count(), 1, "the runtime of the old driver");

    let new = fixture.command_of(&driver, &project, &["culture"]).output();
    printed(&new.unwrap());
    assert_eq!(count(), 2, "the new driver makes its own runtime");
}

#[test]
fn a_driver_that_is_replaced_before_it_builds_keeps_its_identity() {
    let fixture = Fixture::new();
    let project = fixture.project(
        "project",
        &[("src/main.nc", "rite main() { io::println(7); }")],
    );
    // The driver waits at the manifest until something is written to it.
    let manifest = project.join("Necrosis.toml");
    let made = Command::new("mkfifo").arg(&manifest).status().unwrap();
    assert!(made.success());
    let driver = fixture.path("necrosis");
    install_driver(&driver, 2000);
    let old = fixture
        .command_of(&driver, &project, &["run"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // This opens as soon as the driver reads.
    let (sender, receiver) = mpsc::channel();
    let pipe = manifest.clone();
    std::thread::spawn(move || sender.send(fs::File::options().write(true).open(pipe)));
    let mut pipe = receiver
        .recv_timeout(Duration::from_secs(60))
        .expect("the driver reads the manifest")
        .unwrap();
    install_driver(&driver, 1000);
    // What reads the manifest again gets a file.
    let text = "[project]\nname = \"app\"\n";
    let file = fixture.path("manifest");
    fs::write(&file, text).unwrap();
    fs::rename(file, &manifest).unwrap();
    pipe.write_all(text.as_bytes()).unwrap();
    drop(pipe);
    assert_eq!(printed(&old.wait_with_output().unwrap()), "7\n");
    let count = || entries(&fixture.cache()).len();
    assert_eq!(count(), 2, "the program and the runtime");

    let new = fixture.command_of(&driver, &project, &["run"]).output();
    assert_eq!(printed(&new.unwrap()), "7\n");
    assert_eq!(count(), 4, "the new driver makes its own");
}

/// Writes a file and the folders above it.
fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

#[test]
fn cache_shows_the_folder_and_what_is_in_it() {
    let fixture = Fixture::new();
    let project = fixture.project(
        "project",
        &[("src/main.nc", "rite main() { io::println(7); }")],
    );
    let folder = format!("Folder: {}", fixture.cache().display());
    let missing = fixture.run(&project, &["cache"]);
    assert!(
        missing.starts_with(&format!("{folder} (not made yet)\n")),
        "{missing}"
    );
    assert!(!fixture.cache().exists(), "showing the cache made it");

    fixture.run(&project, &["build"]);
    write(
        &fixture.cache().join("pkg").join("a".repeat(40)).join("f"),
        "text",
    );
    let shown = fixture.run(&project, &["cache"]);
    assert!(shown.starts_with(&format!("{folder}\n")), "{shown}");
    assert!(shown.contains("\nObjects: 2 files, "), "{shown}");
    assert!(shown.contains("\nPackages: 1 file, 4 B\n"), "{shown}");
    assert!(shown.ends_with("\nLimit: 10.0 GB\n"), "{shown}");
    let mut left: Vec<_> = fs::read_dir(fixture.cache())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    left.sort();
    assert_eq!(left, ["pkg", "v1"]);
    for (limit, line) in [("0", "Limit: none\n"), ("3", "Limit: 3.0 GB\n")] {
        let mut command = fixture.command(&project, &["cache"]);
        let output = command.env("NECROSIS_CACHE_LIMIT_GB", limit).output();
        let shown = printed(&output.unwrap());
        assert!(shown.ends_with(line), "{shown}");
    }
}

#[test]
fn cache_clear_leaves_the_packages_and_what_is_not_ours() {
    let fixture = Fixture::new();
    let project = fixture.project(
        "project",
        &[("src/main.nc", "rite main() { io::println(7); }")],
    );
    fixture.run(&project, &["build"]);
    let package = fixture.cache().join("pkg").join("a".repeat(40));
    write(&package.join("f"), "text");
    let notes = fixture.cache().join("notes.txt");
    write(&notes, "theirs");

    let cleared = fixture.run(&project, &["cache", "clear"]);
    assert!(cleared.starts_with("Removed 2 files, "), "{cleared}");
    assert!(entries(&fixture.cache()).is_empty());
    assert!(package.join("f").exists() && notes.exists());

    let cleared = fixture.run(&project, &["cache", "clear", "--packages"]);
    assert_eq!(cleared, "Removed 1 file, 4 B\n");
    assert!(!fixture.cache().join("pkg").exists());
    assert!(notes.exists());
}

#[test]
fn cache_prune_removes_what_stopped_builds_and_downloads_left() {
    let fixture = Fixture::new();
    let project = fixture.project("project", &[]);
    fs::create_dir_all(&project).unwrap();
    let object = fixture.cache().join("v1/tmp/.tmpobject");
    let download = fixture.cache().join("pkg/.tmpdownload");
    write(&object, "left");
    write(&download.join("f"), "left");
    let two_days = std::time::Duration::from_secs(2 * 24 * 60 * 60);
    for path in [&object, &download] {
        let file = fs::File::open(path).unwrap();
        file.set_modified(std::time::SystemTime::now() - two_days)
            .unwrap();
    }

    let would = fixture.run(&project, &["cache", "prune", "--dry-run"]);
    assert_eq!(would, "Would remove 2 files, 8 B\n");
    assert!(object.exists() && download.exists());
    let removed = fixture.run(&project, &["cache", "prune"]);
    assert_eq!(removed, "Removed 2 files, 8 B\n");
    assert!(!object.exists() && !download.exists());
}

#[test]
fn a_wrong_limit_fails_the_commands_but_not_a_build() {
    let fixture = Fixture::new();
    let project = fixture.project(
        "project",
        &[("src/main.nc", "rite main() { io::println(7); }")],
    );
    let run = |args: &[&str]| {
        let mut command = fixture.command(&project, args);
        command.env("NECROSIS_CACHE_LIMIT_GB", "many");
        command.output().unwrap()
    };
    assert_eq!(printed(&run(&["run"])), "7\n");
    for args in [&["cache"][..], &["cache", "prune"], &["cache", "clear"]] {
        let output = run(args);
        assert!(!output.status.success(), "{args:?}");
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(
            message.contains("NECROSIS_CACHE_LIMIT_GB must be a whole number, not many"),
            "{message}"
        );
    }
    assert_eq!(entries(&fixture.cache()).len(), 2);
}

#[test]
fn cache_says_why_the_folder_cannot_be_written() {
    let fixture = Fixture::new();
    let project = fixture.project("project", &[]);
    fs::create_dir_all(&project).unwrap();
    fs::create_dir(fixture.cache()).unwrap();
    let mode = |mode| {
        fs::set_permissions(fixture.cache(), fs::Permissions::from_mode(mode)).unwrap();
    };
    mode(0o500);
    let output = fixture.command(&project, &["cache"]).output().unwrap();
    mode(0o700);
    let shown = printed(&output);
    assert!(shown.contains("\nCannot be written: "), "{shown}");
    assert!(shown.contains("Permission denied"), "{shown}");

    let file = fixture.path("file");
    fs::write(&file, "").unwrap();
    let mut command = fixture.command(&project, &["cache"]);
    command.env("NECROSIS_CACHE_DIR", file.join("cache"));
    let shown = printed(&command.output().unwrap());
    assert!(shown.contains("\nCannot be written: "), "{shown}");
    assert!(shown.contains("Not a directory"), "{shown}");
}

#[test]
fn cache_without_a_folder_says_so() {
    let fixture = Fixture::new();
    let project = fixture.project("project", &[]);
    fs::create_dir_all(&project).unwrap();
    for args in [&["cache"][..], &["cache", "prune"], &["cache", "clear"]] {
        let mut command = fixture.command(&project, args);
        for name in ["NECROSIS_CACHE_DIR", "XDG_CACHE_HOME", "HOME"] {
            command.env_remove(name);
        }
        let shown = printed(&command.output().unwrap());
        assert!(shown.starts_with("There is no cache folder"), "{shown}");
    }
}

#[test]
fn cache_clear_removes_what_it_can_and_reports_the_rest() {
    let fixture = Fixture::new();
    let project = fixture.project("project", &[]);
    fs::create_dir_all(&project).unwrap();
    let [locked, other] = ["aa", "bb"].map(|name| {
        let folder = fixture.cache().join("v1").join(name);
        write(&folder.join(format!("{name}00000000000000")), "text");
        folder
    });
    let mode = |mode| fs::set_permissions(&locked, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o500);
    let output = fixture
        .command(&project, &["cache", "clear"])
        .output()
        .unwrap();
    mode(0o700);

    assert!(!output.status.success());
    let shown = String::from_utf8_lossy(&output.stdout);
    assert_eq!(shown, "Removed 1 file, 4 B\n");
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains(locked.to_str().unwrap()), "{message}");
    assert!(!other.exists());
}
