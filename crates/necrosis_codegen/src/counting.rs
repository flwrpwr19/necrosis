//! Decides which values of a rite need reference counting.
//!
//! A slot that holds a reference must be released when it is overwritten and
//! when the rite returns. Most values do not need one: they are used up within
//! their own block, or something else keeps them alive for long enough.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use necrosis_ir::{
    definition, successors, Callee, Function, InstructionKind, Intrinsic, LocalId, OwnerSlot,
    TempId, Terminator, Value, VectorOperation,
};

use crate::placement::{Place, Placement};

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
    /// A string literal, which is never released, or an option or a record without an object.
    Uncounted,
}

pub(crate) struct Counting {
    temporaries: Vec<Holding>,
    lent_parameters: Vec<bool>,
    in_slots: Vec<bool>,
    empty_stores: BTreeSet<Position>,
}

impl Counting {
    pub(crate) fn new(function: &Function, placement: &Placement) -> Self {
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
                if !function.temporaries[out.0].is_counted() {
                    continue;
                }
                if matches!(instruction.kind, InstructionKind::String { .. })
                    || placement.temporary(out) != Place::Object
                {
                    temporaries[out.0] = Holding::Uncounted;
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
            in_slots: (0..function.locals.len())
                .map(|id| placement.local(LocalId(id)) != Place::Object)
                .collect(),
            empty_stores: empty_stores(function, &uses),
        }
    }

    /// Whether the slot that the store at this position fills is always empty.
    pub(crate) fn stores_into_empty_slot(&self, at: Position) -> bool {
        self.empty_stores.contains(&at)
    }

    pub(crate) fn holding(&self, id: TempId) -> Holding {
        self.temporaries[id.0]
    }

