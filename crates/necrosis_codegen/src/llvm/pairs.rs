//! Options in two slots: whether there is a value, and the bits of the value.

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
        _ => unreachable!("placed as a pair"),
    }
}

impl Emitter<'_> {
    pub(super) fn is_pair(&self, place: OwnerSlot) -> bool {
        let place = match place {
            OwnerSlot::Local(id) => self.placement.local(id),
            OwnerSlot::Temp(id) => self.placement.temporary(id),
            OwnerSlot::Through(_) => Place::Object,
        };
        place == Place::Pair
    }

    fn write_pair(&mut self, place: OwnerSlot, found: Operand, bits: Operand) {
        self.write_slot(place, found);
        let slot = self.slot(place);
        self.line(format_args!("  store i64 {bits}, ptr %bits{slot}, align 8"));
    }

    fn read_bits(&mut self, place: OwnerSlot) -> Operand {
        let slot = self.slot(place);
        self.register(format_args!("load i64, ptr %bits{slot}, align 8"))
    }

    fn copy_pair(&mut self, to: OwnerSlot, from: OwnerSlot) {
        let found = self.read_slot(from);
        let bits = self.read_bits(from);
        self.write_pair(to, found, bits);
    }

    fn find(
        &mut self,
        out: TempId,
        name: &'static str,
        mut args: Vec<Operand>,
    ) -> Result<(), CodegenError> {
        let place = OwnerSlot::Temp(out);
        let slot = self.slot(place);
        args.push(self.register(format_args!("ptrtoint ptr %bits{slot} to i64")));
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

    /// Emit an instruction that makes, moves or drops a pair.
    fn make_pair(&mut self, instruction: &InstructionKind) -> Result<(), CodegenError> {
        let zero = Operand::Immediate(0);
        match instruction {
            InstructionKind::Load { out, local } => {
                self.copy_pair(OwnerSlot::Temp(*out), OwnerSlot::Local(*local));
            }
            InstructionKind::Store {
                local,
                value: Value::Temp(id),
            } => self.copy_pair(OwnerSlot::Local(*local), OwnerSlot::Temp(*id)),
            InstructionKind::Release { local } => {
                self.write_pair(OwnerSlot::Local(*local), zero, zero);
            }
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
                match intrinsic {
                    Intrinsic::OptionNone => self.write_pair(place, zero, zero),
                    Intrinsic::OptionSome => {
                        self.write_pair(place, Operand::Immediate(1), values[0]);
                    }
                    _ => self.find(*out, reader(*intrinsic), values)?,
                }
            }
            _ => unreachable!("placed as a pair"),
        }
        Ok(())
    }

    /// Emit an instruction that works on a pair, or tell that it does not.
    pub(super) fn pair_instruction(
        &mut self,
        instruction: &InstructionKind,
    ) -> Result<bool, CodegenError> {
        let made = match instruction {
            InstructionKind::Store { local, .. } | InstructionKind::Release { local } => {
                Some(OwnerSlot::Local(LocalId(local.0)))
            }
            _ => definition(instruction).map(OwnerSlot::Temp),
        };
        if made.is_some_and(|place| self.is_pair(place)) {
            self.make_pair(instruction)?;
            return Ok(true);
        }
        let InstructionKind::Call {
            out: Some(out),
            callee: Callee::Intrinsic(intrinsic),
            args,
        } = instruction
        else {
            return Ok(false);
        };
        let Some(&Value::Temp(id)) = args.first() else {
            return Ok(false);
        };
        let pair = OwnerSlot::Temp(id);
        if !self.is_pair(pair) {
            return Ok(false);
        }
        let found = self.read_slot(pair);
        let value = if *intrinsic == Intrinsic::OptionIsSome {
            found
        } else {
            let bits = self.read_bits(pair);
            let result = self.function.temporaries[out.0];
            self.runtime("necrosis_rt_pair_payload", &[found, bits], Some(result))?[0]
        };
        self.write_slot(OwnerSlot::Temp(*out), value);
        Ok(true)
    }
}
