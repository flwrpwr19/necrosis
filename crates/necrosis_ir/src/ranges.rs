//! Checks the bounds of vectors once before a loop instead of on each turn.
//!
//! A loop that counts from `start` to `end` gets a copy that checks nothing.
//! The blocks before it find out which of the two may run.

use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::Span;

use crate::optimize::{output, visit_inputs, visit_targets, visit_terminator};
use crate::verify::{definition, successors};
use crate::{
    Binary, Block, BlockId, Callee, Function, Instruction, InstructionKind, Intrinsic, LocalId,
    Program, Scalar, TempId, Terminator, Value,
};

/// The largest start, end, base and step. An index made of them cannot wrap.
const LIMIT: i64 = 1 << 30;

/// Give each innermost loop that only changes elements a copy without checks.
pub(crate) fn check_before_loops(program: &mut Program) {
    for function in &mut program.functions {
        for header in 1..function.blocks.len() {
            if let Some((counted, checks)) = plan(function, header) {
                counted.copy(function, checks);
            }
        }
    }
}

/// A loop whose counter grows by one on each turn, in its last block.
struct Counted {
    header: usize,
    /// All of its blocks, with the header.
    blocks: BTreeSet<usize>,
    /// Blocks outside of the loop that go to its header.
    entries: Vec<usize>,
    counter: LocalId,
    end: Value,
    /// The place of each temporary that the loop defines.
    defined: BTreeMap<usize, (usize, usize)>,
    /// Where the counter gets its next value.
    next: (usize, usize),
}

/// The index `base + counter * step`.
#[derive(Clone, Copy)]
struct Index {
    base: Value,
    step: Value,
}

/// The blocks that decide which copy runs, and the accesses that they check.
struct Checks {
    blocks: Vec<Block>,
    accesses: Vec<(usize, usize)>,
}

fn plan(function: &mut Function, header: usize) -> Option<(Counted, Checks)> {
    let counted = Counted::find(function, header)?;
    let mut checker = Checker::new(function, &counted)?;
    checker.find_accesses();
    let accesses = std::mem::take(&mut checker.accesses);
    if accesses.is_empty() {
        return None;
    }
    let (blocks, temporaries) = (checker.finish(), checker.temporaries);
    function.temporaries = temporaries;
    Some((counted, Checks { blocks, accesses }))
}

impl Counted {
    fn find(function: &mut Function, header: usize) -> Option<Self> {
        let (counter, end) = condition(function, header)?;
        let mut predecessors = vec![Vec::new(); function.blocks.len()];
        for (index, block) in function.blocks.iter().enumerate() {
            for to in successors(&block.terminator) {
                predecessors[to.0].push(index);
            }
        }
        let mut entries = Vec::new();
        let mut inner = None;
        for &from in &predecessors[header] {
            // Without the header, only a block of the loop is out of reach of
            // the entry.
            let before = reaching(&predecessors, from, header);
            if before.contains(&0) {
                entries.push(from);
            } else if inner.replace((from, before)).is_some() {
                return None;
            }
        }
        let (last, blocks) = inner?;
        if !is_innermost(function, &blocks, header) {
            return None;
        }
        let mut defined = BTreeMap::new();
        for &block in &blocks {
            for (index, instruction) in function.blocks[block].instructions.iter().enumerate() {
                if let Some(out) = definition(&instruction.kind) {
                    defined.insert(out.0, (block, index));
                }
            }
        }
        if is_used_outside(function, &blocks, &defined) {
            return None;
        }
        let next = next(function, &blocks, last, counter, &defined)?;
        Some(Self {
            header,
            blocks,
            entries,
            counter,
            end,
            defined,
            next,
        })
    }

