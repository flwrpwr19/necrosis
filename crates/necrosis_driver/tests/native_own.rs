//! `--backend own`, which has our own compiler make the native code. Most tests need that
//! compiler at `compiler/target/release/necrosis`, and run only with `NECROSIS_TEST_OWN=1`.
#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]

mod cache_folder;

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use cache_folder::entries;

const OWN: [&str; 2] = ["--backend", "own"];
/// What the driver says of a compiler for another version of the runtime.
const UNFIT: &str = "it does not fit this `necrosis`";

/// A folder with projects, a cache and a folder for temporary files that only one test uses.
struct Fixture {
    root: tempfile::TempDir,
    compiler: PathBuf,
    /// Whether builds see the `CC` of the caller. With one, our linker is not used.
    keeps_cc: bool,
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
            keeps_cc: true,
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
        self.named_script("script", text)
    }

    fn named_script(&self, name: &str, text: &str) -> PathBuf {
        self.write(&[(name, text)]);
        let script = self.path(name);
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
        script
    }

    /// A script that adds its arguments to the file `NAME.log`, as one line, and then runs
    /// `command` with them.
    fn logged(&self, name: &str, command: &str) -> PathBuf {
        let log = self.path(&format!("{name}.log"));
        let text = format!("#!/bin/sh\necho \"$*\" >> '{}'\n{command}\n", log.display());
        self.named_script(name, &text)
    }

    /// Put a script of `logged` first in `PATH` as `cc`, for a build without `CC`. It has the
    /// `cc` that comes next do the work.
    fn cc_in_path(&self, build: &mut Command) {
        let path = std::env::var("PATH").unwrap();
        let first = self.path("bin");
        // The cache takes a file that was written again for another compiler.
        if !first.exists() {
            self.logged("bin/cc", &format!("PATH='{path}'\nexec cc \"$@\""));
        }
        build
            .env_remove("CC")
            .env("PATH", format!("{}:{path}", first.display()));
    }

    /// The lines that a script of `logged` has written.
    fn log(&self, name: &str) -> Vec<String> {
        let text = fs::read_to_string(self.path(&format!("{name}.log"))).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    /// Our compiler behind a script that logs.
    fn logged_compiler(&self) -> PathBuf {
        self.logged("own", &format!("exec '{}' \"$@\"", self.compiler.display()))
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
        if !self.keeps_cc {
            command.env_remove("CC");
        }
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
fn a_conversion_of_the_program_wins_over_the_builtin_one() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&[
        ("app/Necrosis.toml", "[project]\nname='app'\nversion='1.0.0'\n"),
        (
            "app/src/convert.nc",
            "expose graft Convert { rite to_float(&self) -> float; rite to_int(&self) -> int; }
impl Convert for int { rite to_float(&self) -> float { return 0.5; } rite to_int(&self) -> int { return 7; } }
impl Convert for float { rite to_float(&self) -> float { return 1.5; } rite to_int(&self) -> int { return 8; } }",
        ),
        (
            "app/src/main.nc",
            "graft convert::Convert;
graft Whole { rite whole(&self) -> int; }
impl Whole for float { rite whole(&self) -> int { return self.to_int(); } }
rite both[T: Convert](x: T) { io::println(x.to_float()); io::println(x.to_int()); }
rite borrowed(n: &int, x: &float) { io::println(n.to_float()); io::println(x.to_int()); }
rite main() {
    io::println((3).to_float());
    io::println((3.0).to_int());
    borrowed(&3, &3.0);
    both(3);
    both(3.0);
    io::println((3.0).whole());
}",
        ),
    ]);
    // LLVM has no debug builds.
    for (backend, mode) in [
        ("cranelift", None),
        ("cranelift", Some("--release")),
        ("llvm", Some("--release")),
        ("own", None),
        ("own", Some("--release")),
    ] {
        let mut args = vec!["run", "app", "--backend", backend];
        args.extend(mode);
        assert_eq!(
            fixture.printed(&args),
            "0.5\n8\n0.5\n8\n0.5\n7\n1.5\n8\n8\n",
            "{args:?}"
        );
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
    let Some(mut fixture) = Fixture::new() else {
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
    fixture.compiler = fixture.logged_compiler();
    for mode in [&[][..], &["--release"]] {
        let args = [&["run", "app"], mode, &OWN].concat();
        let mut run = fixture.command(&args);
        fixture.cc_in_path(&mut run);
        let output = run.output().unwrap();
        assert_eq!(output.stdout, b"41\n", "{}", errors(&output));
    }
    // One for the runtime, and one for each of the programs.
    let compiled = fixture.log("own");
    assert_eq!(compiled.len(), 3, "{compiled:?}");
    assert!(compiled.iter().all(|line| !line.contains("--link")));
    let linked = fixture.log("bin/cc");
    assert_eq!(linked.len(), 2, "{linked:?}");
    assert!(linked.iter().all(|line| line.contains("native.c")));
}

/// Uses every part of the runtime that calls the system. `INPUT` is its standard input.
const EVERYTHING: &str = r#"graft std::env;
graft std::fmt;
graft std::collections::Vec;

rite make(n: int) -> ~str { vessel made = ~fmt::format("made {}", n); return made; }
rite show(read: Result[str, str]) { match read { Ok(text) => io::println(text), Err(why) => io::println(why), } }
rite say(done: Result[void, str]) { match done { Ok(_) => io::println("ok"), Err(why) => io::println(why), } }

rite main() {
    io::print("1.5 % 1 = ");
    io::println(1.5 % 1.0);
    vessel mut values: Vec[int] = Vec::new();
    for i in 0..5000 { values.push(i % 100); }
    say(io::write_bytes("bytes", &values));
    vessel mut back: Vec[int] = Vec::new();
    say(io::read_bytes("bytes", &mut back));
    io::println(back.len());
    say(io::write("text", "in a file"));
    show(io::read_to_string("text"));
    show(io::read_to_string("missing"));
    show(io::read_line());
    show(io::read_all());
    io::println("a, b, c".split(", ").len());
    vessel owner = make(env::args().len());
    io::println(*owner);
    assert_eq("same", "sa" ++ "me");
    io::eprintln("done");
}
"#;
const INPUT: &str = "first line\nthe rest";
const EVERYTHING_PRINTS: &str = "1.5 % 1 = 0.5\nok\nok\n5000\nok\nin a file\nNo such file or directory\nfirst line\n\nthe rest\n3\nmade 0\n";

/// What the runtime calls in the C library on every system. This is all that a program needs
/// of it, so a new name here is a decision.
///
/// The five in the second line are for programs that call C, which share its streams, so that the output
/// of both comes in the right order. Those without C have them too, as the same rite chooses
/// while the program runs.
const SHARED_NAMES: &str = "exit isatty malloc realloc free memchr memcmp memcpy strerror \
    fwrite fread getchar ferror clearerr";

/// Names that a C program cannot take. With `write`, the runtime would call a `write` in the C
/// sources of the user. `__error` has the address of `errno`. Those with `nocancel` are the plain
/// calls of the system, without a place where a thread can end.
#[cfg(target_os = "macos")]
const SYSTEM_NAMES: &str = "__error __write_nocancel __read_nocancel __open_nocancel \
    __close_nocancel __poll_nocancel __lseek";
/// The same in glibc, where they have no other names for threads.
#[cfg(target_os = "linux")]
const SYSTEM_NAMES: &str = "__errno_location __write __read __open __close __poll __lseek";

/// The streams of C, which `main` gives to the runtime of a program that calls C.
#[cfg(target_os = "macos")]
const STREAMS: &str = "__stdinp __stdoutp";
#[cfg(target_os = "linux")]
const STREAMS: &str = "stdin stdout";

/// The names that a program needs of the system.
#[cfg(target_os = "macos")]
fn needed_names(program: &Path) -> BTreeSet<String> {
    let names = names(&["-u"], program);
    names.lines().map(|line| plain(line).to_owned()).collect()
}

/// The names that a program needs of the system. The start files of the linker have some too.
#[cfg(target_os = "linux")]
fn needed_names(program: &Path) -> BTreeSet<String> {
    let of_start = ["__libc_start_main", "__cxa_finalize", "__gmon_start__"];
    names(&["-D"], program)
        .lines()
        .filter(|line| line.contains('@') || line.contains(" U ") || line.contains(" w "))
        .map(|line| plain(line).to_owned())
        .filter(|name| !of_start.contains(&name.as_str()) && !name.starts_with("_ITM_"))
        .collect()
}

/// The name in a line of `nm`, as it is in C.
fn plain(line: &str) -> &str {
    let name = line.split_whitespace().last().unwrap();
    let name = name.split('@').next().unwrap();
    if cfg!(target_os = "macos") {
        name.strip_prefix('_').unwrap()
    } else {
        name
    }
}

fn names(options: &[&str], program: &Path) -> String {
    let output = Command::new("nm")
        .args(options)
        .arg(program)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", errors(&output));
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_program_needs_only_these_names_of_the_system() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    let with_c = EVERYTHING
        .replace(
            "rite main() {",
            "extern \"C\" rite twice(n: int) -> int;\nrite main() {",
        )
        .replace("io::eprintln", "io::println(twice(21));\n    io::eprintln");
    fixture.write(&[
        ("alone.nc", EVERYTHING),
        (
            "app/Necrosis.toml",
            "[project]\nname='app'\n[native]\nsources=['native.c']\n",
        ),
        (
            "app/native.c",
            "#include <stdint.h>\nint64_t twice(int64_t n) { return n * 2; }",
        ),
        ("app/src/main.nc", &with_c),
    ]);
    let own = [SHARED_NAMES, SYSTEM_NAMES].join(" ");
    let shared = [&own, STREAMS].join(" ");
    for (path, place, needed, printed) in [
        ("alone.nc", "target", own, EVERYTHING_PRINTS.to_owned()),
        (
            "app",
            "app/target",
            shared,
            format!("{EVERYTHING_PRINTS}42\n"),
        ),
    ] {
        for (mode, profile) in [(&[][..], "debug"), (&["--release"], "release")] {
            fixture.printed(&[&["build", path], mode, &OWN].concat());
            let name = path.trim_end_matches(".nc");
            let program = fixture.path(&format!("{place}/{profile}/{name}"));
            let output = output_with(&program, INPUT, &fixture.path("temporary"));
            assert_eq!(String::from_utf8(output.stdout).unwrap(), printed);
            assert_eq!(output.stderr, b"done\n");
            for file in ["bytes", "text"] {
                fs::remove_file(fixture.path("temporary").join(file)).unwrap();
            }
            let needed: BTreeSet<_> = needed.split_whitespace().map(str::to_owned).collect();
            assert_eq!(needed_names(&program), needed, "{path} {profile}");
            // The runtime in C had these names beside the one in Necrosis.
            assert!(!names(&[], &program).contains("necrosis_rt_c_"), "{path}");
        }
    }
}

/// What a program does with this input in a folder.
fn output_with(program: &Path, input: &str, folder: &Path) -> Output {
    let mut started = Command::new(program)
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut given = started.stdin.take().unwrap();
    given.write_all(input.as_bytes()).unwrap();
    drop(given);
    let output = started.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    output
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

/// Both conversions, and every kind of number that has no whole number.
const CONVERSIONS: &str = r"rite main() {
    io::println((7).to_float() / 2.0);
    io::println((-7).to_float());
    io::println((2.9).to_int());
    io::println((-2.9).to_int());
    io::println((1.0 / 0.0).to_int());
    io::println((-1.0 / 0.0).to_int());
    io::println((0.0 / 0.0).to_int());
    io::println((9223372036854775807).to_float().to_int());
}
";

#[test]
fn converts_numbers() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&[("convert.nc", CONVERSIONS)]);
    for mode in [&[][..], &["--release"]] {
        let args = [&["run", "convert.nc"], &OWN[..], mode].concat();
        assert_eq!(
            fixture.printed(&args),
            "3.5\n-7\n2\n-2\n9223372036854775807\n-9223372036854775808\n0\n9223372036854775807\n",
            "{mode:?}"
        );
    }
}

