use necrosis_check::verify;
use necrosis_diags::FileId;
use necrosis_ir::{lower, Binary, Callee, InstructionKind, Intrinsic, Scalar, Terminator};
use necrosis_resolve::{query::Database, Module};

fn project(sources: &[(&str, &str)]) -> necrosis_check::VerifiedProgram {
    let mut db = Database::default();
    let modules = sources
        .iter()
        .enumerate()
        .map(|(i, (name, source))| {
            let file = FileId(u32::try_from(i).unwrap());
            db.set_source(file, source);
            Module::new(file, [*name])
        })
        .collect::<Vec<_>>();
    verify(&mut db, &modules).unwrap()
}

#[test]
fn lowers_the_whole_fibonacci_fixture() {
    let input = include_str!("../../necrosis_syntax/tests/cases/positive/fib.nc");
    let program = lower(&project(&[("app", input)])).unwrap();
    assert_eq!(program.functions.len(), 2);
    let fib = &program.functions[0];
    let main = &program.functions[1];
    assert_eq!(fib.name, "fib");
    assert_eq!(main.name, "main");
    assert!(matches!(
        fib.blocks[0].terminator,
        Terminator::Branch { .. }
    ));
    assert_eq!(fib.blocks.iter().flat_map(|block| &block.instructions)
        .filter(|inst| matches!(inst.kind, InstructionKind::Call { callee: Callee::Rite(id), .. } if id == fib.symbol)).count(), 2);
    assert!(main
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .any(|inst| matches!(
            inst.kind,
            InstructionKind::Call {
                callee: Callee::Intrinsic(Intrinsic::Println),
                ..
            }
        )));
    assert!(main
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .any(|inst| matches!(
            inst.kind,
            InstructionKind::Binary {
                op: Binary::Add,
                ..
            }
        )));
}

#[test]
fn lowers_the_whole_generic_filter_fixture() {
    let input = include_str!("../../necrosis_syntax/tests/cases/positive/filter.nc");
    let program = lower(&project(&[("app", input)])).unwrap();
    program.verify().unwrap();
    let text = program.to_string();
    assert!(text.contains("vec_new"));
    assert!(text.contains("vec_push"));
    assert!(text.contains("index"));
    assert_eq!(text.parse::<necrosis_ir::Program>().unwrap(), program);
}

#[test]
fn generic_instances_keep_distinct_static_callbacks() {
    let source = "rite apply[T: Copy](value: T, op: fn(T) -> T) -> T { return op(value); }
                  rite plus(n: int) -> int { return n + 1; }
                  rite minus(n: int) -> int { return n - 1; }
                  rite main() -> int { return apply(10, plus) + apply(10, minus); }";
    let program = lower(&project(&[("app", source)])).unwrap();
    program.verify().unwrap();
    let instances: Vec<_> = program
        .functions
        .iter()
        .filter(|rite| rite.name == "apply")
        .collect();
    assert_eq!(instances.len(), 2);
    for (instance, name) in instances.into_iter().zip(["plus", "minus"]) {
        let callback = program
            .functions
            .iter()
            .find(|rite| rite.name == name)
            .unwrap();
        assert!(instance.blocks[0].instructions.iter().any(|instruction| matches!(
            instruction.kind, InstructionKind::Call { callee: Callee::Rite(id), .. } if id == callback.symbol
        )));
    }
}

#[test]
fn lower_specializes_a_generic_rite_for_boolean_arguments() {
    let source = "rite ignore[T: Copy](provided: T) -> void {}
                  rite main() -> void { ignore(true); }";
    let program = lower(&project(&[("app", source)])).unwrap();
    program.verify().unwrap();
    let instance = program
        .functions
        .iter()
        .find(|rite| rite.name == "ignore")
        .unwrap();
    assert_eq!(instance.locals, [necrosis_ir::Scalar::Bool]);
}

#[test]
fn rejects_unsupported_collection_representation() {
    // Owners and references cannot be elements.
    for element in ["~int", "&int", "Vec[~int]"] {
        let source = format!(
            "graft std::collections::Vec; rite f(x: Vec[{element}]) {{ }} rite main() {{ }}"
        );
        let error = lower(&project(&[("app", &source)])).unwrap_err();
        assert!(error.message.contains("outside native MIR"), "{element}");
    }
}

