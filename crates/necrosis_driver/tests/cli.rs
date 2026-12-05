use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(dir)
        .env_remove("NECROSIS_DUMP_MIR")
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
    assert!(stdout(&built).contains("target/debug/"));
    let ran = run(root, &["run"]);
    assert!(ran.status.success(), "{}", stderr(&ran));
    assert_eq!(stdout(&ran), "");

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

#[test]
fn build_and_run_reject_semantic_errors_and_report_deferred_locations() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source = root.join("main.nc");
    for command in ["build", "run"] {
        fs::write(&source, "rite main() -> int { return false; }").unwrap();
        let wrong_type = run(root, &[command, "--no-color"]);
        assert_eq!(wrong_type.status.code(), Some(1));
        assert!(
            stderr(&wrong_type).contains("E201"),
            "{}",
            stderr(&wrong_type)
        );

        fs::write(
            &source,
            "surface View {}\nvessel global = 1;\nrite main() {}",
        )
        .unwrap();
        let partial = run(root, &[command, "--no-color"]);
        assert_eq!(partial.status.code(), Some(1));
        let message = stderr(&partial);
        assert!(message.contains("main.nc:1:1: E903"), "{message}");
        assert!(message.contains("main.nc:2:1: E903"), "{message}");
        assert!(message.contains("type checking is incomplete"), "{message}");
        assert!(
            message.contains("ownership checking is incomplete"),
            "{message}"
        );
        assert!(!root.join("target").exists());
    }
}

#[test]
fn build_and_run_reject_an_empty_source_directory() {
    let temp = tempfile::tempdir().unwrap();
    for command in ["build", "run"] {
        let output = run(temp.path(), &[command, "--no-color"]);
        assert_eq!(output.status.code(), Some(1));
        assert!(stderr(&output).contains("no Necrosis source files"));
    }
}

fn with_mir_dump(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(dir)
        .env("NECROSIS_DUMP_MIR", "1")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn build_writes_fibonacci_mir_beside_the_project_sources() {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("project");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(
        project.join("src/main.nc"),
        include_str!("../../necrosis_syntax/tests/cases/positive/fib.nc"),
    )
    .unwrap();

    let output = with_mir_dump(temp.path(), &["build", "project", "--no-color"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("MIR written"),
        "{}",
        stdout(&output)
    );
    let graph = fs::read_to_string(project.join("target/mir.dot")).unwrap();
    assert!(graph.starts_with("digraph mir"));
    assert!(graph.contains("label=\"fib\""));
    assert!(graph.contains("Intrinsic(Println)"));
    assert!(!temp.path().join("target").exists());
}

#[test]
fn build_does_not_overwrite_a_dump_when_verification_fails() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("target")).unwrap();
    let dump = root.join("target/mir.dot");
    fs::write(&dump, "previous dump").unwrap();

    for (source, diagnostic) in [
        ("rite main() -> int { return false; }", "E201"),
        ("surface Demo {} rite main() {}", "E903"),
    ] {
        fs::write(root.join("main.nc"), source).unwrap();
        let output = with_mir_dump(root, &["build", "main.nc", "--no-color"]);
        let errors = stderr(&output);
        assert_eq!(output.status.code(), Some(1));
        assert!(errors.contains(diagnostic), "{errors}");
        assert_eq!(fs::read_to_string(&dump).unwrap(), "previous dump");
    }
}

#[test]
fn run_does_not_write_a_build_dump() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join("main.nc"), "rite main() {}").unwrap();
    let output = with_mir_dump(root, &["run", "main.nc", "--no-color"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!root.join("target/mir.dot").exists());
}

#[test]
fn run_executes_fibonacci_and_propagates_the_entry_status() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(
        root.join("fib.nc"),
        include_str!("../../necrosis_syntax/tests/cases/positive/fib.nc"),
    )
    .unwrap();
    let ran = run(root, &["run", "fib.nc"]);
    assert!(ran.status.success(), "{}", stderr(&ran));
    assert_eq!(stdout(&ran), "0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n");

    fs::write(root.join("status.nc"), "rite main() -> int { return 7; }").unwrap();
    let ran = run(root, &["run", "status.nc"]);
    assert_eq!(ran.status.code(), Some(7), "{}", stderr(&ran));
}