/// A program with its own `from_bytes`, as a rite, as a method and in a tome that has the name
/// of the one in `std`.
const OWN_FROM_BYTES: [(&str, &str); 3] = [
    (
        "own/Necrosis.toml",
        "[project]\nname='own'\nversion='1.0.0'\n",
    ),
    (
        "own/src/str.nc",
        "graft std::collections::Vec;
expose rite from_bytes(bytes: &Vec[int]) -> int { return 10 + bytes.len(); }",
    ),
    (
        "own/src/main.nc",
        "graft std::collections::Vec;
graft str;
graft Bytes { rite from_bytes(&self) -> int; }
impl Bytes for int { rite from_bytes(&self) -> int { return 20; } }
rite from_bytes(n: int) -> int { return n; }
rite main() {
    vessel bytes: Vec[int] = Vec::new();
    io::println(str::from_bytes(&bytes));
    io::println((1).from_bytes());
    io::println(from_bytes(30));
    io::println(std::str::len(&\"four\"));
}",
    ),
];

#[test]
fn a_program_keeps_its_own_from_bytes() {
    let fixture = Fixture::with(Path::new("none"));
    fixture.write(&OWN_FROM_BYTES);
    assert_eq!(fixture.printed(&["run", "own"]), "10\n20\n30\n4\n");
    assert_eq!(
        fixture.printed(&["run", "own", "--release"]),
        "10\n20\n30\n4\n"
    );
}

#[test]
fn our_compiler_keeps_a_from_bytes_of_the_program() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&OWN_FROM_BYTES);
    for mode in [&[][..], &["--release"]] {
        let args = [&["run", "own"], &OWN[..], mode].concat();
        assert_eq!(fixture.printed(&args), "10\n20\n30\n4\n", "{mode:?}");
    }
}

