//! What Cranelift, LLVM and WebAssembly do not build. Only our own compiler gets new parts of
//! the language, and `part` names every operation that is one.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::Span;
use necrosis_ir::{Callee, Function, InstructionKind, Intrinsic, Program, Unary};
use necrosis_resolve::SymbolId;

use crate::{CBinding, CLinkage};

/// A part of a program that a backend does not build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsupported {
    /// The name of the part in a program.
    pub part: &'static str,
    pub span: Span,
}

/// The name of an operation that only our own compiler builds.
fn part(kind: &InstructionKind) -> Option<&'static str> {
    match kind {
        InstructionKind::Unary { op, .. } => match op {
            Unary::ToFloat => Some("to_float"),
            Unary::ToInt => Some("to_int"),
            Unary::Neg | Unary::Not => None,
        },
        InstructionKind::Call {
            callee: Callee::Intrinsic(Intrinsic::StrFromBytes),
            ..
        } => Some("from_bytes"),
        _ => None,
    }
}

/// Find the first part of a program that only our own compiler builds.
pub(crate) fn check(program: &Program) -> Result<(), Unsupported> {
    check_rites(&program.functions)
}

/// Like `check`, for some of the rites.
pub(crate) fn check_rites<'a>(
    rites: impl IntoIterator<Item = &'a Function>,
) -> Result<(), Unsupported> {
    let instructions = rites
        .into_iter()
        .flat_map(|rite| &rite.blocks)
        .flat_map(|block| &block.instructions);
    for instruction in instructions {
        if let Some(part) = part(&instruction.kind) {
            return Err(Unsupported {
                part,
                span: instruction.span,
            });
        }
    }
    Ok(())
}

/// The program without the rites that nothing can call, if some rite has a part that `check`
/// refuses. A tome with such a rite then builds for a program that does not use the rite.
/// Every other program stays as it is.
pub(crate) fn reached<'a>(
    program: &'a Program,
    entry: SymbolId,
    bindings: &[CBinding<'_>],
) -> Cow<'a, Program> {
    if check(program).is_ok() {
        return Cow::Borrowed(program);
    }
    let rites: BTreeMap<_, _> = program
        .functions
        .iter()
        .map(|rite| (rite.symbol.0, rite))
        .collect();
    let exported = bindings
        .iter()
        .filter(|binding| binding.linkage == CLinkage::Export)
        .map(|binding| binding.rite.0);
    let mut pending: Vec<_> = std::iter::once(entry.0).chain(exported).collect();
    let mut seen = BTreeSet::new();
    while let Some(symbol) = pending.pop() {
        if !seen.insert(symbol) {
            continue;
        }
        let blocks = rites.get(&symbol).map_or(&[][..], |rite| &rite.blocks);
        for instruction in blocks.iter().flat_map(|block| &block.instructions) {
            if let InstructionKind::Call {
                callee: Callee::Rite(called),
                ..
            } = instruction.kind
            {
                pending.push(called.0);
            }
        }
    }
    let functions = program
        .functions
        .iter()
        .filter(|rite| seen.contains(&rite.symbol.0))
        .cloned()
        .collect();
    Cow::Owned(Program { functions })
}
