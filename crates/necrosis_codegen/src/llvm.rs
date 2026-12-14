//! Emit LLVM IR for the same 64-bit native ABI used by Cranelift.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};
use std::{fs, process::Command};

use necrosis_diags::FileId;
use necrosis_ir::{
    Binary, Callee, Function, InstructionKind, LocalId, OwnerSlot, Program, Scalar, Terminator,
};
use necrosis_resolve::SymbolId;

use crate::abi::{symbol, Machine, Visibility};
use crate::{CBinding, CLinkage, CodegenError, Options};

// Both host choices use 64-bit integer and pointer argument registers.
const TARGET: &str = if cfg!(target_os = "macos") {
    "arm64-apple-macosx"
} else {
    "x86_64-unknown-linux-gnu"
};

const STACK_PROBE: &str = if cfg!(target_os = "macos") {
    "__chkstk_darwin"
} else {
    "inline-asm"
};

fn clang() -> Command {
    Command::new(std::env::var_os("NECROSIS_CLANG").unwrap_or_else(|| "clang".into()))
}

fn invoke(command: &mut Command) -> Result<String, CodegenError> {
    let program = command.get_program().to_os_string();
    let error = |message| CodegenError::Backend(format!("LLVM backend via {program:?}: {message}"));
    let output = command
        .output()
        .map_err(|cause| error(format!("could not launch Clang 15 or newer: {cause}")))?;
    if !output.status.success() {
        return Err(error(String::from_utf8_lossy(&output.stderr).trim().into()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub(crate) fn identity() -> Result<String, CodegenError> {
    let mut command = clang();
    let version = invoke(command.arg("--version"))?;
    let environment = [
        "PATH",
        "SDKROOT",
        "MACOSX_DEPLOYMENT_TARGET",
        "DEVELOPER_DIR",
    ]
    .map(std::env::var_os);
    let executable = command.get_program();
    let stamp = executable_stamp(executable);
    Ok(format!(
        "{executable:?} {stamp:?} {environment:?} {version:?}"
    ))
}

#[cfg(unix)]
fn executable_stamp(
    executable: &std::ffi::OsStr,
) -> Option<(std::path::PathBuf, std::time::SystemTime, u64)> {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    let executable = Path::new(executable);
    let path = if executable.components().count() > 1 {
        executable.to_owned()
    } else {
        let search = std::env::var_os("PATH")?;
        std::env::split_paths(&search)
            .map(|dir| dir.join(executable))
            .find(|path| {
                fs::metadata(path)
                    .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
            })?
    };
    let path = fs::canonicalize(path).ok()?;
    let metadata = fs::metadata(&path).ok()?;
    Some((path, metadata.modified().ok()?, metadata.len()))
}

#[cfg(not(unix))]
fn executable_stamp(_: &std::ffi::OsStr) -> Option<()> {
    None
}

pub(crate) fn emit(
    program: &Program,
    entry: SymbolId,
    options: Options,
    bindings: &[CBinding<'_>],
    file: Option<FileId>,
) -> Result<Vec<u8>, CodegenError> {
    let text = module_text(program, entry, options, bindings, file)?;
    let directory = tempfile::tempdir()?;
    let ir = directory.path().join("tome.ll");
    let object = directory.path().join("tome.o");
    fs::write(&ir, text)?;
    invoke(
        clang()
            .args([
                "-O3",
                "-fPIC",
                "-Wno-override-module",
                "-target",
                TARGET,
                "-x",
                "ir",
                "-c",
            ])
            .arg(ir)
            .arg("-o")
            .arg(&object),
    )?;
    Ok(fs::read(object)?)
}

struct Module {
    ir: String,
    data: String,
    strings: usize,
    runtime: BTreeMap<&'static str, (usize, bool)>,
    symbols: BTreeMap<usize, (String, bool)>,
    c_imports: BTreeSet<usize>,
}

fn module_text(
    program: &Program,
    entry: SymbolId,
    options: Options,
    bindings: &[CBinding<'_>],
    file: Option<FileId>,
) -> Result<String, CodegenError> {
    let defined = |function: &Function| file.map_or(true, |file| function.span.file == file);
    let required: BTreeSet<_> = program
        .functions
        .iter()
        .filter(|f| defined(f))
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| match instruction.kind {
            InstructionKind::Call {
                callee: Callee::Rite(target),
                ..
            } => Some(target.0),
            _ => None,
        })
        .collect();
    let mut module = Module {
        ir: String::new(),
        data: String::new(),
        strings: 0,
        runtime: BTreeMap::new(),
        symbols: BTreeMap::new(),
        c_imports: bindings
            .iter()
            .filter(|binding| binding.linkage == CLinkage::Import)
            .map(|binding| binding.rite.0)
            .collect(),
    };
    for function in &program.functions {
        let (name, _) = symbol(function, entry, bindings, file);
        module
            .symbols
            .insert(function.symbol.0, (name, function.return_type.is_some()));
    }

    for function in &program.functions {
        let (name, visibility) = symbol(function, entry, bindings, file);
        if visibility == Visibility::Import {
            if required.contains(&function.symbol.0) {
                declaration(
                    &mut module.ir,
                    &name,
                    function.parameters,
                    function.return_type.is_some(),
                );
            }
        } else {
            Emitter {
                module: &mut module,
                function,
                options,
                registers: 0,
            }
            .body(&name, visibility)?;
        }
    }
    for (name, (parameters, returns)) in module.runtime {
        declaration(&mut module.ir, name, parameters, returns);
    }
    module.ir.push_str(&module.data);
    Ok(module.ir)
}

fn return_type(returns: bool) -> &'static str {
    if returns {
        "i64"
    } else {
        "void"
    }
}

fn declaration(ir: &mut String, name: &str, parameters: usize, returns: bool) {
    let ret = return_type(returns);
    let args = vec!["i64"; parameters].join(", ");
    writeln!(ir, "declare {ret} @{name}({args})").unwrap();
}

#[derive(Clone, Copy)]
enum Operand {
    Register(usize),
    Immediate(i64),
}

impl fmt::Display for Operand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Register(id) => write!(f, "%v{id}"),
            Self::Immediate(value) => write!(f, "{value}"),
        }
    }
}

struct Emitter<'a> {
    module: &'a mut Module,
    function: &'a Function,
    options: Options,
    registers: usize,
}

