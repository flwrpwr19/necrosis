use std::collections::BTreeMap;

use crate::verify::{definition, successors};
use crate::{
    Binary, BlockId, Callee, Function, Instruction, InstructionKind, Program, Scalar, TempId,
    Terminator, Unary, Value,
};

/// Optimize verified scalar MIR for targets with wrapping arithmetic.
///
/// Callers verify the output at the code generation boundary. Rites with
/// reference or ownership operations remain in their original form.
pub fn wrapping(program: &mut Program) {
    let inlineable: BTreeMap<_, _> = program
        .functions
        .iter()
        .filter(|function| can_inline(function))
        .map(|function| (function.symbol.0, function.clone()))
        .collect();

    for function in program.functions.iter_mut().filter(|f| scalar_function(f)) {
        let mut aliases = vec![None; function.temporaries.len()];
        for block in &mut function.blocks {
            let old = std::mem::take(&mut block.instructions);
            for mut instruction in old {
                visit_inputs(&mut instruction.kind, |value| {
                    *value = resolve(*value, &aliases);
                });
                if let InstructionKind::Call {
                    out: Some(out),
                    callee: Callee::Rite(symbol),
                    ref args,
                } = instruction.kind
                {
                    if let Some(callee) = inlineable.get(&symbol.0) {
                        aliases[out.0] = Some(inline(
                            callee,
                            args,
                            &mut function.temporaries,
                            &mut aliases,
                            &mut block.instructions,
                        ));
                        continue;
                    }
                }
                record(instruction, &mut aliases, &mut block.instructions);
            }
        }
        for block in &mut function.blocks {
            for instruction in &mut block.instructions {
                visit_inputs(&mut instruction.kind, |value| {
                    *value = resolve(*value, &aliases);
                });
            }
            visit_terminator(&mut block.terminator, |value| {
                *value = resolve(*value, &aliases);
            });
            fold_branch(&mut block.terminator);
        }
        prune_blocks(function);
        prune_values(function);
    }
    crate::inline::rites(program);
    crate::ranges::check_before_loops(program);
}

fn scalar_function(function: &Function) -> bool {
    function
        .locals
        .iter()
        .chain(&function.temporaries)
        .chain(&function.return_type)
        .all(|ty| matches!(ty, Scalar::Int | Scalar::Bool))
        && function.blocks.iter().all(|block| {
            block.instructions.iter().all(|instruction| {
                matches!(
                    instruction.kind,
                    InstructionKind::Load { .. }
                        | InstructionKind::Store { .. }
                        | InstructionKind::Unary { .. }
                        | InstructionKind::Binary { .. }
                        | InstructionKind::Call { .. }
                )
            })
        })
}

fn can_inline(function: &Function) -> bool {
    let [block] = function.blocks.as_slice() else {
        return false;
    };
    scalar_function(function)
        && matches!(block.terminator, Terminator::Return(Some(_)))
        && block.instructions.len() <= 8
        && block
            .instructions
            .iter()
            .all(|instruction| match instruction.kind {
                InstructionKind::Load { local, .. } => local.0 < function.parameters,
                InstructionKind::Binary { .. } | InstructionKind::Unary { .. } => true,
                _ => false,
            })
}

fn inline(
    callee: &Function,
    args: &[Value],
    temporaries: &mut Vec<Scalar>,
    aliases: &mut Vec<Option<Value>>,
    instructions: &mut Vec<Instruction>,
) -> Value {
    let mut values = vec![None; callee.temporaries.len()];
    let translate = |value, values: &[Option<Value>]| match value {
        Value::Temp(id) => values[id.0].expect("inlined temporary is defined"),
        value => value,
    };
    for instruction in &callee.blocks[0].instructions {
        let out = definition(&instruction.kind).expect("inlineable instruction defines a value");
        let value = if let InstructionKind::Load { local, .. } = instruction.kind {
            args[local.0]
        } else {
            let mut instruction = instruction.clone();
            visit_inputs(&mut instruction.kind, |value| {
                *value = translate(*value, &values);
            });
            let id = TempId(temporaries.len());
            *output(&mut instruction.kind).expect("inlined arithmetic defines a result") = id;
            temporaries.push(callee.temporaries[out.0]);
            aliases.push(None);
            record(instruction, aliases, instructions);
            resolve(Value::Temp(id), aliases)
        };
        values[out.0] = Some(value);
    }
    let Terminator::Return(Some(value)) = callee.blocks[0].terminator else {
        unreachable!("inlineable rite returns a value");
    };
    translate(value, &values)
}