    /// Whether the slot of a counted value holds a reference of its own.
    pub(crate) fn fills_slot(&self, place: OwnerSlot) -> bool {
        match place {
            OwnerSlot::Local(id) => {
                !self.in_slots[id.0] && self.lent_parameters.get(id.0) != Some(&true)
            }
            OwnerSlot::Temp(id) => self.temporaries[id.0] == Holding::Slot,
            OwnerSlot::Through(_) => false,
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

/// Stores that have nothing to release, because every path to them released
/// the local's last value or never stored one. A local that is declared in a
/// loop is released at the end of each pass, so its store is one of these.
fn empty_stores(function: &Function, uses: &Uses) -> BTreeSet<Position> {
    const BITS: usize = u64::BITS as usize;
    let mut bits = vec![None; function.locals.len()];
    let mut count = 0;
    for block in &function.blocks {
        for instruction in &block.instructions {
            if let InstructionKind::Release { local } = instruction.kind {
                if !uses.borrowed[local.0] && bits[local.0].is_none() {
                    bits[local.0] = Some(count);
                    count += 1;
                }
            }
        }
    }
    let mut empty = BTreeSet::new();
    if count == 0 {
        return empty;
    }
    let bit = |local: LocalId| bits[local.0].map(|bit: usize| (bit / BITS, 1 << (bit % BITS)));
    // The locals that may hold a value at the start of each reached block.
    let mut filled: Vec<Option<Box<[u64]>>> = vec![None; function.blocks.len()];
    let mut entry = vec![0; count.div_ceil(BITS)];
    for (word, mask) in (0..function.parameters).filter_map(|local| bit(LocalId(local))) {
        entry[word] |= mask;
    }
    filled[0] = Some(entry.into());
    let mut pending = VecDeque::from([0]);
    while let Some(index) = pending.pop_front() {
        let mut state = filled[index].clone().expect("queued blocks are reached");
        for instruction in &function.blocks[index].instructions {
            match instruction.kind {
                InstructionKind::Store { local, .. } => {
                    if let Some((word, mask)) = bit(local) {
                        state[word] |= mask;
                    }
                }
                InstructionKind::Release { local } => {
                    if let Some((word, mask)) = bit(local) {
                        state[word] &= !mask;
                    }
                }
                _ => {}
            }
        }
        for next in successors(&function.blocks[index].terminator) {
            let known = &mut filled[next.0];
            let changed = match known {
                None => {
                    *known = Some(state.clone());
                    true
                }
                Some(known) => known
                    .iter_mut()
                    .zip(&*state)
                    .fold(false, |changed, (was, new)| {
                        let before = *was;
                        *was |= new;
                        changed | (*was != before)
                    }),
            };
            if changed {
                pending.push_back(next.0);
            }
        }
    }
    for (block, state) in filled.into_iter().enumerate() {
        let Some(mut state) = state else { continue };
        for (index, instruction) in function.blocks[block].instructions.iter().enumerate() {
            match instruction.kind {
                InstructionKind::Store { local, .. } => {
                    if let Some((word, mask)) = bit(local) {
                        if state[word] & mask == 0 {
                            empty.insert(Position { block, index });
                        }
                        state[word] |= mask;
                    }
                }
                InstructionKind::Release { local } => {
                    if let Some((word, mask)) = bit(local) {
                        state[word] &= !mask;
                    }
                }
                _ => {}
            }
        }
    }
    empty
}

/// Verified MIR assigns each temporary once, so only uses are recorded.
struct Uses {
    temporaries: Vec<Vec<Position>>,
    /// Positions that assign or release each local, in order.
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
                    InstructionKind::Store { local, .. } | InstructionKind::Release { local } => {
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
        | InstructionKind::DropOwned { .. }
        | InstructionKind::Release { .. } => Vec::new(),
        InstructionKind::Store { value, .. }
        | InstructionKind::LoadRef {
            reference: value, ..
        }
        | InstructionKind::Unary { input: value, .. } => vec![*value],
        InstructionKind::StoreRef { reference, value } => vec![*reference, *value],
        InstructionKind::Binary { left, right, .. } => vec![*left, *right],
        InstructionKind::OwnedVector { args, .. }
        | InstructionKind::OwnedCollection { args, .. }
        | InstructionKind::Call { args, .. } => args.clone(),
    };
    values.into_iter().filter_map(temporary).collect()
}

/// Operands whose references an instruction takes over.
pub(crate) fn kept(instruction: &InstructionKind) -> Vec<TempId> {
    let values = match instruction {
        InstructionKind::Store { value, .. } | InstructionKind::StoreRef { value, .. } => {
            std::slice::from_ref(value)
        }
        InstructionKind::OwnedVector { op, args, .. } => match op {
            VectorOperation::Push => args,
            VectorOperation::Set => &args[1..],
            VectorOperation::Len
            | VectorOperation::Index
            | VectorOperation::Get
            | VectorOperation::Pop => &[],
        },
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
        Intrinsic::RecordSet
        | Intrinsic::VecSet
        | Intrinsic::StrVecSet
        | Intrinsic::TypedVecSet => References::Keeps(2),
        Intrinsic::OptionPayload
        | Intrinsic::ResultPayload
        | Intrinsic::ResultStr
        | Intrinsic::ResultError
        | Intrinsic::RecordGet
        | Intrinsic::StrVecIndex
        | Intrinsic::TypedVecIndex => References::Lends,
        Intrinsic::Println
        | Intrinsic::Eprintln
        | Intrinsic::Print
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
        | Intrinsic::ReadAll
        | Intrinsic::Args
        | Intrinsic::StrByteAt
        | Intrinsic::OwnStr
        | Intrinsic::OwnVector
        | Intrinsic::OwnCollection
        | Intrinsic::OwnAggregate
        | Intrinsic::OwnBits
        | Intrinsic::Write
        | Intrinsic::WriteBytes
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
        | Intrinsic::Index
        | Intrinsic::VecRead
        | Intrinsic::VecWrite => References::Borrows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use necrosis_ir::Program;

    fn counting(rite: &str) -> Counting {
        let program: Program = format!("mir 1\n{rite}end\n").parse().unwrap();
        Counting::new(
            &program.functions[0],
            &Placement::objects(&program.functions[0]),
        )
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
    fn a_released_local_lends_only_until_its_release() {
        let released = "rite 0 0 int 0:0:1
name main
locals str
temps str str int str int
block
  at 0:0:1 call 0 display 1
  at 0:0:1 store 0 %0
  at 0:0:1 load 1 0
  at 0:0:1 call 2 str_len %1
  at 0:0:1 load 3 0
  at 0:0:1 release 0
  at 0:0:1 call 4 str_len %3
  return %4
";
        let holdings = holdings(released);
        assert_eq!([holdings[1], holdings[3]], [Holding::Lent, until(0, 6)]);
    }

    #[test]
    fn a_store_after_every_path_released_the_local_is_into_an_empty_slot() {
        let looped = |body: &str| {
            let counting = counting(&format!(
                "rite 0 0 void 0:0:1
name main
locals str
temps str str
block
  jump 1
block
  at 0:0:1 call 0 display 1
  at 0:0:1 store 0 %0
{body}block
  at 0:0:1 release 0
  jump 1
"
            ));
            counting.stores_into_empty_slot(Position { block: 1, index: 1 })
        };
        assert!(looped("  at 0:0:1 call 1 display 2\n  jump 2\n"));
        assert!(!looped("  at 0:0:1 call 1 display 2\n  branch true 1 2\n"));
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
        let released = "temps str\nblock\n  at 0:0:1 load 0 0\n  at 0:0:1 release 0\n";
        let borrowed = "temps mut_str_ref\nblock\n  at 0:0:1 borrow_local 0 0\n";
        for (body, fills_slot) in [
            (read, false),
            (stored, true),
            (released, true),
            (borrowed, true),
        ] {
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