#[test]
fn run_executes_the_spec_filter_and_result_examples() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(
        root.join("filter.nc"),
        include_str!("../../necrosis_syntax/tests/cases/positive/filter.nc"),
    )
    .unwrap();
    fs::write(
        root.join("result.nc"),
        include_str!("../../necrosis_syntax/tests/cases/positive/result.nc"),
    )
    .unwrap();
    let filter = run(root, &["run", "filter.nc"]);
    assert!(filter.status.success(), "{}", stderr(&filter));
    assert_eq!(stdout(&filter), "2\n4\n6\n8\n10\n");

    let failed_read = run(root, &["run", "result.nc"]);
    assert!(failed_read.status.success(), "{}", stderr(&failed_read));
    assert!(stderr(&failed_read).contains("lesion: failed to read:"));
    assert!(!root.join("output.txt").exists());
    fs::write(root.join("input.txt"), "Necrosis\n").unwrap();
    let uppercase = run(root, &["run", "result.nc"]);
    assert!(uppercase.status.success(), "{}", stderr(&uppercase));
    assert_eq!(stdout(&uppercase), "success\n");
    assert_eq!(fs::read(root.join("output.txt")).unwrap(), b"NECROSIS\n");
}

#[test]
fn run_renders_a_returned_err_as_a_lesion() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(
        root.join("error.nc"),
        r#"rite main() -> Result[int, str] { return Err("division by zero"); }"#,
    )
    .unwrap();
    let stopped = run(root, &["run", "error.nc"]);
    assert_eq!(stopped.status.code(), Some(1));
    assert_eq!(stderr(&stopped), "lesion: division by zero\n");
    assert_eq!(stdout(&stopped), "");
}

#[test]
fn rebuild_reuses_unchanged_tome_objects_and_links_the_changed_tome() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("sample");
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("src/main.nc"),
        "graft worker::value; rite main() { io::println(value()); }",
    )
    .unwrap();
    let worker = root.join("src/worker.nc");
    fs::write(&worker, "expose rite value() -> int { return 6; }").unwrap();
    let first = run(&root, &["run"]);
    assert!(first.status.success(), "{}", stderr(&first));
    assert_eq!(stdout(&first), "6\n");

    let cache = root.join("target/.necrosis/sample");
    let previous_objects: Vec<_> = fs::read_dir(cache)
        .unwrap()
        .map(|file| file.unwrap().path())
        .filter(|path| path.file_name().unwrap() != "runtime.object")
        .map(|path| (fs::metadata(&path).unwrap().modified().unwrap(), path))
        .collect();
    assert_eq!(previous_objects.len(), 2);
    fs::write(
        &worker,
        "rite extra() {} expose rite value() -> int { return 7; }",
    )
    .unwrap();
    fs::write(root.join("src/aaa.nc"), "rite unrelated() {}").unwrap();
    let second = run(&root, &["run"]);
    assert!(second.status.success(), "{}", stderr(&second));
    assert_eq!(stdout(&second), "7\n");
    let reused = previous_objects
        .into_iter()
        .filter(|(modified, path)| fs::metadata(path).unwrap().modified().unwrap() == *modified)
        .count();
    assert_eq!(reused, 1, "the unchanged main tome should keep its object");
}

#[test]
fn native_enums_can_be_constructed_and_matched_across_tomes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(
        root.join("src/model.nc"),
        "expose tissue Event { Idle, Data(int), }
         expose rite choose(event: Event) -> int {
             return match event { Event::Data(n) => n, Event::Idle => 0, };
         }",
    )
    .unwrap();
    fs::write(
        root.join("src/main.nc"),
        "graft model::Event;
         graft model::choose;
         rite main() { io::println(choose(Event::Data(42))); io::println(choose(Event::Idle)); }",
    )
    .unwrap();
    let output = run(root, &["run"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "42\n0\n");
}