#[test]
fn a_collection_comes_out_of_its_holder_with_its_own_tissue() {
    let source = "graft std::collections::Map;
                  graft std::collections::Queue;
                  graft std::collections::Vec;
                  tissue State { rows: Vec[Vec[int]], marks: Map[str, Vec[str]], }
                  rite last(state: &mut State, waiting: &mut Queue[Map[str, int]]) -> int {
                      state.rows[0][1] = 2;
                      for row in &state.rows { io::println(row.len()); }
                      match waiting.pop() { Some(map) => io::println(map.len()), None => {}, }
                      match state.marks.get(\"a\") { Some(texts) => io::println(texts[0]), None => {}, }
                      return state.rows[0][1];
                  }
                  rite main() { }";
    let program = lower(&project(&[("app", source)])).unwrap();
    program.verify().unwrap();
    let text = program.to_string();
    for tissue in ["collection_vec", "map:str:collection", "queue:collection"] {
        assert!(text.contains(tissue), "{tissue} in {text}");
    }
    let given = |operation: Intrinsic| -> Vec<_> {
        let rite = &program.functions[0];
        rite.blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .filter_map(|instruction| match instruction.kind {
                InstructionKind::Call {
                    out: Some(out),
                    callee: Callee::Intrinsic(found),
                    ..
                } if found == operation => Some(rite.temporaries[out.0]),
                _ => None,
            })
            .collect()
    };
    assert_eq!(given(Intrinsic::TypedVecIndex), [Scalar::Handle; 3]);
    assert_eq!(
        given(Intrinsic::OptionPayload),
        [Scalar::Map, Scalar::StrVec]
    );
    assert_eq!(text.parse::<necrosis_ir::Program>().unwrap(), program);
}

#[test]
fn integer_records_project_fields_in_the_declaration_order() {
    let source = "tissue Point { x: int, y: int, }
                  rite read(point: &Point) -> int { return point.x; }
                  rite main() -> int {
                      vessel point = Point { y: 7, x: 19 };
                      return read(&point);
                  }";
    let program = lower(&project(&[("app", source)])).unwrap();
    program.verify().unwrap();
    let text = program.to_string();
    let x = text.find(" 19\n").unwrap();
    let y = text.find(" 7\n").unwrap();
    assert!(x < y);
    assert_eq!(text.parse::<necrosis_ir::Program>().unwrap(), program);
}

#[test]
fn lowers_a_culture_assertion() {
    let program = lower(&project(&[(
        "app",
        "culture equality { assert_eq(true, true); }",
    )]))
    .unwrap();
    program.verify().unwrap();
    assert!(program.to_string().contains("assert_eq true true"));
}

#[test]
fn imported_call_uses_the_original_rite_symbol() {
    let program = lower(&project(&[
        (
            "app",
            "graft lib::value as imported; rite main() -> int { return imported(); }",
        ),
        ("lib", "expose rite value() -> int { return 12; }"),
    ]))
    .unwrap();
    let main = &program.functions[0];
    let other = &program.functions[1];
    assert!(matches!(main.blocks[0].instructions[0].kind,
        InstructionKind::Call { callee: Callee::Rite(id), .. } if id == other.symbol));
}

#[test]
fn both_returning_arms_leave_no_fallthrough_block() {
    let program = lower(&project(&[(
        "app",
        "rite main(flag: bool) -> int { if flag { return 1; } else { return 2; } }",
    )]))
    .unwrap();
    let blocks = &program.functions[0].blocks;
    assert_eq!(blocks.len(), 3);
    assert!(matches!(blocks[1].terminator, Terminator::Return(_)));
    assert!(matches!(blocks[2].terminator, Terminator::Return(_)));
}

#[test]
fn reports_unsupported_operations_at_the_source() {
    let source = "rite main() -> int { vessel mut nums = [1, 2]; nums[0] = 5; return nums[0]; }";
    let failure = lower(&project(&[("app", source)])).unwrap_err();
    assert!(failure.message.contains("assignment"));
    assert_eq!(
        &source[failure.span.start as usize..failure.span.end as usize],
        "nums[0] = 5;"
    );
}

#[test]
fn native_reference_slot_replacement_bounds_mir_expansion() {
    let source = "rite replace(values: [&mut int; 1000000000], next: &mut int) {
        vessel mut values = values;
        values[0] = next;
        *values[0] = 42;
    }";
    let failure = lower(&project(&[("app", source)])).unwrap_err();
    assert!(failure.message.contains("reference slot replacement"));
}

