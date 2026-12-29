mod cache_folder;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use cache_folder::entries;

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
fn autopsy_reports_missing_and_blank_widget_labels() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("view.nc"),
        r#"
        expose surface View(title: str) {
            Column {
                Input(placeholder: "Name")
                Button("  ")
                Input(label: title)
                Button("Save")
            }
        }
        "#,
    )
    .unwrap();
    let output = run(dir.path(), &["--no-color", "autopsy", "view.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let findings = stderr(&output);
    assert_eq!(findings.matches("W8002").count(), 2);
    assert!(findings.contains("Input requires a nonempty label"));
    assert!(findings.contains("Button requires a nonempty label"));

    let strict = run(dir.path(), &["--no-color", "lint", "--strict", "view.nc"]);
    assert!(!strict.status.success());
    assert_eq!(stderr(&strict).matches("ERROR [lesion:").count(), 2);
}

#[test]
fn check_resolves_default_ui_tokens_and_allows_local_overrides() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("view.nc"),
        r#"
        token space.md: length = 20px;
        surface Card {
            padding: token.space.md;
            background: token.paper;
            Text("Hello") style type.display
        }
    "#,
    )
    .unwrap();
    let output = run(dir.path(), &["check", "view.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!stderr(&output).contains("E404"));
}

#[test]
fn new_scaffolds_a_checkable_project_and_refuses_to_overwrite() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    assert!(run(root, &["new", "example"]).status.success());

    let project = root.join("example");
    let manifest = fs::read_to_string(project.join("Necrosis.toml")).unwrap();
    assert!(manifest.contains("name = \"example\""));
    for path in [
        "src/main.nc",
        "web/main.nc",
        "assets/.gitkeep",
        "tests/.gitkeep",
    ] {
        assert!(project.join(path).is_file());
    }
    let check = run(&project, &["check", "."]);
    assert!(check.status.success(), "{}", stderr(&check));
    assert_eq!(stdout(&check), "0 lesions, 2 tomes\n");
    let web = run(&project, &["build", "--web"]);
    assert!(web.status.success(), "{}", stderr(&web));
    let page = fs::read_to_string(project.join("target/web/index.html")).unwrap();
    assert!(page.contains(">Hello, Necrosis</span>"));
    assert_eq!(stdout(&run(&project, &["run"])), "Hello, necrosis\n");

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
fn check_accepts_the_spec_surface_examples_with_the_bundled_theme() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("spec.nc"),
        r#"
        graft std::ui;
        tissue Counter { count: pulse[int], }
        surface Stats(model: Counter) {
            derived doubled: int = model.count * 2;
            derived parity: str = if model.count % 2 == 0 { "even" } else { "odd" };
            Text("{model.count} → {doubled} ({parity})") style type.body
        }

        tissue Scheme { foreground: color, }
        surface ThemedLabel(text: str) {
            Text(text) { color: ambient(scheme).foreground }
        }
        surface Card(title: str, body_text: str) {
            padding: token.space.lg;
            background: token.paper;
            radius: token.radius.card;

            Column(spacing: token.space.sm) {
                Text(title) style type.heading
                Text(body_text) {
                    font: token.type.body,
                    color: token.ink,
                    opacity: 0.7,
                }
                ambient scheme: Scheme = (Scheme { foreground: token.ink }) {
                    ThemedLabel(title)
                }
            }
        }
        rite main() { ui::show(Card("Necrosis", "Surface semantics")); }
        "#,
    )
    .unwrap();
    let checked = run(dir.path(), &["check", "--reactivity", "spec.nc"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    let plan = stdout(&checked);
    assert!(plan.contains("0 lesions, 1 tome"), "{plan}");
    assert!(plan.contains(".count"), "{plan}");
    assert!(plan.contains("reads ambient"), "{plan}");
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
    let cache = temp.path().join("cache");
    let build = |expected: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_necrosis"))
            .current_dir(&root)
            .env("NECROSIS_CACHE_DIR", &cache)
            .arg("run")
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(stdout(&output), expected);
        entries(&cache)
            .into_iter()
            .map(|path| (fs::metadata(&path).unwrap().modified().unwrap(), path))
            .collect::<Vec<_>>()
    };
    let first = build("6\n");
    assert_eq!(first.len(), 3, "two tomes and the runtime");

    // Another tome changes the numbers of the files and the rites, but not their objects.
    fs::write(root.join("src/aaa.nc"), "rite unrelated() {}").unwrap();
    let second = build("6\n");
    assert_eq!(second.len(), 4);
    assert!(first.iter().all(|entry| second.contains(entry)));

    fs::write(
        &worker,
        "rite extra() {} expose rite value() -> int { return 7; }",
    )
    .unwrap();
    let third = build("7\n");
    assert_eq!(third.len(), 5, "only the changed tome gets a new object");
    assert!(second.iter().all(|entry| third.contains(entry)));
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

#[cfg(unix)]
#[test]
fn run_reports_a_program_stopped_by_a_signal() {
    let temp = tempfile::tempdir().unwrap();
    // Nothing can catch this signal. A sanitizer would report a crash itself.
    for (name, text) in [
        (
            "main.nc",
            "extern \"C\" rite stop(); rite main() { stop(); io::println(1); }",
        ),
        (
            "bridge.c",
            "#include <signal.h>\nvoid stop(void) { raise(SIGKILL); }\n",
        ),
        ("Necrosis.toml", "[native]\nsources = [\"bridge.c\"]\n"),
    ] {
        fs::write(temp.path().join(name), text).unwrap();
    }
    let output = run(temp.path(), &["run", "."]);
    let message = stderr(&output);
    assert!(
        message.contains(" was stopped by a signal (signal: 9 (SIGKILL)"),
        "{message}"
    );
    assert_eq!(stdout(&output), "");
    assert_eq!(output.status.code(), Some(137));
}

#[cfg(unix)]
#[test]
fn run_starts_a_file_that_has_one_name() {
    use std::os::unix::fs::MetadataExt;

    let temp = tempfile::tempdir().unwrap();
    fs::write(
        temp.path().join("main.nc"),
        "rite main() { match io::read_line() { Ok(_) => {}, Err(_) => {}, } }",
    )
    .unwrap();
    // The program waits for input, so its private file stays in place.
    let mut child = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(temp.path())
        .args(["run", "main.nc"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let output = temp.path().join("target/debug");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !output.join("main").exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let names = fs::read_dir(&output).map(|entries| {
        entries
            .filter_map(|entry| fs::metadata(entry.unwrap().path().join("cyst")).ok())
            .map(|file| file.nlink())
            .collect::<Vec<_>>()
    });
    drop(child.stdin.take());
    assert!(child.wait().unwrap().success());
    assert_eq!(names.unwrap(), [1]);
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

#[test]
fn check_reactivity_prints_surface_regions_and_dependencies() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("counter.nc"),
        "surface Counter(count: pulse[int]) {
             derived doubled: int = count * 2;
             Text(\"{doubled}\")
         }",
    )
    .unwrap();
    let output = run(dir.path(), &["check", "--reactivity", "counter.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let printed = stdout(&output);
    assert!(printed.contains("surface Counter"), "{printed}");
    assert!(printed.contains("#0 derived doubled"), "{printed}");
    assert!(printed.contains("#1 element Text"), "{printed}");
    assert!(printed.contains("reads derived #0"), "{printed}");

    fs::write(
        dir.path().join("counter.nc"),
        "surface Counter { Text(42) }",
    )
    .unwrap();
    let output = run(dir.path(), &["check", "--reactivity", "counter.nc"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("E201"));
    assert!(!stdout(&output).contains("surface Counter"));
}

#[test]
fn build_web_emits_a_static_surface_with_tokens_and_container_queries() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("page.nc"),
        r#"
        graft std::ui;
        token ink: color = #112233 { dark = #FFFFFF; }
        surface Label(content: str) {
            Text("{{note}} {content}") style type.heading { color: token.ink }
        }
        surface Page {
            Column(spacing: 12px) {
                Label("<em> & \"quoted\"")
                Button("Read", disabled: true)
                when width < 600px {
                    padding: 8px;
                    Text("Small")
                }
            }
        }
        rite main() { ui::show(Page); }
        "#,
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "page.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    for value in [
        "<!doctype html>",
        "<main",
        "{note} &lt;em&gt; &amp; &quot;quoted&quot;",
        "<button type=\"button\" disabled",
        "@media (prefers-color-scheme: dark)",
        "--n-ink",
        "@container (width < 600px)",
        "padding: 8px",
        ">Small</",
    ] {
        assert!(html.contains(value), "missing {value}: {html}");
    }
    assert!(!html.contains("<script"));
}

#[test]
fn unsupported_web_events_preserve_the_previous_artifact() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("app.nc");
    fs::write(&file, "surface App { Text(\"before\") }").unwrap();
    assert!(run(dir.path(), &["build", "--web", "app.nc"])
        .status
        .success());
    let artifact = dir.path().join("target/web/index.html");
    let original = fs::read(&artifact).unwrap();
    fs::write(&file, "surface App { Button(\"Go\", on_press: rite() {}) }").unwrap();
    let output = run(dir.path(), &["build", "--web", "app.nc"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("event handlers"),
        "{}",
        stderr(&output)
    );
    assert_eq!(fs::read(&artifact).unwrap(), original);
}

#[test]
fn web_entry_points_belong_to_the_project() {
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("app");
    let widgets = dir.path().join("widgets");
    for project in [&app, &widgets] {
        fs::create_dir_all(project.join("src")).unwrap();
    }
    fs::write(
        widgets.join("Necrosis.toml"),
        "[project]\nname = 'widgets'\nversion = '1.0.0'\n",
    )
    .unwrap();
    fs::write(
        widgets.join("src/lib.nc"),
        r#"expose surface Label { Text("from widgets") }
           surface Page { Text("dependency page") }
           rite main() {}"#,
    )
    .unwrap();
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
            "widgets",
        ],
        &["-c", "tag.gpgSign=false", "tag", "v1.0.0"],
    ] {
        let output = Command::new("git")
            .current_dir(&widgets)
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", stderr(&output));
    }
    fs::write(
        app.join("Necrosis.toml"),
        "[dependencies]\nwidgets = { git = '../widgets', version = '1' }\n",
    )
    .unwrap();
    // A checkout that an earlier run left in a shared cache would hide a failure.
    let cache = dir.path().join("cache");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_necrosis"))
            .current_dir(&app)
            .env("NECROSIS_CACHE_DIR", &cache)
            .args(args)
            .output()
            .unwrap()
    };
    let source = app.join("src/page.nc");
    let page = "graft widgets::Label; surface Page { Label() }";
    for (main, flags) in [
        ("graft std::ui; rite main() { ui::show(Page); }", &[][..]),
        ("", &[]),
        ("", &["--surface", "Page"]),
    ] {
        fs::write(&source, format!("{page} {main}")).unwrap();
        let mut args = vec!["build", "--web"];
        args.extend_from_slice(flags);
        let output = run(&args);
        assert!(output.status.success(), "{}", stderr(&output));
        let html = fs::read_to_string(app.join("target/web/index.html")).unwrap();
        assert!(html.contains("from widgets"));
    }
    assert!(cache.join("pkg").is_dir());
    let output = run(&["build", "--web", "--surface", "Label"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("E408"));
}

#[test]
fn web_resolves_imported_components_and_escapes_css_and_attributes() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(
        src.join("theme.nc"),
        r#"expose token specimen: text_style = { font: "</style><script>bad</script>", size: 18px };"#,
    ).unwrap();
    fs::write(
        src.join("widget.nc"),
        r#"expose surface Field(label: str) { Input(label: label, value: "<value>") }"#,
    )
    .unwrap();
    fs::write(
        src.join("app.nc"),
        r#"
        graft widget::Field;
        graft theme;
        surface Page {
            vessel width = 1000px;
            Text("Safe") style specimen
            when width < 300px { Text("must stay absent") }
            Field("Entry \"one\"")
        }
        surface Other { Text("Different root") }
        "#,
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "--surface", "Page", "."]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(
        html.contains("aria-label=\"Entry &quot;one&quot;\""),
        "{html}"
    );
    assert!(html.contains("value=\"&lt;value&gt;\""), "{html}");
    assert!(html.contains("\\3c /style>"), "{html}");
    assert!(!html.contains("<script>"));
    assert!(!html.contains("must stay absent"));
    assert!(!html.contains("Different root"));
}