    /// Append the copy of the loop and the blocks before it.
    fn copy(&self, function: &mut Function, checks: Checks) {
        let checks_start = function.blocks.len();
        for &entry in &self.entries {
            visit_targets(&mut function.blocks[entry].terminator, |target| {
                if target.0 == self.header {
                    target.0 = checks_start;
                }
            });
        }
        let copy_start = checks_start + checks.blocks.len();
        let places: BTreeMap<_, _> = self
            .blocks
            .iter()
            .enumerate()
            .map(|(index, &block)| (block, copy_start + index))
            .collect();
        function.blocks.extend(checks.blocks);
        let last = &mut function.blocks[copy_start - 1].terminator;
        visit_targets(last, |target| {
            if target.0 == copy_start {
                target.0 = places[&self.header];
            }
        });
        let mut temporaries = BTreeMap::new();
        for &old in self.defined.keys() {
            temporaries.insert(old, function.temporaries.len());
            function.temporaries.push(function.temporaries[old]);
        }
        let rename = |value: &mut Value| {
            if let Value::Temp(id) = value {
                id.0 = temporaries.get(&id.0).copied().unwrap_or(id.0);
            }
        };
        for &block in &self.blocks {
            let mut copy = function.blocks[block].clone();
            for (index, instruction) in copy.instructions.iter_mut().enumerate() {
                visit_inputs(&mut instruction.kind, rename);
                if let Some(out) = output(&mut instruction.kind) {
                    out.0 = temporaries[&out.0];
                }
                if checks.accesses.contains(&(block, index)) {
                    trust(&mut instruction.kind);
                }
            }
            visit_terminator(&mut copy.terminator, rename);
            visit_targets(&mut copy.terminator, |target| {
                target.0 = places.get(&target.0).copied().unwrap_or(target.0);
            });
            function.blocks.push(copy);
        }
    }
}

/// The counter and the end of a loop with this header.
fn condition(function: &Function, header: usize) -> Option<(LocalId, Value)> {
    let block = &function.blocks[header];
    let Terminator::Branch {
        condition: Value::Temp(condition),
        ..
    } = block.terminator
    else {
        return None;
    };
    let made = |id: TempId| {
        let mut kinds = block
            .instructions
            .iter()
            .map(|instruction| &instruction.kind);
        kinds.find(|kind| definition(kind) == Some(id))
    };
    let Some(&InstructionKind::Binary {
        op: Binary::Lt,
        left: Value::Temp(left),
        right,
        ..
    }) = made(condition)
    else {
        return None;
    };
    match made(left) {
        Some(&InstructionKind::Load { local, .. }) if function.locals[local.0] == Scalar::Int => {
            Some((local, right))
        }
        _ => None,
    }
}

/// The blocks from which `from` can be reached without `header`, and both.
fn reaching(predecessors: &[Vec<usize>], from: usize, header: usize) -> BTreeSet<usize> {
    let mut found = BTreeSet::from([header]);
    let mut pending = vec![from];
    while let Some(block) = pending.pop() {
        if found.insert(block) {
            pending.extend(&predecessors[block]);
        }
    }
    found
}

/// Whether only the header can come after itself, and the branch of the header
/// that is taken at the end leaves the loop.
fn is_innermost(function: &Function, blocks: &BTreeSet<usize>, header: usize) -> bool {
    let Terminator::Branch { yes, no, .. } = function.blocks[header].terminator else {
        return false;
    };
    if !blocks.contains(&yes.0) || blocks.contains(&no.0) {
        return false;
    }
    let mut waiting: BTreeMap<usize, usize> = BTreeMap::new();
    let inside = |block: usize| {
        successors(&function.blocks[block].terminator)
            .map(|to| to.0)
            .filter(|to| *to != header && blocks.contains(to))
    };
    for &block in blocks {
        for to in inside(block) {
            *waiting.entry(to).or_default() += 1;
        }
    }
    let mut pending = vec![header];
    let mut ordered = 0;
    while let Some(block) = pending.pop() {
        ordered += 1;
        for to in inside(block) {
            let count = waiting.get_mut(&to).expect("counted above");
            *count -= 1;
            if *count == 0 {
                pending.push(to);
            }
        }
    }
    ordered == blocks.len()
}

