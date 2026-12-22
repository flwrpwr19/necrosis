//! Definite initialization and availability across control-flow joins.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::{definition, successors};
use crate::{Callee, Function, InstructionKind, Intrinsic, OwnerSlot, Terminator, Value};

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum BorrowSource {
    Frame,
    Parameter(usize),
    Record(usize),
    OpaqueRecord,
}

type BorrowSet = BTreeSet<BorrowSource>;
pub(super) type ReturnedBorrows = BTreeMap<usize, BTreeSet<usize>>;

#[derive(Clone)]
pub(super) struct Availability {
    pub(super) locals: Vec<bool>,
    pub(super) temporaries: Vec<bool>,
    borrows: Option<BorrowOrigins>,
}

#[derive(Clone)]
struct BorrowOrigins {
    locals: Vec<BorrowSet>,
    temporaries: Vec<BorrowSet>,
    // Allocation site and optional field index. A dynamic write may
    // initialize any field, so every projection also consults that entry.
    record_fields: BTreeMap<(usize, Option<i64>), BorrowSet>,
}

impl Availability {
    pub(super) fn frame_borrow(&self, value: Value) -> bool {
        self.loan_sources(value).contains(&BorrowSource::Frame)
    }

    pub(super) fn is_current_frame(&self, value: Value) -> bool {
        self.borrow_sources(value).is_some_and(|origins| {
            !origins.is_empty()
                && origins
                    .iter()
                    .all(|source| matches!(source, BorrowSource::Record(_)))
        })
    }

    fn borrow_sources(&self, value: Value) -> Option<&BorrowSet> {
        let Value::Temp(id) = value else { return None };
        self.borrows.as_ref()?.temporaries.get(id.0)
    }

    fn loan_sources(&self, value: Value) -> BorrowSet {
        self.projected_loan_sources(value, None)
    }

    fn projected_loan_sources(&self, value: Value, field: Option<i64>) -> BorrowSet {
        let mut loans = BorrowSet::new();
        let Some(sources) = self.borrow_sources(value) else {
            return loans;
        };
        for &source in sources {
            if let BorrowSource::Record(id) = source {
                let fields = &self.borrows.as_ref().unwrap().record_fields;
                if let Some(index) = field {
                    for origins in [fields.get(&(id, None)), fields.get(&(id, Some(index)))]
                        .into_iter()
                        .flatten()
                    {
                        loans.extend(origins);
                    }
                } else {
                    for (_, origins) in fields.range((id, None)..=(id, Some(i64::MAX))) {
                        loans.extend(origins);
                    }
                }
            } else if source != BorrowSource::OpaqueRecord {
                loans.insert(source);
            }
        }
        loans
    }

    fn initialize_record(&mut self, args: &[Value]) {
        let [record, index, value] = args else { return };
        let sources = self.loan_sources(*value);
        if sources.is_empty() {
            return;
        }
        let records = self.borrow_sources(*record).cloned().unwrap_or_default();
        for source in records {
            if let BorrowSource::Record(id) = source {
                self.borrows
                    .as_mut()
                    .unwrap()
                    .record_fields
                    .entry((id, field_index(*index)))
                    .or_default()
                    .extend(&sources);
            }
        }
    }

    pub(super) fn apply(
        &mut self,
        function: &Function,
        instruction: &InstructionKind,
        returned: &ReturnedBorrows,
    ) {
        match instruction {
            InstructionKind::TakeOwned { local, .. } | InstructionKind::Release { local } => {
                self.clear_owner(OwnerSlot::Local(*local));
            }
            InstructionKind::DropOwned { place } => self.clear_owner(*place),
            InstructionKind::Store { value, .. } | InstructionKind::StoreRef { value, .. } => {
                self.consume(function, *value);
            }
            InstructionKind::Call { callee, args, .. } => {
                if *callee == Callee::Intrinsic(Intrinsic::RecordSet) {
                    self.initialize_record(args);
                }
                for &argument in args {
                    self.consume(function, argument);
                }
            }
            _ => {}
        }
        if let InstructionKind::Store { local, value } = instruction {
            self.locals[local.0] = true;
            if function.locals[local.0].tracks_borrow_origin() {
                let sources = self.borrow_sources(*value).cloned().unwrap_or_default();
                self.borrows.as_mut().unwrap().locals[local.0] = sources;
            }
        }
        if let Some(out) = definition(instruction) {
            self.temporaries[out.0] = true;
            if function.temporaries[out.0].tracks_borrow_origin() {
                let mut sources = self.output_sources(instruction, returned);
                if function.temporaries[out.0] == crate::Scalar::LocalRecord
                    && matches!(
                        instruction,
                        InstructionKind::Call {
                            callee: Callee::Rite(_),
                            ..
                        }
                    )
                {
                    // Preserve the allocation boundary across joins even
                    // when the returned record carries no tracked loans.
                    sources.insert(BorrowSource::OpaqueRecord);
                }
                self.borrows.as_mut().unwrap().temporaries[out.0] = sources;
            }
        }
    }

