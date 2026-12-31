//! What Cranelift, LLVM and WebAssembly do not build. Only our own compiler gets new parts of
//! the language, and `part` names every operation that is one.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::Span;
use necrosis_ir::{
    definition, inputs, Callee, Function, InstructionKind, Intrinsic, Program, Scalar, TempId,
    Unary, Value,
};
use necrosis_resolve::SymbolId;

use crate::{CBinding, CLinkage};

/// A part of a program that a backend does not build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsupported {
    /// The name of the part in a program.
    pub part: &'static str,
    pub span: Span,
}

/// The name, for a message, of an operation that only our own compiler builds.
fn part(rite: &Function, kind: &InstructionKind) -> Option<&'static str> {
    match kind {
        InstructionKind::Unary { op, .. } => match op {
            Unary::ToFloat => Some("`to_float`"),
            Unary::ToInt => Some("`to_int`"),
            Unary::Neg | Unary::Not => None,
        },
        InstructionKind::Call {
            callee: Callee::Intrinsic(Intrinsic::StrFromBytes),
            ..
        } => Some("`from_bytes`"),
        _ if nests(rite, kind) => Some("a collection inside a record, a list or a map"),
        _ => None,
    }
}

/// Whether an operation puts a collection into another value, takes one out, or works on a
/// collection of them.
fn nests(rite: &Function, kind: &InstructionKind) -> bool {
    use Intrinsic as I;
    let tissue = |temp: TempId| rite.temporaries[temp.0];
    let mut values = definition(kind).into_iter().chain(inputs(kind));
    if values.any(|temp| holds_collections(tissue(temp))) {
        return true;
    }
    let InstructionKind::Call {
        out,
        callee: Callee::Intrinsic(intrinsic),
        args,
    } = kind
    else {
        return false;
    };
    let payload = match intrinsic {
        I::RecordSet | I::OptionSome | I::ResultOk => match args.last() {
            Some(Value::Temp(temp)) => Some(*temp),
            _ => None,
        },
        I::RecordGet | I::OptionPayload | I::ResultPayload => *out,
        _ => None,
    };
    payload.is_some_and(|temp| tissue(temp).is_collection())
}

/// Whether this is a collection of collections, its owner, or a reference to it.
fn holds_collections(tissue: Scalar) -> bool {
    let tissue = tissue.referent().unwrap_or(tissue);
    let tissue = tissue.owned_value().unwrap_or(tissue);
    let element = tissue
        .vector_element()
        .or_else(|| tissue.queue_tissue())
        .or_else(|| tissue.map_tissues().map(|(_, value)| value));
    element == Some(Scalar::Collection)
}

/// Find the first part of a program that only our own compiler builds.
pub(crate) fn check(program: &Program) -> Result<(), Unsupported> {
    check_rites(&program.functions)
}

/// Like `check`, for some of the rites.
pub(crate) fn check_rites<'a>(
    rites: impl IntoIterator<Item = &'a Function>,
) -> Result<(), Unsupported> {
    for rite in rites {
        for instruction in rite.blocks.iter().flat_map(|block| &block.instructions) {
            if let Some(part) = part(rite, &instruction.kind) {
                return Err(Unsupported {
                    part,
                    span: instruction.span,
                });
            }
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