#[test]
fn web_static_demo_matches_the_html_golden() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("demo.nc"),
        include_str!("../../../demo/phase4-static.nc"),
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "demo.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let page = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert_eq!(page, include_str!("fixtures/phase4-static.html"));
}

#[test]
fn web_preserves_token_appearance_through_nested_expressions_and_arguments() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("app.nc"),
        r#"
        token ink: color = #112233 { dark = #abcdef; }
        surface Label(shade: color) { Text("Ready") { color: shade; width: 100px; } }
        surface Page {
            derived shade: color = if true { token.ink } else { #ffffff };
            Label(shade)
        }
    "#,
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "app.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(html.contains("color: var(--n-ink"), "{html}");
    assert!(html.contains("#abcdef"), "{html}");
}

#[test]
fn web_queries_use_explicit_component_width_inside_a_wide_page() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("app.nc"),
        "surface Page {
             Column(width: 200px) {
                 when width < 300px { padding: 8px; Text(\"Compact panel\") }
             }
         }",
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "app.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(
        html.contains("container-type: inline-size;\n        width: 200px;"),
        "{html}"
    );
    assert!(html.contains("width: 100%"), "{html}");
}

#[test]
fn web_queries_preserve_disjunctions_in_container_and_media_rules() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("Necrosis.toml"),
        "[web]\nmedia-query-fallback = true\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("app.nc"),
        r#"surface Page {
            Column {
                when width > 100px {
                    when width < 300px || width > 600px {
                        Text("Outside")
                    }
                }
            }
        }"#,
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "app.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(html.contains("@container ((width > 100px) and (width < 300px)) or ((width > 100px) and (width > 600px))"), "{html}");
    let html = html.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        html.contains(
            "@media not all and (max-width: 100px) { @media not all and (min-width: 300px)"
        ),
        "{html}"
    );
    assert!(
        html.contains(
            "@media not all and (max-width: 100px) { @media not all and (max-width: 600px)"
        ),
        "{html}"
    );
}