fn is_used_outside(
    function: &mut Function,
    blocks: &BTreeSet<usize>,
    defined: &BTreeMap<usize, (usize, usize)>,
) -> bool {
    let mut used = false;
    let mut visit = |value: &mut Value| {
        used |= matches!(value, Value::Temp(id) if defined.contains_key(&id.0));
    };
    for (index, block) in function.blocks.iter_mut().enumerate() {
        if !blocks.contains(&index) {
            for instruction in &mut block.instructions {
                visit_inputs(&mut instruction.kind, &mut visit);
            }
            visit_terminator(&mut block.terminator, &mut visit);
        }
    }
    used
}

/// Where the last block adds one to the counter, if nothing else stores to it.
fn next(
    function: &Function,
    blocks: &BTreeSet<usize>,
    last: usize,
    counter: LocalId,
    defined: &BTreeMap<usize, (usize, usize)>,
) -> Option<(usize, usize)> {
    let mut stores = blocks.iter().flat_map(|&block| {
        let instructions = function.blocks[block].instructions.iter().enumerate();
        instructions.filter_map(move |(index, instruction)| match instruction.kind {
            InstructionKind::Store { local, value } if local == counter => {
                Some(((block, index), value))
            }
            _ => None,
        })
    });
    let (place, Value::Temp(sum)) = stores.next()? else {
        return None;
    };
    if stores.next().is_some() || place.0 != last {
        return None;
    }
    let made = |id: TempId| {
        let &(block, index) = defined.get(&id.0)?;
        Some(&function.blocks[block].instructions[index].kind)
    };
    let &InstructionKind::Binary {
        op: Binary::Add,
        left: Value::Temp(left),
        right: Value::Int(1),
        ..
    } = made(sum)?
    else {
        return None;
    };
    matches!(made(left)?, InstructionKind::Load { local, .. } if *local == counter).then_some(place)
}

/// Turn an access into the one that checks nothing.
fn trust(kind: &mut InstructionKind) {
    if let InstructionKind::Call {
        callee: Callee::Intrinsic(intrinsic),
        ..
    } = kind
    {
        *intrinsic = match intrinsic {
            Intrinsic::Index | Intrinsic::TypedVecIndex => Intrinsic::VecRead,
            _ => Intrinsic::VecWrite,
        };
    }
}

/// Makes the blocks before a loop.
struct Checker<'a> {
    function: &'a Function,
    counted: &'a Counted,
    /// Locals that the loop stores to or releases.
    changed: BTreeSet<usize>,
    /// Whether the loop may change what a reference points at.
    changes_borrowed: bool,
    temporaries: Vec<Scalar>,
    blocks: Vec<Block>,
    /// What the blocks have computed or tested, with the result.
    known: Vec<(InstructionKind, Value)>,
    /// Lengths of vectors, by the instruction that reads the vector.
    lengths: Vec<(InstructionKind, Value)>,
    first: Value,
    last: Value,
    accesses: Vec<(usize, usize)>,
    span: Span,
}

impl<'a> Checker<'a> {
    /// Starts with the tests of the range itself.
    fn new(function: &'a Function, counted: &'a Counted) -> Option<Self> {
        let mut changed = BTreeSet::new();
        for &block in &counted.blocks {
            for instruction in &function.blocks[block].instructions {
                match &instruction.kind {
                    InstructionKind::Store { local, .. } | InstructionKind::Release { local } => {
                        changed.insert(local.0);
                    }
                    kind if keeps_lengths(kind) => {}
                    _ => return None,
                }
            }
        }
        let all = function.blocks.iter().flat_map(|block| &block.instructions);
        let changes_borrowed = all.into_iter().any(|instruction| {
            matches!(instruction.kind, InstructionKind::BorrowLocal { local, .. }
                if changed.contains(&local.0))
        });
        let span = function.blocks[counted.header].instructions[0].span;
        let mut checker = Self {
            function,
            counted,
            changed,
            changes_borrowed,
            temporaries: function.temporaries.clone(),
            blocks: vec![Block {
                instructions: Vec::new(),
                terminator: Terminator::Return(None),
            }],
            known: Vec::new(),
            lengths: Vec::new(),
            first: Value::Int(0),
            last: Value::Int(0),
            accesses: Vec::new(),
            span,
        };
        let end = checker.fixed(counted.end)?;
        checker.first = checker.compute(InstructionKind::Load {
            out: TempId(0),
            local: counted.counter,
        });
        checker.last = checker.binary(Binary::Sub, end, Value::Int(1));
        checker.require(Binary::Lt, checker.first, end);
        checker.require(Binary::Ge, checker.first, Value::Int(-LIMIT));
        checker.require(Binary::Le, end, Value::Int(LIMIT));
        Some(checker)
    }

