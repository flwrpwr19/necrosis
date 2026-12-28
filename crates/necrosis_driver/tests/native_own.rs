//! `--backend own`, which has our own compiler make the native code. Most tests need that
//! compiler at `compiler/target/release/necrosis`, and run only with `NECROSIS_TEST_OWN=1`.
#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]

mod cache_folder;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use cache_folder::entries;

const OWN: [&str; 2] = ["--backend", "own"];
/// What the driver says of a compiler for another version of the runtime.
const UNFIT: &str = "it does not fit this `necrosis`";

/// A folder with projects, a cache and a folder for temporary files that only one test uses.
struct Fixture {
    root: tempfile::TempDir,
    compiler: PathBuf,
}

impl Fixture {
    /// `None` unless the tests of our own compiler are asked for.
    fn new() -> Option<Self> {
        std::env::var_os("NECROSIS_TEST_OWN")?;
        let compiler = repository().join("compiler/target/release/necrosis");
        assert!(compiler.is_file(), "build {} first", compiler.display());
        Some(Self::with(&compiler))
    }

    fn with(compiler: &Path) -> Self {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("temporary")).unwrap();
        Self {
            root,
            compiler: compiler.to_owned(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn cache(&self) -> PathBuf {
        self.path("cache")
    }

    fn write(&self, files: &[(&str, &str)]) {
        for (file, text) in files {
            let file = self.path(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
    }

    /// A program in the place of the compiler.
    fn script(&self, text: &str) -> PathBuf {
        self.write(&[("script", text)]);
        let script = self.path("script");
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
        script
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_necrosis"));
        command
            .current_dir(self.root.path())
            .env("NECROSIS_CACHE_DIR", self.cache())
            .env("NECROSIS_OWN_COMPILER", &self.compiler)
            .env("TMPDIR", self.path("temporary"))
            .env_remove("NECROSIS_CACHE_LIMIT_GB")
            .env_remove("NECROSIS_DUMP_MIR")
            .arg("--no-color")
            .args(args);
        command
    }

    fn output(&self, args: &[&str]) -> Output {
        let output = self.command(args).output().unwrap();
        self.assert_no_temporary_files();
        output
    }

    /// What a program prints that builds and ends well.
    fn printed(&self, args: &[&str]) -> String {
        let output = self.output(args);
        assert!(output.status.success(), "{args:?}: {}", errors(&output));
        String::from_utf8(output.stdout).unwrap()
    }

    fn assert_no_temporary_files(&self) {
        let left: Vec<_> = fs::read_dir(self.path("temporary"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            // Apple's tools keep a cache of their own there.
            .filter(|path| !path.ends_with("xcrun_db"))
            .collect();
        assert!(left.is_empty(), "{left:?}");
        for profile in ["target/debug", "target/release"] {
            for entry in fs::read_dir(self.path(profile)).into_iter().flatten() {
                let name = entry.unwrap().file_name();
                assert!(!name.to_str().unwrap().starts_with('.'), "{name:?}");
            }
        }
    }
}

fn repository() -> PathBuf {
    fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

fn errors(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn assert_same(own: &Output, cranelift: &Output, what: &str) {
    assert_eq!(own.status, cranelift.status, "{what}: {}", errors(own));
    assert!(own.stdout == cranelift.stdout, "{what} prints another text");
    assert_eq!(errors(own), errors(cranelift), "{what}");
}

#[test]
fn prints_the_same_as_cranelift() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    for name in ["hello", "words", "trees"] {
        let source = repository().join(format!("benchmarks/{name}.nc"));
        let file = format!("{name}.nc");
        fixture.write(&[(&file, &fs::read_to_string(source).unwrap())]);
        for mode in [&[][..], &["--release"]] {
            let args = [&["run", &file][..], mode].concat();
            let own = fixture.output(&[&args[..], &OWN].concat());
            assert!(own.status.success(), "{}", errors(&own));
            assert!(!own.stdout.is_empty());
            assert_same(&own, &fixture.output(&args), &format!("{name} {mode:?}"));
        }
    }
}

#[test]
fn builds_a_project_with_several_tomes_and_a_package() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&[
        (
            "arithmetic/Necrosis.toml",
            "[project]\nname='arithmetic'\nversion='1.0.0'\n",
        ),
        (
            "arithmetic/src/detail.nc",
            "expose rite value() -> int { return 42; }",
        ),
        // The program must not start with the `main` of the package.
        (
            "arithmetic/src/lib.nc",
            "graft detail::value;\nexpose rite answer() -> int { return value(); }\nrite main() { io::println(0); }",
        ),
        ("app/Necrosis.toml", "[project]\nname='app'\nversion='1.0.0'\n"),
        (
            "app/src/detail.nc",
            "expose rite value() -> int { return 99; }",
        ),
        (
            "app/src/deep/with space.nc",
            "expose rite unused() -> int { return 1; }",
        ),
        (
            "app/src/main.nc",
            "graft arithmetic::answer;\ngraft detail::value;\nrite main() { io::println(answer()); io::println(value()); }",
        ),
    ]);
    let library = fixture.path("arithmetic");
    for args in [
        &["init", "-q"][..],
        &["add", "."],
        &[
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
        &["-c", "tag.gpgSign=false", "tag", "v1.0.0"],
    ] {
        let output = Command::new("git")
            .current_dir(&library)
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    let mut add = fixture.command(&["add", "../arithmetic", "--version", "^1"]);
    let added = add.current_dir(fixture.path("app")).output().unwrap();
    assert!(added.status.success(), "{}", errors(&added));
    for mode in [&[][..], &["--release"]] {
        let args = [&["run", "app"], mode, &OWN].concat();
        assert_eq!(fixture.printed(&args), "42\n99\n");
    }
}

#[test]
fn starts_the_chosen_binary() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&[
        (
            "app/Necrosis.toml",
            "[project]\nname='app'\n[[bin]]\nname='first'\npath='src/a.nc'\n[[bin]]\nname='second'\npath='src/b.nc'\n",
        ),
        ("app/src/a.nc", "rite main() { io::println(1); }"),
        (
            "app/src/b.nc",
            "tissue Part { x: int, }\nimpl Part { rite main(&self) -> int { return self.x; } }\nrite main() { vessel part = Part { x: 2 }; io::println(part.main()); }",
        ),
    ]);
    for (name, printed) in [("first", "1\n"), ("second", "2\n")] {
        for mode in [&[][..], &["--release"]] {
            let args = [&["run", "app", "--bin", name], mode, &OWN].concat();
            assert_eq!(fixture.printed(&args), printed);
        }
    }
}

#[test]
fn builds_a_program_with_c() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&[
        (
            "app/Necrosis.toml",
            "[project]\nname='app'\n[native]\nsources=['native.c']\n",
        ),
        (
            "app/native.c",
            "#include <stdint.h>\nint64_t twice(int64_t);\nint64_t samples(int64_t n) { return twice(n) + 1; }",
        ),
        (
            "app/src/main.nc",
            "extern \"C\" rite samples(n: int) -> int;\nextern \"C\" rite twice(n: int) -> int { return n * 2; }\nrite main() { io::println(samples(20)); }",
        ),
    ]);
    for mode in [&[][..], &["--release"]] {
        let args = [&["run", "app"], mode, &OWN].concat();
        assert_eq!(fixture.printed(&args), "41\n");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_program_has_only_what_it_uses() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    // C calls `twice` and nothing calls the others. What C runs before `main` stays.
    fixture.write(&[
        (
            "app/Necrosis.toml",
            "[project]\nname='app'\n[native]\nsources=['native.c']\n",
        ),
        (
            "app/native.c",
            "#include <stdint.h>\nint64_t twice(int64_t);\nstatic int64_t more;\n__attribute__((constructor)) static void before(void) { more = 1; }\nconst char *lost(void) { return \"lost in C\"; }\nint64_t samples(int64_t n) { return twice(n) + more; }",
        ),
        (
            "app/src/main.nc",
            "extern \"C\" rite samples(n: int) -> int;\nextern \"C\" rite twice(n: int) -> int { return n * 2; }\nextern \"C\" rite unused(n: int) -> int { io::println(\"lost in a rite\"); return n; }\nrite main() { io::println(\"kept in a rite\"); io::println(samples(20)); }",
        ),
    ]);
    for (mode, profile) in [(&[][..], "debug"), (&["--release"], "release")] {
        for backend in [&[][..], &OWN] {
            let args = [&["run", "app"], mode, backend].concat();
            assert_eq!(fixture.printed(&args), "kept in a rite\n41\n", "{args:?}");
            let program = fs::read(fixture.path(&format!("app/target/{profile}/app"))).unwrap();
            let has = |text: &str| {
                program
                    .windows(text.len())
                    .any(|part| part == text.as_bytes())
            };
            assert!(has("kept in a rite"), "{args:?}");
            assert!(!has("lost in C"), "{args:?}");
            // The objects of the other backends may be one piece.
            assert!(backend.is_empty() || !has("lost in a rite"), "{args:?}");
        }
    }
}

#[test]
fn overflow_ends_a_debug_program_and_wraps_in_release() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&[(
        "wrap.nc",
        "rite add(a: int, b: int) -> int { return a + b; }\nrite main() { io::println(add(9223372036854775807, 1)); }",
    )]);
    let debug = fixture.output(&["run", "wrap.nc", "--backend", "own"]);
    assert!(!debug.status.success());
    assert!(debug.stdout.is_empty());
    assert_same(&debug, &fixture.output(&["run", "wrap.nc"]), "debug");
    assert_eq!(
        fixture.printed(&["run", "wrap.nc", "--release", "--backend", "own"]),
        "-9223372036854775808\n"
    );
}

#[test]
fn a_second_program_reuses_the_runtime() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&[
        ("a.nc", "rite main() { io::println(1); }"),
        ("b.nc", "rite main() { io::println(2); }"),
    ]);
    assert_eq!(fixture.printed(&["run", "a.nc", "--backend", "own"]), "1\n");
    let first = entries(&fixture.cache());
    assert_eq!(first.len(), 2, "the runtime in C and the one in tomes");
    let args = ["run", "b.nc", "--release", "--backend", "own"];
    assert_eq!(fixture.printed(&args), "2\n");
    assert_eq!(entries(&fixture.cache()), first);
}