fn record(
    instruction: Instruction,
    aliases: &mut [Option<Value>],
    instructions: &mut Vec<Instruction>,
) {
    if let Some(value) = folded(&instruction.kind) {
        let out = definition(&instruction.kind).expect("folded instruction defines a value");
        aliases[out.0] = Some(value);
    } else {
        instructions.push(instruction);
    }
}

fn resolve(mut value: Value, aliases: &[Option<Value>]) -> Value {
    while let Value::Temp(id) = value {
        let Some(next) = aliases[id.0] else { break };
        value = next;
    }
    value
}

fn folded(kind: &InstructionKind) -> Option<Value> {
    use Binary::{
        Add, BitAnd, BitOr, BitXor, Div, Eq, Ge, Gt, Le, Lt, Mul, Ne, Rem, Shl, Shr, Sub,
    };
    use Value::{Bool, Int};
    let value = match *kind {
        InstructionKind::Unary {
            op: Unary::Neg,
            input: Int(n),
            ..
        } => Int(n.wrapping_neg()),
        InstructionKind::Unary {
            op: Unary::Not,
            input: Bool(b),
            ..
        } => Bool(!b),
        InstructionKind::Binary {
            op,
            left: Int(a),
            right: Int(b),
            ..
        } => match op {
            Add => Int(a.wrapping_add(b)),
            Sub => Int(a.wrapping_sub(b)),
            Mul => Int(a.wrapping_mul(b)),
            Div if b != 0 => Int(a.wrapping_div(b)),
            Rem if b != 0 => Int(a.wrapping_rem(b)),
            Div | Rem => return None,
            BitAnd => Int(a & b),
            BitOr => Int(a | b),
            BitXor => Int(a ^ b),
            // A shift uses the low six bits of its count, as at run time.
            Shl => Int(a << (b & 63)),
            Shr => Int(a >> (b & 63)),
            Eq => Bool(a == b),
            Ne => Bool(a != b),
            Lt => Bool(a < b),
            Le => Bool(a <= b),
            Gt => Bool(a > b),
            Ge => Bool(a >= b),
        },
        InstructionKind::Binary {
            op: Eq | Ne,
            left: Bool(a),
            right: Bool(b),
            ..
        } => Bool((a == b) == matches!(kind, InstructionKind::Binary { op: Eq, .. })),
        _ => return None,
    };
    Some(value)
}

/// Visit the values an instruction reads, apart from an owner it works on in place.
pub(crate) fn visit_inputs(kind: &mut InstructionKind, mut visit: impl FnMut(&mut Value)) {
    match kind {
        InstructionKind::Store { value, .. }
        | InstructionKind::LoadRef {
            reference: value, ..
        }
        | InstructionKind::Unary { input: value, .. } => visit(value),
        InstructionKind::StoreRef {
            reference: left,
            value: right,
        }
        | InstructionKind::Binary { left, right, .. } => {
            visit(left);
            visit(right);
        }
        InstructionKind::OwnedVector { args, .. }
        | InstructionKind::OwnedCollection { args, .. }
        | InstructionKind::Call { args, .. } => args.iter_mut().for_each(visit),
        InstructionKind::String { .. }
        | InstructionKind::Load { .. }
        | InstructionKind::BorrowLocal { .. }
        | InstructionKind::TakeOwned { .. }
        | InstructionKind::ReadOwned { .. }
        | InstructionKind::DropOwned { .. }
        | InstructionKind::Release { .. } => {}
    }
}

pub(crate) fn visit_terminator(terminator: &mut Terminator, mut visit: impl FnMut(&mut Value)) {
    match terminator {
        Terminator::Branch { condition, .. }
        | Terminator::Switch {
            input: condition, ..
        }
        | Terminator::Panic(condition)
        | Terminator::Return(Some(condition)) => visit(condition),
        _ => {}
    }
}

pub(crate) fn output(kind: &mut InstructionKind) -> Option<&mut TempId> {
    match kind {
        InstructionKind::String { out, .. }
        | InstructionKind::Load { out, .. }
        | InstructionKind::BorrowLocal { out, .. }
        | InstructionKind::LoadRef { out, .. }
        | InstructionKind::TakeOwned { out, .. }
        | InstructionKind::ReadOwned { out, .. }
        | InstructionKind::Unary { out, .. }
        | InstructionKind::Binary { out, .. } => Some(out),
        InstructionKind::OwnedVector { out, .. }
        | InstructionKind::OwnedCollection { out, .. }
        | InstructionKind::Call { out, .. } => out.as_mut(),
        InstructionKind::Store { .. }
        | InstructionKind::StoreRef { .. }
        | InstructionKind::DropOwned { .. }
        | InstructionKind::Release { .. } => None,
    }
}