#[test]
fn formatted_panic_renders_the_message_and_exits_one() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(
        temp.path().join("main.nc"),
        r#"rite main() { panic("expected positive, got {}", -7); }"#,
    )
    .unwrap();
    let output = run(temp.path(), &["run", "main.nc"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(stderr(&output), "lesion: expected positive, got -7\n");
    fs::write(
        temp.path().join("main.nc"),
        r#"rite main() { panic("literal {}"); }"#,
    )
    .unwrap();
    let output = run(temp.path(), &["run", "main.nc"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr(&output), "lesion: literal {}\n");
}

#[test]
fn check_reports_bad_format_templates_and_arguments() {
    let temp = tempfile::tempdir().unwrap();
    let cases = [
        (r#"fmt::format("{");"#, "unsupported opening brace"),
        (r#"fmt::format("}");"#, "unmatched closing brace"),
        (
            r#"fmt::format("{} {} ", 1);"#,
            "2 placeholders but 1 argument",
        ),
        (
            r#"fmt::format("{}", 1, 2);"#,
            "1 placeholder but 2 arguments",
        ),
        (
            r#"vessel template = "{}"; fmt::format(template, 1);"#,
            "requires a string literal",
        ),
        (
            r#"fmt::format("{}", Some(1));"#,
            "must have tissue int, bool, or str",
        ),
    ];
    for (source, message) in cases {
        fs::write(
            temp.path().join("main.nc"),
            format!("graft std::fmt; rite main() {{ {source} }}"),
        )
        .unwrap();
        let output = run(temp.path(), &["check", "main.nc", "--no-color"]);
        assert_eq!(output.status.code(), Some(1), "{source}");
        assert!(stderr(&output).contains(message), "{}", stderr(&output));
    }
}

#[test]
fn build_uses_the_default_binary_name_and_entry_from_the_manifest() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::create_dir(root.join("bin")).unwrap();
    fs::write(root.join("src/main.nc"), "rite main() -> int { return 1; }").unwrap();
    fs::write(
        root.join("bin/entry.nc"),
        "rite main() { io::println(42); }",
    )
    .unwrap();
    fs::write(
        root.join("Necrosis.toml"),
        "[project]\nname = \"sample\"\n[[bin]]\nname = \"manual\"\npath = \"bin/entry.nc\"\n",
    )
    .unwrap();
    let ran = run(root, &["run"]);
    assert!(ran.status.success(), "{}", stderr(&ran));
    assert_eq!(stdout(&ran), "42\n");
    assert!(root.join("target/debug/manual").is_file());
}

#[test]
fn malformed_binary_path_does_not_fall_back_to_another_main() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join("main.nc"), "rite main() {}").unwrap();
    fs::write(root.join("Necrosis.toml"), "[[bin]]\npath = 7\n").unwrap();
    let built = run(root, &["build"]);
    assert_eq!(built.status.code(), Some(1));
    assert!(stderr(&built).contains("bin.path must be a string"));
    assert!(!root.join("target").exists());
}

#[test]
fn extern_c_rites_link_and_call_in_both_directions() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(
        root.join("main.nc"),
        r#"extern "C" rite adjust(n: int) -> int;
extern "C" rite double_value(n: int) -> int { return n * 2; }
rite main() { io::println(adjust(20)); }"#,
    )
    .unwrap();
    fs::write(
        root.join("bridge.c"),
        "#include <stdint.h>\nextern int64_t double_value(int64_t);\nint64_t adjust(int64_t n) { return double_value(n + 1); }\n",
    )
    .unwrap();
    fs::write(
        root.join("Necrosis.toml"),
        "[native]\nsources = [\"bridge.c\"]\n",
    )
    .unwrap();
    let ran = run(root, &["run"]);
    assert!(ran.status.success(), "{}", stderr(&ran));
    assert_eq!(stdout(&ran), "42\n");
}