#[test]
fn a_new_compiler_builds_the_runtime_again() {
    let Some(mut fixture) = Fixture::new() else {
        return;
    };
    let copy = fixture.path("copy");
    fs::copy(&fixture.compiler, &copy).unwrap();
    fixture.compiler.clone_from(&copy);
    fixture.write(&[("a.nc", "rite main() { io::println(1); }")]);
    let args = ["run", "a.nc", "--backend", "own"];
    assert_eq!(fixture.printed(&args), "1\n");
    assert_eq!(entries(&fixture.cache()).len(), 2);
    let file = fs::File::options().write(true).open(&copy).unwrap();
    let later = file.metadata().unwrap().modified().unwrap() + Duration::from_secs(5);
    file.set_modified(later).unwrap();
    drop(file);
    assert_eq!(fixture.printed(&args), "1\n");
    assert_eq!(entries(&fixture.cache()).len(), 3, "only the tomes are new");
}

#[test]
fn a_program_is_the_same_with_every_cache() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&[("a.nc", "rite main() { io::println(\"same\"); }")]);
    let args = ["build", "a.nc", "--release", "--backend", "own"];
    let build = || {
        fixture.printed(&args);
        fs::read(fixture.path("target/release/a")).unwrap()
    };
    let empty = build();
    assert!(build() == empty, "with a full cache");
    for entry in entries(&fixture.cache()) {
        fs::write(entry, "damaged").unwrap();
    }
    assert!(build() == empty, "with a damaged cache");
    fs::remove_dir_all(fixture.cache()).unwrap();
    fs::write(fixture.cache(), "no folder").unwrap();
    assert!(build() == empty, "without a cache");
}

