use necrosis_check::verify;
use necrosis_diags::FileId;
use necrosis_ir::{lower, Program};
use necrosis_resolve::{query::Database, Module};

#[test]
fn collection_calls_and_option_matches_round_trip() {
    let mut database = Database::default();
    let file = FileId(0);
    database.set_source(
        file,
        r#"graft std::collections;
           rite main() {
               vessel mut values: collections::Vec[int] = collections::Vec::new();
               values.push(3);
               match values.get(0) {
                   Some(first) => io::println(first),
                   None => io::println("empty vector"),
               }
               vessel _last: Option[int] = values.pop();
               vessel mut scores: collections::Map[str, int] = collections::Map::new();
               scores.insert("alice", 100);
               match scores.get("alice") {
                   Some(score) => io::println(score),
                   None => io::println("not found"),
               }
           }"#,
    );
    let verified = verify(&mut database, &[Module::new(file, ["app"])]).unwrap();
    let program = lower(&verified).unwrap();
    program.verify().unwrap();
    let text = program.to_string();
    for operation in [
        "vec_get",
        "vec_pop",
        "map_new",
        "map_insert",
        "map_get",
        "option_is_some",
        "option_payload",
    ] {
        assert!(text.contains(operation), "{text}");
    }
    assert_eq!(text.parse::<Program>().unwrap(), program);
}

#[test]
fn lowers_owned_option_propagation_and_construction() {
    let mut database = Database::default();
    let file = FileId(0);
    database.set_source(
        file,
        "rite next(previous: Option[int]) -> Option[int] {
             vessel value = previous?;
             return Some(value + 1);
         }
         rite main() -> int {
             return match next(None) { Some(value) => value, None => 21, };
         }",
    );
    let verified = verify(&mut database, &[Module::new(file, ["app"])]).unwrap();
    let program = lower(&verified).unwrap();
    program.verify().unwrap();
    let text = program.to_string();
    for operation in [
        "option_none",
        "option_some",
        "option_is_some",
        "option_payload",
    ] {
        assert!(text.contains(operation), "{text}");
    }
}

#[test]
fn lowers_io_and_string_calls_through_aliases_and_shared_receivers() {
    let mut database = Database::default();
    let file = FileId(0);
    database.set_source(
        file,
        "graft std::io as stream;
         graft std::fmt::display as show;
         rite length(value: &str) -> int { return value.len(); }
         rite main() {
             match stream::read_line() {
                 Ok(line) => stream::println(show(line.len() + length(&line))),
                 Err(error) => stream::eprintln(error),
             }
         }",
    );
    let checked = verify(&mut database, &[Module::new(file, ["app"])]).unwrap();
    let program = lower(&checked).unwrap();
    program.verify().unwrap();
    let text = program.to_string();
    for operation in ["read_line", "str_len", "display"] {
        assert!(text.contains(operation), "{text}");
    }
    assert_eq!(text.parse::<Program>().unwrap(), program);
}

#[test]
fn typed_queue_keeps_operation_spellings_and_checks_payloads() {
    let text = "mir 1
rite 0 0 void 0:0:0
name main
locals
temps queue:bool option
block
  at 0:0:0 call 0 queue_new
  at 0:0:0 call _ queue_push %0 false
  at 0:0:0 call 1 queue_pop %0
  return
end\n";
    let program = text.parse::<Program>().unwrap();
    assert_eq!(program.to_string(), text);
    let integer = text.replace("queue:bool", "queue").replace("false", "42");
    assert_eq!(integer.parse::<Program>().unwrap().to_string(), integer);
    let wrong = text.replace("false", "42");
    let error = wrong.parse::<Program>().unwrap_err();
    assert!(error.to_string().contains("element tissue"));
}
