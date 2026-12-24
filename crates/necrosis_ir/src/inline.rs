//! Puts the blocks of small rites where they are called.

use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::Span;

use crate::optimize::{output, visit_inputs, visit_targets, visit_terminator};
use crate::verify::definition;
use crate::{
    Block, BlockId, Callee, Function, Instruction, InstructionKind, LocalId, Program, Scalar,
    TempId, Terminator, Value,
};

/// The largest rite that is inlined.
const BLOCKS: usize = 6;
const INSTRUCTIONS: usize = 24;
/// The size at which a caller gets no more blocks.
const CALLER_INSTRUCTIONS: usize = 2000;

/// Inline calls of small rites that call no rite themselves. Nothing lives
/// longer than it did with the call.
pub(crate) fn rites(program: &mut Program) {
    let small: BTreeMap<_, _> = program
        .functions
        .iter()
        .filter(|function| is_small(function))
        .map(|function| (function.symbol.0, function.clone()))
        .collect();
    for function in &mut program.functions {
        Caller::new(function).inline(&small);
    }
}

fn size(function: &Function) -> usize {
    let blocks = function.blocks.iter();
    blocks.map(|block| block.instructions.len()).sum()
}

fn is_small(function: &Function) -> bool {
    let is_plain = |tissue: &Scalar| {
        tissue.owned_value().is_none()
            && tissue.referent().is_none()
            && *tissue != Scalar::LocalRecord
    };
    function.blocks.len() <= BLOCKS
        && size(function) <= INSTRUCTIONS
        && !function.c_export
        && function
            .locals
            .iter()
            .chain(&function.temporaries)
            .all(is_plain)
        && function
            .blocks
            .iter()
            .any(|block| matches!(block.terminator, Terminator::Return(_)))
        && function
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .all(|instruction| rite(&instruction.kind).is_none())
}

/// The rite that an instruction calls.
fn rite(instruction: &InstructionKind) -> Option<usize> {
    match instruction {
        InstructionKind::Call {
            callee: Callee::Rite(symbol),
            ..
        } => Some(symbol.0),
        _ => None,
    }
}

struct Caller<'a> {
    function: &'a mut Function,
    size: usize,
    /// Temporaries that a block uses which does not define them.
    shared: BTreeSet<usize>,
}

impl<'a> Caller<'a> {
    fn new(function: &'a mut Function) -> Self {
        let mut shared = BTreeSet::new();
        for block in &mut function.blocks {
            let mut defined = BTreeSet::new();
            let mut read = |value: &mut Value, defined: &BTreeSet<usize>| {
                if let Value::Temp(id) = value {
                    if !defined.contains(&id.0) {
                        shared.insert(id.0);
                    }
                }
            };
            for instruction in &mut block.instructions {
                visit_inputs(&mut instruction.kind, |value| read(value, &defined));
                defined.extend(definition(&instruction.kind).map(|id| id.0));
            }
            visit_terminator(&mut block.terminator, |value| read(value, &defined));
        }
        Self {
            size: size(function),
            function,
            shared,
        }
    }

    fn inline(&mut self, small: &BTreeMap<usize, Function>) {
        for index in 0..self.function.blocks.len() {
            let mut block = index;
            let mut start = 0;
            while let Some(position) = self.function.blocks[block].instructions[start..]
                .iter()
                .position(|instruction| rite(&instruction.kind).is_some())
            {
                let at = start + position;
                let call = &self.function.blocks[block].instructions[at].kind;
                match rite(call).and_then(|symbol| small.get(&symbol)) {
                    Some(callee) if self.size < CALLER_INSTRUCTIONS => {
                        block = self.replace(block, at, callee);
                        start = 0;
                    }
                    _ => start = at + 1,
                }
            }
        }
    }

    fn local(&mut self, tissue: Scalar) -> LocalId {
        self.function.locals.push(tissue);
        LocalId(self.function.locals.len() - 1)
    }

    fn temporary(&mut self, tissue: Scalar) -> TempId {
        self.function.temporaries.push(tissue);
        TempId(self.function.temporaries.len() - 1)
    }