    /// Test the first and last index of each access that has both.
    fn find_accesses(&mut self) {
        for &block in &self.counted.blocks {
            // The header also runs with the counter at the end.
            if block == self.counted.header {
                continue;
            }
            let instructions = &self.function.blocks[block].instructions;
            for (index, instruction) in instructions.iter().enumerate() {
                if let Some((vector, position)) = access(self.function, &instruction.kind) {
                    if self.check(vector, position).is_some() {
                        self.accesses.push((block, index));
                    }
                }
            }
        }
    }

    fn check(&mut self, vector: Value, position: Value) -> Option<()> {
        // Look at both before anything is emitted for one of them.
        let read = self.vector(vector)?;
        let Index { base, step } = self.index(position)?;
        let small =
            |value: Value| !matches!(value, Value::Int(n) if !(-LIMIT..=LIMIT).contains(&n));
        if !small(base) || !small(step) {
            return None;
        }
        for value in [base, step] {
            self.require(Binary::Ge, value, Value::Int(-LIMIT));
            self.require(Binary::Le, value, Value::Int(LIMIT));
        }
        let ends = [self.first, self.last].map(|counter| {
            let distance = self.binary(Binary::Mul, counter, step);
            self.binary(Binary::Add, base, distance)
        });
        let (lowest, highest) = match step {
            Value::Int(0..) => (&ends[..1], &ends[1..]),
            Value::Int(_) => (&ends[1..], &ends[..1]),
            _ => (&ends[..], &ends[..]),
        };
        for &index in lowest {
            self.require(Binary::Ge, index, Value::Int(0));
        }
        let length = self.length(vector, read);
        for &index in highest {
            self.require(Binary::Lt, index, length);
        }
        Some(())
    }

    /// The instruction that defines a temporary in the loop, and its place.
    fn made(&self, id: TempId) -> Option<((usize, usize), InstructionKind)> {
        let &(block, index) = self.counted.defined.get(&id.0)?;
        let instruction = &self.function.blocks[block].instructions[index];
        Some(((block, index), instruction.kind.clone()))
    }

    /// How to read a vector that is the same on each turn. A vector from
    /// before the loop is read already.
    fn vector(&mut self, vector: Value) -> Option<Read> {
        let Value::Temp(id) = vector else { return None };
        match self.made(id) {
            None => Some(Read::Before),
            Some((_, ref kind @ InstructionKind::Load { local, .. })) => {
                (!self.changed.contains(&local.0)).then(|| Read::Again(kind.clone()))
            }
            Some((_, InstructionKind::LoadRef { out, reference })) if !self.changes_borrowed => {
                let reference = self.fixed(reference)?;
                Some(Read::Again(InstructionKind::LoadRef { out, reference }))
            }
            Some(_) => None,
        }
    }

    /// The length of a vector. The vector is read again in the block that
    /// needs it, because a counted temporary of two blocks lives too long.
    fn length(&mut self, vector: Value, read: Read) -> Value {
        let key = match read.clone() {
            Read::Before => InstructionKind::Store {
                local: LocalId(0),
                value: vector,
            },
            Read::Again(mut kind) => {
                *output(&mut kind).expect("a read has a result") = TempId(0);
                kind
            }
        };
        if let Some((_, length)) = self.lengths.iter().find(|(known, _)| *known == key) {
            return *length;
        }
        let Value::Temp(id) = vector else {
            unreachable!("a vector is a temporary");
        };
        let tissue = self.temporaries[id.0];
        let vector = match read {
            Read::Before => vector,
            Read::Again(kind) => self.emit(kind, tissue),
        };
        let length = if tissue == Scalar::Handle {
            Intrinsic::Len
        } else {
            Intrinsic::TypedVecLen
        };
        let length = self.emit(
            InstructionKind::Call {
                out: Some(TempId(0)),
                callee: Callee::Intrinsic(length),
                args: vec![vector],
            },
            Scalar::Int,
        );
        self.lengths.push((key, length));
        length
    }