impl Emitter<'_> {
    fn body(&mut self, name: &str, visibility: Visibility) -> Result<(), CodegenError> {
        let linkage = match visibility {
            Visibility::Local => "internal ",
            Visibility::Hidden => "hidden ",
            Visibility::Export => "",
            Visibility::Import => unreachable!(),
        };
        let ret = return_type(self.function.return_type.is_some());
        let args = (0..self.function.parameters)
            .map(|index| format!("i64 %arg{index}"))
            .collect::<Vec<_>>()
            .join(", ");
        self.line(format_args!(
            "define {linkage}{ret} @{name}({args}) \"probe-stack\"=\"{STACK_PROBE}\" {{\nentry:"
        ));
        // The optimization pipeline promotes frame slots to SSA except for
        // locals whose addresses escape through MIR borrow instructions.
        let slots = self.function.locals.len() + self.function.temporaries.len();
        for slot in 0..slots {
            self.line(format_args!("  %slot{slot} = alloca i64, align 8"));
        }
        for owner in self.owner_slots() {
            self.write_slot(owner, Operand::Immediate(0));
        }
        for index in 0..self.function.parameters {
            self.line(format_args!(
                "  store i64 %arg{index}, ptr %slot{index}, align 8"
            ));
        }
        self.line(format_args!("  br label %b0"));
        for (index, block) in self.function.blocks.iter().enumerate() {
            self.line(format_args!("b{index}:"));
            for instruction in &block.instructions {
                self.instruction(&instruction.kind)?;
            }
            self.terminator(&block.terminator)?;
        }
        self.line(format_args!("}}"));
        Ok(())
    }

    fn terminator(&mut self, terminator: &Terminator) -> Result<(), CodegenError> {
        match *terminator {
            Terminator::Jump(target) => self.line(format_args!("  br label %b{}", target.0)),
            Terminator::Branch { condition, yes, no } => {
                let condition = self.value(condition);
                let condition = self.register(format_args!("icmp ne i64 {condition}, 0"));
                self.line(format_args!(
                    "  br i1 {condition}, label %b{}, label %b{}",
                    yes.0, no.0
                ));
            }
            Terminator::Switch {
                input,
                ref cases,
                otherwise,
            } => {
                let input = self.value(input);
                self.line(format_args!(
                    "  switch i64 {input}, label %b{} [",
                    otherwise.0
                ));
                for (value, target) in cases {
                    self.line(format_args!("    i64 {value}, label %b{}", target.0));
                }
                self.line(format_args!("  ]"));
            }
            Terminator::Return(value) => {
                let value = value.map(|value| self.take_value(value));
                self.drop_owners()?;
                if let Some(value) = value {
                    self.line(format_args!("  ret i64 {value}"));
                } else {
                    self.line(format_args!("  ret void"));
                }
            }
            Terminator::Panic(message) => {
                let message = self.value(message);
                self.runtime("necrosis_rt_panic", &[message], None)?;
                self.line(format_args!("  unreachable"));
            }
            Terminator::Extern => {
                return Err(CodegenError::Backend(format!(
                    "external C rite '{}' needs an import binding",
                    self.function.name
                )))
            }
        }
        Ok(())
    }

    fn line(&mut self, text: fmt::Arguments<'_>) {
        writeln!(self.module.ir, "{text}").unwrap();
    }

    fn register(&mut self, expr: fmt::Arguments<'_>) -> Operand {
        let number = self.registers;
        self.registers += 1;
        self.line(format_args!("  %v{number} = {expr}"));
        Operand::Register(number)
    }

    fn slot(&self, slot: OwnerSlot) -> usize {
        match slot {
            OwnerSlot::Local(id) => id.0,
            OwnerSlot::Temp(id) => self.function.locals.len() + id.0,
        }
    }

    fn call(
        &mut self,
        name: &str,
        args: &[Operand],
        returns: bool,
        c_import: bool,
    ) -> Vec<Operand> {
        let operands = args
            .iter()
            .map(|arg| format!("i64 {arg}"))
            .collect::<Vec<_>>()
            .join(", ");
        // Project C symbols may have names such as labs. Preserve the
        // actual linkage instead of assuming the C library implementation.
        let attributes = if c_import { " nobuiltin" } else { "" };
        if returns {
            vec![self.register(format_args!("call i64 @{name}({operands}){attributes}"))]
        } else {
            self.line(format_args!("  call void @{name}({operands}){attributes}"));
            Vec::new()
        }
    }
}

