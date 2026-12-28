use serde_json::{json, Value};
use std::fmt::Write as _;
use std::io::{BufRead, Cursor, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

const URI: &str = "untitled:lesson.nc";

fn exchange(messages: &[Value]) -> Vec<Value> {
    exchange_in(None, messages)
}

/// `exchange` with a server that has `cache` as its cache folder.
fn exchange_in(cache: Option<&Path>, messages: &[Value]) -> Vec<Value> {
    let mut input = Vec::new();
    for message in messages {
        let body = message.to_string();
        write!(input, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    }
    let mut server = Command::new(env!("CARGO_BIN_EXE_necrosis"));
    if let Some(cache) = cache {
        server.env("NECROSIS_CACHE_DIR", cache);
    }
    let mut child = server
        .arg("lsp")
        .env("PATH", "")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&input).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty(), "{output:?}");
    let mut stream = Cursor::new(output.stdout);
    let mut messages = Vec::new();
    loop {
        let mut header = String::new();
        if stream.read_line(&mut header).unwrap() == 0 {
            return messages;
        }
        let length = header
            .strip_prefix("Content-Length: ")
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let mut separator = String::new();
        stream.read_line(&mut separator).unwrap();
        assert_eq!(separator, "\r\n");
        let mut payload = vec![0; length];
        stream.read_exact(&mut payload).unwrap();
        messages.push(serde_json::from_slice(&payload).unwrap());
    }
}

fn request(id: i32, method: &str, params: &Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
}

fn notification(method: &str, params: &Value) -> Value {
    json!({"jsonrpc":"2.0","method":method,"params":params})
}

#[test]
fn editor_uses_unsaved_text_for_diagnostics_outline_and_formatting() {
    let bad = r#"rite main() { io::println("🧫"); vessel x: int = ; }"#;
    let good = r#"rite     main(){io::println("🧫");}"#;
    let document = json!({"textDocument":{"uri":URI}});
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        notification(
            "textDocument/didOpen",
            &json!({
                "textDocument":{"uri":URI,"languageId":"necrosis","version":1,"text":bad}
            }),
        ),
        request(2, "textDocument/formatting", &document),
        notification(
            "textDocument/didChange",
            &json!({
                "textDocument":{"uri":URI,"version":2},"contentChanges":[{"text":good}]
            }),
        ),
        notification(
            "textDocument/didChange",
            &json!({
                "textDocument":{"uri":URI,"version":1},"contentChanges":[{"text":bad}]
            }),
        ),
        request(3, "textDocument/documentSymbol", &document),
        request(4, "textDocument/formatting", &document),
        notification("textDocument/didClose", &document),
        request(5, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);

    assert_eq!(
        replies[0]["result"]["capabilities"]["textDocumentSync"]["change"],
        1
    );
    assert_eq!(
        replies[0]["result"]["capabilities"]["positionEncoding"],
        "utf-16"
    );
    let diagnostics = &replies[1]["params"];
    assert_eq!(diagnostics["uri"], URI);
    assert_eq!(diagnostics["version"], 1);
    assert_eq!(diagnostics["diagnostics"][0]["severity"], 1);
    let expected_col = bad[..bad.find("= ;").unwrap() + 2].encode_utf16().count();
    assert_eq!(
        diagnostics["diagnostics"][0]["range"]["start"]["character"],
        expected_col
    );
    assert_eq!(replies[2]["result"], json!([]));
    assert_eq!(replies[3]["params"]["diagnostics"], json!([]));
    assert_eq!(replies[3]["params"]["version"], 2);
    assert_eq!(replies[4]["result"][0]["name"], "main");
    assert_eq!(
        replies[5]["result"][0]["newText"],
        "rite main() {\n    io::println(\"🧫\");\n}\n"
    );
    assert_eq!(
        replies[5]["result"][0]["range"]["end"]["character"],
        good.encode_utf16().count()
    );
    assert_eq!(replies[6]["params"]["diagnostics"], json!([]));
    assert_eq!(replies[7], json!({"jsonrpc":"2.0","id":5,"result":null}));
}