#[cfg(unix)]
#[test]
fn web_artifact_can_be_read_by_a_separate_server_account() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("app.nc"),
        "surface Page { Text(\"Hello\") }",
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "app.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let permissions = fs::metadata(dir.path().join("target/web/index.html"))
        .unwrap()
        .permissions();
    assert_eq!(permissions.mode() & 0o777, 0o644);
}

#[test]
fn web_manifest_adds_legacy_media_queries_for_viewport_rules_only() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("site.nc"),
        "surface Page {
            when 400px <= width && width < 700px { Text(\"Viewport\") }
            Column(width: 200px) {
                when width < 300px { Text(\"Component\") }
            }
        }",
    )
    .unwrap();
    let artifact = root.join("target/web/index.html");

    let output = run(root, &["build", "--web", "site.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let default_output = fs::read_to_string(&artifact).unwrap();
    assert!(!default_output.contains("@supports not (container-type: inline-size)"));

    let manifest = root.join("Necrosis.toml");
    fs::write(&manifest, "[web]\nmedia-query-fallback = true\n").unwrap();
    let output = run(root, &["build", "--web", "site.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let fallback = fs::read_to_string(&artifact).unwrap();
    assert!(
        fallback.contains("@container (width < 300px)"),
        "{fallback}"
    );
    let (_, legacy) = fallback
        .split_once("@supports not (container-type: inline-size)")
        .expect("fallback feature query");
    assert!(legacy.contains("@media (min-width: 400px)"), "{legacy}");
    assert!(
        legacy.contains("@media not all and (min-width: 700px)"),
        "{legacy}"
    );
    assert!(!legacy.contains("300px"), "{legacy}");

    fs::write(&manifest, "[web]\nmedia-query-fallback = \"true\"\n").unwrap();
    let output = run(root, &["build", "--web", "site.nc"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("web.media-query-fallback must be a boolean"));
    assert_eq!(fs::read_to_string(&artifact).unwrap(), fallback);
}

#[test]
fn web_evaluates_static_collections_and_lexically_scoped_blocks() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("app.nc"),
        r#"
        surface Page {
            vessel index = 0;
            vessel values = ["first", "second", "third"];
            derived selected: str = if true {
                vessel bounds = 1..=2;
                fossil position: int = 1;
                vessel index = position;
                values[bounds][index]
            } else { "inactive" };
            Text("{selected}")
            Text(values[index])
        }
        "#,
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "app.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(html.contains("<span>third</span>"), "{html}");
    assert!(html.contains("<span>first</span>"), "{html}");
}

#[test]
fn web_reports_static_index_and_slice_bounds() {
    let dir = tempfile::tempdir().unwrap();
    for expression in [
        "values[3]",
        "values[-1]",
        "values[1..=9223372036854775807][0]",
        "values[1..0][0]",
    ] {
        fs::write(
            dir.path().join("app.nc"),
            format!("surface Page {{ vessel values = [\"a\", \"b\"]; Text({expression}) }}"),
        )
        .unwrap();
        let output = run(dir.path(), &["build", "--web", "app.nc"]);
        assert!(!output.status.success(), "{expression}");
        assert!(
            stderr(&output).contains("out of bounds"),
            "{expression}: {}",
            stderr(&output)
        );
        assert!(!dir.path().join("target/web/index.html").exists());
    }
}

#[test]
fn web_matches_imported_enums_and_nested_payloads_at_build_time() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("state.nc"),
        "expose tissue State { Quiet, Active((str, int)), }",
    )
    .unwrap();
    fs::write(
        root.join("page.nc"),
        r#"
        graft state::State;
        graft state::State::Quiet as Standby;
        graft std::ui;

        rite inactive() -> str { return "unexpected"; }

        surface Page(state: State) {
            vessel name = "outside";
            Text(match state {
                Standby => inactive(),
                State::Active(("other", _)) => inactive(),
                State::Active((name, _)) => name,
            })
            Text(match Standby {
                Standby => "quiet",
                State::Active(_) => inactive(),
            })
            Text(name)
        }

        rite main() { ui::show(Page(State::Active(("<active>", 2)))); }
        "#,
    )
    .unwrap();
    let output = run(root, &["build", "--web", "."]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(root.join("target/web/index.html")).unwrap();
    assert!(html.contains("<span>&lt;active&gt;</span>"), "{html}");
    assert!(html.contains("<span>quiet</span>"), "{html}");
    assert!(html.contains("<span>outside</span>"), "{html}");
    assert!(!html.contains("unexpected"), "{html}");
}

#[test]
fn web_matches_builtin_variants_and_record_patterns() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("app.nc"),
        r#"
        tissue Label { text: str, }
        surface Page {
            derived model: Option[Label] = Some(Label { text: "present" });
            derived text: str = match model {
                Some(Label { text: label }) => label,
                None => "absent",
            };
            Text("{text}")
        }
        "#,
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "app.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(html.contains("<span>present</span>"), "{html}");
}

#[test]
fn web_evaluates_direct_and_imported_rites_for_static_widget_arguments() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("labels.nc"),
        r#"
        expose rite prefix(text: str) -> str {
            vessel label = "Observed ";
            return label ++ text;
        }
        "#,
    )
    .unwrap();
    fs::write(
        root.join("app.nc"),
        r#"
        graft labels::prefix as annotate;
        rite status(count: int) -> str {
            return if count == 0 { "none" } else { "ready" };
        }
        rite descend(count: int) -> int {
            return if count == 0 { 0 } else { 1 + descend(count - 1) };
        }
        surface Page(count: int) {
            Text(annotate(status(descend(count))))
        }
        rite unused() { io::println("never"); }
        surface Root { Page(2) }
        "#,
    )
    .unwrap();
    let output = run(root, &["build", "--web", "."]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(root.join("target/web/index.html")).unwrap();
    assert!(html.contains("<span>Observed ready</span>"), "{html}");
}

#[test]
fn web_reports_effectful_and_unbounded_static_rite_calls() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for (source, expected) in [
        (
            r#"rite label() -> str { io::println("effect"); return "label"; }
               surface Page { Text(label()) }"#,
            "static blocks require immutable bindings with initializers",
        ),
        (
            r"rite label() -> str { return label(); }
               surface Page { Text(label()) }",
            "static rite call depth limit",
        ),
        (
            r"rite nodes(depth: int) -> int {
                  return if depth == 0 { 1 } else { nodes(depth - 1) + nodes(depth - 1) };
              }
              surface Page { Grid(columns: nodes(16)) }",
            "static rite call budget",
        ),
    ] {
        fs::write(root.join("app.nc"), source).unwrap();
        let output = run(root, &["build", "--web", "app.nc"]);
        assert!(!output.status.success(), "{source}");
        assert!(stderr(&output).contains(expected), "{}", stderr(&output));
        assert!(!root.join("target/web/index.html").exists());
    }
}