#[test]
fn a_program_that_our_compiler_refuses_says_why() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&[
        ("card.nc", "surface Card() { }\nrite main() {}"),
        // Only our compiler looks at this name.
        (
            "app/src/taken.nc",
            "\nexpose extern \"C\" rite malloc(n: int) -> int { return n; }",
        ),
        (
            "app/src/z.nc",
            "graft taken::malloc;\nrite main() { io::println(malloc(1)); }",
        ),
        // It would get into the private part of the runtime.
        (
            "inside.nc",
            "extern \"C\" rite necrosis_rt_region_take(a: int, b: int) -> int;\nrite main() {}",
        ),
    ]);
    for (path, program, reasons) in [
        ("card.nc", "target/debug/card", &["card.nc:1:1"][..]),
        (
            "app",
            "app/target/debug/app",
            &["taken.nc:2:", "`malloc` as the name of this rite in C"],
        ),
        (
            "inside.nc",
            "target/debug/inside",
            &["inside.nc:1:1", "reserved or invalid name"],
        ),
    ] {
        let output = fixture.output(&["build", path, "--backend", "own"]);
        assert_eq!(output.status.code(), Some(1));
        let errors = errors(&output);
        for reason in reasons {
            assert!(errors.contains(reason), "{errors}");
        }
        assert!(!fixture.path(program).exists());
    }
}

