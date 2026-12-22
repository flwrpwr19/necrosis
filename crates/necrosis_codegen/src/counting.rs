//! Decides which values of a rite need reference counting.
//!
//! A slot that holds a reference must be released when it is overwritten and
//! when the rite returns. Most values do not need one: they are used up within
//! their own block, or something else keeps them alive for long enough.

use std::collections::BTreeMap;

use necrosis_ir::{
    definition, Callee, Function, InstructionKind, Intrinsic, LocalId, OwnerSlot, Scalar, TempId,
    Terminator, Value, VectorOperation,
};

/// A block and the index of an instruction in it. A block's terminator comes
/// after its last instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Position {
    pub(crate) block: usize,
    pub(crate) index: usize,
}

/// What keeps a counted temporary alive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holding {
    /// Its slot holds a reference until it is overwritten or the rite returns.
    Slot,
    /// It holds a reference that ends at this use, or at its definition when
    /// it has no uses.
    Until(Position),
    /// Another value keeps it alive through its last use.
    Lent,
    /// A string literal, which is never released.
    Literal,
}

pub(crate) struct Counting {
    temporaries: Vec<Holding>,
    lent_parameters: Vec<bool>,
}

impl Counting {
    pub(crate) fn new(function: &Function) -> Self {
        let uses = Uses::new(function);
        let lent_parameters: Vec<_> = (0..function.parameters)
            .map(|index| !uses.borrowed[index] && !uses.stores.contains_key(&index))
            .collect();
        let mut temporaries = vec![Holding::Slot; function.temporaries.len()];
        // The local that keeps each lent temporary alive.
        let mut lenders: Vec<Option<LocalId>> = vec![None; function.temporaries.len()];
        for (block, body) in function.blocks.iter().enumerate() {
            for (index, instruction) in body.instructions.iter().enumerate() {
                let Some(out) = definition(&instruction.kind) else {
                    continue;
                };
                if !is_counted(function.temporaries[out.0]) {
                    continue;
                }
                if matches!(instruction.kind, InstructionKind::String { .. }) {
                    temporaries[out.0] = Holding::Literal;
                    continue;
                }
                let at = Position { block, index };
                let last = uses.last_in_block(out, at);
                let lender = lender(&instruction.kind, &lenders)
                    .filter(|local| !uses.borrowed[local.0])
                    .filter(|local| {
                        lent_parameters.get(local.0) == Some(&true)
                            || last.is_some_and(|last| !uses.stored_between(*local, at, last))
                    });
                if lender.is_some() {
                    lenders[out.0] = lender;
                    temporaries[out.0] = Holding::Lent;
                } else if let Some(last) = last {
                    temporaries[out.0] = Holding::Until(last);
                }
            }
        }
        Self {
            temporaries,
            lent_parameters,
        }
    }

    pub(crate) fn holding(&self, id: TempId) -> Holding {
        self.temporaries[id.0]
    }

    /// Whether the slot of a counted value holds a reference of its own.
    pub(crate) fn fills_slot(&self, place: OwnerSlot) -> bool {
        match place {
            OwnerSlot::Local(id) => self.lent_parameters.get(id.0) != Some(&true),
            OwnerSlot::Temp(id) => self.temporaries[id.0] == Holding::Slot,
        }
    }
}

/// The local that keeps an instruction's result alive while its value is
/// unchanged. Records, options, and results never replace what they hold.
fn lender(instruction: &InstructionKind, lenders: &[Option<LocalId>]) -> Option<LocalId> {
    match instruction {
        InstructionKind::Load { local, .. } => Some(*local),
        InstructionKind::Call {
            callee:
                Callee::Intrinsic(
                    Intrinsic::OptionPayload
                    | Intrinsic::ResultPayload
                    | Intrinsic::ResultStr
                    | Intrinsic::ResultError
                    | Intrinsic::RecordGet,
                ),
            args,
            ..
        } => args
            .first()
            .copied()
            .and_then(temporary)
            .and_then(|id| lenders[id.0]),
        _ => None,
    }
}

