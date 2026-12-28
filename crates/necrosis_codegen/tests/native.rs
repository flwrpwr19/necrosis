#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]

use std::process::Command;

use necrosis_codegen::{emit_executable, emit_executable_with_options, Options};
use necrosis_diags::{FileId, Span};
use necrosis_ir::{
    Binary, Block, BlockId, Callee, Function, Instruction, InstructionKind, Intrinsic, LocalId,
    Program, Scalar, TempId, Terminator, Value,
};
use necrosis_resolve::SymbolId;

fn span() -> Span {
    Span {
        file: FileId(0),
        start: 0,
        end: 0,
    }
}

fn instruction(kind: InstructionKind) -> Instruction {
    Instruction { span: span(), kind }
}

fn execute(functions: Vec<Function>, options: Options) -> std::process::Output {
    let dir = tempfile::tempdir().unwrap();
    let destination = dir.path().join("sample");
    emit_executable_with_options(&Program { functions }, SymbolId(0), &destination, options)
        .unwrap();
    Command::new(destination).output().unwrap()
}

#[test]
fn native_calls_branch_and_print() {
    let helper = Function {
        c_export: false,
        name: "less".into(),
        symbol: SymbolId(1),
        span: span(),
        parameters: 1,
        locals: vec![Scalar::Int],
        temporaries: vec![Scalar::Int, Scalar::Bool],
        return_type: Some(Scalar::Bool),
        blocks: vec![Block {
            instructions: vec![
                instruction(InstructionKind::Load {
                    out: TempId(0),
                    local: LocalId(0),
                }),
                instruction(InstructionKind::Binary {
                    out: TempId(1),
                    op: Binary::Lt,
                    left: Value::Temp(TempId(0)),
                    right: Value::Int(9),
                }),
            ],
            terminator: Terminator::Return(Some(Value::Temp(TempId(1)))),
        }],
    };
    let main = Function {
        c_export: false,
        name: "main".into(),
        symbol: SymbolId(0),
        span: span(),
        parameters: 0,
        locals: vec![],
        temporaries: vec![Scalar::Bool],
        return_type: Some(Scalar::Int),
        blocks: vec![
            Block {
                instructions: vec![instruction(InstructionKind::Call {
                    out: Some(TempId(0)),
                    callee: Callee::Rite(SymbolId(1)),
                    args: vec![Value::Int(6)],
                })],
                terminator: Terminator::Branch {
                    condition: Value::Temp(TempId(0)),
                    yes: BlockId(1),
                    no: BlockId(2),
                },
            },
            Block {
                instructions: vec![instruction(InstructionKind::Call {
                    out: None,
                    callee: Callee::Intrinsic(Intrinsic::Println),
                    args: vec![Value::Int(42)],
                })],
                terminator: Terminator::Return(Some(Value::Int(0))),
            },
            Block {
                instructions: vec![],
                terminator: Terminator::Return(Some(Value::Int(1))),
            },
        ],
    };
    let output = execute(vec![main, helper], Options::default());
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"42\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn overflow_reports_a_lesion_or_wraps_by_profile() {
    let function = || Function {
        c_export: false,
        name: "main".into(),
        symbol: SymbolId(0),
        span: span(),
        parameters: 0,
        locals: vec![],
        temporaries: vec![Scalar::Int],
        return_type: None,
        blocks: vec![Block {
            instructions: vec![
                instruction(InstructionKind::Binary {
                    out: TempId(0),
                    op: Binary::Add,
                    left: Value::Int(i64::MAX),
                    right: Value::Int(1),
                }),
                instruction(InstructionKind::Call {
                    out: None,
                    callee: Callee::Intrinsic(Intrinsic::Println),
                    args: vec![Value::Temp(TempId(0))],
                }),
            ],
            terminator: Terminator::Return(None),
        }],
    };
    let checked = execute(vec![function()], Options::default());
    assert_eq!(checked.status.code(), Some(1));
    assert!(checked.stdout.is_empty());
    assert_eq!(checked.stderr, b"lesion E299: arithmetic overflow\n");

    let wrapping = execute(
        vec![function()],
        Options {
            checked_arithmetic: false,
            ..Options::default()
        },
    );
    assert_eq!(wrapping.status.code(), Some(0));
    assert_eq!(wrapping.stdout, b"-9223372036854775808\n");
}

#[test]
fn invalid_entry_does_not_replace_an_existing_binary() {
    let dir = tempfile::tempdir().unwrap();
    let destination = dir.path().join("sample");
    std::fs::write(&destination, b"keep").unwrap();
    assert!(emit_executable(&Program { functions: vec![] }, SymbolId(0), &destination).is_err());
    assert_eq!(std::fs::read(destination).unwrap(), b"keep");
}