#[test]
fn a_compiler_that_finds_other_lesions_is_named() {
    let Some(mut fixture) = Fixture::new() else {
        return;
    };
    let script = format!(
        "#!/bin/sh\nfor last; do :; done\nif [ \"$last\" = --runtime ]; then exec '{}' \"$@\"; fi\necho 'E101 0 1 2 unknown'\necho 'no native code for a project with lesions' >&2\nexit 1",
        fixture.compiler.display()
    );
    fixture.compiler = fixture.script(&script);
    let errors = refusal(&fixture);
    assert!(errors.contains("E101 0 1 2 unknown"), "{errors}");
}

/// Our compiler with another mark for the runtime in its source.
fn compiler_for_another_runtime(fixture: &Fixture) -> PathBuf {
    let source = repository().join("compiler");
    let read = |file: &str| fs::read_to_string(source.join(file)).unwrap();
    let main = read("src/main.nc");
    let (start, value) = main.split_once("RUNTIME_SOURCES: str = \"").unwrap();
    let (_, end) = value.split_once('"').unwrap();
    let main = format!("{start}RUNTIME_SOURCES: str = \"another\"{end}");
    fixture.write(&[("compiler/Necrosis.toml", &read("Necrosis.toml"))]);
    for entry in fs::read_dir(source.join("src")).unwrap() {
        let name = format!("src/{}", entry.unwrap().file_name().to_str().unwrap());
        fixture.write(&[(&format!("compiler/{name}"), &read(&name))]);
    }
    fixture.write(&[("compiler/src/main.nc", &main)]);
    fixture.printed(&["build", "compiler", "--release", "--backend", "own"]);
    fixture.path("compiler/target/release/necrosis")
}

#[test]
fn a_compiler_for_another_runtime_is_refused() {
    let Some(mut fixture) = Fixture::new() else {
        return;
    };
    let other = compiler_for_another_runtime(&fixture);
    let fitting = std::mem::replace(&mut fixture.compiler, other);
    fs::remove_dir_all(fixture.cache()).unwrap();
    let errors = refusal(&fixture);
    assert!(errors.contains(UNFIT), "{errors}");
    assert!(errors.contains("for the runtime another, not"), "{errors}");

    // The stamp of a script stays the same when the compiler behind it is another one.
    let link = fixture.path("link");
    std::os::unix::fs::symlink(fitting, &link).unwrap();
    let script = format!("#!/bin/sh\nexec '{}' \"$@\"", link.display());
    let other = std::mem::replace(&mut fixture.compiler, PathBuf::new());
    fixture.compiler = fixture.script(&script);
    fixture.write(&[("b.nc", "rite main() { io::println(1); }")]);
    assert_eq!(fixture.printed(&["run", "b.nc", "--backend", "own"]), "1\n");
    let kept = entries(&fixture.cache());
    fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(other, &link).unwrap();
    let errors = refusal(&fixture);
    assert!(errors.contains(UNFIT), "{errors}");
    assert_eq!(entries(&fixture.cache()), kept);
}

