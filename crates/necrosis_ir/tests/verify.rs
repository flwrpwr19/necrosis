use necrosis_check::verify;
use necrosis_diags::FileId;
use necrosis_ir::{
    lower, valid_c_export_name, BlockId, Callee, InstructionKind, LocalId, Program, Terminator,
    Value,
};
use necrosis_resolve::{query::Database, Module, SymbolId};

fn mir(source: &str) -> Program {
    let file = FileId(0);
    let mut db = Database::default();
    db.set_source(file, source);
    lower(&verify(&mut db, &[Module::new(file, ["app"])]).unwrap()).unwrap()
}

#[test]
fn verifies_fibonacci_and_branch_initialized_values() {
    mir(include_str!(
        "../../necrosis_syntax/tests/cases/positive/fib.nc"
    ))
    .verify()
    .unwrap();
    mir("rite pick(flag: bool) -> int { return if flag { 1 } else { 2 }; }")
        .verify()
        .unwrap();
}

#[test]
fn rejects_a_branch_target_outside_the_function() {
    let mut program = mir("rite main() {}");
    program.functions[0].blocks[0].terminator = Terminator::Jump(BlockId(5));
    let error = program.verify().unwrap_err();
    assert_eq!(error.block, Some(BlockId(0)));
    assert!(error.message.contains("block target"), "{error:?}");
}

#[test]
fn rejects_a_non_boolean_branch() {
    let mut program = mir("rite pick(flag: bool) -> int { return if flag { 1 } else { 2 }; }");
    let Terminator::Branch { condition, .. } = &mut program.functions[0].blocks[0].terminator
    else {
        panic!("entry should branch");
    };
    *condition = Value::Int(1);
    assert!(program
        .verify()
        .unwrap_err()
        .message
        .contains("branch condition"));
}

#[test]
fn rejects_a_temp_defined_twice() {
    let mut program = mir("rite add(n: int) -> int { return n + 1; }");
    let instructions = &mut program.functions[0].blocks[0].instructions;
    let InstructionKind::Load { out: first, .. } = instructions[0].kind else {
        panic!("expected load");
    };
    let InstructionKind::Binary { out, .. } = &mut instructions[1].kind else {
        panic!("expected add");
    };
    *out = first;
    assert!(program
        .verify()
        .unwrap_err()
        .message
        .contains("defined more than once"));
}

#[test]
fn rejects_a_temp_used_before_it_is_defined() {
    let mut program = mir("rite add(n: int) -> int { return n + 1; }");
    program.functions[0].blocks[0].instructions.swap(0, 1);
    assert!(program
        .verify()
        .unwrap_err()
        .message
        .contains("not available"));
}

#[test]
fn rejects_a_local_initialized_on_only_one_path() {
    let mut program = mir("rite pick(flag: bool) -> int { return if flag { 1 } else { 2 }; }");
    program.functions[0].blocks[2].instructions.clear();
    assert!(program
        .verify()
        .unwrap_err()
        .message
        .contains("not initialized"));
}

#[test]
fn rejects_a_store_with_the_wrong_tissue() {
    let mut program = mir("rite main() -> int { vessel n = 1; return n; }");
    let InstructionKind::Store { local, value } =
        &mut program.functions[0].blocks[0].instructions[0].kind
    else {
        panic!("expected store");
    };
    assert_eq!(*local, LocalId(0));
    *value = Value::Bool(false);
    assert!(program.verify().unwrap_err().message.contains("store"));
}

#[test]
fn rejects_calls_to_missing_symbols_and_wrong_signatures() {
    let mut program =
        mir("rite id(n: int) -> int { return n; } rite main() -> int { return id(1); }");
    let InstructionKind::Call { args, .. } =
        &mut program.functions[1].blocks[0].instructions[0].kind
    else {
        panic!("expected call");
    };
    args[0] = Value::Bool(false);
    assert!(program.verify().unwrap_err().message.contains("argument"));
    let InstructionKind::Call { callee, .. } =
        &mut program.functions[1].blocks[0].instructions[0].kind
    else {
        panic!("expected call");
    };
    *callee = Callee::Rite(SymbolId(999));
    assert!(program
        .verify()
        .unwrap_err()
        .message
        .contains("unknown rite"));
}

#[test]
fn rejects_a_temporary_used_on_a_path_that_bypasses_its_definition() {
    let mut program = mir("rite pick(n: int) -> int { return if n == 0 { n + 1 } else { 2 }; }");
    let blocks = &mut program.functions[0].blocks;
    let InstructionKind::Binary { out, .. } = blocks[1].instructions[1].kind else {
        panic!("expected addition in the first arm");
    };
    blocks[3].terminator = Terminator::Return(Some(Value::Temp(out)));
    assert!(program
        .verify()
        .unwrap_err()
        .message
        .contains("not available"));
}

#[test]
fn rejects_a_return_with_the_wrong_tissue() {
    let mut program = mir("rite main() -> int { return 1; }");
    program.functions[0].blocks[0].terminator = Terminator::Return(Some(Value::Bool(true)));
    assert!(program
        .verify()
        .unwrap_err()
        .message
        .contains("return value"));
}

#[test]
fn rejects_a_conversion_of_the_wrong_tissue() {
    let program = mir("rite f(n: int, x: float) -> int { n.to_float(); return x.to_int(); }");
    program.verify().unwrap();
    let mut changed = 0;
    for index in 0..program.functions[0].blocks[0].instructions.len() {
        let mut program = program.clone();
        let kind = &mut program.functions[0].blocks[0].instructions[index].kind;
        if let InstructionKind::Unary { input, .. } = kind {
            *input = Value::Bool(true);
            changed += 1;
            let message = program.verify().unwrap_err().message;
            assert!(message.contains("unary operand"), "{message}");
        }
    }
    assert_eq!(changed, 2);
}

#[test]
fn a_rite_cannot_take_the_name_of_a_system_rite_that_the_runtime_calls() {
    for name in [
        "clearerr",
        "close",
        "creat",
        "getchar",
        "isatty",
        "open",
        "read",
        "strerror",
        "write",
        "__error",
        "__errno_location",
    ] {
        assert!(!valid_c_export_name(name), "{name} is free");
    }
    assert!(valid_c_export_name("write_all"));
}
