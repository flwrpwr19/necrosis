use necrosis_check::verify;
use necrosis_diags::FileId;
use necrosis_ir::{lower, Program, TextError};
use necrosis_resolve::{query::Database, Module};

fn mir(source: &str) -> Program {
    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(file, source);
    lower(&verify(&mut db, &[Module::new(file, ["app"])]).unwrap()).unwrap()
}

#[test]
fn fibonacci_round_trips_with_types_symbols_and_source_spans() {
    let program = mir(include_str!(
        "../../necrosis_syntax/tests/cases/positive/fib.nc"
    ));
    let text = program.to_string();
    assert!(text.starts_with("mir 1\n"));
    let parsed: Program = text.parse().unwrap();
    assert_eq!(parsed, program);
    assert_eq!(parsed.to_string(), text);
}

#[test]
fn round_trip_preserves_names_and_scalar_instructions() {
    let program = mir("rite λ(n: int, flag: bool) -> bool {
             vessel mut next = -n;
             next = next * 2;
             return !(next >= 3) == flag;
         }
         rite main() { io::println(λ(-10, false)); }");
    assert_eq!(program.to_string().parse::<Program>().unwrap(), program);
}

#[test]
fn mutable_borrows_round_trip_as_address_operations() {
    let program = mir("rite increment(value: &mut int) { *value = *value + 1; }
        rite main() { vessel mut value = 3; increment(&mut value); }");
    let text = program.to_string();
    assert!(
        text.contains("borrow_local") && text.contains("load_ref") && text.contains("store_ref")
    );
    assert_eq!(text.parse::<Program>().unwrap(), program);
}

#[test]
fn exclusive_reference_arrays_round_trip_with_dynamic_projections() {
    let program = mir(
        "rite write(values: [&mut int; 2], index: int) { *values[index] = 42; }
         rite main() {
             vessel mut first = 0; vessel mut last = 1;
             write([&mut first, &mut last], 1);
         }",
    );
    let text = program.to_string();
    assert!(text.contains("local_record"));
    assert!(text.contains("record_get"));
    assert!(text.contains("store_ref"));
    assert_eq!(text.parse::<Program>().unwrap(), program);
}

#[test]
fn local_records_round_trip_and_cannot_escape_a_rite() {
    let source = "mir 1
rite 0 0 void 0:0:0
name local
locals int
temps local_record mut_int_ref mut_int_ref
block
  at 0:0:0 store 0 1
  at 0:0:0 call 0 record_new 1
  at 0:0:0 borrow_local 1 0
  at 0:0:0 call _ record_set %0 0 %1
  at 0:0:0 call 2 record_get %0 0
  at 0:0:0 store_ref %2 3
  return
end";
    let program: Program = source.parse().unwrap();
    assert_eq!(program.to_string().parse::<Program>().unwrap(), program);
    for (tissue, output, expected) in [
        ("local_record", "%0", "borrows a local in the current frame"),
        ("mut_int_ref", "%2", "borrows a local in the current frame"),
    ] {
        let input = source
            .replace("rite 0 0 void", &format!("rite 0 0 {tissue}"))
            .replace("\n  return\n", &format!("\n  return {output}\n"));
        let error = input.parse::<Program>().unwrap_err();
        assert!(
            matches!(&error, TextError::Invalid(problem) if problem.message.contains(expected)),
            "{error:?}"
        );
    }
}

#[test]
fn a_borrowed_record_parameter_can_round_trip_through_a_rite() {
    let source = "mir 1
rite 0 1 local_record 0:0:0
name identity
locals local_record
temps local_record
block
  at 0:0:0 load 0 0
  return %0
end";
    let program: Program = source.parse().unwrap();
    assert_eq!(program.to_string().parse::<Program>().unwrap(), program);
}

#[test]
fn record_return_inherits_the_origin_of_a_wrapped_input_reference() {
    let source = "mir 1
rite 0 0 int 0:0:0
name caller
locals int
temps mut_int_ref local_record mut_int_ref int
block
  at 0:0:0 store 0 1
  at 0:0:0 borrow_local 0 0
  at 0:0:0 call 1 @1 %0
  at 0:0:0 call 2 record_get %1 0
  at 0:0:0 store_ref %2 5
  at 0:0:0 load 3 0
  return %3
end
rite 1 1 local_record 0:0:0
name wrap
locals mut_int_ref local_record
temps mut_int_ref local_record local_record
block
  at 0:0:0 load 0 0
  at 0:0:0 call 1 record_new 1
  at 0:0:0 store 1 %1
  at 0:0:0 load 2 1
  at 0:0:0 call _ record_set %2 0 %0
  return %1
end";
    source.parse::<Program>().unwrap();
    for (tissue, value) in [("local_record", "%1"), ("mut_int_ref", "%2")] {
        let escaping = source
            .replace("rite 0 0 int", &format!("rite 0 0 {tissue}"))
            .replace("return %3", &format!("return {value}"));
        assert!(
            matches!(escaping.parse::<Program>(), Err(TextError::Invalid(problem))
            if problem.message.contains("borrows a local in the current frame"))
        );
    }
}

#[test]
fn record_projection_uses_its_own_field_origin() {
    let source = "mir 1
rite 0 2 mut_int_ref 0:0:0
name project
locals mut_int_ref int int
temps mut_int_ref mut_int_ref local_record mut_int_ref int
block
  at 0:0:0 store 2 10
  at 0:0:0 load 0 0
  at 0:0:0 borrow_local 1 2
  at 0:0:0 call 2 record_new 2
  at 0:0:0 load 4 1
  at 0:0:0 call _ record_set %2 0 %0
  at 0:0:0 call _ record_set %2 1 %1
  at 0:0:0 call 3 record_get %2 0
  return %3
end";
    source.parse::<Program>().unwrap();
    for escaping in [
        source.replace("record_get %2 0", "record_get %2 1"),
        source.replace("record_get %2 0", "record_get %2 %4"),
        source.replace("record_set %2 1 %1", "record_set %2 %4 %1"),
    ] {
        assert!(
            matches!(escaping.parse::<Program>(), Err(TextError::Invalid(problem))
            if problem.message.contains("borrows a local in the current frame"))
        );
    }
}

#[test]
fn record_parameter_cannot_store_a_callee_stack_reference() {
    let source = "mir 1
rite 0 1 void 0:0:0
name rejected
locals local_record int
temps local_record mut_int_ref
block
  at 0:0:0 load 0 0
  at 0:0:0 store 1 1
  at 0:0:0 borrow_local 1 1
  at 0:0:0 call _ record_set %0 0 %1
  return
end";
    let error = source.parse::<Program>().unwrap_err();
    assert!(
        matches!(&error, TextError::Invalid(problem)
        if problem.message.contains("only initialize a record created in the current rite")),
        "{error:?}"
    );
}

#[test]
fn join_cannot_prove_a_returned_record_was_allocated_in_the_caller() {
    let source = "mir 1
rite 0 1 void 0:0:0
name join
locals bool int local_record
temps bool mut_int_ref local_record local_record local_record
block
  at 0:0:0 load 0 0
  at 0:0:0 store 1 1
  at 0:0:0 borrow_local 1 1
  branch %0 1 2
block
  at 0:0:0 call 2 record_new 1
  at 0:0:0 store 2 %2
  jump 3
block
  at 0:0:0 call 3 @1
  at 0:0:0 store 2 %3
  jump 3
block
  at 0:0:0 load 4 2
  at 0:0:0 call _ record_set %4 0 %1
  return
end
rite 1 0 local_record 0:0:0
name empty
locals
temps local_record
block
  at 0:0:0 call 0 record_new 1
  return %0
end";
    assert!(
        matches!(source.parse::<Program>(), Err(TextError::Invalid(problem))
            if problem.message.contains("only initialize a record created in the current rite"))
    );
}

#[test]
fn owned_string_moves_and_scope_cleanup_round_trip() {
    let program = mir(r#"rite consume(text: ~str) { io::println(text); }
        rite main() { { vessel label = ~"section"; consume(label); }; }"#);
    let text = program.to_string();
    assert!(
        text.contains("take_owned") && text.contains("read_owned") && text.contains("drop_owned")
    );
    assert_eq!(text.parse::<Program>().unwrap(), program);
}

#[test]
fn owned_vector_operations_round_trip_with_typed_results() {
    let program = mir("graft std::collections::Vec;
        rite inspect() -> bool {
            vessel mut values: ~Vec[bool] = ~Vec::new();
            values.push(true);
            return values[0];
        }");
    let text = program.to_string();
    assert!(text.contains("owned_bool_vec") && text.contains("owned_vec _ 0 push true"));
    assert_eq!(text.parse::<Program>().unwrap(), program);
}

#[test]
fn owned_map_operations_round_trip_and_validate_the_key() {
    let program = mir(r#"graft std::collections::Map;
        rite main() {
            vessel mut entries: ~Map[bool, str] = ~Map::new();
            entries.insert(true, "specimen");
            io::println(entries.len());
        }"#);
    let text = program.to_string();
    assert!(text.contains("owned:map:bool:str"));
    assert_eq!(text.parse::<Program>().unwrap(), program);
    let wrong_key = text.replace("map_insert true", "map_insert 1");
    assert_ne!(text, wrong_key);
    assert!(matches!(
        wrong_key.parse::<Program>(),
        Err(TextError::Invalid(_))
    ));
    let wrong_operation = text.replace("map_insert true", "map_new true");
    assert!(matches!(
        wrong_operation.parse::<Program>(),
        Err(TextError::Invalid(_))
    ));
}

#[test]
fn text_mir_rejects_using_an_owned_temporary_after_move() {
    let text = "mir 1
rite 0 0 void 0:0:0
name main
locals owned_str
temps str owned_str str
block
  at 0:0:0 string 0 -78
  at 0:0:0 call 1 own_str %0
  at 0:0:0 store 0 %1
  at 0:0:0 read_owned 2 %1
  return
end";
    let error = text.parse::<Program>().unwrap_err();
    assert!(
        matches!(&error, TextError::Invalid(problem)
            if problem.message.contains("owner is not live")),
        "{error:?}"
    );
}

#[test]
fn rejects_returning_a_stack_borrow_through_a_call_and_local() {
    let text = "mir 1
rite 0 0 mut_int_ref 0:0:0
name leak
locals int mut_int_ref
temps mut_int_ref mut_int_ref mut_int_ref
block
  at 0:0:0 store 0 1
  at 0:0:0 borrow_local 0 0
  at 0:0:0 call 1 @1 %0
  at 0:0:0 store 1 %1
  at 0:0:0 load 2 1
  return %2
end
rite 1 1 mut_int_ref 0:0:0
name forward
locals mut_int_ref
temps mut_int_ref
block
  at 0:0:0 load 0 0
  return %0
end";
    let error = text.parse::<Program>().unwrap_err();
    assert!(
        matches!(&error, TextError::Invalid(problem)
            if problem.message.contains("borrows a local in the current frame")),
        "{error:?}"
    );
}

#[test]
fn returning_input_through_a_call_ignores_the_rites_other_borrowed_arguments() {
    let text = "mir 1
rite 0 1 mut_int_ref 0:0:0
name forward
locals mut_int_ref int
temps mut_int_ref mut_int_ref mut_int_ref
block
  at 0:0:0 load 0 0
  at 0:0:0 store 1 1
  at 0:0:0 borrow_local 1 1
  at 0:0:0 call 2 @1 %1 %0
  return %2
end
rite 1 2 mut_int_ref 0:0:0
name second
locals mut_int_ref mut_int_ref
temps mut_int_ref
block
  at 0:0:0 load 0 1
  return %0
end";
    assert!(
        text.parse::<Program>().is_ok(),
        "{:?}",
        text.parse::<Program>()
    );
}

#[test]
fn switch_round_trips_with_signed_keys_and_graph_edges() {
    let program =
        mir("rite choose(n: int) -> int { return match n { -1 => 20, 9 => 10, _ => 0, }; }");
    let text = program.to_string();
    assert_eq!(text.parse::<Program>().unwrap(), program);
    assert!(text.contains("switch") && text.contains(" -1 "));
    assert!(program.to_dot().contains("[label=\"-1\"]"));
    assert!(program.to_dot().contains("[label=\"default\"]"));
}

#[test]
fn variant_payload_match_round_trips() {
    let program = mir(r#"rite choose(input: Result[int, str]) -> int {
        return match input {
            Ok(0) => 10,
            Ok(n) => n,
            Err("missing") => 20,
            _ => 30,
        };
    }"#);
    assert_eq!(program.to_string().parse::<Program>().unwrap(), program);
}

#[test]
fn nested_option_patterns_round_trip_with_typed_payloads() {
    let program = mir("rite choose(input: Option[Option[bool]]) -> int {
        return match input {
            Some(Some(true)) => 1,
            Some(Some(false)) => 2,
            Some(None) => 3,
            None => 4,
        };
    }");
    let text = program.to_string();
    assert!(text.contains("option_payload"));
    assert_eq!(text.parse::<Program>().unwrap(), program);
}

#[test]
fn recursive_enum_construction_and_matching_round_trip() {
    let program = mir("tissue Chain { Link(int, Chain), End, }
        rite make() -> Chain { return Chain::Link(3, Chain::End); }
        rite choose(value: Chain) -> int {
            return match value {
                Chain::Link(n, Chain::End) => n,
                Chain::Link(_, _) => 0,
                Chain::End => 0,
            };
        }");
    let text = program.to_string();
    assert!(text.contains("record_get"));
    assert_eq!(text.parse::<Program>().unwrap(), program);
}

#[test]
fn string_methods_round_trip_through_verified_mir() {
    let program = mir(r#"rite main() {
        vessel text = " é ".trim().uppercase();
        match text.slice(0, 2) {
            Some(value) => io::println(value),
            None => io::println("invalid byte range"),
        }
        match "42".parse() {
            Some(value) => io::println(value),
            None => io::println("invalid integer"),
        }
    }"#);
    let text = program.to_string();
    for operation in ["str_trim", "str_slice", "str_parse", "str_uppercase"] {
        assert!(text.contains(operation), "{text}");
    }
    assert_eq!(text.parse::<Program>().unwrap(), program);
}

#[test]
fn string_vector_mir_round_trips_and_rejects_integer_indexing() {
    let program = mir(r#"rite main() {
        vessel parts = "a,b".split(",");
        io::println(parts[1]);
    }"#);
    let text = program.to_string();
    assert!(text.contains("str_split") && text.contains("str_vec_index"));
    assert_eq!(text.parse::<Program>().unwrap(), program);
    let invalid = text.replace("str_vec_index", "index");
    let TextError::Invalid(error) = invalid.parse::<Program>().unwrap_err() else {
        panic!("expected a string vector tissue error");
    };
    assert!(error
        .message
        .contains("intrinsic argument has the wrong tissue"));
}

#[test]
fn literal_formatting_uses_a_verified_string_join() {
    let program = mir(r#"graft std::fmt;
        rite main() { io::println(fmt::format("{{{}}} {}", 42, true)); }"#);
    let text = program.to_string();
    assert!(text.contains("display") && text.contains("format_join"));
    assert_eq!(text.parse::<Program>().unwrap(), program);
    let invalid = text.replace("str_vec_new", "vec_new");
    assert!(matches!(
        invalid.parse::<Program>(),
        Err(TextError::Invalid(_))
    ));
}

#[test]
fn typed_vector_text_rejects_mismatched_pushes_and_projections() {
    let program = mir("graft std::collections::Vec;
        rite main() {
            vessel mut flags: Vec[bool] = Vec::new();
            flags.push(true);
            io::println(flags[0]);
        }");
    let text = program.to_string();
    assert!(text.contains("bool_vec") && text.contains("typed_vec_push"));
    assert_eq!(text.parse::<Program>().unwrap(), program);
    for invalid in [
        text.replace(" true\n", " 1\n"),
        text.replace(" bool\n", " int\n"),
    ] {
        assert_ne!(invalid, text);
        let error = invalid.parse::<Program>().unwrap_err();
        let TextError::Invalid(error) = error else {
            panic!("expected typed vector element error, got {error}");
        };
        assert!(error.message.contains("element tissue"), "{error:?}");
    }
}

#[test]
fn only_a_collection_is_an_element_of_a_collection_of_them() {
    let program = mir("graft std::collections::Vec;
        rite main() {
            vessel mut rows: Vec[Vec[int]] = Vec::new();
            rows.push(Vec::new());
            io::println(rows[0].len());
        }");
    let text = program.to_string();
    assert_eq!(text.parse::<Program>().unwrap(), program);
    let push = text
        .lines()
        .find(|line| line.contains(" typed_vec_push "))
        .unwrap();
    let (prefix, _) = push.rsplit_once(' ').unwrap();
    let error = text
        .replace(push, &format!("{prefix} 0"))
        .parse::<Program>()
        .unwrap_err();
    let TextError::Invalid(error) = error else {
        panic!("expected typed vector element error, got {error}");
    };
    assert!(error.message.contains("element tissue"), "{error:?}");
    // No value has the tissue of any collection.
    let error = text.replace(" handle ", " collection ").parse::<Program>();
    assert!(matches!(error, Err(TextError::Syntax { .. })), "{error:?}");
}

#[test]
fn map_and_set_tissues_round_trip_and_reject_mismatched_operands() {
    let program = mir(r#"graft std::collections;
        rite main() {
            vessel mut data: collections::Map[bool, str] = collections::Map::new();
            data.insert(false, "stored");
            vessel mut seen: collections::Set[str] = collections::Set::new();
            io::println(seen.insert("stored"));
        }"#);
    let text = program.to_string();
    assert!(text.contains("map:bool:str") && text.contains("set:str"));
    assert_eq!(text.parse::<Program>().unwrap(), program);

    let invalid_key = text.replace(" false %", " 0 %");
    let insert = text
        .lines()
        .find(|line| line.contains(" map_insert "))
        .unwrap();
    let (prefix, _) = insert.rsplit_once(' ').unwrap();
    let invalid_value = text.replace(insert, &format!("{prefix} 0"));
    for (invalid, expected) in [
        (
            invalid_key,
            "map operation does not match its key or value tissue",
        ),
        (
            invalid_value,
            "map operation does not match its key or value tissue",
        ),
        (
            text.replace("set:str", "set:bool"),
            "set operation does not match its element tissue",
        ),
    ] {
        assert_ne!(invalid, text);
        let error = invalid.parse::<Program>().unwrap_err();
        let TextError::Invalid(error) = error else {
            panic!("expected a verifier error, got {error}");
        };
        assert!(error.message.contains(expected), "{error:?}");
    }
}

#[test]
fn nested_record_match_round_trips_with_typed_fields() {
    let program = mir("tissue Inner { flag: bool, }
        tissue Outer { inner: Inner, }
        rite choose(value: Outer) -> int {
            return match value {
                Outer { inner: Inner { flag: true } } => 1,
                _ => 0,
            };
        }");
    let text = program.to_string();
    assert!(text.contains("record_get"));
    assert_eq!(text.parse::<Program>().unwrap(), program);
}

#[test]
fn textual_switch_rejects_duplicate_keys_invalid_tissues_and_missing_targets() {
    let source = "mir 1
rite 0 0 void 0:0:0
name main
locals
temps
block
SWITCH
block
return
block
return
end
";
    for (terminator, message) in [
        ("switch 1 2 1 1 1 2", "duplicate case"),
        ("switch true 2 7 1", "Boolean switch cases"),
        ("switch 1 2 1 3", "target is out of range"),
        ("switch 1 3 1 1", "target is out of range"),
    ] {
        let invalid = source.replace("SWITCH", terminator);
        let error = invalid.parse::<Program>().unwrap_err();
        let TextError::Invalid(error) = error else {
            panic!("expected verifier error for {terminator}, got {error}");
        };
        assert!(error.message.contains(message), "{error:?}");
    }
}

#[test]
fn reader_rejects_a_malformed_instruction_at_its_line() {
    let text = mir("rite main() -> int { vessel x = 1; return x; }").to_string();
    let invalid = text.replace("store", "unknown");
    let error = invalid.parse::<Program>().unwrap_err();
    let TextError::Syntax { line, message } = error else {
        panic!("expected syntax error");
    };
    assert_eq!(
        line,
        invalid
            .lines()
            .position(|row| row.contains("unknown"))
            .unwrap()
            + 1
    );
    assert!(message.contains("unknown instruction"), "{message}");
}

#[test]
fn reader_runs_the_verifier_on_syntactically_valid_mir() {
    let text = mir("rite main() -> int { return 1; }").to_string();
    let invalid = text.replace("return 1", "return false");
    let TextError::Invalid(error) = invalid.parse::<Program>().unwrap_err() else {
        panic!("expected verifier error");
    };
    assert!(error.message.contains("return value"));
}

#[test]
fn unknown_format_versions_are_rejected() {
    let TextError::Syntax { line, .. } = "mir 999\n".parse::<Program>().unwrap_err() else {
        panic!("expected version error");
    };
    assert_eq!(line, 1);
}

#[test]
fn rejects_reversed_source_spans_and_extra_operands() {
    let program = mir("rite main() -> int { return 1; }");
    let text = program.to_string();
    let invalid_span = text.replace(&format!("0:0:{}", program.functions[0].span.end), "0:9:2");
    let TextError::Syntax { line, message } = invalid_span.parse::<Program>().unwrap_err() else {
        panic!("expected source span error");
    };
    assert_eq!(line, 2);
    assert!(message.contains("ends before it starts"));
    let error = text
        .replace("return 1", "return 1 2")
        .parse::<Program>()
        .unwrap_err();
    assert!(error.to_string().contains("unexpected token"), "{error}");
}

#[test]
fn float_operands_round_trip_without_losing_signed_zero() {
    let program = mir("rite current() -> float { return -0.0; }
        rite main() { io::println(current() + 1.25); }");
    let text = program.to_string();
    assert!(text.contains("f64:3ff4000000000000"));
    assert_eq!(text.parse::<Program>().unwrap(), program);
}

#[test]
fn a_local_is_released_when_its_scope_ends() {
    let program = mir(r#"rite name(n: int) -> str { return "a" ++ "b"; }
        rite main() {
            vessel mut n = 0;
            while n < 9 {
                vessel label = name(n);
                n = n + label.len();
                if n > 4 { break; }
            }
        }"#);
    let text = program.to_string();
    // One release for `break` and one for the end of the loop body.
    assert_eq!(text.matches(" release ").count(), 2, "{text}");
    assert_eq!(text.parse::<Program>().unwrap(), program);
    let scalar = text.replacen("locals int str", "locals int int", 1);
    assert_ne!(text, scalar);
    assert!(matches!(
        scalar.parse::<Program>(),
        Err(TextError::Invalid(_))
    ));
}

#[test]
fn collection_references_and_index_stores_round_trip() {
    let program = mir(r#"graft std::collections::Vec;
        graft std::collections::Map;
        rite edit(a: &mut Vec[str], b: &mut ~Vec[bool], c: &mut Map[int, str]) {
            a[0] = "first";
            b[1] = true;
            c.insert(2, a[0]);
            *a = Vec::new();
        }"#);
    let text = program.to_string();
    for expected in [
        "mut_ref:str_vec",
        "mut_ref:owned_bool_vec",
        "mut_ref:map:int:str",
        "str_vec_set",
        " set 1 true",
        "store_ref",
    ] {
        assert!(text.contains(expected), "no {expected} in {text}");
    }
    assert_eq!(text.parse::<Program>().unwrap(), program);
    for (from, to) in [
        ("mut_ref:str_vec", "mut_ref:str"),
        ("mut_ref:str_vec", "mut_ref:mut_ref:str_vec"),
        (" set 1 true", " set true 1"),
        (" set 1 true", " set 1"),
    ] {
        let damaged = text.replace(from, to);
        assert_ne!(text, damaged);
        assert!(damaged.parse::<Program>().is_err(), "{damaged}");
    }
}

#[test]
fn unchecked_access_is_for_elements_that_are_not_counted() {
    let text = |vector: &str, read: &str, tissue: &str| {
        format!(
            "mir 1\nrite 0 1 int 0:0:1\nname read\nlocals {vector}\n\
             temps {vector} {tissue}\nblock\n  at 0:0:1 load 0 0\n  at 0:0:1 {read}\n  return 0\nend\n"
        )
    };
    let valid = |vector, read, tissue| text(vector, read, tissue).parse::<Program>().is_ok();
    assert!(valid("handle", "call 1 vec_read %0 0", "int"));
    assert!(valid("float_vec", "call 1 vec_read %0 0", "float"));
    assert!(valid("bool_vec", "call _ vec_write %0 0 true", ""));
    assert!(!valid("float_vec", "call 1 vec_read %0 0", "int"));
    assert!(!valid("float_vec", "call 1 vec_read %0 true", "float"));
    assert!(!valid("record_vec", "call 1 vec_read %0 0", "record"));
    assert!(!valid("str_vec", "call 1 vec_read %0 0", "str"));
    assert!(!valid("bool_vec", "call _ vec_write %0 0 1", ""));
    assert!(!valid("bool_vec", "call _ vec_write %0 0", ""));
}
