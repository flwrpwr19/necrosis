//! Options and records in slots: whether there is a value, and the bits of the
//! number or of each field.

use necrosis_ir::{
    definition, Callee, InstructionKind, Intrinsic, LocalId, OwnerSlot, Scalar, TempId, Value,
    VectorOperation,
};

use super::{Emitter, Operand};
use crate::abi::Machine;
use crate::placement::Place;
use crate::CodegenError;

/// The function that puts the number in a slot and tells whether there is one.
fn reader(op: Intrinsic) -> &'static str {
    match op {
        Intrinsic::VecGet | Intrinsic::TypedVecGet => "necrosis_rt_vec_find",
        Intrinsic::VecPop | Intrinsic::TypedVecPop => "necrosis_rt_vec_take",
        Intrinsic::MapGet => "necrosis_rt_map_find",
        Intrinsic::QueuePop => "necrosis_rt_queue_take",
        Intrinsic::QueuePeek => "necrosis_rt_queue_first",
        _ => unreachable!("placed in slots"),
    }
}

impl Emitter<'_> {
    /// The slots of an option or a record that has no object.
    pub(super) fn parts(&self, place: OwnerSlot) -> Option<usize> {
        match place {
            OwnerSlot::Local(id) => self.placement.local(id),
            OwnerSlot::Temp(id) => self.placement.temporary(id),
            OwnerSlot::Through(_) => Place::Object,
        }
        .parts()
    }

    pub(super) fn write_part(&mut self, place: OwnerSlot, part: usize, bits: Operand) {
        let slot = self.slot(place);
        self.line(format_args!(
            "  store i64 {bits}, ptr %bits{slot}.{part}, align 8"
        ));
    }

    fn read_part(&mut self, place: OwnerSlot, part: usize) -> Operand {
        let slot = self.slot(place);
        self.register(format_args!("load i64, ptr %bits{slot}.{part}, align 8"))
    }

    fn clear(&mut self, place: OwnerSlot) {
        self.write_slot(place, Operand::Immediate(0));
        for part in 0..self.parts(place).unwrap_or(0) {
            self.write_part(place, part, Operand::Immediate(0));
        }
    }

    /// Connected places have the same slots.
    fn copy_parts(&mut self, to: OwnerSlot, from: OwnerSlot) {
        let found = self.read_slot(from);
        self.write_slot(to, found);
        for part in 0..self.parts(from).unwrap_or(0) {
            let bits = self.read_part(from, part);
            self.write_part(to, part, bits);
        }
    }

    fn find(
        &mut self,
        out: TempId,
        name: &'static str,
        mut args: Vec<Operand>,
    ) -> Result<(), CodegenError> {
        let place = OwnerSlot::Temp(out);
        let slot = self.slot(place);
        args.push(self.register(format_args!("ptrtoint ptr %bits{slot}.0 to i64")));
        let found = self.runtime(name, &args, Some(Scalar::Bool))?[0];
        self.write_slot(place, found);
        Ok(())
    }

    /// The payload of an owned collection, then the arguments.
    fn owner_arguments(
        &mut self,
        place: OwnerSlot,
        args: &[Value],
    ) -> Result<Vec<Operand>, CodegenError> {
        let owner = self.owner_handle(place);
        let payload = self.runtime("necrosis_rt_owner_payload", &[owner], Some(Scalar::Handle))?;
        Ok(payload
            .into_iter()
            .chain(args.iter().map(|&arg| self.value(arg)))
            .collect())
    }

    /// Emit an instruction that makes, moves or drops an option or a record in slots.
    fn make_parts(&mut self, instruction: &InstructionKind) -> Result<(), CodegenError> {
        match instruction {
            InstructionKind::Load { out, local } => {
                self.copy_parts(OwnerSlot::Temp(*out), OwnerSlot::Local(*local));
            }
            InstructionKind::Store {
                local,
                value: Value::Temp(id),
            } => self.copy_parts(OwnerSlot::Local(*local), OwnerSlot::Temp(*id)),
            InstructionKind::Release { local } => self.clear(OwnerSlot::Local(*local)),
            InstructionKind::OwnedVector {
                out: Some(out),
                place,
                op,
                args,
            } => {
                let args = self.owner_arguments(*place, args)?;
                let op = match op {
                    VectorOperation::Get => Intrinsic::VecGet,
                    _ => Intrinsic::VecPop,
                };
                self.find(*out, reader(op), args)?;
            }
            InstructionKind::OwnedCollection {
                out: Some(out),
                place,
                op,
                args,
            } => {
                let args = self.owner_arguments(*place, args)?;
                self.find(*out, reader(*op), args)?;
            }
            InstructionKind::Call {
                out: Some(out),
                callee: Callee::Intrinsic(intrinsic),
                args,
            } => {
                let values: Vec<_> = args.iter().map(|&arg| self.value(arg)).collect();
                let place = OwnerSlot::Temp(*out);
                let record = match args.first() {
                    Some(&Value::Temp(id)) => Some(OwnerSlot::Temp(id)),
                    _ => None,
                }
                .filter(|&record| self.parts(record).is_some());
                match (intrinsic, record) {
                    (Intrinsic::OptionNone, _) => self.clear(place),
                    (Intrinsic::RecordNew, _) => self.write_slot(place, Operand::Immediate(1)),
                    (Intrinsic::OptionSome, Some(record)) => self.copy_parts(place, record),
                    (Intrinsic::OptionPayload, Some(option)) => {
                        // This refuses an option without a value.
                        let found = self.read_slot(option);
                        let args = [found, Operand::Immediate(0)];
                        self.runtime("necrosis_rt_pair_payload", &args, Some(Scalar::Int))?;
                        self.copy_parts(place, option);
                    }
                    (Intrinsic::OptionSome, None) => {
                        self.write_slot(place, Operand::Immediate(1));
                        self.write_part(place, 0, values[0]);
                    }
                    _ => self.find(*out, reader(*intrinsic), values)?,
                }
            }
            _ => unreachable!("placed in slots"),
        }
        Ok(())
    }

    /// Emit an instruction that works on an option or a record in slots, or tell
    /// that it does not.
    pub(super) fn slot_instruction(
        &mut self,
        instruction: &InstructionKind,
    ) -> Result<bool, CodegenError> {
        let made = match instruction {
            InstructionKind::Store { local, .. } | InstructionKind::Release { local } => {
                Some(OwnerSlot::Local(LocalId(local.0)))
            }
            _ => definition(instruction).map(OwnerSlot::Temp),
        };
        if made.is_some_and(|place| self.parts(place).is_some()) {
            self.make_parts(instruction)?;
            return Ok(true);
        }
        let InstructionKind::Call {
            out,
            callee: Callee::Intrinsic(intrinsic),
            args,
        } = instruction
        else {
            return Ok(false);
        };
        let Some(&Value::Temp(id)) = args.first() else {
            return Ok(false);
        };
        let place = OwnerSlot::Temp(id);
        if self.parts(place).is_none() {
            return Ok(false);
        }
        let field = match args.get(1) {
            Some(&Value::Int(index)) => usize::try_from(index).expect("a field that exists"),
            _ => 0,
        };
        let Some(out) = *out else {
            // Only `RecordSet` has no result.
            let value = self.value(args[2]);
            self.write_part(place, field, value);
            return Ok(true);
        };
        let value = match intrinsic {
            Intrinsic::OptionIsSome => self.read_slot(place),
            Intrinsic::RecordGet => self.read_part(place, field),
            _ => {
                let found = self.read_slot(place);
                let bits = self.read_part(place, 0);
                let result = self.function.temporaries[out.0];
                self.runtime("necrosis_rt_pair_payload", &[found, bits], Some(result))?[0]
            }
        };
        self.write_slot(OwnerSlot::Temp(out), value);
        Ok(true)
    }
}