#[test]
fn short_circuiting_enters_the_rhs_only_when_needed() {
    let source = "rite rhs() -> bool { return true; }
                  rite and(left: bool) -> bool { return left && rhs(); }
                  rite or(left: bool) -> bool { return left || rhs(); }";
    let program = lower(&project(&[("app", source)])).unwrap();
    program.verify().unwrap();
    for (function, require_true) in program.functions[1..].iter().zip([true, false]) {
        let Terminator::Branch { yes, no, .. } = function.blocks[0].terminator else {
            panic!("expected initial branch");
        };
        let (evaluate, skip) = if require_true { (yes, no) } else { (no, yes) };
        let calls = |id: necrosis_ir::BlockId| {
            function.blocks[id.0]
                .instructions
                .iter()
                .any(|instruction| matches!(instruction.kind, InstructionKind::Call { .. }))
        };
        assert!(calls(evaluate));
        assert!(!calls(skip));
    }
}

#[test]
fn else_if_values_share_the_continuation() {
    let program = lower(&project(&[(
        "app",
        "rite choose(x: int) -> int { return if x < 1 { 1 } else if x < 2 { 2 } else { 3 }; }",
    )]))
    .unwrap();
    let function = &program.functions[0];
    assert_eq!(
        function
            .blocks
            .iter()
            .filter(|block| matches!(block.terminator, Terminator::Branch { .. }))
            .count(),
        2
    );
    assert_eq!(
        function
            .blocks
            .iter()
            .filter(|block| matches!(block.terminator, Terminator::Return(Some(_))))
            .count(),
        1
    );
}

#[test]
fn range_end_is_evaluated_once_before_the_back_edge() {
    let program = lower(&project(&[(
        "app",
        "rite end() -> int { return 3; } rite main() { for i in 0..end() { io::println(i); } }",
    )]))
    .unwrap();
    let end = program.functions[0].symbol;
    let main = &program.functions[1];
    assert!(matches!(main.blocks[0].instructions[0].kind,
        InstructionKind::Call { callee: Callee::Rite(id), .. } if id == end));
    assert!(main.blocks[1..].iter().flat_map(|b| &b.instructions)
        .all(|instruction| !matches!(instruction.kind, InstructionKind::Call { callee: Callee::Rite(id), .. } if id == end)));
}

#[test]
fn graphviz_dump_shows_function_clusters_and_control_flow_edges() {
    let program = lower(&project(&[(
        "app",
        "rite choose(flag: bool) -> int { if flag { return 1; } else { return 2; } }",
    )]))
    .unwrap();
    let graph = program.to_dot();
    let id = program.functions[0].symbol.0;
    assert!(graph.starts_with("digraph mir"));
    assert!(graph.contains(&format!("subgraph cluster_f{id}")));
    assert!(graph.contains(&format!("f{id}_b0 -> f{id}_b1 [label=\"true\"]")));
    assert!(graph.contains(&format!("f{id}_b0 -> f{id}_b2 [label=\"false\"]")));
}

#[test]
fn a_generic_rite_with_endless_types_is_refused() {
    let too_large = "types of generic rite `f` exceed 256 parts; a rite that leads back to itself with a larger type never ends";
    let too_many = "generic rite `f` exceeds 1024 native instances";
    for (body, message) in [
        ("rite f[T](x: T) { f((x, 1)); }", too_large),
        ("rite f[T: Copy](x: T) { f((x, x)); }", too_large),
        (
            "rite f[T](x: T) { g(x); } rite g[T](x: T) { f((x, 1)); }",
            too_large,
        ),
        (
            "rite f[T: Copy](x: T) { f((x, 1)); f((x, true)); }",
            too_many,
        ),
    ] {
        let source = format!("{body} rite main() {{ f(1); }}");
        let error = lower(&project(&[("app", &source)])).unwrap_err();
        assert_eq!(error.message, message, "{body}");
    }
}

#[test]
fn a_generic_rite_can_call_itself_with_types_that_come_back() {
    let source =
        "rite f[T, U](n: int, x: T, y: U) { if n > 0 { f(n - 1, y, x); } } rite main() { f(3, 1, true); }";
    let program = lower(&project(&[("app", source)])).unwrap();
    assert_eq!(program.functions.len(), 3);
}