/// Only `std::str` has `from_bytes`, also where the compiler takes it from.
#[test]
fn from_bytes_has_one_place() {
    let fixture = Fixture::with(Path::new("none"));
    for path in ["str", "std::fmt", "std::text", "fmt", "std::io"] {
        let source = format!(
            "graft std::collections::Vec;\ngraft std::fmt;\nrite main() {{ vessel b: Vec[int] = Vec::new(); {path}::from_bytes(&b); }}"
        );
        fixture.write(&[("a.nc", &source)]);
        let output = fixture.output(&["check", "a.nc"]);
        assert_eq!(output.status.code(), Some(1), "{path}");
        let errors = errors(&output);
        assert!(errors.contains("E101"), "{path}: {errors}");
    }
}

#[test]
fn makes_texts_from_bytes() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&[("bytes.nc", FROM_BYTES)]);
    for mode in [&[][..], &["--release"]] {
        let args = [&["run", "bytes.nc"], &OWN[..], mode].concat();
        assert_eq!(
            fixture.printed(&args),
            "H\u{e4}\nbyte 3 is not UTF-8\nbyte 4 is not between 0 and 255\n",
            "{mode:?}"
        );
    }
}

const FROM_BYTES: &str = r"graft std::collections::Vec;
graft std::str::from_bytes;
rite show(bytes: &Vec[int]) {
    match from_bytes(bytes) { Ok(text) => io::println(text), Err(why) => io::println(why), }
}
rite main() {
    vessel mut bytes: Vec[int] = Vec::new();
    bytes.push(72); bytes.push(195); bytes.push(164);
    show(&bytes);
    bytes.push(195);
    show(&bytes);
    bytes.push(256);
    show(&bytes);
}
";