#[test]
fn editor_publishes_semantic_diagnostics_and_handles_unknown_requests() {
    let replies = exchange(&[
        request(1, "textDocument/documentSymbol", &Value::Null),
        request(2, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        notification(
            "textDocument/didOpen",
            &json!({
                "textDocument":{"uri":URI,"languageId":"necrosis","version":10,
                    "text":"rite main() { missing(); }"}
            }),
        ),
        request(3, "unknown/method", &Value::Null),
        request(4, "shutdown", &Value::Null),
        request(5, "textDocument/documentSymbol", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    assert_eq!(replies[0]["error"]["code"], -32002);
    assert_eq!(replies[2]["params"]["diagnostics"][0]["code"], "E101");
    assert_eq!(replies[3]["error"]["code"], -32601);
    assert_eq!(replies[5]["error"]["code"], -32600);
}

#[test]
fn editor_resolves_imports_from_saved_project_tomes() {
    let project = tempfile::Builder::new()
        .prefix("necrosis editor ")
        .tempdir()
        .unwrap();
    let root = project.path().canonicalize().unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(
        root.join("Necrosis.toml"),
        "[project]\nname = \"editor-demo\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/helper.nc"),
        "expose rite answer() -> int { return 42; }",
    )
    .unwrap();
    let path = root.join("src/main.nc");
    // The editor text deliberately differs from the saved file.
    std::fs::write(&path, "rite main() { missing(); }").unwrap();
    let uri = format!("file://{}", path.to_str().unwrap().replace(' ', "%20"));
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        notification(
            "textDocument/didOpen",
            &json!({
                "textDocument":{"uri":uri,"languageId":"necrosis","version":1,
                    "text":"graft helper::answer; rite main() { io::println(answer()); }"}
            }),
        ),
        request(2, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    assert_eq!(replies[1]["params"]["uri"], uri);
    assert_eq!(replies[1]["params"]["diagnostics"], json!([]));
}

fn open(uri: &str, text: &str) -> Value {
    notification(
        "textDocument/didOpen",
        &json!({"textDocument":{"uri":uri,"languageId":"necrosis","version":1,"text":text}}),
    )
}

fn diagnostic_history<'a>(replies: &'a [Value], uri: &str) -> Vec<&'a Value> {
    replies
        .iter()
        .filter(|reply| reply["method"] == "textDocument/publishDiagnostics")
        .map(|reply| &reply["params"])
        .filter(|params| params["uri"] == uri)
        .collect()
}

#[test]
fn editor_rechecks_dependents_after_unsaved_changes_and_close() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(
        root.join("Necrosis.toml"),
        "[project]\nname = \"workspace\"\n",
    )
    .unwrap();
    let uri = |name: &str| format!("file://{}/src/{name}.nc", root.display());
    let main = uri("main");
    let helper = uri("helper");
    let other = "untitled:other.nc";
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        open(other, "rite other() {}"),
        open(
            &main,
            "graft helper::answer; rite main() { io::println(answer()); }",
        ),
        open(&helper, "expose rite answer() -> int { return 42; }"),
        notification(
            "textDocument/didChange",
            &json!({
                "textDocument":{"uri":helper,"version":2},
                "contentChanges":[{"text":"expose rite other() -> int { return 0; }"}]
            }),
        ),
        notification(
            "textDocument/didChange",
            &json!({
                "textDocument":{"uri":helper,"version":3},
                "contentChanges":[{"text":"expose rite answer() -> int { return 21; }"}]
            }),
        ),
        notification(
            "textDocument/didClose",
            &json!({"textDocument":{"uri":helper}}),
        ),
        request(2, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);

    let history = diagnostic_history(&replies, &main);
    assert_eq!(history.len(), 5, "{replies:?}");
    for (params, clean) in history.into_iter().zip([false, true, false, true, false]) {
        assert_eq!(params["version"], 1);
        let entries = params["diagnostics"].as_array().unwrap();
        assert_eq!(entries.is_empty(), clean, "{entries:?}");
    }
    assert_eq!(diagnostic_history(&replies, other).len(), 1);
    assert!(!root.join("src/helper.nc").exists());
}

#[test]
fn editor_applies_native_buffers_to_web_and_tests_only_within_the_project() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    for dir in ["src", "web", "tests"] {
        std::fs::create_dir(root.join(dir)).unwrap();
    }
    std::fs::write(
        root.join("Necrosis.toml"),
        "[project]\nname = \"workspace\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/helper.nc"),
        "expose rite absent() -> int { return 0; }",
    )
    .unwrap();
    let uri = |name: &str| format!("file://{}/{name}.nc", root.display());
    let native = uri("src/helper");
    let web = uri("web/main");
    let test = uri("tests/check");
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        open(
            &web,
            "graft helper::answer; rite main() { io::println(answer()); }",
        ),
        open(
            &test,
            "graft helper::answer; rite probe() -> int { return answer(); }",
        ),
        open(&native, "expose rite answer() -> int { return 42; }"),
        notification(
            "textDocument/didClose",
            &json!({"textDocument":{"uri":native}}),
        ),
        request(2, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    for uri in [&web, &test] {
        let history = diagnostic_history(&replies, uri);
        assert!(!history.first().unwrap()["diagnostics"]
            .as_array()
            .unwrap()
            .is_empty());
        assert!(history
            .iter()
            .any(|event| event["diagnostics"] == json!([])));
        assert!(!history.last().unwrap()["diagnostics"]
            .as_array()
            .unwrap()
            .is_empty());
    }
}

/// A checkout of the package `name`, as `necrosis check` leaves one in the cache.
fn write_checkout(cache: &Path, name: &str) {
    std::fs::create_dir_all(cache.join("src")).unwrap();
    let manifest = format!("[project]\nname = '{name}'\nversion = '1.0.0'\n");
    let library = "expose rite answer() -> int { return 42; }";
    std::fs::write(cache.join("Necrosis.toml"), &manifest).unwrap();
    std::fs::write(cache.join("src/lib.nc"), library).unwrap();
    // The list that says that the checkout is complete.
    std::fs::write(
        cache.join(".necrosis-files"),
        format!(
            "2\0{} Necrosis.toml\0{} src/lib.nc\0",
            manifest.len(),
            library.len()
        ),
    )
    .unwrap();
}

