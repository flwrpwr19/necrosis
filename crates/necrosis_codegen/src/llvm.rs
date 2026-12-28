//! Emit LLVM IR for the same 64-bit native ABI used by Cranelift.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};
use std::{fs, process::Command};

use necrosis_diags::FileId;
use necrosis_ir::{
    Binary, Callee, Function, InstructionKind, LocalId, OwnerSlot, Placement, Program, Scalar,
    Terminator,
};
use necrosis_resolve::SymbolId;

use crate::abi::{symbol, Machine, Visibility, HEADER_SIZE, IMMORTAL_COUNT, STRING_KIND};
use crate::counting::{Counting, Position};
use crate::llvm_runtime::Copies;
use crate::{cache::tools, CBinding, CLinkage, CodegenError, Options, Target};

mod slots;

pub(crate) fn clang() -> Command {
    Command::new(std::env::var_os("NECROSIS_CLANG").unwrap_or_else(|| "clang".into()))
}

pub(crate) fn invoke(command: &mut Command) -> Result<String, CodegenError> {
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
    Ok(format!("{} {version:?}", tools(command.get_program())))
}

pub(crate) const fn triple(target: Target) -> &'static str {
    match target {
        Target::MacosArm64 => "arm64-apple-macosx",
        Target::LinuxX64 => target.triple(),
    }
}