/// The state of a small app, which is one record.
const LISTS_IN_RECORDS: &str = include_str!("fixtures/lists_in_records.nc");

#[test]
fn lists_in_records() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&[
        ("state.nc", LISTS_IN_RECORDS),
        (
            "moved.nc",
            "graft std::collections::Vec;
tissue Note { lines: Vec[str], }
rite main() {
    vessel lines: Vec[str] = Vec::new();
    vessel note = Note { lines: lines, };
    io::println(note.lines.len() + lines.len());
}",
        ),
    ]);
    for mode in [&[][..], &["--release"]] {
        let args = [&["build", "state.nc"], &OWN[..], mode].concat();
        fixture.printed(&args);
        let folder = if mode.is_empty() { "debug" } else { "release" };
        let output = Command::new(fixture.path(&format!("target/{folder}/state")))
            .env("NECROSIS_DEBUG_LEAKS", "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "{mode:?}: {}", errors(&output));
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            "2\nsecond\n1\n5\n2\n2\nnone\n4\n1\n",
            "{mode:?}"
        );
        let args = [&["build", "moved.nc"], &OWN[..], mode].concat();
        let output = fixture.output(&args);
        assert_eq!(output.status.code(), Some(1), "{mode:?}");
        assert!(errors(&output).contains("E301"), "{}", errors(&output));
    }
}