/// Verified MIR assigns each temporary once, so only uses are recorded.
struct Uses {
    temporaries: Vec<Vec<Position>>,
    /// Positions that assign each local, in order.
    stores: BTreeMap<usize, Vec<Position>>,
    /// Locals whose address is taken, so any call may assign them.
    borrowed: Vec<bool>,
}

impl Uses {
    fn new(function: &Function) -> Self {
        let mut uses = Self {
            temporaries: vec![Vec::new(); function.temporaries.len()],
            stores: BTreeMap::new(),
            borrowed: vec![false; function.locals.len()],
        };
        for (block, body) in function.blocks.iter().enumerate() {
            for (index, instruction) in body.instructions.iter().enumerate() {
                let at = Position { block, index };
                for id in inputs(&instruction.kind) {
                    uses.temporaries[id.0].push(at);
                }
                match instruction.kind {
                    InstructionKind::Store { local, .. } => {
                        uses.stores.entry(local.0).or_default().push(at);
                    }
                    InstructionKind::BorrowLocal { local, .. } => uses.borrowed[local.0] = true,
                    _ => {}
                }
            }
            if let Terminator::Return(Some(Value::Temp(id)))
            | Terminator::Panic(Value::Temp(id))
            | Terminator::Branch {
                condition: Value::Temp(id),
                ..
            }
            | Terminator::Switch {
                input: Value::Temp(id),
                ..
            } = body.terminator
            {
                uses.temporaries[id.0].push(Position {
                    block,
                    index: body.instructions.len(),
                });
            }
        }
        uses
    }

    /// The last use, if every use follows the definition in the same block.
    fn last_in_block(&self, id: TempId, defined: Position) -> Option<Position> {
        let uses = &self.temporaries[id.0];
        let (Some(&first), Some(&last)) = (uses.first(), uses.last()) else {
            return Some(defined);
        };
        (first > defined && first.block == defined.block && last.block == defined.block)
            .then_some(last)
    }

    fn stored_between(&self, local: LocalId, start: Position, end: Position) -> bool {
        self.stores.get(&local.0).is_some_and(|stores| {
            let next = stores.partition_point(|&store| store <= start);
            stores.get(next).is_some_and(|&store| store < end)
        })
    }
}

/// Temporaries an instruction reads, apart from an owner it works on in place.
pub(crate) fn inputs(instruction: &InstructionKind) -> Vec<TempId> {
    let values = match instruction {
        InstructionKind::String { .. }
        | InstructionKind::Load { .. }
        | InstructionKind::BorrowLocal { .. }
        | InstructionKind::TakeOwned { .. }
        | InstructionKind::ReadOwned { .. }
        | InstructionKind::DropOwned { .. } => Vec::new(),
        InstructionKind::Store { value, .. }
        | InstructionKind::LoadRef {
            reference: value, ..
        }
        | InstructionKind::Unary { input: value, .. } => vec![*value],
        InstructionKind::StoreRef { reference, value } => vec![*reference, *value],
        InstructionKind::Binary { left, right, .. } => vec![*left, *right],
        InstructionKind::OwnedVector { arg, .. } => arg.iter().copied().collect(),
        InstructionKind::OwnedCollection { args, .. } | InstructionKind::Call { args, .. } => {
            args.clone()
        }
    };
    values.into_iter().filter_map(temporary).collect()
}

/// Operands whose references an instruction takes over.
pub(crate) fn kept(instruction: &InstructionKind) -> Vec<TempId> {
    let values = match instruction {
        InstructionKind::Store { value, .. }
        | InstructionKind::StoreRef { value, .. }
        | InstructionKind::OwnedVector {
            op: VectorOperation::Push,
            arg: Some(value),
            ..
        } => std::slice::from_ref(value),
        InstructionKind::Call {
            callee: Callee::Intrinsic(intrinsic),
            args,
            ..
        } => match references(*intrinsic) {
            References::Keeps(first) => &args[first..],
            References::Borrows | References::Lends => &[],
        },
        // The receiver is the owner itself rather than the first argument.
        InstructionKind::OwnedCollection { op, args, .. } => match references(*op) {
            References::Keeps(first) => &args[first - 1..],
            References::Borrows | References::Lends => &[],
        },
        _ => &[],
    };
    values.iter().copied().filter_map(temporary).collect()
}