/// Compile the rites of `file`, or all, with the runtime ready to inline.
pub(crate) fn emit(
    program: &Program,
    entry: SymbolId,
    options: Options,
    bindings: &[CBinding<'_>],
    runtime: &Copies,
    file: Option<FileId>,
) -> Result<Vec<u8>, CodegenError> {
    let target = options.target()?;
    let text = module_text(program, entry, options, bindings, &runtime.attributes, file)?;
    let directory = tempfile::tempdir()?;
    let ir = directory.path().join("tome.ll");
    let object = directory.path().join("tome.o");
    fs::write(&ir, text)?;
    let mut command = clang();
    command.args([
        "-O3",
        "-fPIC",
        "-Wno-override-module",
        "-target",
        triple(target),
    ]);
    if let Some(bitcode) = &runtime.bitcode {
        let path = directory.path().join("runtime.bc");
        fs::write(&path, bitcode)?;
        // This takes only the functions that the tome needs, unlike -mlink-bitcode-file.
        command
            .args(["-Xclang", "-mlink-builtin-bitcode", "-Xclang"])
            .arg(path);
    }
    invoke(
        command
            .args(["-x", "ir", "-c"])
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
    attributes: String,
}

fn module_text(
    program: &Program,
    entry: SymbolId,
    options: Options,
    bindings: &[CBinding<'_>],
    attributes: &str,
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
        attributes: attributes.into(),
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
            let placement = Placement::new(function);
            Emitter {
                module: &mut module,
                function,
                counting: Counting::new(function, &placement),
                placement,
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
    counting: Counting,
    placement: Placement,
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
        let stack_probe = match self.options.target()? {
            Target::MacosArm64 => "__chkstk_darwin",
            Target::LinuxX64 => "inline-asm",
        };
        let attributes = self.module.attributes.clone();
        self.line(format_args!(
            "define {linkage}{ret} @{name}({args}) {attributes} \"probe-stack\"=\"{stack_probe}\" {{\nentry:"
        ));
        // The optimization pipeline promotes frame slots to SSA except for
        // locals whose addresses escape through MIR borrow instructions.
        let slots = self.function.locals.len() + self.function.temporaries.len();
        let cleanup = self.cleanup_slots();
        let in_array: BTreeSet<_> = cleanup.iter().map(|&place| self.slot(place)).collect();
        for slot in (0..slots).filter(|slot| !in_array.contains(slot)) {
            self.line(format_args!("  %slot{slot} = alloca i64, align 8"));
        }
        for place in self.places() {
            let Some(parts) = self.parts(place) else {
                continue;
            };
            let slot = self.slot(place);
            for part in 0..parts {
                self.line(format_args!("  %bits{slot}.{part} = alloca i64, align 8"));
                self.write_part(place, part, Operand::Immediate(0));
            }
            self.write_slot(place, Operand::Immediate(0));
        }
        if !cleanup.is_empty() {
            let count = cleanup.len();
            self.line(format_args!(
                "  %cleanup_slots = alloca [{count} x i64], align 8"
            ));
        }
        for (position, &place) in cleanup.iter().enumerate() {
            let slot = self.slot(place);
            self.line(format_args!(
                "  %slot{slot} = getelementptr i64, ptr %cleanup_slots, i64 {position}"
            ));
        }
        if self.function.return_type.is_some() {
            self.line(format_args!("  %result = alloca i64, align 8"));
        }
        for place in cleanup {
            self.write_slot(place, Operand::Immediate(0));
        }
        for index in 0..self.function.parameters {
            self.line(format_args!(
                "  store i64 %arg{index}, ptr %slot{index}, align 8"
            ));
        }
        self.retain_parameters()?;
        self.line(format_args!("  br label %b0"));
        for (index, block) in self.function.blocks.iter().enumerate() {
            self.line(format_args!("b{index}:"));
            for (position, instruction) in block.instructions.iter().enumerate() {
                let at = Position {
                    block: index,
                    index: position,
                };
                self.instruction(at, &instruction.kind)?;
            }
            self.terminator(&block.terminator)?;
        }
        if self.returns() {
            self.line(format_args!("cleanup:"));
            self.clean_up()?;
            if self.function.return_type.is_some() {
                let value = self.register(format_args!("load i64, ptr %result, align 8"));
                self.line(format_args!("  ret i64 {value}"));
            } else {
                self.line(format_args!("  ret void"));
            }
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
                if let Some(value) = value {
                    let value = self.take_result(value)?;
                    self.line(format_args!("  store i64 {value}, ptr %result, align 8"));
                }
                self.line(format_args!("  br label %cleanup"));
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
            OwnerSlot::Through(_) => unreachable!("a referenced owner has no slot here"),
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

impl Emitter<'_> {
    fn double(&mut self, bits: Operand) -> Operand {
        self.register(format_args!("bitcast i64 {bits} to double"))
    }
}

impl Machine for Emitter<'_> {
    type Value = Operand;

    fn function(&self) -> &Function {
        self.function
    }

    fn counting(&self) -> &Counting {
        &self.counting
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

    fn address_cleanup_slots(&mut self) -> Operand {
        self.register(format_args!("ptrtoint ptr %cleanup_slots to i64"))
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
        write!(data, "@s{id} = private unnamed_addr constant {{ i32, i16, i16, i64, i64, [{storage} x i8] }} {{ i32 {IMMORTAL_COUNT}, i16 {STRING_KIND}, i16 0, i64 0, i64 {length}, [{storage} x i8] c\"").unwrap();
        for byte in text.bytes() {
            write!(data, "\\{byte:02X}").unwrap();
        }
        writeln!(data, "\\00\" }}, align 8").unwrap();
        let value = self.register(format_args!(
            "getelementptr i8, ptr @s{id}, i64 {HEADER_SIZE}"
        ));
        Ok(self.register(format_args!("ptrtoint ptr {value} to i64")))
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
        // LLVM gives these calls the C types when it links the runtime's bitcode.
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
        // LLVM gives a poison value for a shift of 64 or more.
        let right = if matches!(op, Binary::Shl | Binary::Shr) {
            self.register(format_args!("and i64 {right}, 63"))
        } else {
            right
        };
        let instruction = match op {
            Binary::Add => "add",
            Binary::Sub => "sub",
            Binary::Mul => "mul",
            Binary::BitAnd => "and",
            Binary::BitOr => "or",
            Binary::BitXor => "xor",
            Binary::Shl => "shl",
            Binary::Shr => "ashr",
            Binary::Eq => "icmp eq",
            Binary::Ne => "icmp ne",
            Binary::Lt => "icmp slt",
            Binary::Le => "icmp sle",
            Binary::Gt => "icmp sgt",
            Binary::Ge => "icmp sge",
            Binary::Div | Binary::Rem => unreachable!("division is checked by the runtime"),
        };
        let result = self.register(format_args!("{instruction} i64 {left}, {right}"));
        if matches!(
            op,
            Binary::Add
                | Binary::Sub
                | Binary::Mul
                | Binary::BitAnd
                | Binary::BitOr
                | Binary::BitXor
                | Binary::Shl
                | Binary::Shr
        ) {
            result
        } else {
            self.register(format_args!("zext i1 {result} to i64"))
        }
    }

    fn float_binary(
        &mut self,
        op: Binary,
        left: Operand,
        right: Operand,
    ) -> Result<Operand, CodegenError> {
        // Comparisons with NaN are false, except `!=`.
        let instruction = match op {
            Binary::Add => "fadd",
            Binary::Sub => "fsub",
            Binary::Mul => "fmul",
            Binary::Div => "fdiv",
            Binary::Rem => "frem",
            Binary::Eq => "fcmp oeq",
            Binary::Ne => "fcmp une",
            Binary::Lt => "fcmp olt",
            Binary::Le => "fcmp ole",
            Binary::Gt => "fcmp ogt",
            Binary::Ge => "fcmp oge",
            Binary::BitAnd | Binary::BitOr | Binary::BitXor | Binary::Shl | Binary::Shr => {
                unreachable!("bit operators take integers")
            }
        };
        let left = self.double(left);
        let right = self.double(right);
        let result = self.register(format_args!("{instruction} double {left}, {right}"));
        Ok(if instruction.starts_with("fcmp") {
            self.register(format_args!("zext i1 {result} to i64"))
        } else {
            self.register(format_args!("bitcast double {result} to i64"))
        })
    }

    fn special(&mut self, instruction: &InstructionKind) -> Result<bool, CodegenError> {
        self.slot_instruction(instruction)
    }

    fn float_neg(&mut self, input: Operand) -> Result<Operand, CodegenError> {
        let input = self.double(input);
        let result = self.register(format_args!("fneg double {input}"));
        Ok(self.register(format_args!("bitcast double {result} to i64")))
    }
}

#[cfg(test)]
mod tests {
    use super::module_text;
    use crate::Options;
    use necrosis_ir::Program;
    use necrosis_resolve::SymbolId;

    fn text(rite: &str) -> String {
        let main = "rite 1 0 void 0:0:1\nname main\nlocals\ntemps\nblock\n  return\nend\n";
        let program: Program = format!("mir 1\n{rite}{main}").parse().unwrap();
        module_text(&program, SymbolId(1), Options::default(), &[], "", None).unwrap()
    }

    #[test]
    fn float_arithmetic_is_native() {
        // a * b + c < -c
        let text = text(
            "rite 0 3 bool 0:0:1
name blend
locals float float float
temps float float float float float float float bool
block
  at 0:0:1 load 0 0
  at 0:0:1 load 1 1
  at 0:0:1 mul 2 %0 %1
  at 0:0:1 load 3 2
  at 0:0:1 add 4 %2 %3
  at 0:0:1 load 5 2
  at 0:0:1 neg 6 %5
  at 0:0:1 lt 7 %4 %6
  return %7
end
",
        );
        for instruction in [
            "fmul double",
            "fadd double",
            "fneg double",
            "fcmp olt double",
        ] {
            assert!(text.contains(instruction), "{instruction}: {text}");
        }
        assert!(!text.contains("necrosis_rt_float_"), "{text}");
    }

    #[test]
    fn only_vectors_of_counted_values_release_what_they_lose() {
        let text = text(
            "rite 0 0 void 0:0:1
name edit
locals
temps handle float_vec str_vec str
block
  at 0:0:1 call 0 vec_new
  at 0:0:1 call _ vec_set %0 0 7
  at 0:0:1 call 1 typed_vec_new
  at 0:0:1 call _ typed_vec_set %1 0 f64:3ff0000000000000
  at 0:0:1 call 2 str_vec_new
  at 0:0:1 string 3 -61
  at 0:0:1 call _ str_vec_set %2 0 %3
  return
end
",
        );
        assert_eq!(
            text.matches("call void @necrosis_rt_vec_put(").count(),
            2,
            "{text}"
        );
        assert_eq!(
            text.matches("call void @necrosis_rt_vec_set(").count(),
            1,
            "{text}"
        );
    }

    #[test]
    fn an_option_of_a_number_needs_no_object() {
        let text = text(
            "rite 0 2 int 0:0:1
name find
locals map:int:int int
temps map:int:int int option bool int
block
  at 0:0:1 load 0 0
  at 0:0:1 load 1 1
  at 0:0:1 call 2 map_get %0 %1
  at 0:0:1 call 3 option_is_some %2
  branch %3 1 2
block
  at 0:0:1 call 4 option_payload %2
  return %4
block
  return 0
end
",
        );
        assert!(text.contains("call i64 @necrosis_rt_map_find("), "{text}");
        for name in [
            "necrosis_rt_map_get",
            "necrosis_rt_option_",
            "necrosis_rt_retain",
            "necrosis_rt_release",
            "cleanup_slots",
        ] {
            assert!(!text.contains(name), "{name}: {text}");
        }
    }
    #[test]
    fn a_record_of_numbers_needs_no_object() {
        let text = text(
            "rite 0 1 int 0:0:1
name first
locals int option
temps int record option bool record int
block
  at 0:0:1 load 0 0
  at 0:0:1 call 1 record_new 2
  at 0:0:1 call _ record_set %1 0 %0
  at 0:0:1 call _ record_set %1 1 7
  at 0:0:1 call 2 option_some %1
  at 0:0:1 store 1 %2
  at 0:0:1 call 3 option_is_some %2
  branch %3 1 2
block
  at 0:0:1 call 4 option_payload %2
  at 0:0:1 call 5 record_get %4 1
  at 0:0:1 release 1
  return %5
block
  at 0:0:1 release 1
  return 0
end
",
        );
        assert!(
            text.contains("call i64 @necrosis_rt_pair_payload("),
            "{text}"
        );
        for name in [
            "necrosis_rt_record_",
            "necrosis_rt_option_",
            "necrosis_rt_retain",
            "necrosis_rt_release",
            "cleanup_slots",
        ] {
            assert!(!text.contains(name), "{name}: {text}");
        }
    }
}