    /// A value that is the same on each turn, for use before the loop.
    fn fixed(&mut self, value: Value) -> Option<Value> {
        let Value::Temp(id) = value else {
            return Some(value);
        };
        let Some((_, mut kind)) = self.made(id) else {
            return Some(value);
        };
        match &mut kind {
            InstructionKind::Load { local, .. } if !self.changed.contains(&local.0) => {}
            InstructionKind::LoadRef { reference, .. } if !self.changes_borrowed => {
                *reference = self.fixed(*reference)?;
            }
            InstructionKind::Binary {
                op: op @ (Binary::Add | Binary::Sub | Binary::Mul),
                left,
                right,
                ..
            } if self.function.temporaries[id.0] == Scalar::Int => {
                let (left, right) = (self.fixed(*left)?, self.fixed(*right)?);
                return Some(self.binary(*op, left, right));
            }
            _ => return None,
        }
        let tissue = self.function.temporaries[id.0];
        // A reference to a local of this rite is not counted, and neither is a
        // number: both may be used in all of the blocks.
        if tissue.is_counted() {
            return None;
        }
        Some(self.compute_as(kind, tissue))
    }

    /// Take an index apart. Its parts may wrap: the sum is still the index in
    /// the numbers of 64 bits, and the tests keep the sum itself from it.
    fn index(&mut self, value: Value) -> Option<Index> {
        if let Some(base) = self.fixed(value) {
            let step = Value::Int(0);
            return Some(Index { base, step });
        }
        let Value::Temp(id) = value else { return None };
        match self.made(id)? {
            (place, InstructionKind::Load { local, .. }) if local == self.counted.counter => {
                let next = self.counted.next;
                (place.0 != next.0 || place.1 < next.1).then_some(Index {
                    base: Value::Int(0),
                    step: Value::Int(1),
                })
            }
            (
                _,
                InstructionKind::Binary {
                    op, left, right, ..
                },
            ) => {
                let (left, right) = (self.index(left)?, self.index(right)?);
                match op {
                    Binary::Add | Binary::Sub => Some(Index {
                        base: self.binary(op, left.base, right.base),
                        step: self.binary(op, left.step, right.step),
                    }),
                    Binary::Mul => {
                        let (index, factor) = match (left.step, right.step) {
                            (_, Value::Int(0)) => (left, right.base),
                            (Value::Int(0), _) => (right, left.base),
                            _ => return None,
                        };
                        Some(Index {
                            base: self.binary(op, index.base, factor),
                            step: self.binary(op, index.step, factor),
                        })
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn binary(&mut self, op: Binary, left: Value, right: Value) -> Value {
        match (op, left, right) {
            (Binary::Add, Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_add(b)),
            (Binary::Sub, Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_sub(b)),
            (Binary::Mul, Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_mul(b)),
            (Binary::Mul, _, Value::Int(0)) | (Binary::Mul, Value::Int(0), _) => Value::Int(0),
            (Binary::Add | Binary::Sub, value, Value::Int(0))
            | (Binary::Add, Value::Int(0), value)
            | (Binary::Mul, value, Value::Int(1))
            | (Binary::Mul, Value::Int(1), value) => value,
            _ => self.compute(InstructionKind::Binary {
                out: TempId(0),
                op,
                left,
                right,
            }),
        }
    }

    fn compute(&mut self, kind: InstructionKind) -> Value {
        self.compute_as(kind, Scalar::Int)
    }

    /// Emit an instruction, unless its result is there already.
    fn compute_as(&mut self, mut kind: InstructionKind, tissue: Scalar) -> Value {
        *output(&mut kind).expect("a computation has a result") = TempId(0);
        if let Some((_, value)) = self.known.iter().find(|(known, _)| *known == kind) {
            return *value;
        }
        let value = self.emit(kind.clone(), tissue);
        self.known.push((kind, value));
        value
    }

    fn emit(&mut self, mut kind: InstructionKind, tissue: Scalar) -> Value {
        let id = TempId(self.temporaries.len());
        self.temporaries.push(tissue);
        *output(&mut kind).expect("a computation has a result") = id;
        let span = self.span;
        let block = self.blocks.last_mut().expect("starts with a block");
        block.instructions.push(Instruction { span, kind });
        Value::Temp(id)
    }

    /// Go on to the next block if the comparison holds, and to the loop with
    /// its checks if not.
    fn require(&mut self, op: Binary, left: Value, right: Value) {
        if let (Value::Int(left), Value::Int(right)) = (left, right) {
            let holds = match op {
                Binary::Lt => left < right,
                Binary::Le => left <= right,
                _ => left >= right,
            };
            if holds {
                return;
            }
        }
        let kind = InstructionKind::Binary {
            out: TempId(0),
            op,
            left,
            right,
        };
        if self.known.iter().any(|(known, _)| *known == kind) {
            return;
        }
        let condition = self.compute_as(kind, Scalar::Bool);
        let next = self.function.blocks.len() + self.blocks.len();
        let block = self.blocks.last_mut().expect("starts with a block");
        block.terminator = Terminator::Branch {
            condition,
            yes: BlockId(next),
            no: BlockId(self.counted.header),
        };
        self.blocks.push(Block {
            instructions: Vec::new(),
            terminator: Terminator::Return(None),
        });
    }

    /// The blocks, where the last one goes to the block after them.
    fn finish(&mut self) -> Vec<Block> {
        let mut blocks = std::mem::take(&mut self.blocks);
        let after = BlockId(self.function.blocks.len() + blocks.len());
        let last = blocks.last_mut().expect("starts with a block");
        last.terminator = Terminator::Jump(after);
        blocks
    }
}

/// Whether an instruction changes no length of a vector, and nothing that a
/// reference points at.
fn keeps_lengths(kind: &InstructionKind) -> bool {
    match kind {
        InstructionKind::String { .. }
        | InstructionKind::Load { .. }
        | InstructionKind::LoadRef { .. }
        | InstructionKind::Unary { .. }
        | InstructionKind::Binary { .. } => true,
        InstructionKind::Call {
            callee: Callee::Intrinsic(intrinsic),
            ..
        } => !matches!(
            intrinsic,
            Intrinsic::VecPush
                | Intrinsic::VecPop
                | Intrinsic::StrVecPush
                | Intrinsic::StrVecPop
                | Intrinsic::TypedVecPush
                | Intrinsic::TypedVecPop
                | Intrinsic::ReadBytes
        ),
        _ => false,
    }
}

/// How to have a vector before the loop.
#[derive(Clone)]
enum Read {
    /// It was read before the loop.
    Before,
    /// This instruction of the loop reads the same vector there.
    Again(InstructionKind),
}

/// The vector and index of a checked access to elements that are not counted.
fn access(function: &Function, kind: &InstructionKind) -> Option<(Value, Value)> {
    let InstructionKind::Call {
        callee:
            Callee::Intrinsic(
                Intrinsic::Index
                | Intrinsic::VecSet
                | Intrinsic::TypedVecIndex
                | Intrinsic::TypedVecSet,
            ),
        args,
        ..
    } = kind
    else {
        return None;
    };
    let &[vector @ Value::Temp(id), index, ..] = args.as_slice() else {
        return None;
    };
    let plain = match function.temporaries.get(id.0)? {
        Scalar::Handle => true,
        Scalar::Vector(element) => !element.tissue().is_counted(),
        _ => false,
    };
    plain.then_some((vector, index))
}
