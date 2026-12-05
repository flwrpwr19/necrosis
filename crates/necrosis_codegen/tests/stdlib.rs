use std::io::Write;
use std::process::{Command, Output, Stdio};

use necrosis_codegen::emit_executable;
use necrosis_ir::{Program, TextError};
use necrosis_resolve::SymbolId;

fn execute(text: &str) -> Output {
    execute_with_input(text, &[])
}

fn execute_with_input(text: &str, input: &[u8]) -> Output {
    let program: Program = text.parse().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let executable = directory.path().join("app");
    emit_executable(&program, SymbolId(0), &executable).unwrap();
    let mut child = Command::new(executable)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn absent_option_payload_reports_a_runtime_lesion() {
    let output = execute(
        "mir 1
rite 0 0 int 0:0:0
name main
locals
temps option int
block
  at 0:0:0 call 0 option_none
  at 0:0:0 call 1 option_int %0
  return %1
end",
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        output.stderr,
        b"lesion: accessed an absent Option payload\n"
    );
}

#[test]
fn wrong_option_payload_type_reports_a_runtime_lesion() {
    let output = execute(
        "mir 1
rite 0 0 void 0:0:0
name main
locals
temps option str
block
  at 0:0:0 call 0 option_some true
  at 0:0:0 call 1 option_payload %0
  at 0:0:0 call _ println %1
  return
end",
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stderr, b"lesion: invalid native Option payload\n");
}

#[test]
fn map_handles_cannot_be_used_as_vector_handles() {
    let result = "mir 1
rite 0 0 void 0:0:0
name main
locals
temps map option
block
  at 0:0:0 call 0 map_new
  at 0:0:0 call 1 vec_pop %0
  return
end"
    .parse::<Program>();
    assert!(matches!(result, Err(TextError::Invalid(_))));
}

#[test]
fn record_projections_reject_wrong_tags_and_uninitialized_fields() {
    let program = "mir 1
rite 0 0 void 0:0:0
name main
locals
temps record str
block
  at 0:0:0 call 0 record_new 1
SETUP
  at 0:0:0 call 1 record_get %0 0
  at 0:0:0 call _ println %1
  return
end";
    for setup in ["", "  at 0:0:0 call _ record_set %0 0 42"] {
        let output = execute(&program.replace("SETUP", setup));
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            output.stderr,
            b"lesion: record field tissue does not match\n"
        );
    }
}

#[test]
fn vectors_and_maps_keep_absent_zero_and_replaced_values_distinct() {
    let output = execute(
        "mir 1
rite 0 0 void 0:0:0
name main
locals
temps handle option bool option int map str str option bool option int int
block
  at 0:0:0 call 0 vec_new
  at 0:0:0 call 1 vec_get %0 -1
  at 0:0:0 call 2 option_is_some %1
  at 0:0:0 call _ println %2
  at 0:0:0 call _ vec_push %0 0
  at 0:0:0 call 3 vec_pop %0
  at 0:0:0 call 4 option_int %3
  at 0:0:0 call _ println %4
  at 0:0:0 call 5 map_new
  at 0:0:0 string 6 -610062
  at 0:0:0 string 7 -610062
  at 0:0:0 call 8 map_get %5 %6
  at 0:0:0 call 9 option_is_some %8
  at 0:0:0 call _ println %9
  at 0:0:0 call _ map_insert %5 %6 10
  at 0:0:0 call _ map_insert %5 %7 11
  at 0:0:0 call 10 map_get %5 %6
  at 0:0:0 call 11 option_int %10
  at 0:0:0 call _ println %11
  at 0:0:0 call 12 map_len %5
  at 0:0:0 call _ println %12
  return
end",
    );
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, b"false\n0\nfalse\n11\n1\n");
}

#[test]
fn read_line_preserves_terminator_and_display_formats_its_byte_length() {
    let output = execute_with_input(
        "mir 1
rite 0 0 void 0:0:0
name main
locals
temps result str int str result str int
block
  at 0:0:0 call 0 read_line
  at 0:0:0 call 1 result_str %0
  at 0:0:0 call 2 str_len %1
  at 0:0:0 call 3 display %2
  at 0:0:0 call _ println %3
  at 0:0:0 call 4 read_line
  at 0:0:0 call 5 result_str %4
  at 0:0:0 call 6 str_len %5
  at 0:0:0 call _ println %6
  return
end",
        "é\n".as_bytes(),
    );
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, b"3\n0\n");
}

#[test]
fn read_line_returns_an_error_for_invalid_utf8() {
    let output = execute_with_input(
        "mir 1
rite 0 0 result 0:0:0
name main
locals
temps result
block
  at 0:0:0 call 0 read_line
  return %0
end",
        b"\xff\n",
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.starts_with(b"lesion: "));
}