#[test]
fn debug_native_exit_reports_a_surviving_lexical_owner() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(
        root.join("main.nc"),
        r#"extern "C" rite leak_owner();
rite main() { leak_owner(); }"#,
    )
    .unwrap();
    fs::write(
        root.join("bridge.c"),
        "#include <stddef.h>\n\
        typedef struct { size_t length; unsigned char bytes[]; } String;\n\
        extern void *necrosis_rt_own_str(const String *);\n\
        void leak_owner(void) {\n\
            const String empty = {0};\n\
            necrosis_rt_own_str(&empty);\n\
        }\n",
    )
    .unwrap();
    fs::write(
        root.join("Necrosis.toml"),
        "[native]\nsources = [\"bridge.c\"]\n",
    )
    .unwrap();
    let exited = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(root)
        .env("NECROSIS_DEBUG_LEAKS", "1")
        .arg("run")
        .output()
        .unwrap();
    assert_eq!(exited.status.code(), Some(1));
    assert_eq!(
        stderr(&exited),
        "lesion: native owners survived scope cleanup\n"
    );
}

#[test]
fn check_rejects_unsupported_c_abi_signatures() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("invalid.nc");
    fs::write(file, r#"extern "C" rite invalid(data: str) -> int;"#).unwrap();
    let checked = run(temp.path(), &["check", "invalid.nc", "--no-color"]);
    assert_eq!(checked.status.code(), Some(1));
    assert!(
        stderr(&checked).contains("invalid.nc:1:1: E214"),
        "{}",
        stderr(&checked)
    );
}

#[test]
fn c_exports_cannot_replace_runtime_symbols() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(
        root.join("main.nc"),
        r#"extern "C" rite puts(value: int) -> int { return value; }
rite main() { io::println(true); }"#,
    )
    .unwrap();
    let output = run(root, &["run", "main.nc", "--no-color"]);
    assert_eq!(output.status.code(), Some(1));
    let message = stderr(&output);
    assert!(message.contains("main.nc:1:1: E906"), "{message}");
    assert!(
        message.contains("reserved or invalid name `puts`"),
        "{message}"
    );
}

#[cfg(unix)]
#[test]
fn c_sources_must_stay_inside_the_project() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    fs::create_dir(&root).unwrap();
    let external = temp.path().join("external.c");
    fs::write(&external, "").unwrap();
    std::os::unix::fs::symlink(&external, root.join("alias.c")).unwrap();
    fs::write(root.join("main.nc"), "rite main() {}").unwrap();
    fs::write(
        root.join("Necrosis.toml"),
        "[native]\nsources = [\"alias.c\"]\n",
    )
    .unwrap();
    let built = run(&root, &["build"]);
    assert_eq!(built.status.code(), Some(1));
    assert!(stderr(&built).contains("alias.c must resolve to a .c file in the project"));
}

#[test]
fn cultures_run_independently_and_lib_excludes_integration_tomes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::create_dir(root.join("tests")).unwrap();
    fs::write(
        root.join("src/app.nc"),
        r#"culture addition { assert_eq(1 + 2, 3); assert_eq("culture", "cul" ++ "ture"); }"#,
    )
    .unwrap();
    fs::write(
        root.join("tests/integration.nc"),
        "culture failing { assert_eq(false, true); }\nculture passing { assert_eq(4, 4); }",
    )
    .unwrap();

    let tests = run(root, &["test"]);
    assert_eq!(tests.status.code(), Some(1), "{}", stderr(&tests));
    assert_eq!(
        stdout(&tests),
        "culture: 2 passed, 1 lesion\n",
        "{}",
        stderr(&tests)
    );
    assert!(stderr(&tests).contains("culture failing failed"));

    let lib = run(root, &["test", "--lib"]);
    assert!(lib.status.success(), "{}", stderr(&lib));
    assert_eq!(stdout(&lib), "culture: 1 passed, 0 lesions\n");
}