pub(crate) fn visit_targets(terminator: &mut Terminator, mut visit: impl FnMut(&mut BlockId)) {
    match terminator {
        Terminator::Jump(id) => visit(id),
        Terminator::Branch { yes, no, .. } => {
            visit(yes);
            visit(no);
        }
        Terminator::Switch {
            cases, otherwise, ..
        } => {
            visit(otherwise);
            cases.iter_mut().for_each(|(_, block)| visit(block));
        }
        Terminator::Return(_) | Terminator::Panic(_) | Terminator::Extern => {}
    }
}

fn fold_branch(terminator: &mut Terminator) {
    let target = match *terminator {
        Terminator::Branch {
            condition: Value::Bool(condition),
            yes,
            no,
        } => {
            if condition {
                yes
            } else {
                no
            }
        }
        Terminator::Switch {
            input,
            ref cases,
            otherwise,
        } => {
            let key = match input {
                Value::Int(value) => value,
                Value::Bool(value) => i64::from(value),
                Value::Temp(_) | Value::Float(_) | Value::Char(_) => return,
            };
            cases
                .iter()
                .find(|(case, _)| *case == key)
                .map_or(otherwise, |&(_, block)| block)
        }
        _ => return,
    };
    *terminator = Terminator::Jump(target);
}

fn prune_blocks(function: &mut Function) {
    let mut live = vec![false; function.blocks.len()];
    let mut pending = vec![BlockId(0)];
    while let Some(id) = pending.pop() {
        if !std::mem::replace(&mut live[id.0], true) {
            pending.extend(successors(&function.blocks[id.0].terminator));
        }
    }
    let mut index = 0;
    let mapping: Vec<_> = live
        .iter()
        .map(|&live| {
            let id = BlockId(index);
            index += usize::from(live);
            id
        })
        .collect();
    let mut live = live.into_iter();
    function
        .blocks
        .retain(|_| live.next().expect("one mark per block"));
    for block in &mut function.blocks {
        visit_targets(&mut block.terminator, |id| *id = mapping[id.0]);
    }
}

fn discardable(kind: &InstructionKind) -> bool {
    matches!(
        kind,
        InstructionKind::Load { .. } | InstructionKind::Unary { .. }
    ) || matches!(kind, InstructionKind::Binary { op, .. } if !matches!(op, Binary::Div | Binary::Rem))
}

fn prune_values(function: &mut Function) {
    let mut definitions = vec![None; function.temporaries.len()];
    let mut pending = Vec::new();
    let enqueue = |value: &mut Value, pending: &mut Vec<TempId>| {
        if let Value::Temp(id) = *value {
            pending.push(id);
        }
    };
    for (block_index, block) in function.blocks.iter_mut().enumerate() {
        for (index, instruction) in block.instructions.iter_mut().enumerate() {
            if let Some(out) = definition(&instruction.kind) {
                definitions[out.0] = Some((block_index, index));
                if !discardable(&instruction.kind) {
                    pending.push(out);
                }
            } else {
                visit_inputs(&mut instruction.kind, |value| enqueue(value, &mut pending));
            }
        }
        visit_terminator(&mut block.terminator, |value| enqueue(value, &mut pending));
    }
    let mut live = vec![false; definitions.len()];
    while let Some(id) = pending.pop() {
        if !std::mem::replace(&mut live[id.0], true) {
            let (block, instruction) = definitions[id.0].expect("live temporary is defined");
            visit_inputs(
                &mut function.blocks[block].instructions[instruction].kind,
                |value| enqueue(value, &mut pending),
            );
        }
    }
    let mut mapping = vec![TempId(0); live.len()];
    let mut index = 0;
    let mut keep = live.iter().copied();
    function
        .temporaries
        .retain(|_| keep.next().expect("one mark per temporary"));
    for (old, keep) in live.iter().copied().enumerate() {
        mapping[old] = TempId(index);
        index += usize::from(keep);
    }
    let update = |value: &mut Value| {
        if let Value::Temp(id) = value {
            *id = mapping[id.0];
        }
    };
    for block in &mut function.blocks {
        block
            .instructions
            .retain(|instruction| definition(&instruction.kind).map_or(true, |out| live[out.0]));
        for instruction in &mut block.instructions {
            if let Some(out) = output(&mut instruction.kind) {
                *out = mapping[out.0];
            }
            visit_inputs(&mut instruction.kind, update);
        }
        visit_terminator(&mut block.terminator, update);
    }
}