    /// Put the callee where a block calls it. Gives the block with the
    /// instructions after the call.
    fn replace(&mut self, block: usize, at: usize, callee: &Function) -> usize {
        let base = self.function.blocks.len();
        let rest = base + callee.blocks.len();
        let body = &mut self.function.blocks[block];
        let mut after = body.instructions.split_off(at);
        let mut terminator =
            std::mem::replace(&mut body.terminator, Terminator::Jump(BlockId(base)));
        let Instruction { span, kind } = after.remove(0);
        self.size -= 1;
        let InstructionKind::Call { out, args, .. } = kind else {
            unreachable!("only calls are inlined");
        };
        let emit = |kind| Instruction { span, kind };
        let mut before = self.keep(block, span, &mut after, &mut terminator);

        let locals = self.function.locals.len();
        self.function.locals.extend(&callee.locals);
        before.extend(args.iter().enumerate().map(|(index, &value)| {
            let local = LocalId(locals + index);
            emit(InstructionKind::Store { local, value })
        }));
        self.size += before.len();
        self.function.blocks[block].instructions.extend(before);

        let result = out.map(|out| (out, self.local(self.function.temporaries[out.0])));
        let ends: Vec<_> = (0..callee.locals.len())
            .filter(|&index| callee.locals[index].is_counted())
            .map(|index| {
                let local = LocalId(locals + index);
                emit(InstructionKind::Release { local })
            })
            .collect();
        let result_local = result.map(|(_, local)| local);
        self.copy(callee, span, locals, &ends, result_local);
        if let Some((out, local)) = result {
            let taken = self.take(span, out, local);
            self.size += taken.len();
            after.splice(0..0, taken);
        }
        self.function.blocks.push(Block {
            instructions: after,
            terminator,
        });
        rest
    }

    /// Read a local for the last time.
    fn take(&self, span: Span, out: TempId, local: LocalId) -> Vec<Instruction> {
        let mut taken = vec![Instruction {
            span,
            kind: InstructionKind::Load { out, local },
        }];
        if self.function.locals[local.0].is_counted() {
            taken.push(Instruction {
                span,
                kind: InstructionKind::Release { local },
            });
        }
        taken
    }

    /// A counted temporary that is used in one block is released after its
    /// last use there. One that is used after the call needs a local, or it
    /// would live until its rite returns. Gives the stores before the call.
    fn keep(
        &mut self,
        block: usize,
        span: Span,
        after: &mut Vec<Instruction>,
        terminator: &mut Terminator,
    ) -> Vec<Instruction> {
        let mut used = BTreeSet::new();
        let mut read = |value: &mut Value| {
            if let Value::Temp(id) = value {
                used.insert(id.0);
            }
        };
        for instruction in after.iter_mut() {
            visit_inputs(&mut instruction.kind, &mut read);
        }
        visit_terminator(terminator, &mut read);
        let kept: Vec<_> = self.function.blocks[block]
            .instructions
            .iter()
            .filter(|instruction| !matches!(instruction.kind, InstructionKind::String { .. }))
            .filter_map(|instruction| definition(&instruction.kind))
            .filter(|id| used.contains(&id.0) && !self.shared.contains(&id.0))
            .filter(|id| self.function.temporaries[id.0].is_counted())
            .collect();
        let mut stores = Vec::with_capacity(kept.len());
        for old in kept {
            let tissue = self.function.temporaries[old.0];
            let local = self.local(tissue);
            let new = self.temporary(tissue);
            stores.push(Instruction {
                span,
                kind: InstructionKind::Store {
                    local,
                    value: Value::Temp(old),
                },
            });
            let mut rename = |value: &mut Value| {
                if *value == Value::Temp(old) {
                    *value = Value::Temp(new);
                }
            };
            for instruction in after.iter_mut() {
                visit_inputs(&mut instruction.kind, &mut rename);
            }
            visit_terminator(terminator, &mut rename);
            let taken = self.take(span, new, local);
            self.size += taken.len();
            after.splice(0..0, taken);
        }
        stores
    }

    /// Append the callee's blocks. Each return stores its value, releases the
    /// callee's locals, and goes to the block that comes after them.
    fn copy(
        &mut self,
        callee: &Function,
        span: Span,
        locals: usize,
        ends: &[Instruction],
        result: Option<LocalId>,
    ) {
        let blocks = self.function.blocks.len();
        let rest = BlockId(blocks + callee.blocks.len());
        let temporaries = self.function.temporaries.len();
        self.function.temporaries.extend(&callee.temporaries);
        let moved = |value: &mut Value| {
            if let Value::Temp(id) = value {
                id.0 += temporaries;
            }
        };
        for block in &callee.blocks {
            let mut block = block.clone();
            for instruction in &mut block.instructions {
                visit_inputs(&mut instruction.kind, moved);
                if let Some(out) = output(&mut instruction.kind) {
                    out.0 += temporaries;
                }
                if let InstructionKind::Load { local, .. }
                | InstructionKind::Store { local, .. }
                | InstructionKind::Release { local } = &mut instruction.kind
                {
                    local.0 += locals;
                }
            }
            visit_terminator(&mut block.terminator, moved);
            visit_targets(&mut block.terminator, |target| target.0 += blocks);
            if let Terminator::Return(value) = block.terminator {
                if let (Some(local), Some(value)) = (result, value) {
                    block.instructions.push(Instruction {
                        span,
                        kind: InstructionKind::Store { local, value },
                    });
                }
                block.instructions.extend_from_slice(ends);
                block.terminator = Terminator::Jump(rest);
            }
            self.size += block.instructions.len();
            self.function.blocks.push(block);
        }
    }
}
