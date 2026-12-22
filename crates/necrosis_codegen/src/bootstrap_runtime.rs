//! Keeps the copy of the native runtime in the bootstrap C backend current.

use std::fmt::Write;
use std::fs;
use std::path::Path;

const UPDATE: &str = "NECROSIS_UPDATE_BOOTSTRAP_RUNTIME";

/// The file-scope name that a line declares with internal linkage.
fn private_name(line: &str) -> Option<&str> {
    let declaration = if line.starts_with('}') {
        line.split_once(" = ")?.0
    } else {
        line.strip_prefix("static ")?
            .split(['(', '[', '=', ';', '{'])
            .next()?
    };
    let name = declaration.trim_end().rsplit([' ', '*', '}']).next()?;
    (!name.is_empty() && name != "struct").then_some(name)
}

/// Emitted C holds the runtime and the program in one translation unit, where
/// a foreign symbol could otherwise share a name with a runtime helper.
fn embedded(runtime: &str) -> String {
    let mut names: Vec<_> = runtime.lines().filter_map(private_name).collect();
    names.sort_unstable();
    names.dedup();
    let mut header = String::from(
        "/* Generated from the native runtime in crates/necrosis_codegen. Do not edit.\n * bootstrap/README.md describes how to regenerate it. */\nstatic const char *const runtime_lines[] = {\n",
    );
    let renames = names
        .iter()
        .map(|name| format!("#define {name} necrosis_private_{name}"));
    for line in renames.chain(runtime.lines().map(str::to_owned)) {
        let escaped = line.replace('\\', "\\\\").replace('"', "\\\"");
        writeln!(header, "    \"{escaped}\",").unwrap();
    }
    header.push_str("};\n");
    header
}

#[test]
fn bootstrap_embeds_the_current_runtime() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bootstrap/src/runtime.h");
    let expected = embedded(super::RUNTIME);
    if std::env::var_os(UPDATE).is_some() {
        fs::write(&path, &expected).unwrap();
    }
    let actual = fs::read_to_string(&path).unwrap_or_default();
    assert!(
        actual == expected,
        "bootstrap/src/runtime.h is out of date; set {UPDATE}=1 and rerun this test"
    );
}