#[test]
fn native_rites_call_c_and_c_calls_exported_rites() {
    use necrosis_codegen::{emit_executable_with_c, CBinding, CLinkage};

    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("foreign.c");
    std::fs::write(
        &source,
        "#include <stdint.h>\nint64_t nc_twice(int64_t);\nint64_t c_forward(int64_t n) { return nc_twice(n); }\n",
    )
    .unwrap();

    let main = Function {
        c_export: false,
        name: "main".into(),
        symbol: SymbolId(0),
        span: span(),
        parameters: 0,
        locals: vec![],
        temporaries: vec![Scalar::Int],
        return_type: Some(Scalar::Int),
        blocks: vec![Block {
            instructions: vec![instruction(InstructionKind::Call {
                out: Some(TempId(0)),
                callee: Callee::Rite(SymbolId(1)),
                args: vec![Value::Int(21)],
            })],
            terminator: Terminator::Return(Some(Value::Temp(TempId(0)))),
        }],
    };
    let imported = Function {
        c_export: false,
        name: "forward".into(),
        symbol: SymbolId(1),
        span: span(),
        parameters: 1,
        locals: vec![Scalar::Int],
        temporaries: vec![],
        return_type: Some(Scalar::Int),
        blocks: vec![Block {
            instructions: vec![],
            terminator: Terminator::Return(Some(Value::Int(0))),
        }],
    };
    let exported = Function {
        c_export: false,
        name: "twice".into(),
        symbol: SymbolId(2),
        span: span(),
        parameters: 1,
        locals: vec![Scalar::Int],
        temporaries: vec![Scalar::Int, Scalar::Int],
        return_type: Some(Scalar::Int),
        blocks: vec![Block {
            instructions: vec![
                instruction(InstructionKind::Load {
                    out: TempId(0),
                    local: LocalId(0),
                }),
                instruction(InstructionKind::Binary {
                    out: TempId(1),
                    op: Binary::Mul,
                    left: Value::Temp(TempId(0)),
                    right: Value::Int(2),
                }),
            ],
            terminator: Terminator::Return(Some(Value::Temp(TempId(1)))),
        }],
    };

    let path = dir.path().join("sample");
    emit_executable_with_c(
        &Program {
            functions: vec![main, imported, exported],
        },
        SymbolId(0),
        &path,
        Options::default(),
        &[
            CBinding {
                rite: SymbolId(1),
                name: "c_forward",
                linkage: CLinkage::Import,
            },
            CBinding {
                rite: SymbolId(2),
                name: "nc_twice",
                linkage: CLinkage::Export,
            },
        ],
        &[&source],
        None,
    )
    .unwrap();
    assert_eq!(Command::new(path).status().unwrap().code(), Some(42));
}

#[test]
fn invalid_result_payload_is_a_runtime_lesion() {
    let result = TempId(0);
    let projection = TempId(1);
    let function = Function {
        c_export: false,
        name: "main".into(),
        symbol: SymbolId(0),
        span: span(),
        parameters: 0,
        locals: vec![],
        temporaries: vec![Scalar::Result, Scalar::Str],
        return_type: None,
        blocks: vec![Block {
            instructions: vec![
                instruction(InstructionKind::Call {
                    out: Some(result),
                    callee: Callee::Intrinsic(Intrinsic::ResultOk),
                    args: vec![Value::Int(1)],
                }),
                instruction(InstructionKind::Call {
                    out: Some(projection),
                    callee: Callee::Intrinsic(Intrinsic::ResultStr),
                    args: vec![Value::Temp(result)],
                }),
                instruction(InstructionKind::Call {
                    out: None,
                    callee: Callee::Intrinsic(Intrinsic::Println),
                    args: vec![Value::Temp(projection)],
                }),
            ],
            terminator: Terminator::Return(None),
        }],
    };
    let output = execute(vec![function], Options::default());
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stderr, b"lesion: invalid native Result payload\n");
    assert!(output.stdout.is_empty());
}

#[test]
fn division_by_zero_is_a_runtime_lesion_in_both_profiles() {
    for checked_arithmetic in [true, false] {
        let output = execute(
            vec![Function {
                c_export: false,
                name: "main".into(),
                symbol: SymbolId(0),
                span: span(),
                parameters: 0,
                locals: vec![],
                temporaries: vec![Scalar::Int],
                return_type: Some(Scalar::Int),
                blocks: vec![Block {
                    instructions: vec![instruction(InstructionKind::Binary {
                        out: TempId(0),
                        op: Binary::Div,
                        left: Value::Int(1),
                        right: Value::Int(0),
                    })],
                    terminator: Terminator::Return(Some(Value::Temp(TempId(0)))),
                }],
            }],
            Options {
                checked_arithmetic,
                ..Options::default()
            },
        );
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(output.stderr, b"lesion: division by zero\n");
    }
}

#[test]
fn panic_outputs_the_source_message_and_exits() {
    let output = execute(
        vec![Function {
            c_export: false,
            name: "main".into(),
            symbol: SymbolId(0),
            span: span(),
            parameters: 0,
            locals: vec![],
            temporaries: vec![Scalar::Str],
            return_type: Some(Scalar::Int),
            blocks: vec![Block {
                instructions: vec![instruction(InstructionKind::String {
                    out: TempId(0),
                    value: "test \u{03c0}".into(),
                })],
                terminator: Terminator::Panic(Value::Temp(TempId(0))),
            }],
        }],
        Options::default(),
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stderr, "lesion: test \u{03c0}\n".as_bytes());
    assert!(output.stdout.is_empty());
}
