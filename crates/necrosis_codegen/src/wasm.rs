//! Standalone WebAssembly for verified scalar MIR.

use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::Span;
use necrosis_ir::{
    Binary, Callee, Function, InstructionKind, Program, Scalar, Terminator, Unary, Value,
};
use necrosis_resolve::SymbolId;
use necrosis_wasm::{section, signature, signed, unsigned};

/// Unsupported standalone WebAssembly operation and its source location.
pub struct Error {
    pub span: Span,
    pub message: String,
}

/// Emit a standalone module that exports the selected rite as `main`.
///
/// # Errors
/// Reports invalid MIR and operations outside the scalar Wasm subset.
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
    let mut seen = BTreeSet::new();
    let mut pending = vec![*first];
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
    let indices = functions
        .iter()
        .enumerate()
        .map(|(i, f)| (f.symbol.0, i))
        .collect();
    let mut bytes = b"\0asm\x01\0\0\0".to_vec();
    let mut types = Vec::new();
    let mut declarations = Vec::new();
    let mut code = Vec::new();
    for section in [&mut types, &mut declarations, &mut code] {
        unsigned(section, functions.len());
    }
    for (index, function) in functions.into_iter().enumerate() {
        if function
            .locals
            .iter()
            .chain(&function.temporaries)
            .chain(&function.return_type)
            .any(|ty| !matches!(ty, Scalar::Int | Scalar::Bool))
        {
            return Err(unsupported(function.span, "non-scalar tissue"));
        }
        signature(
            &mut types,
            function.parameters,
            usize::from(function.return_type.is_some()),
        );
        unsigned(&mut declarations, index);
        let body = Body::new(function, &indices).emit()?;
        unsigned(&mut code, body.len());
        code.extend(body);
    }
    section(&mut bytes, 1, &types);
    section(&mut bytes, 3, &declarations);
    section(&mut bytes, 7, b"\x01\x04main\x00\x00");
    section(&mut bytes, 10, &code);
    Ok(bytes)
}

fn unsupported(span: Span, operation: &str) -> Error {
    Error {
        span,
        message: format!(
            "{operation} is unsupported in standalone WebAssembly. Use integer and boolean rites."
        ),
    }
}

struct Body<'a> {
    function: &'a Function,
    indices: &'a BTreeMap<usize, usize>,
    pc: usize,
    bytes: Vec<u8>,
}

impl<'a> Body<'a> {
    fn new(function: &'a Function, indices: &'a BTreeMap<usize, usize>) -> Self {
        Self {
            function,
            indices,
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
        let out = match *kind {
            InstructionKind::Load { out, local } => {
                self.indexed(0x20, local.0);
                out
            }
            InstructionKind::Store { local, value } => {
                self.value(value);
                self.indexed(0x21, local.0);
                return Ok(());
            }
            InstructionKind::Unary { out, op, input } => {
                match op {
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
            _ => return Err(unsupported(span, "a native runtime operation")),
        };
        self.indexed(0x21, self.function.locals.len() + out.0);
        Ok(())
    }

    fn binary(&mut self, op: Binary, left: Value, right: Value) {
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
            _ => return Err(unsupported(self.function.span, "an external rite or panic")),
        }
        self.indexed(0x0c, depth);
        Ok(())
    }
}
