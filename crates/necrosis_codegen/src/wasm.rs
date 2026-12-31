//! Standalone WebAssembly for verified core MIR.

mod strings;
mod vectors;

use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::Span;
use necrosis_ir::{
    Binary, Callee, Function, InstructionKind, Intrinsic, Program, Scalar, TempId, Terminator,
    Unary, Value,
};
use necrosis_resolve::SymbolId;
use necrosis_wasm::{section, signature, signed, unsigned};
use strings::Feature;

use crate::support;

/// Unsupported standalone WebAssembly operation and its source location.
pub struct Error {
    pub span: Span,
    pub message: String,
}

/// Emit a standalone module that exports the selected rite as `main`.
///
/// # Errors
/// Reports invalid MIR and operations outside the supported Wasm subset.
pub fn emit(program: &Program, entry: SymbolId) -> Result<Vec<u8>, Error> {
    program.verify().map_err(|error| Error {
        span: error.span,
        message: error.message,
    })?;
    let by_id: BTreeMap<_, _> = program.functions.iter().map(|f| (f.symbol.0, f)).collect();
    let Some(first) = by_id.get(&entry.0) else {
        return Err(Error {
            span: Span {
                file: necrosis_diags::FileId(0),
                start: 0,
                end: 0,
            },
            message: "no WebAssembly entry rite was lowered".into(),
        });
    };
    let functions = reachable_rites(first, &by_id);
    support::check_rites(functions.iter().copied())
        .map_err(|problem| unsupported(problem.span, &format!("`{}`", problem.part)))?;
    let parameters = &first.locals[..first.parameters];
    if parameters
        .iter()
        .any(|ty| !matches!(ty, Scalar::Int | Scalar::Bool | Scalar::Str))
        || first
            .return_type
            .is_some_and(|ty| !matches!(ty, Scalar::Int | Scalar::Bool))
    {
        return Err(unsupported(first.span, "the exported main signature"));
    }
    let mut resources = Resources::collect(&functions)?;
    if parameters.contains(&Scalar::Str) {
        resources.features.insert(Feature::Input);
    }
    let import_count = resources.imports.len();
    let runtime = strings::Runtime::new(import_count + functions.len(), &resources.features);
    let function_count = functions.len() + runtime.map_or(0, strings::Runtime::function_count);
    let indices = functions
        .iter()
        .enumerate()
        .map(|(i, f)| (f.symbol.0, i + import_count))
        .collect();
    let mut bytes = b"\0asm\x01\0\0\0".to_vec();
    let mut types = Vec::new();
    let mut declarations = Vec::new();
    let mut code = Vec::new();
    unsigned(&mut types, function_count + import_count);
    let imports = resources.encode_imports(&mut types);
    for section in [&mut declarations, &mut code] {
        unsigned(section, function_count);
    }
    for (index, function) in functions.into_iter().enumerate() {
        if function
            .locals
            .iter()
            .chain(&function.temporaries)
            .chain(&function.return_type)
            .any(|ty| {
                !matches!(
                    ty,
                    Scalar::Int | Scalar::Bool | Scalar::Str | Scalar::Option | Scalar::Handle
                )
            })
        {
            return Err(unsupported(function.span, "a runtime-backed tissue"));
        }
        signature(
            &mut types,
            function.parameters,
            usize::from(function.return_type.is_some()),
        );
        unsigned(&mut declarations, index + import_count);
        let body = Body::new(function, &indices, &resources, runtime).emit()?;
        strings::append_body(&mut code, &body);
    }
    if let Some(runtime) = runtime {
        runtime.encode(
            &mut types,
            &mut declarations,
            &mut code,
            first,
            import_count,
            resources.data.len(),
        );
    }
    section(&mut bytes, 1, &types);
    if import_count != 0 {
        section(&mut bytes, 2, &imports);
    }
    section(&mut bytes, 3, &declarations);
    let entry = runtime
        .and_then(|runtime| runtime.entry)
        .unwrap_or(import_count);
    resources.finish_module(&mut bytes, entry, &code);
    Ok(bytes)
}

fn reachable_rites<'a>(
    first: &'a Function,
    by_id: &BTreeMap<usize, &'a Function>,
) -> Vec<&'a Function> {
    let mut seen = BTreeSet::new();
    let mut pending = vec![first];
    let mut functions = Vec::new();
    while let Some(function) = pending.pop() {
        if !seen.insert(function.symbol.0) {
            continue;
        }
        functions.push(function);
        for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
            if let InstructionKind::Call {
                callee: Callee::Rite(id),
                ..
            } = instruction.kind
            {
                pending.push(by_id[&id.0]);
            }
        }
    }
    functions
}