#[test]
fn editor_loads_locked_runtime_and_dev_packages_without_invoking_git() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let shared = folder.path().canonicalize().unwrap();
    for dir in ["src", "tests"] {
        std::fs::create_dir(root.join(dir)).unwrap();
    }
    std::fs::write(
        root.join("Necrosis.toml"),
        r#"
[project]
name = "example"
[dependencies]
supply = { git = "https://example.invalid/supply.git", version = "1" }
[dev-dependencies]
fixture = { git = "https://example.invalid/fixture.git", version = "1" }
"#,
    )
    .unwrap();
    let mut lock = String::from("version = 1\n");
    for (name, digit) in [("supply", "a"), ("fixture", "b")] {
        let revision = digit.repeat(40);
        let cache = shared.join("pkg").join(&revision);
        write_checkout(&cache, name);
        write!(lock, "\n[[package]]\nname = '{name}'\ngit = 'https://example.invalid/{name}.git'\nversion = '1.0.0'\nrev = '{revision}'\n").unwrap();
    }
    let lock_path = root.join("Necrosis.lock");
    std::fs::write(&lock_path, &lock).unwrap();
    let main = format!("file://{}/src/main.nc", root.display());
    let test = format!("file://{}/tests/example.nc", root.display());
    let program = "graft supply::answer; rite main() { io::println(answer()); }";
    let messages = [
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        open(&main, program),
        open(
            &test,
            "graft fixture::answer; rite probe() -> int { return answer(); }",
        ),
        define(9, &main, 0, program, "answer"),
        request(2, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ];
    let initial = exchange_in(Some(&shared), &messages);
    for uri in [&main, &test] {
        assert_eq!(
            diagnostic_history(&initial, uri)[0]["diagnostics"],
            json!([])
        );
    }
    let location = &response(&initial, 9)["result"];
    assert_eq!(
        location["uri"],
        format!(
            "file://{}/pkg/{}/src/lib.nc",
            shared.display(),
            "a".repeat(40)
        )
    );
    assert_eq!(location["range"]["start"], json!({"line":0,"character":12}));
    let runtime = exchange_in(
        Some(&shared),
        &[
            request(1, "initialize", &json!({"capabilities":{}})),
            notification("initialized", &json!({})),
            open(
                &main,
                "graft fixture::answer; rite main() { io::println(answer()); }",
            ),
            request(2, "shutdown", &Value::Null),
            notification("exit", &Value::Null),
        ],
    );
    assert_eq!(
        diagnostic_history(&runtime, &main)[0]["diagnostics"][0]["code"],
        "E101"
    );
    std::fs::remove_dir_all(shared.join("pkg").join("b".repeat(40))).unwrap();
    let missing = exchange_in(Some(&shared), &messages);
    for report in diagnostic_history(&missing, &main) {
        assert_eq!(report["diagnostics"], json!([]));
    }
    let diagnostics = diagnostic_history(&missing, &test)[0]["diagnostics"]
        .as_array()
        .unwrap();
    assert!(diagnostics.iter().any(|entry| {
        entry["code"] == "W8101" && entry["message"].as_str().unwrap().contains("fixture 1.0.0")
    }));
    assert_eq!(std::fs::read_to_string(lock_path).unwrap(), lock);
    assert!(!root.join("target/necrosis/pkg/resolution.lock").exists());
}

fn define(id: i32, uri: &str, line: usize, source: &str, name: &str) -> Value {
    let byte = source.rfind(name).unwrap();
    let column = source[..byte].encode_utf16().count();
    request(
        id,
        "textDocument/definition",
        &json!({"textDocument":{"uri":uri},"position":{"line":line,"character":column}}),
    )
}

fn response(messages: &[Value], id: i32) -> &Value {
    messages.iter().find(|reply| reply["id"] == id).unwrap()
}

