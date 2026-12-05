use necrosis_check::verify;
use necrosis_diags::FileId;
use necrosis_ir::{lower, Program};
use necrosis_resolve::{query::Database, Module};

fn verified(source: &str) -> necrosis_check::VerifiedProgram {
    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(file, source);
    verify(&mut db, &[Module::new(file, ["app"])]).unwrap()
}

#[test]
fn hello_and_error_entry_round_trip() {
    let program = lower(&verified(
        "graft std::io; rite main() -> Result[int, str] { io::println(\"pulse\"); return Err(\"division by zero\"); }",
    ))
    .unwrap();
    let text = program.to_string();
    assert_eq!(text.parse::<Program>().unwrap(), program);
}

#[test]
fn propagates_and_matches_file_results() {
    let program = lower(&verified(
        r#"
graft std::io;

rite read_file(path: str) -> Result {
    match std::io::read_to_string(path) {
        Ok(content) => return Ok(content),
        Err(e) => return Err("failed to read: " ++ e),
    }
}

rite process() -> Result {
    vessel data = read_file("input.txt")?;
    vessel processed = data.uppercase();
    std::io::write("output.txt", processed)?;
    return Ok(());
}

rite main() -> void {
    match process() {
        Ok(_) => io::println("success"),
        Err(e) => io::eprintln("lesion: " ++ e),
    }
}
"#,
    ))
    .unwrap();
    let text = program.to_string();
    assert_eq!(text.parse::<Program>().unwrap(), program);
}

#[test]
fn lowers_panic_as_a_terminator() {
    let program = lower(&verified(
        r#"rite main() -> int { panic("index out of bounds"); }"#,
    ))
    .unwrap();
    assert_eq!(program.functions[0].blocks.len(), 1);
    let text = program.to_string();
    assert!(text.contains("  panic %0"));
    assert_eq!(text.parse::<Program>().unwrap(), program);
}