fn unsupported(span: Span, operation: &str) -> Error {
    Error {
        span,
        message: format!("{operation} is unsupported in standalone WebAssembly."),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Host {
    PrintInt,
    PrintBool,
    Write,
    WriteLine,
}

impl Host {
    /// Text callbacks take a stream and a byte range in linear memory.
    fn takes_text(self) -> bool {
        matches!(self, Self::Write | Self::WriteLine)
    }
}

fn host_output(function: &Function, intrinsic: Intrinsic, value: Option<Value>) -> Option<Host> {
    match intrinsic {
        Intrinsic::Println => match value.expect("verified println takes one argument") {
            Value::Int(_) => Some(Host::PrintInt),
            Value::Bool(_) => Some(Host::PrintBool),
            Value::Float(_) | Value::Char(_) => None,
            Value::Temp(id) => match function.temporaries.get(id.0) {
                Some(Scalar::Int) => Some(Host::PrintInt),
                Some(Scalar::Bool) => Some(Host::PrintBool),
                Some(Scalar::Str) => Some(Host::WriteLine),
                // Type support is checked before emitting the function.
                Some(Scalar::Float | Scalar::Char) => None,
                _ => unreachable!("verified println tissue"),
            },
        },
        Intrinsic::Eprintln => Some(Host::WriteLine),
        Intrinsic::Print => Some(Host::Write),
        _ => None,
    }
}

#[derive(Default)]
struct Resources<'a> {
    imports: BTreeMap<Host, usize>,
    strings: BTreeMap<&'a str, i64>,
    data: Vec<u8>,
    features: BTreeSet<Feature>,
}

impl<'a> Resources<'a> {
    fn collect(functions: &[&'a Function]) -> Result<Self, Error> {
        let mut resources = Self::default();
        for function in functions {
            if function
                .blocks
                .iter()
                .any(|block| matches!(block.terminator, Terminator::Panic(_)))
            {
                resources.add_import(Host::WriteLine);
            }
            for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
                match &instruction.kind {
                    InstructionKind::String { value, .. } => {
                        resources.intern(value, instruction.span)?;
                    }
                    InstructionKind::Call {
                        callee: Callee::Intrinsic(intrinsic),
                        args,
                        ..
                    } => {
                        match intrinsic {
                            Intrinsic::StrConcat => {
                                resources.features.insert(Feature::Concat);
                            }
                            Intrinsic::StrTrim => {
                                resources.features.insert(Feature::Trim);
                            }
                            Intrinsic::StrSlice => {
                                resources.features.insert(Feature::Slice);
                            }
                            Intrinsic::VecNew
                            | Intrinsic::VecPush
                            | Intrinsic::Len
                            | Intrinsic::Index => {
                                resources.features.insert(Feature::Vector);
                            }
                            _ => {}
                        }
                        if let Some(host) = host_output(function, *intrinsic, args.first().copied())
                        {
                            resources.add_import(host);
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(resources)
    }

    fn add_import(&mut self, host: Host) {
        let index = self.imports.len();
        self.imports.entry(host).or_insert(index);
    }

    fn finish_module(self, bytes: &mut Vec<u8>, entry: usize, code: &[u8]) {
        let input = self.features.contains(&Feature::Input);
        let allocates =
            self.features.contains(&Feature::Concat) || self.features.contains(&Feature::Vector);
        let export_memory = input || self.imports.keys().any(|host| host.takes_text());
        let grows = input || allocates;
        let has_memory = !self.features.is_empty() || export_memory;
        if has_memory {
            let size = self.data.len().div_ceil(strings::PAGE_BYTES);
            let mut memory = vec![1, u8::from(!grows)];
            unsigned(&mut memory, size);
            if !grows {
                unsigned(&mut memory, size);
            }
            section(bytes, 5, &memory);
        }
        let mut globals = vec![u8::from(allocates) + u8::from(input)];
        if allocates {
            globals.extend([0x7e, 1, 0x42, 0, 0x0b]); // Mutable arena end.
        }
        if input {
            globals.extend([0x7e, 0, 0x42]); // Read-only base of host input.
            signed(
                &mut globals,
                i64::try_from(self.data.len()).expect("string pool fits memory32"),
            );
            globals.push(0x0b);
        }
        if globals[0] > 0 {
            section(bytes, 6, &globals);
        }
        let mut exports = vec![
            1 + u8::from(export_memory) + u8::from(input),
            4,
            b'm',
            b'a',
            b'i',
            b'n',
            0,
        ];
        unsigned(&mut exports, entry);
        if export_memory {
            exports.extend(b"\x06memory\x02\x00");
        }
        if input {
            exports.extend(b"\x0ainput_base\x03");
            exports.push(u8::from(allocates));
        }
        section(bytes, 7, &exports);
        section(bytes, 10, code);
        if has_memory && !self.data.is_empty() {
            let mut data = vec![1, 0, 0x41, 0, 0x0b]; // One active segment at offset zero.
            unsigned(&mut data, self.data.len());
            data.extend(self.data);
            section(bytes, 11, &data);
        }
    }

    fn intern(&mut self, value: &'a str, span: Span) -> Result<(), Error> {
        if let std::collections::btree_map::Entry::Vacant(entry) = self.strings.entry(value) {
            let too_large = || unsupported(span, "a string pool larger than Wasm memory");
            let offset = u32::try_from(self.data.len()).map_err(|_| too_large())?;
            let length = u32::try_from(value.len()).map_err(|_| too_large())?;
            offset.checked_add(length).ok_or_else(too_large)?;
            // Interning means byte-equal literals have identical packed values.
            let packed = (u64::from(length) << 32) | u64::from(offset);
            entry.insert(i64::from_le_bytes(packed.to_le_bytes()));
            self.data.extend_from_slice(value.as_bytes());
        }
        Ok(())
    }

    fn encode_imports(&self, types: &mut Vec<u8>) -> Vec<u8> {
        let mut imports = Vec::new();
        unsigned(&mut imports, self.imports.len());
        let mut hosts: Vec<_> = self.imports.iter().collect();
        hosts.sort_unstable_by_key(|(_, index)| *index);
        for (&host, &index) in hosts {
            let name: &[u8] = match host {
                Host::PrintInt => b"print_int",
                Host::PrintBool => b"print_bool",
                Host::Write => b"write",
                Host::WriteLine => b"write_line",
            };
            if host.takes_text() {
                types.extend([0x60, 3, 0x7f, 0x7f, 0x7f, 0]);
            } else {
                signature(types, 1, 0);
            }
            imports.extend(b"\x08necrosis");
            unsigned(&mut imports, name.len());
            imports.extend(name);
            imports.push(0); // Function import.
            unsigned(&mut imports, index);
        }
        imports
    }
}

struct Body<'a> {
    function: &'a Function,
    indices: &'a BTreeMap<usize, usize>,
    resources: &'a Resources<'a>,
    runtime: Option<strings::Runtime>,
    pc: usize,
    bytes: Vec<u8>,
}

impl<'a> Body<'a> {
    fn new(
        function: &'a Function,
        indices: &'a BTreeMap<usize, usize>,
        resources: &'a Resources<'a>,
        runtime: Option<strings::Runtime>,
    ) -> Self {
        Self {
            function,
            indices,
            resources,
            runtime,
            pc: function.locals.len() + function.temporaries.len(),
            bytes: Vec::new(),
        }
    }

    fn emit(mut self) -> Result<Vec<u8>, Error> {
        // Locals and temporaries share Wasm local slots. The final i32 selects
        // the next MIR block at the top of the dispatch loop.
        let locals = self.pc - self.function.parameters;
        self.bytes.push(if locals == 0 { 1 } else { 2 });
        if locals != 0 {
            unsigned(&mut self.bytes, locals);
            self.bytes.push(0x7e);
        }
        self.bytes.extend([1, 0x7f, 0x02, 0x40, 0x03, 0x40]);
        let count = self.function.blocks.len();
        for _ in 0..count {
            self.bytes.extend([0x02, 0x40]);
        }
        self.indexed(0x20, self.pc);
        self.indexed(0x0e, count);
        for depth in 0..count {
            unsigned(&mut self.bytes, depth);
        }
        unsigned(&mut self.bytes, count + 1);
        for (index, block) in self.function.blocks.iter().enumerate() {
            self.bytes.push(0x0b);
            for instruction in &block.instructions {
                self.instruction(&instruction.kind, instruction.span)?;
            }
            self.terminator(&block.terminator, count - index - 1)?;
        }
        self.bytes.extend([0x0b, 0x0b, 0x00, 0x0b]);
        Ok(self.bytes)
    }

    fn indexed(&mut self, op: u8, index: usize) {
        self.bytes.push(op);
        unsigned(&mut self.bytes, index);
    }

    fn value(&mut self, value: Value) {
        match value {
            Value::Int(n) => self.constant(n),
            Value::Float(_) | Value::Char(_) => {
                unreachable!("tissue rejected before Wasm emission")
            }
            Value::Bool(b) => self.constant(i64::from(b)),
            Value::Temp(id) => self.indexed(0x20, self.function.locals.len() + id.0),
        }
    }

    fn constant(&mut self, value: i64) {
        self.bytes.push(0x42);
        signed(&mut self.bytes, value);
    }

    fn next(&mut self, block: usize) {
        self.bytes.push(0x41);
        signed(
            &mut self.bytes,
            i64::try_from(block).expect("block index fits in i64"),
        );
        self.indexed(0x21, self.pc);
    }

    fn instruction(&mut self, kind: &InstructionKind, span: Span) -> Result<(), Error> {
        // A comparison or output call can contain a float literal even in a
        // rite with no float locals, parameters, or temporary results.
        let native_literal = |value: &Value| matches!(value, Value::Float(_) | Value::Char(_));
        let uses_native_literal = match kind {
            InstructionKind::Binary { left, right, .. } => {
                native_literal(left) || native_literal(right)
            }
            InstructionKind::Call { args, .. } => args.iter().any(native_literal),
            _ => false,
        };
        if uses_native_literal {
            return Err(unsupported(span, "float or char operations"));
        }
        let out = match *kind {
            InstructionKind::String { out, ref value } => {
                self.constant(self.resources.strings[value.as_str()]);
                out
            }
            InstructionKind::Load { out, local } => {
                self.indexed(0x20, local.0);
                out
            }
            InstructionKind::Store { local, value } => {
                self.value(value);
                self.indexed(0x21, local.0);
                return Ok(());
            }
            // Module memory is not reference counted.
            InstructionKind::Release { .. } => return Ok(()),
            InstructionKind::Unary { out, op, input } => {
                match op {
                    Unary::ToFloat | Unary::ToInt => {
                        unreachable!("refused before Wasm emission")
                    }
                    Unary::Neg => {
                        self.constant(0);
                        self.value(input);
                        self.bytes.push(0x7d);
                    }
                    Unary::Not => {
                        self.value(input);
                        self.bytes.extend([0x50, 0xad]);
                    }
                }
                out
            }
            InstructionKind::Binary {
                out,
                op,
                left,
                right,
            } => {
                self.binary(op, left, right);
                out
            }
            InstructionKind::Call {
                out,
                callee: Callee::Rite(id),
                ref args,
            } => {
                for &arg in args {
                    self.value(arg);
                }
                self.indexed(0x10, self.indices[&id.0]);
                let Some(out) = out else { return Ok(()) };
                out
            }
            InstructionKind::Call {
                out,
                callee: Callee::Intrinsic(intrinsic),
                ref args,
            } => {
                let Some(out) = self.intrinsic(intrinsic, args, span, out)? else {
                    return Ok(());
                };
                out
            }
            _ => return Err(unsupported(span, "a native runtime operation")),
        };
        self.indexed(0x21, self.function.locals.len() + out.0);
        Ok(())
    }

    fn intrinsic(
        &mut self,
        intrinsic: Intrinsic,
        args: &[Value],
        span: Span,
        out: Option<TempId>,
    ) -> Result<Option<TempId>, Error> {
        let argument = args.first().copied();
        if let Some(host) = host_output(self.function, intrinsic, argument) {
            let stream = if intrinsic == Intrinsic::Eprintln {
                2
            } else {
                1
            };
            self.output(host, stream, args[0]);
            return Ok(None);
        }
        match intrinsic {
            Intrinsic::StrLen => {
                self.value(args[0]);
                self.constant(32);
                self.bytes.push(0x88); // i64.shr_u
            }
            Intrinsic::StrConcat => {
                self.value(args[0]);
                self.value(args[1]);
                self.indexed(
                    0x10,
                    self.runtime
                        .and_then(|runtime| runtime.concat)
                        .expect("concatenation runtime"),
                );
            }
            Intrinsic::StrTrim => {
                self.value(args[0]);
                self.indexed(
                    0x10,
                    self.runtime
                        .and_then(|runtime| runtime.trim)
                        .expect("trim runtime"),
                );
            }
            Intrinsic::StrSlice => {
                for &argument in args {
                    self.value(argument);
                }
                self.indexed(
                    0x10,
                    self.runtime
                        .and_then(|runtime| runtime.slice)
                        .expect("slice runtime"),
                );
            }
            Intrinsic::VecNew | Intrinsic::VecPush | Intrinsic::Len | Intrinsic::Index => {
                for &argument in args {
                    self.value(argument);
                }
                let base = self
                    .runtime
                    .and_then(|runtime| runtime.vector)
                    .expect("integer vector runtime");
                self.indexed(0x10, base + vectors::offset(intrinsic));
            }
            Intrinsic::OptionNone => self.constant(-1),
            Intrinsic::OptionSome if self.is_string(args[0]) => self.value(args[0]),
            Intrinsic::OptionIsSome => {
                self.value(args[0]);
                self.constant(-1);
                self.bytes.extend([0x52, 0xad]); // i64.ne, i64.extend_i32_u
            }
            Intrinsic::OptionPayload if out.is_some_and(|id| self.is_string(Value::Temp(id))) => {
                self.value(args[0]);
                self.constant(-1);
                self.bytes.extend([0x51, 0x04, 0x40, 0x00, 0x0b]); // Trap on None.
                self.value(args[0]);
            }
            Intrinsic::AssertEq => {
                self.binary(Binary::Eq, args[0], args[1]);
                self.bytes.extend([0x50, 0x04, 0x40, 0x00, 0x0b]); // Trap if unequal.
                return Ok(None);
            }
            _ => return Err(unsupported(span, "a native runtime operation")),
        }
        Ok(out)
    }

    fn output(&mut self, host: Host, stream: u8, value: Value) {
        if host.takes_text() {
            self.bytes.extend([0x41, stream]); // i32.const
            self.value(value);
            self.bytes.push(0xa7); // i32.wrap_i64
            self.value(value);
            self.constant(32);
            self.bytes.extend([0x88, 0xa7]); // i64.shr_u, i32.wrap_i64
        } else {
            self.value(value);
        }
        self.indexed(0x10, self.resources.imports[&host]);
    }

    fn is_string(&self, value: Value) -> bool {
        matches!(value, Value::Temp(id) if self.function.temporaries[id.0] == Scalar::Str)
    }

    fn binary(&mut self, op: Binary, left: Value, right: Value) {
        if let Some(runtime) = self.runtime.filter(|_| self.is_string(left)) {
            self.value(left);
            self.value(right);
            self.indexed(0x10, runtime.equal);
            if op == Binary::Ne {
                self.bytes.extend([0x50, 0xad]); // i64.eqz, i64.extend_i32_u
            }
            return;
        }
        if op == Binary::Div {
            // Wasm's signed division traps on MIN / -1. Release Necrosis wraps it.
            self.value(left);
            self.constant(i64::MIN);
            self.bytes.push(0x51);
            self.value(right);
            self.constant(-1);
            self.bytes.extend([0x51, 0x71, 0x04, 0x7e]);
            self.constant(i64::MIN);
            self.bytes.push(0x05);
        }
        self.value(left);
        self.value(right);
        let opcode = match op {
            Binary::Add => 0x7c,
            Binary::Sub => 0x7d,
            Binary::Mul => 0x7e,
            Binary::Div => 0x7f,
            Binary::Rem => 0x81,
            Binary::Eq => 0x51,
            Binary::Ne => 0x52,
            Binary::Lt => 0x53,
            Binary::Gt => 0x55,
            Binary::Le => 0x57,
            Binary::Ge => 0x59,
            // Wasm takes a shift count modulo 64.
            Binary::BitAnd => 0x83,
            Binary::BitOr => 0x84,
            Binary::BitXor => 0x85,
            Binary::Shl => 0x86,
            Binary::Shr => 0x87,
        };
        self.bytes.push(opcode);
        if opcode <= 0x59 {
            self.bytes.push(0xad);
        }
        if op == Binary::Div {
            self.bytes.push(0x0b);
        }
    }

    fn terminator(&mut self, terminator: &Terminator, depth: usize) -> Result<(), Error> {
        match *terminator {
            Terminator::Jump(target) => self.next(target.0),
            Terminator::Branch { condition, yes, no } => {
                self.value(condition);
                self.bytes.extend([0xa7, 0x04, 0x40]);
                self.next(yes.0);
                self.bytes.push(0x05);
                self.next(no.0);
                self.bytes.push(0x0b);
            }
            Terminator::Switch {
                input,
                ref cases,
                otherwise,
            } => {
                self.next(otherwise.0);
                for &(key, target) in cases {
                    self.value(input);
                    self.constant(key);
                    self.bytes.extend([0x51, 0x04, 0x40]);
                    self.next(target.0);
                    self.bytes.push(0x0b);
                }
            }
            Terminator::Return(value) => {
                if let Some(value) = value {
                    self.value(value);
                }
                self.bytes.push(0x0f);
                return Ok(());
            }
            Terminator::Panic(message) => {
                self.output(Host::WriteLine, 2, message);
                self.bytes.push(0x00); // unreachable
                return Ok(());
            }
            Terminator::Extern => return Err(unsupported(self.function.span, "an external rite")),
        }
        self.indexed(0x0c, depth);
        Ok(())
    }
}