/// The release of a value goes on in a loop, so that no depth fills the stack.
#[test]
fn a_deep_tree_is_released() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture.write(&[("tree.nc", include_str!("fixtures/deep_tree.nc"))]);
    for mode in [&[][..], &["--release"]] {
        let args = [&["build", "tree.nc"], &OWN[..], mode].concat();
        fixture.printed(&args);
        let folder = if mode.is_empty() { "debug" } else { "release" };
        let output = Command::new("sh")
            .args(["-c", "ulimit -s 512 && exec \"$0\""])
            .arg(fixture.path(&format!("target/{folder}/tree")))
            .env("NECROSIS_DEBUG_LEAKS", "1")
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{mode:?}: {}",
            errors(&output)
        );
        assert_eq!(output.stdout, b"done\n", "{mode:?}");
    }
}

#[test]
fn other_backends_name_what_they_refuse() {
    let fixture = Fixture::with(Path::new("none"));
    fixture.write(&[
        ("convert.nc", CONVERSIONS),
        ("bytes.nc", FROM_BYTES),
        ("state.nc", LISTS_IN_RECORDS),
        (
            "back.nc",
            "rite main() { io::println((2.9).to_int()); }",
        ),
        // Nothing calls the rite with the conversion.
        (
            "unused.nc",
            "rite half(n: int) -> float { return n.to_float() / 2.0; }\nrite main() { io::println(1); }",
        ),
    ]);
    // LLVM has no debug builds.
    for (backend, mode, name) in [
        ("cranelift", None, "Cranelift"),
        ("cranelift", Some("--release"), "Cranelift"),
        ("llvm", Some("--release"), "LLVM"),
    ] {
        let args = |command, file| {
            let mut args = vec![command, file, "--backend", backend];
            args.extend(mode);
            args
        };
        // The rite of `std` is refused where it is written.
        for (file, place, part) in [
            ("convert.nc", "convert.nc", "`to_float`"),
            ("back.nc", "back.nc", "`to_int`"),
            ("bytes.nc", "<std>/str.nc", "`from_bytes`"),
            (
                "state.nc",
                "state.nc",
                "a collection inside a record, a list or a map",
            ),
        ] {
            let output = fixture.output(&args("build", file));
            assert_eq!(output.status.code(), Some(1), "{backend}");
            let errors = errors(&output);
            let reason = format!("the {name} backend does not build {part}; use `--backend own`");
            for text in ["E906", place, &reason] {
                assert!(errors.contains(text), "{backend}: {errors}");
            }
        }
        assert_eq!(
            fixture.printed(&args("run", "unused.nc")),
            "1\n",
            "{backend}"
        );
    }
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
    assert_eq!(first.len(), 1, "the runtime: {first:?}");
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
    assert_eq!(entries(&fixture.cache()).len(), 1);
    let file = fs::File::options().write(true).open(&copy).unwrap();
    let later = file.metadata().unwrap().modified().unwrap() + Duration::from_secs(5);
    file.set_modified(later).unwrap();
    drop(file);
    assert_eq!(fixture.printed(&args), "1\n");
    assert_eq!(entries(&fixture.cache()).len(), 2);
}

#[test]
fn a_program_is_the_same_with_every_cache() {
    let Some(mut fixture) = Fixture::new() else {
        return;
    };
    // With `-g`, the C compiler would write the changing name of a folder to the program.
    fixture.keeps_cc = false;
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
    let Some(mut fixture) = Fixture::new() else {
        return;
    };
    fixture.keeps_cc = false;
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
    // Without sources in C, our own linker sees it first.
    fixture.write(&[(
        "alone.nc",
        "extern \"C\" rite nowhere_at_all() -> int;\nrite main() { io::println(nowhere_at_all()); }",
    )]);
    for (path, program, name) in [
        ("app", "app/target/debug/app", "necrosis_rt_nope"),
        ("alone.nc", "target/debug/alone", "nowhere_at_all"),
    ] {
        let output = fixture.output(&["build", path, "--backend", "own"]);
        assert_eq!(output.status.code(), Some(1));
        let errors = errors(&output);
        assert!(errors.contains("native linking failed"), "{errors}");
        assert!(errors.contains(name), "{errors}");
        assert!(!errors.contains("NECROSIS_OWN_COMPILER"), "{errors}");
        assert!(!fixture.path(program).exists());
    }
}