#[test]
fn an_older_compiler_is_refused() {
    let mut fixture = Fixture::with(Path::new(""));
    // Those before `--fits` have this answer to an option that they do not know.
    fixture.compiler = fixture.script(
        "#!/bin/sh\ncase \" $* \" in *' --fits '*) echo 'usage: necrosis' >&2; exit 2;; esac\necho 'took it' >&2; exit 1",
    );
    let errors = refusal(&fixture);
    assert!(errors.contains(UNFIT), "{errors}");
}

#[test]
fn a_missing_rite_in_c_is_an_error_of_the_linker() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&[
        (
            "app/Necrosis.toml",
            "[project]\nname='app'\n[native]\nsources=['native.c']\n",
        ),
        (
            "app/native.c",
            "#include <stdint.h>\nint64_t necrosis_rt_nope(void);\nint64_t sample(void) { return necrosis_rt_nope(); }",
        ),
        (
            "app/src/main.nc",
            "extern \"C\" rite sample() -> int;\nrite main() { io::println(sample()); }",
        ),
    ]);
    let output = fixture.output(&["build", "app", "--backend", "own"]);
    assert_eq!(output.status.code(), Some(1));
    let errors = errors(&output);
    assert!(errors.contains("native linking failed"), "{errors}");
    assert!(errors.contains("necrosis_rt_nope"), "{errors}");
    assert!(!errors.contains("NECROSIS_OWN_COMPILER"), "{errors}");
    assert!(!fixture.path("app/target/debug/app").exists());
}

/// Builds with this compiler and gives what the driver says of it.
fn refusal(fixture: &Fixture) -> String {
    fixture.write(&[("a.nc", "rite main() {}")]);
    let output = fixture.output(&["build", "a.nc", "--backend", "own"]);
    assert_eq!(output.status.code(), Some(1), "{}", errors(&output));
    assert!(!fixture.path("target/debug/a").exists());
    let errors = errors(&output);
    let compiler = fixture.compiler.to_str().unwrap();
    assert!(errors.contains(compiler), "{errors}");
    assert!(errors.contains("NECROSIS_OWN_COMPILER"), "{errors}");
    errors
}

#[test]
fn without_the_compiler_the_command_says_how_to_get_it() {
    let folder = tempfile::tempdir().unwrap();
    refusal(&Fixture::with(&folder.path().join("nothing")));
}

#[test]
fn a_broken_compiler_is_named() {
    let mut fixture = Fixture::with(Path::new(""));
    for (script, reason) in [
        ("no program", ""),
        (
            "#!/bin/sh\necho 'this rite is new' >&2; exit 1",
            "this rite is new",
        ),
        ("#!/bin/sh\necho 'usage: other' >&2; exit 2", "usage: other"),
        (
            "#!/bin/sh\necho 'other' >&2; exit 3",
            "exit status: 3: other",
        ),
        ("#!/bin/sh\nkill -9 $$", "signal"),
        ("#!/bin/sh\nexit 0", "no object"),
        ("#!/bin/sh\necho text > \"$3\"", "no object"),
    ] {
        fixture.compiler = fixture.script(script);
        let errors = refusal(&fixture);
        assert!(errors.contains(reason), "{script}: {errors}");
        let kept = entries(&fixture.cache());
        assert!(kept.is_empty(), "{script}: {kept:?}");
    }
    let script = fixture.compiler.clone();
    fs::set_permissions(script, fs::Permissions::from_mode(0o600)).unwrap();
    refusal(&fixture);
}

#[test]
fn a_foreign_target_is_refused() {
    let fixture = Fixture::with(Path::new("/nothing"));
    fixture.write(&[("a.nc", "rite main() {}")]);
    let target = if cfg!(target_os = "macos") {
        "x86_64-unknown-linux-gnu"
    } else {
        "aarch64-apple-darwin"
    };
    for command in ["build", "run"] {
        let args = [command, "a.nc", "--backend", "own", "--target", target];
        let output = fixture.output(&args);
        assert!(!output.status.success());
        let errors = errors(&output);
        let reason = "--backend own builds only for this computer";
        assert!(errors.contains(reason), "{errors}");
    }
}