impl Machine for Emitter<'_> {
    type Value = Operand;

    fn function(&self) -> &Function {
        self.function
    }

    fn checked_arithmetic(&self) -> bool {
        self.options.checked_arithmetic
    }

    fn constant(&mut self, value: i64) -> Operand {
        Operand::Immediate(value)
    }

    fn read_slot(&mut self, place: OwnerSlot) -> Operand {
        let slot = self.slot(place);
        self.register(format_args!("load i64, ptr %slot{slot}, align 8"))
    }

    fn write_slot(&mut self, place: OwnerSlot, value: Operand) {
        let slot = self.slot(place);
        self.line(format_args!(
            "  store i64 {value}, ptr %slot{slot}, align 8"
        ));
    }

    fn address_local(&mut self, local: LocalId) -> Operand {
        self.register(format_args!("ptrtoint ptr %slot{} to i64", local.0))
    }

    fn load_ref(&mut self, address: Operand, _: Scalar) -> Operand {
        let ptr = self.register(format_args!("inttoptr i64 {address} to ptr"));
        self.register(format_args!("load i64, ptr {ptr}, align 8"))
    }

    fn store_ref(&mut self, address: Operand, value: Operand) {
        let ptr = self.register(format_args!("inttoptr i64 {address} to ptr"));
        self.line(format_args!("  store i64 {value}, ptr {ptr}, align 8"));
    }

    fn string(&mut self, text: &str) -> Result<Operand, CodegenError> {
        let id = self.module.strings;
        self.module.strings += 1;
        let length = text.len();
        let storage = length + 1;
        let data = &mut self.module.data;
        write!(data, "@s{id} = private unnamed_addr constant {{ i64, [{storage} x i8] }} {{ i64 {length}, [{storage} x i8] c\"").unwrap();
        for byte in text.bytes() {
            write!(data, "\\{byte:02X}").unwrap();
        }
        writeln!(data, "\\00\" }}, align 8").unwrap();
        Ok(self.register(format_args!("ptrtoint ptr @s{id} to i64")))
    }

    fn call_rite(
        &mut self,
        symbol: SymbolId,
        args: &[Operand],
    ) -> Result<Vec<Operand>, CodegenError> {
        let (name, returns) = self.module.symbols[&symbol.0].clone();
        Ok(self.call(
            &name,
            args,
            returns,
            self.module.c_imports.contains(&symbol.0),
        ))
    }

    fn runtime(
        &mut self,
        name: &'static str,
        args: &[Operand],
        result: Option<Scalar>,
    ) -> Result<Vec<Operand>, CodegenError> {
        // On the supported 64-bit native ABIs signed integers, the language's
        // 64-bit booleans, and pointer bits use the same argument/return registers.
        // LLVM objects are linked against the C runtime without cross-language LTO.
        let signature = (args.len(), result.is_some());
        let known = self.module.runtime.entry(name).or_insert(signature);
        if *known != signature {
            return Err(CodegenError::Backend(format!(
                "incompatible native signatures for {name}"
            )));
        }
        Ok(self.call(name, args, signature.1, false))
    }

    fn integer_binary(&mut self, op: Binary, left: Operand, right: Operand) -> Operand {
        let instruction = match op {
            Binary::Add => "add",
            Binary::Sub => "sub",
            Binary::Mul => "mul",
            Binary::Eq => "icmp eq",
            Binary::Ne => "icmp ne",
            Binary::Lt => "icmp slt",
            Binary::Le => "icmp sle",
            Binary::Gt => "icmp sgt",
            Binary::Ge => "icmp sge",
            Binary::Div | Binary::Rem => unreachable!("division is checked by the runtime"),
        };
        let result = self.register(format_args!("{instruction} i64 {left}, {right}"));
        if matches!(op, Binary::Add | Binary::Sub | Binary::Mul) {
            result
        } else {
            self.register(format_args!("zext i1 {result} to i64"))
        }
    }
}