    fn output_sources(
        &self,
        instruction: &InstructionKind,
        returned: &ReturnedBorrows,
    ) -> BorrowSet {
        match instruction {
            InstructionKind::BorrowLocal { .. } => BTreeSet::from([BorrowSource::Frame]),
            InstructionKind::Call {
                callee: Callee::Intrinsic(Intrinsic::RecordNew),
                out: Some(out),
                ..
            } => BTreeSet::from([BorrowSource::Record(out.0)]),
            InstructionKind::Call {
                callee: Callee::Intrinsic(Intrinsic::RecordGet),
                args,
                ..
            } => match args.as_slice() {
                [record, index] => self.projected_loan_sources(*record, field_index(*index)),
                _ => BorrowSet::new(),
            },
            InstructionKind::Load { local, .. } => self
                .borrows
                .as_ref()
                .unwrap()
                .locals
                .get(local.0)
                .cloned()
                .unwrap_or_default(),
            // Carry the returned loans without granting the caller permission
            // to initialize fields on the returned record.
            InstructionKind::Call {
                args,
                callee: Callee::Rite(target),
                ..
            } => returned
                .get(&target.0)
                .into_iter()
                .flatten()
                .filter_map(|&index| args.get(index))
                .flat_map(|&argument| self.loan_sources(argument))
                .collect(),
            _ => BTreeSet::new(),
        }
    }

    fn consume(&mut self, function: &Function, value: Value) {
        if let Value::Temp(id) = value {
            if function
                .temporaries
                .get(id.0)
                .is_some_and(|ty| ty.owned_value().is_some())
            {
                self.clear_owner(OwnerSlot::Temp(id));
            }
        }
    }

    fn clear_owner(&mut self, place: OwnerSlot) {
        let slot = match place {
            OwnerSlot::Local(id) => self.locals.get_mut(id.0),
            OwnerSlot::Temp(id) => self.temporaries.get_mut(id.0),
            OwnerSlot::Through(_) => None,
        };
        if let Some(slot) = slot {
            *slot = false;
        }
    }

    fn intersect(&mut self, other: &Self) -> bool {
        let mut changed = false;
        for (was, incoming) in self
            .locals
            .iter_mut()
            .chain(&mut self.temporaries)
            .zip(other.locals.iter().chain(&other.temporaries))
        {
            changed |= *was && !incoming;
            *was &= *incoming;
        }
        if let (Some(existing), Some(incoming)) = (&mut self.borrows, &other.borrows) {
            for (was, incoming) in existing
                .locals
                .iter_mut()
                .chain(&mut existing.temporaries)
                .zip(incoming.locals.iter().chain(&incoming.temporaries))
            {
                let before = was.len();
                was.extend(incoming);
                changed |= was.len() != before;
            }
            for (&id, incoming) in &incoming.record_fields {
                let fields = existing.record_fields.entry(id).or_default();
                let before = fields.len();
                fields.extend(incoming);
                changed |= fields.len() != before;
            }
        }
        changed
    }
}

fn field_index(value: Value) -> Option<i64> {
    match value {
        Value::Int(index) => Some(index),
        _ => None,
    }
}

/// The state at each reachable block's entry. A value must be available
/// from every predecessor. A borrow may come from any predecessor.
pub(super) fn entries(
    function: &Function,
    returned: &ReturnedBorrows,
) -> Vec<Option<Availability>> {
    let mut entries = vec![None; function.blocks.len()];
    entries[0] = Some(Availability {
        locals: (0..function.locals.len())
            .map(|index| index < function.parameters)
            .collect(),
        temporaries: vec![false; function.temporaries.len()],
        borrows: function
            .locals
            .iter()
            .chain(&function.temporaries)
            .any(|ty| ty.tracks_borrow_origin())
            .then(|| BorrowOrigins {
                locals: function
                    .locals
                    .iter()
                    .enumerate()
                    .map(|(index, ty)| {
                        if index < function.parameters && ty.tracks_borrow_origin() {
                            BTreeSet::from([BorrowSource::Parameter(index)])
                        } else {
                            BTreeSet::new()
                        }
                    })
                    .collect(),
                temporaries: vec![BTreeSet::new(); function.temporaries.len()],
                record_fields: BTreeMap::new(),
            }),
    });
    let mut pending = VecDeque::from([0]);
    while let Some(index) = pending.pop_front() {
        let mut after = entries[index]
            .as_ref()
            .expect("queued blocks are reachable")
            .clone();
        let block = &function.blocks[index];
        for instruction in &block.instructions {
            after.apply(function, &instruction.kind, returned);
        }
        for next in successors(&block.terminator) {
            match &mut entries[next.0] {
                Some(existing) => {
                    if existing.intersect(&after) {
                        pending.push_back(next.0);
                    }
                }
                slot @ None => {
                    *slot = Some(after.clone());
                    pending.push_back(next.0);
                }
            }
        }
    }
    entries
}

/// Compute which inputs each borrowed return can originate from. Each pass
/// adds possible inputs, including those returned through recursive calls.
pub(super) fn returned_borrows(functions: &[Function]) -> ReturnedBorrows {
    let mut returned = BTreeMap::new();
    let returning_ref: Vec<_> = functions
        .iter()
        .filter(|function| {
            function
                .return_type
                .is_some_and(crate::Scalar::tracks_borrow_origin)
        })
        .collect();
    loop {
        let mut changed = false;
        for function in &returning_ref {
            let mut inputs = BTreeSet::new();
            for (block, entry) in function.blocks.iter().zip(entries(function, &returned)) {
                let (Terminator::Return(Some(value)), Some(mut state)) =
                    (block.terminator.clone(), entry)
                else {
                    continue;
                };
                for instruction in &block.instructions {
                    state.apply(function, &instruction.kind, &returned);
                }
                inputs.extend(state.loan_sources(value).into_iter().filter_map(
                    |source| match source {
                        BorrowSource::Parameter(index) => Some(index),
                        BorrowSource::Frame
                        | BorrowSource::Record(_)
                        | BorrowSource::OpaqueRecord => None,
                    },
                ));
            }
            let known = returned
                .entry(function.symbol.0)
                .or_insert_with(BTreeSet::new);
            let before = known.len();
            known.extend(inputs);
            changed |= known.len() != before;
        }
        if !changed {
            return returned;
        }
    }
}