#[test]
fn definition_tracks_unsaved_import_targets_and_utf16_positions() {
    let project = tempfile::Builder::new()
        .prefix("editor definition ")
        .tempdir()
        .unwrap();
    let root = project.path().canonicalize().unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("Necrosis.toml"), "[project]\nname = 'sample'\n").unwrap();
    // A syntax error elsewhere must not block jumps between well-formed tomes.
    std::fs::write(root.join("src/incomplete.nc"), "rite incomplete(").unwrap();
    let helper_path = root.join("src/helper.nc");
    std::fs::write(&helper_path, "expose rite sample() -> int { return 42; }").unwrap();
    let main = format!(
        "file://{}/src/main.nc",
        root.to_str().unwrap().replace(' ', "%20")
    );
    let helper = format!(
        "file://{}",
        helper_path.to_str().unwrap().replace(' ', "%20")
    );
    let line = r#"rite main() { io::println("🧫" + fmt::format("{}", pick())); }"#;
    let src = format!("graft helper::sample as pick;\n{line}");
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        open(&main, &src),
        define(2, &main, 1, line, "pick"),
        open(&helper, "\n\nexpose rite sample() -> int { return 7; }"),
        define(3, &main, 1, line, "pick"),
        notification(
            "textDocument/didClose",
            &json!({"textDocument":{"uri":helper}}),
        ),
        define(4, &main, 1, line, "pick"),
        request(5, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    assert_eq!(
        response(&replies, 1)["result"]["capabilities"]["definitionProvider"],
        true
    );
    for (id, line) in [(2, 0), (3, 2), (4, 0)] {
        let location = &response(&replies, id)["result"];
        assert_eq!(location["uri"], helper);
        assert_eq!(
            location["range"],
            json!({
                "start":{"line":line,"character":12},
                "end":{"line":line,"character":18}
            })
        );
    }
}