fn temporary(value: Value) -> Option<TempId> {
    match value {
        Value::Temp(id) => Some(id),
        Value::Int(_) | Value::Float(_) | Value::Char(_) | Value::Bool(_) => None,
    }
}

/// Whether a value is a handle with a reference count. Lexical `~` owners and
/// borrowed addresses are not counted.
pub(crate) fn is_counted(tissue: Scalar) -> bool {
    match tissue {
        Scalar::Str
        | Scalar::StrVec
        | Scalar::Vector(_)
        | Scalar::Handle
        | Scalar::Result
        | Scalar::Option
        | Scalar::Map
        | Scalar::TypedMap(..)
        | Scalar::Set
        | Scalar::TypedSet(_)
        | Scalar::Queue
        | Scalar::TypedQueue(_)
        | Scalar::Record
        | Scalar::LocalRecord => true,
        Scalar::Int
        | Scalar::Float
        | Scalar::Char
        | Scalar::Bool
        | Scalar::MutIntRef
        | Scalar::MutFloatRef
        | Scalar::MutCharRef
        | Scalar::MutBoolRef
        | Scalar::MutStrRef
        | Scalar::MutRecordRef
        | Scalar::OwnedStr
        | Scalar::OwnedInt
        | Scalar::OwnedFloat
        | Scalar::OwnedChar
        | Scalar::OwnedBool
        | Scalar::OwnedIntVec
        | Scalar::OwnedStrVec
        | Scalar::OwnedTypedVec(_)
        | Scalar::OwnedMap(_)
        | Scalar::OwnedSet(_)
        | Scalar::OwnedQueue(_)
        | Scalar::OwnedRecord
        | Scalar::OwnedOption
        | Scalar::OwnedResult => false,
    }
}

/// How an intrinsic treats references to counted values.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum References {
    /// Borrows its arguments; any counted result is a new reference.
    Borrows,
    /// Takes over one reference to each argument from this index onward.
    Keeps(usize),
    /// Borrows its arguments; its result still belongs to the first of them.
    Lends,
}