#[test]
fn web_emits_a_counter_wasm_island() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("counter.nc"),
        include_str!("../../necrosis_syntax/tests/cases/positive/counter.nc"),
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "counter.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(html.contains("data-nc-press="), "{html}");
    assert!(html.contains("data-nc-pulse="), "{html}");
    assert!(html.contains("WebAssembly.instantiate"), "{html}");
    assert!(html.contains("Counter.count"), "{html}");
}

#[test]
fn web_islands_diagnose_reactive_text_they_cannot_patch() {
    let dir = tempfile::tempdir().unwrap();
    let source = include_str!("../../necrosis_syntax/tests/cases/positive/counter.nc").replace(
        "Text(\"Count: {model.count}\")",
        "derived half: int = model.count / 2; Text(\"Count: {model.count}; Half: {half}\")",
    );
    fs::write(dir.path().join("counter.nc"), source).unwrap();
    let output = run(dir.path(), &["build", "--web", "counter.nc"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("cannot update this reactive region"),
        "{}",
        stderr(&output)
    );
    assert!(!dir.path().join("target/web/index.html").exists());
}

#[test]
fn web_islands_emit_computed_pulse_text() {
    let dir = tempfile::tempdir().unwrap();
    let source = include_str!("../../necrosis_syntax/tests/cases/positive/counter.nc").replace(
        "Text(\"Count: {model.count}\")",
        "derived doubled: int = model.count * 2;
         derived next: int = doubled + 1;
         Text(\"Count: {model.count}; Next: {next}\")",
    );
    fs::write(dir.path().join("counter.nc"), source).unwrap();
    let output = run(dir.path(), &["build", "--web", "counter.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(html.contains("data-nc-compute="), "{html}");
    assert!(html.contains(">1</span>"), "{html}");
}

#[test]
fn web_folds_bit_operators_with_negative_values_and_large_counts() {
    let cases = [
        ("-13 & 6", "2"),
        ("-13 | 6", "-9"),
        ("-13 ^ 6", "-11"),
        ("-13 << 2", "-52"),
        ("-13 >> 2", "-4"),
        ("1 << 63", "-9223372036854775808"),
        ("-13 << 64", "-13"),
        ("-13 >> 64", "-13"),
        ("-13 << 66", "-52"),
        ("-13 >> 66", "-4"),
        ("-13 << -1", "-9223372036854775808"),
        ("-13 >> -1", "-1"),
    ];
    let mut source = String::from("surface Page {\n");
    for (number, (expression, _)) in cases.iter().enumerate() {
        source.push_str(&format!(
            "vessel v{number} = {expression}; Text(\"case{number}={{v{number}}};\")\n"
        ));
    }
    source.push('}');
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("page.nc"), source).unwrap();
    let output = run(dir.path(), &["build", "--web", "page.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    for (number, (expression, expected)) in cases.iter().enumerate() {
        assert!(
            html.contains(&format!("case{number}={expected};")),
            "{expression}: {html}"
        );
    }
}

#[test]
fn web_islands_do_not_silently_keep_a_reactive_widget_argument_static() {
    let dir = tempfile::tempdir().unwrap();
    let source = include_str!("../../necrosis_syntax/tests/cases/positive/counter.nc").replace(
        "Text(\"Count: {model.count}\")",
        "derived twice: int = model.count * 2;
         Text(\"Count: {twice}\", color: if twice == 0 { #112233 } else { #334455 })",
    );
    fs::write(dir.path().join("counter.nc"), source).unwrap();
    let output = run(dir.path(), &["build", "--web", "counter.nc"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("cannot update this reactive region"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn web_islands_emit_the_spec_parity_label() {
    let dir = tempfile::tempdir().unwrap();
    let source = include_str!("../../necrosis_syntax/tests/cases/positive/counter.nc").replace(
        "Text(\"Count: {model.count}\")",
        "derived even: bool = model.count % 2 == 0;
         derived parity: str = if even { \"even\" } else { \"odd\" };
         Text(\"Count: {model.count} ({parity})\")",
    );
    fs::write(dir.path().join("counter.nc"), source).unwrap();
    let output = run(dir.path(), &["build", "--web", "counter.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(html.contains("data-nc-true=\"even\""), "{html}");
    assert!(html.contains("data-nc-false=\"odd\""), "{html}");
    assert!(html.contains(">even</span>"), "{html}");
}

#[test]
fn web_islands_emit_reactive_disabled_properties() {
    let dir = tempfile::tempdir().unwrap();
    let source = include_str!("../../necrosis_syntax/tests/cases/positive/counter.nc").replace(
        "Button(\"Increment\", on_press: rite() { model.count = model.count + 1 })",
        "derived locked: bool = model.count > 0;
         Input(label: \"Name\", disabled: locked)
         Button(\"Increment\", disabled: locked, on_press: rite() { model.count = model.count + 1 })
         Button(\"Reset\", on_press: rite() { model.count = 0 }) { disabled: !locked; }",
    );
    let path = dir.path().join("counter.nc");
    fs::write(&path, &source).unwrap();
    let output = run(dir.path(), &["build", "--web", "counter.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert_eq!(html.matches(" data-nc-disabled=\"").count(), 3, "{html}");

    fs::write(
        &path,
        source.replace(
            "label: \"Name\"",
            "label: if locked { \"Locked\" } else { \"Name\" }",
        ),
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "counter.nc"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("cannot update this reactive region"),
        "{}",
        stderr(&output)
    );

    fs::write(
        &path,
        source
            .replace(", on_press: rite() { model.count = model.count + 1 }", "")
            .replace(", on_press: rite() { model.count = 0 }", ""),
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "counter.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(
        html.contains("<button type=\"button\" disabled>Reset</button>"),
        "{html}"
    );
    assert!(
        !html.contains("data-nc-disabled") && !html.contains("<script"),
        "{html}"
    );
}

#[test]
fn overridden_disabled_bindings_do_not_count_toward_the_island_budget() {
    let dir = tempfile::tempdir().unwrap();
    let fields =
        "Input(label: \"Name\", disabled: model.count > 4) { disabled: false; }\n".repeat(450);
    let source = include_str!("../../necrosis_syntax/tests/cases/positive/counter.nc")
        .replace("Text(\"Count: {model.count}\") style type.heading", &fields);
    fs::write(dir.path().join("counter.nc"), source).unwrap();
    let output = run(dir.path(), &["build", "--web", "counter.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert_eq!(html.matches("<input ").count(), 450);
    assert!(!html.contains(" data-nc-disabled="));
}

#[test]
fn web_islands_emit_initially_hidden_reactive_children() {
    let dir = tempfile::tempdir().unwrap();
    let source = include_str!("../../necrosis_syntax/tests/cases/positive/counter.nc").replace(
        "Text(\"Count: {model.count}\") style type.heading",
        "derived visible: bool = model.count % 2 != 0;
         when visible { Input(label: \"Details\") }",
    );
    fs::write(dir.path().join("counter.nc"), source).unwrap();
    let output = run(dir.path(), &["build", "--web", "counter.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(
        html.contains(" data-nc-branch hidden style=\"display: none;\" data-nc-when="),
        "{html}"
    );
    assert!(html.contains("aria-label=\"Details\""), "{html}");
}

#[test]
fn web_static_render_skips_unselected_reactive_branches() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("guard.nc"),
        r#"graft std::ui;
        tissue Model { count: pulse[int], }
        surface Page(model: Model) {
            when model.count > 0 {
                Button("Unreachable", on_press: rite() {})
            }
            Text("Static")
        }
        rite main() { ui::show(Page(Model { count: pulse(0) })); }"#,
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "guard.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(html.contains(">Static</span>"), "{html}");
    assert!(
        !html.contains("Unreachable") && !html.contains("<script"),
        "{html}"
    );
}

#[test]
fn web_islands_compile_ordered_pulse_writes() {
    let dir = tempfile::tempdir().unwrap();
    let source = r#"graft std::ui;
        tissue Pair { left: pulse[int], right: pulse[int], }
        surface Page(model: Pair) {
            Text("{model.left} {model.right}")
            Button("Change", on_press: rite() {
                model.left = model.left + 1;
                model.right = model.left * 2;
                model.left = model.right + 1;
            })
        }
        rite main() { ui::show(Page(Pair { left: pulse(1), right: pulse(0) })); }"#;
    fs::write(dir.path().join("pair.nc"), source).unwrap();
    let output = run(dir.path(), &["build", "--web", "pair.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(html.contains("data-nc-writes=\"0,1\""), "{html}");
    assert!(
        html.contains("data-nc-fields=\"Pair.left,Pair.right\""),
        "{html}"
    );
}

#[test]
fn preview_help_documents_the_web_target_and_browser_override() {
    let dir = tempfile::tempdir().unwrap();
    let output = run(dir.path(), &["preview", "--help"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let help = stdout(&output);
    assert!(
        help.contains("--web") && help.contains("--no-open"),
        "{help}"
    );
}

#[test]
fn web_build_accepts_the_bundled_anatomy_surfaces() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("anatomy.nc"),
        r#"graft std::ui::anatomy::Cavity;
        graft std::ui::anatomy::Field;
        surface Demo {
            Cavity("Field notes", "Enter a specimen name.")
            Field("Specimen name", "Untitled")
        }"#,
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "anatomy.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(html.contains("Field notes"), "{html}");
    assert!(html.contains("aria-label=\"Specimen name\""), "{html}");
    assert!(html.contains("placeholder=\"Untitled\""), "{html}");
    assert!(!html.contains("<script"), "{html}");
}

#[test]
fn web_build_emits_semantic_prose_without_a_runtime() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("chapter.nc"),
        r#"graft std::ui::Heading;
        surface Chapter {
            Heading("The book", level: 1)
            Heading("First chapter")
            Paragraph("Use <samples> & compare.")
            Link("Standard library", href: "../std/index.html?q=one&v=two#types")
            Link(text: "Home", href: "https://example.com/")
        }"#,
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "chapter.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    for expected in [
        "<h1>The book</h1>",
        "<h2>First chapter</h2>",
        "<p>Use &lt;samples&gt; &amp; compare.</p>",
        "<a href=\"../std/index.html?q=one&amp;v=two#types\">Standard library</a>",
        "<a href=\"https://example.com/\">Home</a>",
    ] {
        assert!(html.contains(expected), "{html}");
    }
    assert!(!html.contains("<script"), "{html}");
}

#[test]
fn web_build_rejects_invalid_document_elements() {
    let dir = tempfile::tempdir().unwrap();
    for (source, expected) in [
        (
            r#"Heading("Chapter", level: 7)"#,
            "invalid static value for `level`",
        ),
        (r#"Link("Chapter")"#, "requires an href"),
        (r##"Link(" ", href: "#chapter")"##, "requires nonempty text"),
        (
            r#"Link("Chapter", href: "javascript:alert(1)")"#,
            "invalid static value for `href`",
        ),
        (
            r#"Link("Chapter", href: "//example.com")"#,
            "invalid static value for `href`",
        ),
    ] {
        fs::write(
            dir.path().join("chapter.nc"),
            format!("surface Chapter {{ {source} }}"),
        )
        .unwrap();
        let output = run(dir.path(), &["build", "--web", "chapter.nc"]);
        assert!(!output.status.success(), "{source}");
        assert!(stderr(&output).contains(expected), "{}", stderr(&output));
    }
}

#[test]
fn web_build_emits_typed_transitions_with_reduced_motion() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("motion.nc"),
        r#"token quick: duration = 160ms;
        surface Motion {
            Column {
                transition: token.quick;
                opacity: 0.5;
                when width > 600px { opacity: 1.0; }
                Text("Specimen")
            }
        }"#,
    )
    .unwrap();
    let output = run(dir.path(), &["build", "--web", "motion.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(
        html.contains("transition-duration: var(--n-quick"),
        "{html}"
    );
    assert!(
        html.contains("transition-property: opacity, color, background-color"),
        "{html}"
    );
    assert!(
        html.contains("@media (prefers-reduced-motion: reduce)"),
        "{html}"
    );
    assert!(!html.contains("<script"), "{html}");
}

#[test]
fn web_islands_compile_local_bindings_and_conditional_callbacks() {
    let dir = tempfile::tempdir().unwrap();
    let source = include_str!("../../necrosis_syntax/tests/cases/positive/counter.nc").replace(
        "model.count = model.count + 1",
        "vessel original = model.count + 0;
         model.count = original + 1;
         if original == 0 && model.count == 1 { model.count = original + 5; }
         else { model.count = -1; }",
    );
    fs::write(dir.path().join("counter.nc"), source).unwrap();
    let output = run(dir.path(), &["build", "--web", "counter.nc"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let html = fs::read_to_string(dir.path().join("target/web/index.html")).unwrap();
    assert!(html.contains("data-nc-press="), "{html}");
}

#[cfg(feature = "native-preview")]
#[test]
fn native_preview_mounts_the_checked_counter_without_a_window() {
    let source =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/phase5-native.nc");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .arg("preview")
        .arg(&source)
        .args([
            "--native",
            "--surface",
            "CounterView",
            "--pulse",
            "model.count=0",
            "--pulse",
            "model.name=Ada",
            "--no-open",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout,
        b"Native surface CounterView mounted successfully\n"
    );
}

#[cfg(feature = "native-preview")]
#[test]
fn combined_preview_reports_a_busy_web_port_before_opening_a_window() {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/phase5-dual.nc");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .arg("preview")
        .arg(source)
        .args([
            "--native",
            "--web",
            "--surface",
            "PreviewCounter",
            "--port",
            &port,
            "--no-open",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let diagnostics = String::from_utf8_lossy(&output.stderr);
    assert!(
        diagnostics.contains("could not bind web preview"),
        "{diagnostics}"
    );
}

#[cfg(feature = "native-preview")]
#[test]
fn native_preview_mounts_the_shared_motion_showcase() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = run(
        &root,
        &[
            "preview",
            "--native",
            "demo/motion/showcase.nc",
            "--surface",
            "Showcase",
            "--pulse",
            "state.stage=1",
            "--no-open",
        ],
    );
    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn symbols_dump_lists_targets_and_reckoning() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join("a.nc"), "expose rite f() {} rite g() {}").unwrap();
    fs::write(
        root.join("with space.nc"),
        "graft a::f; graft a::g; rite h() { f(); }",
    )
    .unwrap();
    fs::write(
        root.join("manifest"),
        "project pair\ntome a a.nc\ntome b with space.nc\nproject alone\ntome a a.nc\n",
    )
    .unwrap();

    let output = run(root, &["dump", "symbols", "manifest"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "project pair
symbol 0 Rite f 0 0 18
symbol 1 Rite g 0 19 30
symbol 2 Rite h 1 24 41
import a::f 1 0 11 symbol 0
binding 1 f symbol 0
export 0 f symbol 0
use f 1 35 39 symbol 0
E104 1 12 23 name `a::g` is private
  reckoning 0 19 30
project alone
symbol 0 Rite f 0 0 18
symbol 1 Rite g 0 19 30
export 0 f symbol 0
"
    );
}

#[test]
fn symbols_dump_rejects_malformed_manifests() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join("a.nc"), "").unwrap();
    for manifest in [
        "tome a a.nc",
        "project p\nfile a a.nc",
        "project p\ntome a",
        "project",
    ] {
        fs::write(root.join("manifest"), manifest).unwrap();
        let output = run(root, &["dump", "symbols", "manifest"]);
        assert!(!output.status.success(), "accepted {manifest:?}");
        assert!(stderr(&output).contains("manifest"), "{}", stderr(&output));
    }
}