#[test]
fn an_object_that_cannot_be_written_is_no_fault_of_the_compiler() {
    let Some(mut fixture) = Fixture::new() else {
        return;
    };
    // The compiler may write no byte of the program's object. The runtime comes before that.
    let text = format!(
        "#!/bin/sh\ncase \" $* \" in *' --runtime '*) ;; *) trap '' XFSZ; ulimit -f 0;; esac\nexec '{}' \"$@\"",
        fixture.compiler.display()
    );
    fixture.compiler = fixture.script(&text);
    fixture.write(&[("a.nc", "rite main() {}")]);
    let mut build = fixture.command(&["build", "a.nc", "--backend", "own"]);
    let output = build.env("CC", "cc").output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let errors = errors(&output);
    for part in ["cannot write", "program.o", "too large"] {
        assert!(errors.contains(part), "{errors}");
    }
    for part in ["NECROSIS_OWN_COMPILER", "lesions"] {
        assert!(!errors.contains(part), "{errors}");
    }
    assert!(!fixture.path("target/debug/a").exists());
    fixture.assert_no_temporary_files();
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

/// Tests of our own linker, which makes programs for macOS.
#[cfg(target_os = "macos")]
mod linker {
    use super::*;

    const BUILD: [&str; 4] = ["build", "a.nc", "--backend", "own"];
    const FIRST: &str = "rite main() { io::println(\"first\"); }";
    const SECOND: &str = "rite main() { io::println(\"second\"); }";

    /// Builds with our linker, also if the caller has a `CC`.
    fn fixture() -> Option<Fixture> {
        let fixture = Fixture::new()?;
        Some(Fixture {
            keeps_cc: false,
            ..fixture
        })
    }

    /// What a finished program prints.
    fn run(program: &Path) -> String {
        let output = Command::new(program).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn names_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn builds_without_a_c_compiler() {
        let Some(fixture) = fixture() else {
            return;
        };
        fixture.write(&[("a.nc", EVERYTHING)]);
        // Nor is there anything else to start, such as `strip` or `codesign`.
        let nothing = fixture.path("nothing");
        fs::create_dir(&nothing).unwrap();
        let mut build = fixture.command(&["build", "a.nc", "--release", "--backend", "own"]);
        let output = build.env("PATH", &nothing).output().unwrap();
        assert!(output.status.success(), "{}", errors(&output));
        let program = fixture.path("target/release/a");
        let output = output_with(&program, INPUT, &nothing);
        assert_eq!(String::from_utf8(output.stdout).unwrap(), EVERYTHING_PRINTS);
        assert_eq!(output.stderr, b"done\n");
    }

    /// The other backends keep a runtime in C, and so did our own one before.
    #[test]
    fn a_runtime_in_c_in_the_cache_is_not_used() {
        let Some(fixture) = fixture() else {
            return;
        };
        fixture.write(&[("a.nc", FIRST)]);
        let program = fixture.path("target/debug/a");
        fixture.printed(&BUILD);
        let alone = fs::read(&program).unwrap();
        let own = entries(&fixture.cache());
        assert_eq!(own.len(), 1, "only the runtime in Necrosis: {own:?}");
        fs::remove_dir_all(fixture.cache()).unwrap();

        fixture.printed(&BUILD[..2]);
        let others = entries(&fixture.cache());
        assert!(!others.is_empty());
        assert!(others.iter().all(|entry| !own.contains(entry)));
        fixture.printed(&BUILD);
        assert!(fs::read(&program).unwrap() == alone);
        let mut both = [own, others].concat();
        both.sort();
        assert_eq!(entries(&fixture.cache()), both);
    }

    #[test]
    fn our_linker_needs_no_c_compiler() {
        let Some(fixture) = fixture() else {
            return;
        };
        fixture.write(&[("a.nc", FIRST), ("b.nc", SECOND)]);
        let run = |args: &[&str]| {
            let mut run = fixture.command(args);
            fixture.cc_in_path(&mut run);
            run
        };
        let printed = |mut run: Command| {
            let output = run.output().unwrap();
            assert!(output.status.success(), "{}", errors(&output));
            String::from_utf8(output.stdout).unwrap()
        };
        let first = ["run", "a.nc", "--backend", "own"];
        assert_eq!(printed(run(&first)), "first\n");
        for mode in [&[][..], &["--release"]] {
            let args = [&["run", "b.nc"], mode, &OWN].concat();
            assert_eq!(printed(run(&args)), "second\n");
        }
        // An empty `CC` is none.
        let mut empty = run(&first);
        empty.env("CC", "");
        assert_eq!(printed(empty), "first\n");
        assert_eq!(fixture.log("bin/cc"), [""; 0]);
    }

    #[test]
    fn a_c_compiler_that_is_set_links() {
        let Some(mut fixture) = fixture() else {
            return;
        };
        fixture.compiler = fixture.logged_compiler();
        // Each of these calls needs stack, more in all than a program has without the flag.
        fixture.write(&[(
            "a.nc",
            "rite deep(n: int) -> int { if n == 0 { return 0; } return deep(n - 1) + 1; }\nrite main() { io::println(deep(1000000)); }",
        )]);
        let c_compiler = fixture.logged("wrapper", "exec cc -Wl,-stack_size,0x10000000 \"$@\"");
        for mode in [&[][..], &["--release"]] {
            let args = [&["run", "a.nc"], mode, &OWN].concat();
            let output = fixture.command(&args).env("CC", &c_compiler).output();
            let output = output.unwrap();
            assert!(output.status.success(), "{mode:?}: {output:?}");
            assert_eq!(output.stdout, b"1000000\n");
        }
        let linked = fixture.log("wrapper");
        assert_eq!(linked.len(), 2, "one for each program: {linked:?}");
        let compiled = fixture.log("own");
        assert!(compiled.iter().all(|line| !line.contains("--link")));
    }

    /// Uses a rite of the system that our linker does not know.
    const UNKNOWN: &str =
        "extern \"C\" rite getpid() -> int;\nrite main() { io::println(getpid() > 0); }";

    #[test]
    fn a_name_we_do_not_know_goes_to_the_c_compiler() {
        let Some(mut fixture) = fixture() else {
            return;
        };
        fixture.compiler = fixture.logged_compiler();
        fixture.write(&[("a.nc", UNKNOWN)]);
        let mut run = fixture.command(&["run", "a.nc", "--backend", "own"]);
        fixture.cc_in_path(&mut run);
        let output = run.output().unwrap();
        assert!(output.status.success(), "{}", errors(&output));
        assert_eq!(output.stdout, b"true\n");
        let linked = fixture.log("bin/cc");
        assert_eq!(linked.len(), 1, "{linked:?}");
        let compiled = fixture.log("own");
        assert_eq!(
            compiled.len(),
            2,
            "the runtime and the program: {compiled:?}"
        );
        assert!(compiled[1].contains("--link"), "{compiled:?}");
        fixture.assert_no_temporary_files();
    }

    #[test]
    fn a_program_can_be_built_again_while_it_runs() {
        let Some(fixture) = fixture() else {
            return;
        };
        let waiting = |text: &str| {
            format!(
                "rite main() {{ match io::read_line() {{ Ok(line) => io::println(\"{text} \" ++ line), Err(_) => io::println(\"no line\"), }} }}"
            )
        };
        let program = fixture.path("target/debug/a");
        let start = || {
            Command::new(&program)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        };
        let finish = |mut started: std::process::Child| {
            let mut input = started.stdin.take().unwrap();
            input.write_all(b"line\n").unwrap();
            drop(input);
            let output = started.wait_with_output().unwrap();
            assert!(output.status.success(), "{output:?}");
            String::from_utf8(output.stdout).unwrap()
        };
        fixture.write(&[("a.nc", &waiting("old"))]);
        fixture.printed(&BUILD);
        let old = start();
        fixture.write(&[("a.nc", &waiting("new"))]);
        fixture.printed(&BUILD);
        assert_eq!(finish(start()).trim_end(), "new line");
        assert_eq!(finish(old).trim_end(), "old line");
    }

    #[test]
    fn builds_in_a_folder_with_an_odd_name() {
        let Some(fixture) = fixture() else {
            return;
        };
        let folder = "über straße/a b";
        fixture.write(&[
            (
                &format!("{folder}/Necrosis.toml"),
                "[project]\nname='app'\nversion='1.0.0'\n",
            ),
            (&format!("{folder}/src/main.nc"), FIRST),
        ]);
        for mode in [&[][..], &["--release"]] {
            let args = [&["run", folder], mode, &OWN].concat();
            assert_eq!(fixture.printed(&args), "first\n");
        }
    }

    #[test]
    fn a_program_has_the_usual_permissions() {
        let Some(fixture) = fixture() else {
            return;
        };
        fixture.write(&[("a.nc", FIRST)]);
        for (mask, mode) in [("022", 0o755), ("027", 0o750), ("000", 0o777)] {
            let build = fixture.command(&BUILD);
            let mut masked = Command::new("/bin/sh");
            for (key, value) in build.get_envs() {
                match value {
                    Some(value) => masked.env(key, value),
                    None => masked.env_remove(key),
                };
            }
            let output = masked
                .args(["-c", &format!("umask {mask}; exec \"$0\" \"$@\"")])
                .arg(build.get_program())
                .args(build.get_args())
                .current_dir(build.get_current_dir().unwrap())
                .output()
                .unwrap();
            assert!(output.status.success(), "{}", errors(&output));
            let program = fs::metadata(fixture.path("target/debug/a")).unwrap();
            assert_eq!(program.permissions().mode() & 0o7777, mode, "umask {mask}");
        }
    }

    #[test]
    fn a_build_that_fails_leaves_the_old_program() {
        let Some(mut fixture) = fixture() else {
            return;
        };
        let compiler = fixture.compiler.clone();
        fixture.write(&[("a.nc", FIRST)]);
        fixture.printed(&BUILD);
        let program = fixture.path("target/debug/a");
        let old = fs::read(&program).unwrap();
        fixture.write(&[("a.nc", SECOND)]);
        let place = "target/debug/a: ";
        // The limit is at most 20,480 bytes, less than this program has. macOS ends a compiler that
        // goes over it, or if that is ignored, the write fails half way.
        for (name, linking, reason) in [
            ("full", "trap '' XFSZ; ulimit -f 20", place),
            ("ended", "ulimit -f 20", "signal"),
            ("empty", "exit 0", "no program"),
            ("text", "echo text > \"$3\"; exit 0", "no program"),
            ("half", "echo text > \"$3\"; exit 3", "no object"),
            ("older", "echo 'usage: necrosis' >&2; exit 2", UNFIT),
        ] {
            let text = format!(
                "#!/bin/sh\ncase \" $* \" in *' --link '*) {linking};; esac\nexec '{}' \"$@\"",
                compiler.display()
            );
            fixture.compiler = fixture.named_script(name, &text);
            let output = fixture.output(&BUILD);
            assert_eq!(output.status.code(), Some(1), "{name}");
            let errors = errors(&output);
            assert!(errors.contains(reason), "{errors}");
            assert_eq!(errors.contains("too large"), name == "full", "{errors}");
            let is_advised = errors.contains("NECROSIS_OWN_COMPILER");
            assert_eq!(is_advised, name != "full", "{errors}");
            assert!(fs::read(&program).unwrap() == old, "{name}");
            assert_eq!(names_in(program.parent().unwrap()), ["a"], "{name}");
        }
        assert_eq!(run(&program), "first\n");
        fixture.compiler = compiler;
        fixture.printed(&BUILD);
        assert_eq!(run(&program), "second\n");
    }

    #[test]
    fn an_object_for_the_c_compiler_that_cannot_be_written_is_told() {
        let Some(mut fixture) = fixture() else {
            return;
        };
        let text = format!(
            "#!/bin/sh\ncase \" $* \" in *' --link '*) trap '' XFSZ; ulimit -f 0;; esac\nexec '{}' \"$@\"",
            fixture.compiler.display()
        );
        fixture.compiler = fixture.script(&text);
        fixture.write(&[("a.nc", UNKNOWN)]);
        let output = fixture.output(&BUILD);
        assert_eq!(output.status.code(), Some(1));
        let errors = errors(&output);
        for part in ["target/debug/a: ", "too large"] {
            assert!(errors.contains(part), "{errors}");
        }
        for part in ["NECROSIS_OWN_COMPILER", "cannot link"] {
            assert!(!errors.contains(part), "{errors}");
        }
        assert!(names_in(&fixture.path("target/debug")).is_empty());
    }

    #[test]
    fn linking_leaves_the_cache_as_it_is() {
        let Some(fixture) = fixture() else {
            return;
        };
        fixture.write(&[("a.nc", FIRST)]);
        let kept = || -> Vec<_> {
            let entries = entries(&fixture.cache()).into_iter();
            entries
                .map(|entry| {
                    let mode = fs::metadata(&entry).unwrap().permissions().mode();
                    (fs::read(&entry).unwrap(), mode, entry)
                })
                .collect()
        };
        fixture.printed(&BUILD);
        let program = fixture.path("target/debug/a");
        let first = (fs::read(&program).unwrap(), kept());
        fs::remove_file(&program).unwrap();
        fixture.printed(&BUILD);
        assert!((fs::read(&program).unwrap(), kept()) == first);
        assert_eq!(run(&program), "first\n");
    }
}