pub(crate) fn references(intrinsic: Intrinsic) -> References {
    match intrinsic {
        Intrinsic::OptionSome
        | Intrinsic::ResultOk
        | Intrinsic::ResultOkStr
        | Intrinsic::ResultErr => References::Keeps(0),
        Intrinsic::VecPush
        | Intrinsic::StrVecPush
        | Intrinsic::TypedVecPush
        | Intrinsic::MapInsert
        | Intrinsic::SetInsert
        | Intrinsic::QueuePush => References::Keeps(1),
        Intrinsic::RecordSet => References::Keeps(2),
        Intrinsic::OptionPayload
        | Intrinsic::ResultPayload
        | Intrinsic::ResultStr
        | Intrinsic::ResultError
        | Intrinsic::RecordGet
        | Intrinsic::StrVecIndex
        | Intrinsic::TypedVecIndex => References::Lends,
        Intrinsic::Println
        | Intrinsic::Eprintln
        | Intrinsic::StrConcat
        | Intrinsic::StrUppercase
        | Intrinsic::StrLen
        | Intrinsic::StrTrim
        | Intrinsic::StrSlice
        | Intrinsic::StrParse
        | Intrinsic::StrSplit
        | Intrinsic::Display
        | Intrinsic::FormatJoin
        | Intrinsic::ResultIsOk
        | Intrinsic::ResultInt
        | Intrinsic::ReadToString
        | Intrinsic::ReadLine
        | Intrinsic::OwnStr
        | Intrinsic::OwnVector
        | Intrinsic::OwnCollection
        | Intrinsic::OwnAggregate
        | Intrinsic::OwnBits
        | Intrinsic::Write
        | Intrinsic::AssertEq
        | Intrinsic::VecNew
        | Intrinsic::StrVecNew
        | Intrinsic::StrVecGet
        | Intrinsic::StrVecPop
        | Intrinsic::StrVecLen
        | Intrinsic::TypedVecNew
        | Intrinsic::TypedVecGet
        | Intrinsic::TypedVecPop
        | Intrinsic::TypedVecLen
        | Intrinsic::RecordNew
        | Intrinsic::VecGet
        | Intrinsic::VecPop
        | Intrinsic::MapNew
        | Intrinsic::MapGet
        | Intrinsic::MapLen
        | Intrinsic::SetNew
        | Intrinsic::SetContains
        | Intrinsic::SetLen
        | Intrinsic::QueueNew
        | Intrinsic::QueuePop
        | Intrinsic::QueuePeek
        | Intrinsic::QueueLen
        | Intrinsic::OptionNone
        | Intrinsic::OptionIsSome
        | Intrinsic::OptionInt
        | Intrinsic::Len
        | Intrinsic::Index => References::Borrows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use necrosis_ir::Program;

    fn counting(rite: &str) -> Counting {
        let program: Program = format!("mir 1\n{rite}end\n").parse().unwrap();
        Counting::new(&program.functions[0])
    }

    fn holdings(rite: &str) -> Vec<Holding> {
        counting(rite).temporaries
    }

    fn until(block: usize, index: usize) -> Holding {
        Holding::Until(Position { block, index })
    }

    #[test]
    fn a_local_lends_only_until_it_is_replaced() {
        let lent = "rite 0 0 int 0:0:1
name main
locals str
temps str str int str
block
  at 0:0:1 call 0 display 1
  at 0:0:1 store 0 %0
  at 0:0:1 load 1 0
  at 0:0:1 call 2 str_len %1
  at 0:0:1 call 3 display 2
  at 0:0:1 store 0 %3
  return %2
";
        assert_eq!(holdings(lent)[..2], [until(0, 1), Holding::Lent]);
        let replaced = "rite 0 0 int 0:0:1
name main
locals str
temps str str str int
block
  at 0:0:1 call 0 display 1
  at 0:0:1 store 0 %0
  at 0:0:1 load 1 0
  at 0:0:1 call 2 display 2
  at 0:0:1 store 0 %2
  at 0:0:1 call 3 str_len %1
  return %3
";
        assert_eq!(
            holdings(replaced)[..3],
            [until(0, 1), until(0, 5), until(0, 4)]
        );
    }

    #[test]
    fn a_borrowed_local_never_lends() {
        let borrowed = "rite 0 1 int 0:0:1
name main
locals str
temps mut_str_ref str int
block
  at 0:0:1 borrow_local 0 0
  at 0:0:1 load 1 0
  at 0:0:1 call 2 str_len %1
  return %2
";
        assert_eq!(holdings(borrowed)[1], until(0, 2));
    }

    #[test]
    fn values_used_in_another_block_keep_their_slots() {
        let split = "rite 0 1 int 0:0:1
name main
locals str
temps str str int
block
  at 0:0:1 load 0 0
  at 0:0:1 call 1 display 1
  jump 1
block
  at 0:0:1 call _ println %1
  at 0:0:1 call 2 str_len %0
  return %2
";
        assert_eq!(holdings(split)[..2], [Holding::Lent, Holding::Slot]);
    }

    #[test]
    fn a_parameter_is_lent_unless_the_rite_may_replace_it() {
        let read = "temps str\nblock\n  at 0:0:1 load 0 0\n";
        let stored = "temps str\nblock\n  at 0:0:1 load 0 0\n  at 0:0:1 store 0 %0\n";
        let borrowed = "temps mut_str_ref\nblock\n  at 0:0:1 borrow_local 0 0\n";
        for (body, fills_slot) in [(read, false), (stored, true), (borrowed, true)] {
            let counting = counting(&format!(
                "rite 0 1 void 0:0:1\nname main\nlocals str\n{body}  return\n"
            ));
            assert_eq!(
                counting.fills_slot(OwnerSlot::Local(LocalId(0))),
                fills_slot,
                "{body}"
            );
        }
    }
}