#[test]
fn definition_uses_lexical_scope_and_ignores_comments_and_strings() {
    let outer = "    io::println(value);";
    let inner = "        io::println(value);";
    let commented = "    // value is a local";
    let string = "    io::println(\"value\");";
    let src = format!("rite main() {{\n    vessel value = 1;\n    if true {{\n        vessel value = 2;\n{inner}\n    }}\n{outer}\n{commented}\n{string}\n}}");
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        open(URI, &src),
        define(2, URI, 4, inner, "value"),
        define(3, URI, 6, outer, "value"),
        define(4, URI, 7, commented, "value"),
        define(5, URI, 8, string, "value"),
        request(6, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    assert_eq!(
        response(&replies, 2)["result"]["range"]["start"],
        json!({"line":3,"character":15})
    );
    assert_eq!(
        response(&replies, 3)["result"]["range"]["start"],
        json!({"line":1,"character":11})
    );
    assert_eq!(response(&replies, 4)["result"], Value::Null);
    assert_eq!(response(&replies, 5)["result"], Value::Null);
}

#[test]
fn definition_resolves_local_variants_and_repeated_references() {
    let uses = "rite main() { io::println(value() + value()); }";
    let variant = "rite choose() -> Event { return Event::Ready; }";
    let tissue = "tissue Event { Ready, Pending, }";
    let src = format!("{tissue}\nrite value() -> int {{ return 1; }}\n{uses}\n{variant}");
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        open(URI, &src),
        define(2, URI, 2, uses, "value"),
        define(3, URI, 3, variant, "Ready"),
        hover(9, URI, 3, variant, "Ready"),
        references(10, URI, 0, tissue, "Ready", true),
        request(4, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    assert_eq!(
        response(&replies, 2)["result"]["range"]["start"],
        json!({"line":1,"character":5})
    );
    assert_eq!(
        response(&replies, 3)["result"]["range"]["start"],
        json!({"line":0,"character":15})
    );
    assert_eq!(
        response(&replies, 9)["result"]["contents"]["value"],
        "Event::Ready"
    );
    assert_eq!(
        locations_at(response(&replies, 10), URI),
        [(0, 15), (3, 39)]
    );
}

fn hover(id: i32, uri: &str, line: usize, source: &str, name: &str) -> Value {
    let mut message = define(id, uri, line, source, name);
    message["method"] = json!("textDocument/hover");
    message
}

#[test]
fn hover_displays_inferred_names_and_documented_signatures() {
    let call = "    io::println(count(batch));";
    let src = format!(
        "tissue Batch {{ samples: int, }}\n\
         /// Count the stored samples.\n\
         rite count(batch: Batch) -> int {{ return batch.samples; }}\n\
         rite main() {{\n    vessel batch = Batch {{ samples: 6 }};\n{call}\n}}"
    );
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        open(URI, &src),
        hover(2, URI, 5, call, "count"),
        hover(3, URI, 5, call, "batch"),
        hover(4, URI, 2, "rite count", "count"),
        request(5, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    assert_eq!(
        response(&replies, 1)["result"]["capabilities"]["hoverProvider"],
        true
    );
    let signature = &response(&replies, 2)["result"];
    assert_eq!(signature["contents"]["kind"], "plaintext");
    assert_eq!(
        signature["contents"]["value"],
        "rite count(batch: Batch) -> int\n\nCount the stored samples."
    );
    assert_eq!(
        signature["range"],
        json!({
            "start":{"line":5,"character":16},
            "end":{"line":5,"character":21}
        })
    );
    assert_eq!(
        response(&replies, 3)["result"]["contents"]["value"],
        "batch: Batch"
    );
    assert_eq!(
        response(&replies, 4)["result"]["contents"]["value"],
        signature["contents"]["value"]
    );
}

#[test]
fn hover_displays_design_token_values_and_ignores_string_literals() {
    let usage = r#"surface Panel { Text("accent") { color: token.pigment.accent; } }"#;
    let declaration = "token pigment.accent: color = #FFFFFF { dark = #101010; }";
    let style = r#"surface Heading { Text("Heading") style type.heading }"#;
    let src = format!("/// Panel accent.\n{declaration}\n{usage}\n{style}");
    let literal = r#"surface Panel { Text("accent"#;
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        open(URI, &src),
        hover(2, URI, 2, usage, "accent"),
        hover(3, URI, 2, literal, "accent"),
        hover(4, URI, 3, style, "heading"),
        request(5, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    assert_eq!(
        response(&replies, 2)["result"]["contents"]["value"],
        format!("{declaration}\n\nPanel accent.")
    );
    assert_eq!(response(&replies, 3)["result"], Value::Null);
    assert!(response(&replies, 4)["result"]["contents"]["value"]
        .as_str()
        .unwrap()
        .contains("size: 28px"));
}

fn references(
    id: i32,
    uri: &str,
    line: usize,
    source: &str,
    name: &str,
    declaration: bool,
) -> Value {
    let mut message = define(id, uri, line, source, name);
    message["method"] = json!("textDocument/references");
    message["params"]["context"] = json!({"includeDeclaration":declaration});
    message
}

fn locations_at(message: &Value, uri: &str) -> Vec<(u64, u64)> {
    message["result"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|location| location["uri"] == uri)
        .map(|location| {
            let range = &location["range"]["start"];
            (
                range["line"].as_u64().unwrap(),
                range["character"].as_u64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn references_cross_imports_and_restore_saved_sources_after_close() {
    let workspace = tempfile::tempdir().unwrap();
    let root = workspace.path().canonicalize().unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("Necrosis.toml"), "[project]\nname = 'sample'\n").unwrap();
    let declare = "expose rite answer() -> int { return 42; }";
    std::fs::write(root.join("src/helper.nc"), declare).unwrap();
    std::fs::write(
        root.join("src/caller.nc"),
        "graft helper::answer;\nrite probe() -> int { return answer(); }",
    )
    .unwrap();
    let uri = |name: &str| format!("file://{}/src/{name}.nc", root.display());
    let main = uri("main");
    let helper = uri("helper");
    let caller = uri("caller");
    let import = "graft helper::answer as sample;";
    let calls = "rite main() { io::println(sample() + sample()); }";
    let src = format!("{import}\n{calls}\n// sample()");
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        open(&main, &src),
        references(2, &main, 1, calls, "sample", false),
        references(3, &main, 0, import, "answer", true),
        open(&helper, &format!("\n{declare}")),
        references(4, &helper, 1, declare, "answer", true),
        open(&caller, "rite probe() -> int { return 0; }"),
        references(5, &main, 1, calls, "sample", true),
        notification(
            "textDocument/didClose",
            &json!({"textDocument":{"uri":caller}}),
        ),
        references(6, &main, 1, calls, "sample", false),
        request(7, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    assert_eq!(
        response(&replies, 1)["result"]["capabilities"]["referencesProvider"],
        true
    );
    assert_eq!(
        locations_at(response(&replies, 2), &main),
        [(0, 14), (1, 26), (1, 37)]
    );
    assert_eq!(
        locations_at(response(&replies, 2), &caller),
        [(0, 14), (1, 29)]
    );
    assert!(locations_at(response(&replies, 2), &helper).is_empty());
    assert_eq!(locations_at(response(&replies, 3), &helper), [(0, 12)]);
    assert_eq!(locations_at(response(&replies, 4), &helper), [(1, 12)]);
    assert_eq!(
        locations_at(response(&replies, 4), &main),
        [(0, 14), (1, 26), (1, 37)]
    );
    assert!(locations_at(response(&replies, 5), &caller).is_empty());
    assert_eq!(
        locations_at(response(&replies, 6), &caller),
        [(0, 14), (1, 29)]
    );
}

#[test]
fn references_distinguish_shadowed_names_and_utf16_positions() {
    let outer = r#"    io::println("🧫"); io::println(value + value);"#;
    let inner = "        io::println(value);";
    let src = format!("rite main() {{\n    vessel value = 1;\n    if true {{\n        vessel value = 2;\n{inner}\n    }}\n{outer}\n}}");
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        open(URI, &src),
        references(2, URI, 6, outer, "value", true),
        references(3, URI, 3, "        vessel value = 2;", "value", false),
        request(4, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    let columns: Vec<_> = outer
        .match_indices("value")
        .map(|(index, _)| u64::try_from(outer[..index].encode_utf16().count()).unwrap())
        .collect();
    assert_eq!(
        locations_at(response(&replies, 2), URI),
        [(1, 11), (6, columns[0]), (6, columns[1])]
    );
    assert_eq!(locations_at(response(&replies, 3), URI), [(4, 20)]);
}

fn rename(id: i32, uri: &str, line: usize, source: &str, old: &str, new: &str) -> Value {
    let mut message = define(id, uri, line, source, old);
    message["method"] = json!("textDocument/rename");
    message["params"]["newName"] = json!(new);
    message
}

#[test]
fn rename_surface_checks_native_web_and_test_tomes_and_preserves_aliases() {
    let workspace = tempfile::tempdir().unwrap();
    let root = workspace.path().canonicalize().unwrap();
    for dir in ["src", "web", "tests"] {
        std::fs::create_dir(root.join(dir)).unwrap();
    }
    std::fs::write(root.join("Necrosis.toml"), "[project]\nname = 'sample'\n").unwrap();
    let declaration = "expose surface Card { Text(\"sample\") }";
    std::fs::write(root.join("src/view.nc"), declaration).unwrap();
    let web = "graft view::Card as Tile;\nsurface Screen { Tile() }";
    std::fs::write(root.join("web/main.nc"), web).unwrap();
    std::fs::write(
        root.join("tests/show.nc"),
        "graft view::Card;\nsurface Demo { Card() }",
    )
    .unwrap();
    let uri = |path: &str| format!("file://{}/{path}", root.display());
    let view_uri = uri("src/view.nc");
    let requests = [
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        open(&view_uri, declaration),
        rename(2, &view_uri, 0, declaration, "Card", "Panel"),
        request(3, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ];
    let replies = exchange(&requests);
    assert_eq!(
        response(&replies, 1)["result"]["capabilities"]["renameProvider"]["prepareProvider"],
        true
    );
    let changes = &response(&replies, 2)["result"]["changes"];
    for (file, count) in [("src/view.nc", 1), ("web/main.nc", 1), ("tests/show.nc", 2)] {
        let edits = changes[uri(file)]
            .as_array()
            .unwrap_or_else(|| panic!("{replies:?}"));
        assert_eq!(edits.len(), count);
        assert!(edits.iter().all(|edit| edit["newText"] == "Panel"));
    }
    assert_eq!(
        changes[uri("web/main.nc")][0]["range"]["start"],
        json!({"line":0,"character":12})
    );
    assert_eq!(
        std::fs::read_to_string(root.join("web/main.nc")).unwrap(),
        web
    );
}

#[test]
fn rename_checks_binding_capture_and_rejects_keywords() {
    let line = "    vessel count = 1;";
    let code = format!("rite main() {{\n{line}\n    if true {{\n        vessel item = 2;\n        io::println(count + item);\n    }}\n}}");
    let capture = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        open(URI, &code),
        rename(2, URI, 1, line, "count", "item"),
        rename(3, URI, 1, line, "count", "total"),
        rename(4, URI, 1, line, "count", "vessel"),
        request(5, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    assert!(response(&capture, 2).get("error").is_some());
    assert_eq!(
        response(&capture, 3)["result"]["changes"][URI]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(response(&capture, 4).get("error").is_some());
}

#[test]
fn rename_token_edits_only_the_leaf_and_versions_open_buffers() {
    let declaration = "token type.notice: text_style = { size: 16px, weight: 400, leading: 1.5 };";
    let usage = r#"surface Panel { Text("notice") style type.notice }"#;
    let source = format!("{declaration}\n{usage}");
    let mut prepare = define(2, URI, 1, usage, "notice");
    prepare["method"] = json!("textDocument/prepareRename");
    let replies = exchange(&[
        request(
            1,
            "initialize",
            &json!({
                "capabilities":{"workspace":{"workspaceEdit":{"documentChanges":true}}}
            }),
        ),
        notification("initialized", &json!({})),
        open(URI, &source),
        prepare,
        rename(3, URI, 1, usage, "notice", "callout"),
        request(4, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    let prepared = &response(&replies, 2)["result"];
    let start = usage.rfind("notice").unwrap();
    assert_eq!(
        *prepared,
        json!({"start":{"line":1,"character":start},"end":{"line":1,"character":start+6}})
    );
    let replacements = &response(&replies, 3)["result"]["documentChanges"][0];
    assert_eq!(replacements["textDocument"], json!({"uri":URI,"version":1}));
    assert_eq!(replacements["edits"].as_array().unwrap().len(), 2);
    assert_eq!(
        replacements["edits"][1],
        json!({"range":prepared,"newText":"callout"})
    );
}

#[test]
fn rename_declines_names_used_inside_interpolation() {
    let declaration = "expose vessel count = 1;";
    let usage = r#"surface Panel { Paragraph("{count}") }"#;
    let source = format!("{declaration}\n{usage}");
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        notification("initialized", &json!({})),
        open(URI, &source),
        rename(2, URI, 0, declaration, "count", "total"),
        request(3, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    assert!(
        response(&replies, 2)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("cannot be located precisely"),
        "{replies:?}"
    );
}

fn complete(id: i32, uri: &str, line: usize, prefix: &str) -> Value {
    request(
        id,
        "textDocument/completion",
        &json!({
            "textDocument":{"uri":uri},
            "position":{"line":line,"character":prefix.encode_utf16().count()}
        }),
    )
}

#[test]
fn completion_uses_widget_properties_in_unfinished_surfaces() {
    let body = r#"surface Panel { Column { Text("🧫") Input { when true { disa"#;
    let args = "surface Panel { Input(label: \"x\", on_";
    let wrong_widget = "surface Panel { Text(\"x\") { disa";
    let already_used = "surface Panel { Input(disabled: true, disa";
    let in_comment = "surface Panel { Input { /* disa */";
    let in_value = "surface Panel { Input { width: pad";
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        open(URI, body),
        complete(2, URI, 0, body),
        open(URI, args),
        complete(3, URI, 0, args),
        open(URI, wrong_widget),
        complete(4, URI, 0, wrong_widget),
        open(URI, already_used),
        complete(5, URI, 0, already_used),
        open(URI, in_comment),
        complete(6, URI, 0, in_comment.trim_end_matches(" */")),
        open(URI, in_value),
        complete(7, URI, 0, in_value),
        request(8, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    assert_eq!(
        response(&replies, 1)["result"]["capabilities"]["completionProvider"]["triggerCharacters"],
        json!(["."])
    );
    let disabled = &response(&replies, 2)["result"][0];
    assert_eq!(disabled["label"], "disabled");
    assert_eq!(disabled["detail"], "bool");
    assert_eq!(disabled["textEdit"]["newText"], "disabled: ");
    assert_eq!(
        disabled["textEdit"]["range"]["start"]["character"],
        body.encode_utf16().count() - 4,
    );
    let event = &response(&replies, 3)["result"];
    assert_eq!(event.as_array().unwrap().len(), 1);
    assert_eq!(event[0]["label"], "on_change");
    for id in 4..=7 {
        assert_eq!(response(&replies, id)["result"], json!([]), "id {id}");
    }
}

#[test]
fn completion_follows_widget_aliases_and_keeps_an_existing_colon() {
    let import = "graft std::ui::Input as Field;";
    let before = "surface Panel { Field(dis";
    let source = format!("{import}\n{before}zzz: true) }}");
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        open(URI, &source),
        complete(2, URI, 1, before),
        request(3, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    let items = response(&replies, 2)["result"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["label"], "disabled");
    assert_eq!(items[0]["textEdit"]["newText"], "disabled");
    assert_eq!(
        items[0]["textEdit"]["range"]["end"]["character"],
        before.len() + 3,
    );
}

#[test]
fn completion_uses_visible_tokens_and_replaces_the_partial_path() {
    let workspace = tempfile::tempdir().unwrap();
    let root = workspace.path().canonicalize().unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("Necrosis.toml"), "[project]\nname = 'sample'\n").unwrap();
    std::fs::write(
        root.join("src/theme.nc"),
        "expose token pigment.accent: color = #FFFFFF;\n\
         expose token pigment.shared: color = #333333;\n\
         token pigment.hidden: color = #000000;",
    )
    .unwrap();
    std::fs::write(
        root.join("src/extra.nc"),
        "expose token pigment.shared: color = #444444;",
    )
    .unwrap();
    let main = format!("file://{}/src/main.nc", root.display());
    let prefix = "surface Panel { Text(\"🧫\") { color: token.pigment.ac";
    let src = format!(
        "graft theme;\ngraft theme as alias;\ngraft extra;\n\
         token pigment.active: color = #222222;\n{prefix}czzz; }} }}"
    );
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        open(&main, &src),
        complete(2, &main, 4, prefix),
        complete(3, &main, 4, prefix.trim_end_matches("ac")),
        request(4, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    let matches = response(&replies, 2)["result"].as_array().unwrap();
    let names: Vec<_> = matches.iter().map(|item| &item["label"]).collect();
    assert_eq!(
        names,
        [
            &json!("token.pigment.accent"),
            &json!("token.pigment.active")
        ]
    );
    assert_eq!(matches[0]["textEdit"]["newText"], "token.pigment.accent");
    assert_eq!(
        matches[0]["textEdit"]["range"]["end"]["character"],
        prefix.encode_utf16().count() + 4,
    );
    let all = response(&replies, 3)["result"].as_array().unwrap();
    assert!(all.iter().all(|item| {
        let label = item["label"].as_str().unwrap();
        !label.ends_with(".shared") && !label.ends_with(".hidden")
    }));
}

#[test]
fn completion_respects_surface_bindings_and_token_spacing_during_recovery() {
    let parameter = "surface Panel(Input: int) { Input(dis";
    let vessel = "surface Panel { vessel Input: int = 0; when true { Input { dis";
    let token = "surface Panel { color: token . pigment . ac";
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        open(URI, parameter),
        complete(2, URI, 0, parameter),
        open(URI, vessel),
        complete(3, URI, 0, vessel),
        open(
            URI,
            &format!("token pigment.accent: color = #FFFFFF;\n{token}"),
        ),
        complete(4, URI, 1, token),
        request(5, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    for id in 2..=3 {
        assert_eq!(response(&replies, id)["result"], json!([]), "id {id}");
    }
    assert_eq!(
        response(&replies, 4)["result"][0]["textEdit"]["newText"],
        "token.pigment.accent",
    );
}

#[test]
fn completion_does_not_replace_an_operand_repeat_an_argument_or_split_a_comment() {
    let argument = "surface Panel { Input(dis";
    let operand = "surface Panel(width: str) { Text(wi";
    let comment = "surface Panel { Input { /";
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        open(URI, &format!("{argument}, disabled: true) }}")),
        complete(2, URI, 0, argument),
        open(URI, &format!(r#"{operand}dth ++ "!") }}"#)),
        complete(3, URI, 0, operand),
        open(URI, &format!("{comment}* comment */ }} }}")),
        complete(4, URI, 0, comment),
        request(5, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    for id in 2..=4 {
        assert_eq!(response(&replies, id)["result"], json!([]), "id {id}");
    }
}

#[test]
fn completion_uses_graft_dispatch_for_concrete_and_bounded_receivers() {
    let declarations = "graft Inspect { rite read(&self) -> int; rite reset(&mut self); rite take(self) -> int; }\n\
        tissue Counter { value: int, }\n\
        impl Inspect for Counter {\n\
            rite read(&self) -> int { return self.value; }\n\
            rite reset(&mut self) { self.value = 0; }\n\
            rite take(self) -> int { return self.value; }\n\
        }\n";
    let concrete = "rite inspect(counter: Counter) -> int { return counter.re";
    let generic = "rite inspect[T: Inspect](counter: T) -> int { return counter.re";
    let none = "rite inspect(counter: int) -> int { return counter.re";
    let borrowed = "rite inspect(counter: &Counter) -> int { return counter.ta";
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        open(URI, &format!("{declarations}{concrete}junk }}")),
        complete(2, URI, 7, concrete),
        open(URI, &format!("{declarations}{generic}")),
        complete(3, URI, 7, generic),
        open(URI, &format!("{declarations}{none}")),
        complete(4, URI, 7, none),
        open(URI, &format!("{declarations}{borrowed}; }}")),
        complete(5, URI, 7, borrowed),
        request(6, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    for id in 2..=3 {
        let items = response(&replies, id)["result"].as_array().unwrap();
        assert_eq!(items.len(), 1, "id {id}: {items:?}");
        assert_eq!(items[0]["label"], "read");
        assert_eq!(items[0]["kind"], 2);
        assert_eq!(items[0]["textEdit"]["newText"], "read");
    }
    for id in 4..=5 {
        assert_eq!(response(&replies, id)["result"], json!([]));
    }
}

fn quick_fixes(id: i32, line: usize, end: usize) -> Value {
    request(
        id,
        "textDocument/codeAction",
        &json!({
            "textDocument":{"uri":URI},
            "range":{"start":{"line":line,"character":0},"end":{"line":line,"character":end}},
            "context":{"diagnostics":[],"only":["quickfix"]}
        }),
    )
}

#[test]
fn code_actions_fix_current_unused_vessels_missing_fields_and_theme_contrast() {
    let unused = "rite main() { vessel mut count: int = 0; count = 1; }";
    let missing = "tissue Counter { value: int, visible: bool, }\n\
        rite main() -> Counter { return Counter { value: 5 }; }\n\
        rite bad() -> bool { return 1; }";
    let contrast = "token pigment.ink: color = #767676;\n\
        token pigment.paper: color = #757575;\n\
        token pigment.alt: color = #fff;\n\
        surface Panel { background: token.pigment.paper; Text(\"low contrast\") { color: token.pigment.ink; } }\n\
        surface Other { background: token.pigment.alt; Text(\"higher contrast\") { color: token.pigment.ink; } }";
    let replies = exchange(&[
        request(1, "initialize", &json!({"capabilities":{}})),
        open(URI, unused),
        quick_fixes(2, 0, unused.len()),
        open(URI, missing),
        quick_fixes(3, 1, missing.lines().nth(1).unwrap().len()),
        open(URI, contrast),
        quick_fixes(4, 0, contrast.lines().next().unwrap().len()),
        open(URI, &contrast.replace("#757575", "#777")),
        quick_fixes(5, 0, contrast.lines().next().unwrap().len()),
        open(URI, "rite main() {}"),
        quick_fixes(6, 0, 0),
        request(7, "shutdown", &Value::Null),
        notification("exit", &Value::Null),
    ]);
    assert_eq!(
        response(&replies, 1)["result"]["capabilities"]["codeActionProvider"]["codeActionKinds"],
        json!(["quickfix"])
    );
    let unused_edits = response(&replies, 2)["result"][0]["edit"]["changes"][URI]
        .as_array()
        .unwrap();
    assert_eq!(unused_edits.len(), 2);
    assert!(unused_edits.iter().all(|edit| edit["newText"] == "_count"));
    assert!(
        response(&replies, 3)["result"][0]["edit"]["changes"][URI][0]["newText"]
            .as_str()
            .unwrap()
            .contains("visible: false")
    );
    for id in 4..=5 {
        assert_eq!(
            response(&replies, id)["result"][0]["edit"]["changes"][URI][0]["newText"],
            "#000000"
        );
    }
    assert_eq!(response(&replies, 6)["result"], json!([]));
}
