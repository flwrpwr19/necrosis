//! Shared MIR lowering and native runtime calls for both object emitters.

use necrosis_ir::{
    definition, inputs, scalar, slot_tissue, Binary, Callee, Function, InstructionKind, Intrinsic,
    LocalId, OwnerSlot, Scalar, TempId, Terminator, Unary, Value as MirValue, VectorOperation,
};
use necrosis_resolve::SymbolId;

use crate::counting::{kept, references, Counting, Holding, Position, References};
use crate::{CBinding, CLinkage, CodegenError};
use necrosis_diags::FileId;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Visibility {
    Local,
    Hidden,
    Import,
    Export,
}

pub(crate) fn symbol(
    function: &Function,
    entry: SymbolId,
    bindings: &[CBinding<'_>],
    file: Option<FileId>,
) -> (String, Visibility) {
    let other_file = file.is_some_and(|file| file != function.span.file);
    if let Some(binding) = bindings
        .iter()
        .find(|binding| binding.rite == function.symbol)
    {
        let linkage = if other_file || binding.linkage == CLinkage::Import {
            Visibility::Import
        } else {
            Visibility::Export
        };
        return (binding.name.into(), linkage);
    }
    if function.symbol == entry {
        let linkage = if other_file {
            Visibility::Import
        } else {
            Visibility::Export
        };
        return ("necrosis_entry".into(), linkage);
    }
    let linkage = match file {
        Some(_) if other_file => Visibility::Import,
        Some(_) => Visibility::Hidden,
        None => Visibility::Local,
    };
    (format!("necrosis_rite_{}", function.symbol.0), linkage)
}

fn file_rite(intrinsic: Intrinsic) -> &'static str {
    match intrinsic {
        Intrinsic::Write => "necrosis_rt_write",
        Intrinsic::WriteBytes => "necrosis_rt_write_bytes",
        _ => "necrosis_rt_read_bytes",
    }
}

/// Access to an element that a check before its loop covers.
fn unchecked_access(intrinsic: Intrinsic) -> &'static str {
    if intrinsic == Intrinsic::VecWrite {
        "necrosis_rt_vec_write"
    } else {
        "necrosis_rt_vec_read"
    }
}

/// Only a counted value has to be released when another takes its place.
fn vector_set(vector: Scalar) -> &'static str {
    let element = vector.vector_element().expect("verified vector");
    if element.is_counted() {
        "necrosis_rt_vec_set"
    } else {
        "necrosis_rt_vec_put"
    }
}

/// Only our own backend builds these, and `support::check` refuses them before this.
fn no_code(intrinsic: Intrinsic) -> CodegenError {
    CodegenError::Backend(format!("{intrinsic:?} has no code"))
}

fn text_runtime(intrinsic: Intrinsic, tissue: Scalar) -> &'static str {
    match (intrinsic, tissue) {
        (Intrinsic::Println, Scalar::Int) => "necrosis_rt_print_int",
        (Intrinsic::Println, Scalar::Float) => "necrosis_rt_print_float",
        (Intrinsic::Println, Scalar::Char) => "necrosis_rt_print_char",
        (Intrinsic::Println, Scalar::Bool) => "necrosis_rt_print_bool",
        (Intrinsic::Println, Scalar::Str) => "necrosis_rt_print_str",
        (Intrinsic::Display, Scalar::Int) => "necrosis_rt_display_int",
        (Intrinsic::Display, Scalar::Float) => "necrosis_rt_display_float",
        (Intrinsic::Display, Scalar::Char) => "necrosis_rt_display_char",
        (Intrinsic::Display, Scalar::Bool) => "necrosis_rt_display_bool",
        (Intrinsic::Display, Scalar::Str) => "necrosis_rt_display_str",
        _ => unreachable!("MIR verified intrinsic types"),
    }
}

/// Layout of the object header in `runtime.c`, needed for string literals.
pub(crate) const HEADER_SIZE: u8 = 16;
pub(crate) const IMMORTAL_COUNT: u32 = 0x8000_0000;
pub(crate) const STRING_KIND: u16 = 1;

/// Emits one rite. Rites borrow their arguments and return a new reference.
/// `Counting` says which slots hold a reference of their own; those start empty.
pub(crate) trait Machine {
    type Value: Copy;

    fn function(&self) -> &Function;
    fn counting(&self) -> &Counting;
    fn checked_arithmetic(&self) -> bool;
    fn constant(&mut self, value: i64) -> Self::Value;
    fn read_slot(&mut self, place: OwnerSlot) -> Self::Value;
    fn write_slot(&mut self, place: OwnerSlot, value: Self::Value);
    fn address_local(&mut self, local: LocalId) -> Self::Value;
    /// Address of the array described by `cleanup_slots`.
    fn address_cleanup_slots(&mut self) -> Self::Value;
    fn load_ref(&mut self, address: Self::Value, tissue: Scalar) -> Self::Value;
    fn store_ref(&mut self, address: Self::Value, value: Self::Value);
    fn string(&mut self, value: &str) -> Result<Self::Value, CodegenError>;
    fn call_rite(
        &mut self,
        symbol: SymbolId,
        args: &[Self::Value],
    ) -> Result<Vec<Self::Value>, CodegenError>;
    fn runtime(
        &mut self,
        name: &'static str,
        args: &[Self::Value],
        result: Option<Scalar>,
    ) -> Result<Vec<Self::Value>, CodegenError>;
    fn integer_binary(&mut self, op: Binary, left: Self::Value, right: Self::Value) -> Self::Value;

    /// Operands and results are the bits of floats, and a comparison gives a boolean.
    fn float_binary(
        &mut self,
        op: Binary,
        left: Self::Value,
        right: Self::Value,
    ) -> Result<Self::Value, CodegenError> {
        let (runtime, result) = match op {
            Binary::Add => ("necrosis_rt_float_add", Scalar::Float),
            Binary::Sub => ("necrosis_rt_float_sub", Scalar::Float),
            Binary::Mul => ("necrosis_rt_float_mul", Scalar::Float),
            Binary::Div => ("necrosis_rt_float_div", Scalar::Float),
            Binary::Rem => ("necrosis_rt_float_rem", Scalar::Float),
            Binary::Eq => ("necrosis_rt_float_eq", Scalar::Bool),
            Binary::Ne => ("necrosis_rt_float_ne", Scalar::Bool),
            Binary::Lt => ("necrosis_rt_float_lt", Scalar::Bool),
            Binary::Le => ("necrosis_rt_float_le", Scalar::Bool),
            Binary::Gt => ("necrosis_rt_float_gt", Scalar::Bool),
            Binary::Ge => ("necrosis_rt_float_ge", Scalar::Bool),
            Binary::BitAnd | Binary::BitOr | Binary::BitXor | Binary::Shl | Binary::Shr => {
                unreachable!("bit operators take integers")
            }
        };
        Ok(self.runtime(runtime, &[left, right], Some(result))?[0])
    }

    /// Emit an instruction whose values this emitter keeps in places of its own,
    /// or tell that it is an ordinary one.
    fn special(&mut self, _: &InstructionKind) -> Result<bool, CodegenError> {
        Ok(false)
    }

    fn float_neg(&mut self, input: Self::Value) -> Result<Self::Value, CodegenError> {
        Ok(self.runtime("necrosis_rt_float_neg", &[input], Some(Scalar::Float))?[0])
    }

    fn value(&mut self, value: MirValue) -> Self::Value {
        match value {
            MirValue::Int(value) => self.constant(value),
            MirValue::Float(bits) => self.constant(i64::from_ne_bytes(bits.to_ne_bytes())),
            MirValue::Char(value) => self.constant(i64::from(u32::from(value))),
            MirValue::Bool(value) => self.constant(i64::from(value)),
            MirValue::Temp(id) => self.read_slot(OwnerSlot::Temp(id)),
        }
    }

    fn unary(&mut self, op: Unary, input: MirValue) -> Result<Self::Value, CodegenError> {
        let tissue = self.scalar(input);
        let input = self.value(input);
        match op {
            Unary::Neg if tissue == Scalar::Float => self.float_neg(input),
            Unary::Neg => {
                let zero = self.constant(0);
                self.binary(Binary::Sub, zero, input)
            }
            Unary::Not => {
                let zero = self.constant(0);
                Ok(self.integer_binary(Binary::Eq, input, zero))
            }
            // `support::check` comes first.
            Unary::ToFloat | Unary::ToInt => {
                Err(CodegenError::Backend(format!("{op:?} has no code")))
            }
        }
    }

    fn binary_operand(
        &mut self,
        op: Binary,
        left: MirValue,
        right: MirValue,
    ) -> Result<Self::Value, CodegenError> {
        let tissue = self.scalar(left);
        let left = self.value(left);
        let right = self.value(right);
        if tissue == Scalar::Float {
            return self.float_binary(op, left, right);
        }
        if tissue == Scalar::Str {
            if op == Binary::Eq {
                return Ok(self.runtime(
                    "necrosis_rt_str_equal",
                    &[left, right],
                    Some(Scalar::Bool),
                )?[0]);
            }
            let (runtime, op) = match op {
                Binary::Ne => ("necrosis_rt_str_equal", Binary::Eq),
                _ => ("necrosis_rt_str_compare", op),
            };
            let result = self.runtime(runtime, &[left, right], Some(Scalar::Int))?[0];
            let zero = self.constant(0);
            return Ok(self.integer_binary(op, result, zero));
        }
        self.binary(op, left, right)
    }

    fn binary(
        &mut self,
        op: Binary,
        left: Self::Value,
        right: Self::Value,
    ) -> Result<Self::Value, CodegenError> {
        let checked = self.checked_arithmetic();
        let name = match op {
            Binary::Add if checked => "necrosis_rt_add",
            Binary::Sub if checked => "necrosis_rt_sub",
            Binary::Mul if checked => "necrosis_rt_mul",
            Binary::Div if checked => "necrosis_rt_div",
            Binary::Div => "necrosis_rt_div_wrapping",
            Binary::Rem => "necrosis_rt_rem",
            _ => return Ok(self.integer_binary(op, left, right)),
        };
        Ok(self.runtime(name, &[left, right], Some(Scalar::Int))?[0])
    }

    fn slot_tissue(&self, place: OwnerSlot) -> Scalar {
        slot_tissue(self.function(), place)
    }

    /// Slots that start empty and are cleaned up when the rite returns. Each
    /// emitter keeps them in one stack array in this order: counted, then owned.
    fn cleanup_slots(&self) -> Vec<OwnerSlot> {
        let (mut slots, owned) = self.counted_and_owned();
        slots.extend(owned);
        slots
    }

    /// The locals, then the temporaries.
    fn places(&self) -> std::vec::IntoIter<OwnerSlot> {
        let locals = (0..self.function().locals.len()).map(|i| OwnerSlot::Local(LocalId(i)));
        let temporaries =
            (0..self.function().temporaries.len()).map(|i| OwnerSlot::Temp(TempId(i)));
        locals.chain(temporaries).collect::<Vec<_>>().into_iter()
    }

    fn counted_and_owned(&self) -> (Vec<OwnerSlot>, Vec<OwnerSlot>) {
        self.places()
            .filter(|&place| {
                let tissue = self.slot_tissue(place);
                (tissue.is_counted() && self.counting().fills_slot(place))
                    || tissue.owned_value().is_some()
            })
            .partition(|&place| self.slot_tissue(place).is_counted())
    }

    fn returns(&self) -> bool {
        self.function()
            .blocks
            .iter()
            .any(|block| matches!(block.terminator, Terminator::Return(_)))
    }

    fn retain(&mut self, tissue: Scalar, value: Self::Value) -> Result<(), CodegenError> {
        if tissue.is_counted() {
            self.runtime("necrosis_rt_retain", &[value], None)?;
        }
        Ok(())
    }

    fn release(&mut self, value: Self::Value) -> Result<(), CodegenError> {
        self.runtime("necrosis_rt_release", &[value], None)?;
        Ok(())
    }

    /// Callers lend their arguments. A parameter slot takes its own reference
    /// only if the rite may replace the value.
    fn retain_parameters(&mut self) -> Result<(), CodegenError> {
        for index in 0..self.function().parameters {
            let tissue = self.function().locals[index];
            let place = OwnerSlot::Local(LocalId(index));
            if tissue.is_counted() && self.counting().fills_slot(place) {
                let value = self.read_slot(place);
                self.retain(tissue, value)?;
            }
        }
        Ok(())
    }

    /// Supply the references that an instruction takes over.
    fn retain_kept(
        &mut self,
        at: Position,
        instruction: &InstructionKind,
    ) -> Result<(), CodegenError> {
        let kept = kept(instruction);
        for (index, &id) in kept.iter().enumerate() {
            let repeated = kept[index + 1..].contains(&id);
            let moved = match self.counting().holding(id) {
                Holding::Until(last) => last == at && !repeated,
                Holding::Uncounted => true,
                Holding::Slot | Holding::Lent => false,
            };
            if !moved {
                let value = self.read_slot(OwnerSlot::Temp(id));
                self.retain(self.function().temporaries[id.0], value)?;
            }
        }
        Ok(())
    }

    /// Release temporaries whose last use this was, unless it took them over.
    fn release_finished(
        &mut self,
        at: Position,
        instruction: &InstructionKind,
    ) -> Result<(), CodegenError> {
        let kept = kept(instruction);
        let mut finished = inputs(instruction);
        finished.extend(definition(instruction));
        finished.sort_unstable_by_key(|id| id.0);
        finished.dedup();
        for id in finished {
            if self.counting().holding(id) == Holding::Until(at) && !kept.contains(&id) {
                let value = self.read_slot(OwnerSlot::Temp(id));
                self.release(value)?;
            }
        }
        Ok(())
    }

    /// Give a result that belongs to another value its own reference, unless
    /// that value outlives it.
    fn retain_lent(&mut self, out: TempId, value: Self::Value) -> Result<(), CodegenError> {
        if self.counting().holding(out) == Holding::Lent {
            return Ok(());
        }
        self.retain(self.function().temporaries[out.0], value)
    }

    /// Store a value whose reference the slot takes over, dropping the old one.
    fn replace_slot(&mut self, place: OwnerSlot, value: Self::Value) -> Result<(), CodegenError> {
        let tissue = self.slot_tissue(place);
        if tissue.is_counted() && self.counting().fills_slot(place) {
            let previous = self.read_slot(place);
            self.write_slot(place, value);
            return self.release(previous);
        }
        if tissue.owned_value().is_some() {
            self.drop_owner(place)?;
        }
        self.write_slot(place, value);
        Ok(())
    }

    /// Hand a result to the caller so that cleanup leaves it alive.
    fn take_result(&mut self, value: MirValue) -> Result<Self::Value, CodegenError> {
        if let MirValue::Temp(id) = value {
            let tissue = self.function().temporaries[id.0];
            if tissue.is_counted() {
                let place = OwnerSlot::Temp(id);
                return match self.counting().holding(id) {
                    Holding::Slot => Ok(self.take_owner(place)),
                    Holding::Until(_) | Holding::Uncounted => Ok(self.read_slot(place)),
                    Holding::Lent => {
                        let value = self.read_slot(place);
                        self.retain(tissue, value)?;
                        Ok(value)
                    }
                };
            }
        }
        Ok(self.take_value(value))
    }

    fn take_owner(&mut self, place: OwnerSlot) -> Self::Value {
        let value = self.read_slot(place);
        let empty = self.constant(0);
        self.write_slot(place, empty);
        value
    }

    fn take_value(&mut self, value: MirValue) -> Self::Value {
        if let MirValue::Temp(id) = value {
            if self.function().temporaries[id.0].owned_value().is_some() {
                return self.take_owner(OwnerSlot::Temp(id));
            }
        }
        self.value(value)
    }

    fn drop_owner(&mut self, place: OwnerSlot) -> Result<(), CodegenError> {
        let previous = self.take_owner(place);
        self.runtime("necrosis_rt_drop_owned", &[previous], None)?;
        Ok(())
    }

    /// Runs once per rite, in the block shared by all of its returns.
    fn clean_up(&mut self) -> Result<(), CodegenError> {
        let (counted, owned) = self.counted_and_owned();
        if counted.is_empty() && owned.is_empty() {
            return Ok(());
        }
        let slots = self.address_cleanup_slots();
        let counted = self.constant(i64::try_from(counted.len()).expect("slot count"));
        let owned = self.constant(i64::try_from(owned.len()).expect("slot count"));
        self.runtime("necrosis_rt_clean_up", &[slots, counted, owned], None)?;
        Ok(())
    }

    fn instruction(
        &mut self,
        at: Position,
        instruction: &InstructionKind,
    ) -> Result<(), CodegenError> {
        self.retain_kept(at, instruction)?;
        if !self.special(instruction)? {
            self.operation(at, instruction)?;
        }
        self.release_finished(at, instruction)
    }

    fn operation(
        &mut self,
        at: Position,
        instruction: &InstructionKind,
    ) -> Result<(), CodegenError> {
        let (out, value) = match instruction {
            InstructionKind::String { out, value } => (*out, self.string(value)?),
            InstructionKind::Load { out, local } => {
                let value = self.read_slot(OwnerSlot::Local(*local));
                self.retain_lent(*out, value)?;
                (*out, value)
            }
            InstructionKind::Store { local, value } => {
                let value = self.take_value(*value);
                let place = OwnerSlot::Local(*local);
                if self.counting().stores_into_empty_slot(at) {
                    self.write_slot(place, value);
                    return Ok(());
                }
                return self.replace_slot(place, value);
            }
            InstructionKind::BorrowLocal { out, local } => (*out, self.address_local(*local)),
            InstructionKind::LoadRef { out, reference } => {
                let address = self.value(*reference);
                let tissue = self.function().temporaries[out.0];
                let value = self.load_ref(address, tissue);
                self.retain(tissue, value)?;
                (*out, value)
            }
            InstructionKind::StoreRef { reference, value } => {
                return self.replace_referent(*reference, *value);
            }
            InstructionKind::TakeOwned { out, local } => {
                (*out, self.take_owner(OwnerSlot::Local(*local)))
            }
            InstructionKind::ReadOwned { out, place } => (*out, self.read_owner(*place)?),
            InstructionKind::DropOwned { place } => {
                self.drop_owner(*place)?;
                return Ok(());
            }
            InstructionKind::Release { local } => {
                let slot = OwnerSlot::Local(*local);
                let value = self.take_owner(slot);
                return self.release(value);
            }
            InstructionKind::OwnedCollection {
                out,
                place,
                op,
                args,
            } => {
                let values = self.owned_collection(*place, *op, args, *out)?;
                let Some(out) = out else { return Ok(()) };
                (*out, values[0])
            }
            InstructionKind::OwnedVector {
                out,
                place,
                op,
                args,
            } => {
                let Some(value) = self.owned_vector(*place, *op, args)? else {
                    return Ok(());
                };
                let out = out.expect("verified vector output");
                if *op == VectorOperation::Index {
                    self.retain_lent(out, value)?;
                }
                (out, value)
            }
            InstructionKind::Unary { out, op, input } => (*out, self.unary(*op, *input)?),
            InstructionKind::Binary {
                out,
                op,
                left,
                right,
            } => (*out, self.binary_operand(*op, *left, *right)?),
            InstructionKind::Call { out, callee, args } => {
                let values = args
                    .iter()
                    .map(|value| self.take_value(*value))
                    .collect::<Vec<_>>();
                let results = match callee {
                    Callee::Rite(symbol) => self.call_rite(*symbol, &values)?,
                    Callee::Intrinsic(intrinsic) => {
                        self.intrinsic(*intrinsic, args, &values, *out)?
                    }
                };
                let Some(out) = out else {
                    return Ok(());
                };
                if let Callee::Intrinsic(intrinsic) = callee {
                    if references(*intrinsic) == References::Lends {
                        self.retain_lent(*out, results[0])?;
                    }
                }
                (*out, results[0])
            }
        };
        self.replace_slot(OwnerSlot::Temp(out), value)
    }

    fn replace_referent(
        &mut self,
        reference: necrosis_ir::Value,
        value: necrosis_ir::Value,
    ) -> Result<(), CodegenError> {
        let address = self.value(reference);
        let tissue = self.scalar(value);
        let value = self.take_value(value);
        let drop = if tissue.is_counted() {
            "necrosis_rt_release"
        } else if tissue.owned_value().is_some() {
            "necrosis_rt_drop_owned"
        } else {
            self.store_ref(address, value);
            return Ok(());
        };
        let previous = self.load_ref(address, tissue);
        self.store_ref(address, value);
        self.runtime(drop, &[previous], None)?;
        Ok(())
    }

    fn owner_payload_tissue(&self, place: OwnerSlot) -> Scalar {
        self.slot_tissue(place)
            .owned_value()
            .expect("verified owner")
    }

    /// The owner's handle, which an exclusive reference holds the address of.
    fn owner_handle(&mut self, place: OwnerSlot) -> Self::Value {
        if let OwnerSlot::Through(reference) = place {
            let address = self.read_slot(OwnerSlot::Temp(reference));
            return self.load_ref(address, self.slot_tissue(place));
        }
        self.read_slot(place)
    }

    fn read_owner(&mut self, place: OwnerSlot) -> Result<Self::Value, CodegenError> {
        let handle = self.owner_handle(place);
        let tissue = self.owner_payload_tissue(place);
        let runtime = match tissue {
            Scalar::Int | Scalar::Float | Scalar::Char | Scalar::Bool => {
                "necrosis_rt_read_owned_bits"
            }
            Scalar::Str => "necrosis_rt_read_owned_str",
            Scalar::Map | Scalar::TypedMap(..) | Scalar::Set | Scalar::TypedSet(_) => {
                "necrosis_rt_read_owned_map"
            }
            Scalar::Queue | Scalar::TypedQueue(_) => "necrosis_rt_read_owned_queue",
            Scalar::Record => "necrosis_rt_read_owned_record",
            Scalar::Option => "necrosis_rt_read_owned_option",
            Scalar::Result => "necrosis_rt_read_owned_result",
            _ => "necrosis_rt_read_owned_vector",
        };
        Ok(self.runtime(runtime, &[handle], Some(tissue))?[0])
    }

    fn owned_collection(
        &mut self,
        place: OwnerSlot,
        op: Intrinsic,
        args: &[MirValue],
        out: Option<TempId>,
    ) -> Result<Vec<Self::Value>, CodegenError> {
        let owner = self.owner_handle(place);
        let payload = self.runtime("necrosis_rt_owner_payload", &[owner], Some(Scalar::Handle))?[0];
        let receiver = self.owner_payload_tissue(place);
        let values: Vec<_> = std::iter::once(payload)
            .chain(args.iter().map(|arg| self.value(*arg)))
            .collect();
        self.collection_intrinsic(op, Some(receiver), &values, out)
    }

    fn owned_vector(
        &mut self,
        place: OwnerSlot,
        op: VectorOperation,
        args: &[MirValue],
    ) -> Result<Option<Self::Value>, CodegenError> {
        let owner = self.owner_handle(place);
        let args: Vec<_> = args.iter().map(|arg| self.value(*arg)).collect();
        if op == VectorOperation::Push {
            self.runtime("necrosis_rt_owned_vector_push", &[owner, args[0]], None)?;
            return Ok(None);
        }
        let vector = self.runtime("necrosis_rt_owner_payload", &[owner], Some(Scalar::Handle))?[0];
        let element = self
            .owner_payload_tissue(place)
            .vector_element()
            .expect("verified owner");
        let (name, args, result) = match op {
            VectorOperation::Set => {
                let name = vector_set(self.owner_payload_tissue(place));
                self.runtime(name, &[vector, args[0], args[1]], None)?;
                return Ok(None);
            }
            VectorOperation::Len => ("necrosis_rt_vec_len", vec![vector], Scalar::Int),
            VectorOperation::Index => {
                ("necrosis_rt_vec_index_bits", vec![vector, args[0]], element)
            }
            VectorOperation::Get => (
                "necrosis_rt_vec_get_tagged",
                vec![vector, args[0], self.payload_tag(element)],
                Scalar::Handle,
            ),
            VectorOperation::Pop => (
                "necrosis_rt_vec_pop_tagged",
                vec![vector, self.payload_tag(element)],
                Scalar::Handle,
            ),
            VectorOperation::Push => unreachable!(),
        };
        Ok(self.runtime(name, &args, Some(result))?.first().copied())
    }

    fn intrinsic(
        &mut self,
        intrinsic: Intrinsic,
        arguments: &[MirValue],
        values: &[Self::Value],
        out: Option<TempId>,
    ) -> Result<Vec<Self::Value>, CodegenError> {
        let name = match intrinsic {
            Intrinsic::OptionSome
            | Intrinsic::ResultOk
            | Intrinsic::OptionPayload
            | Intrinsic::ResultPayload => {
                return self.variant_access(intrinsic, arguments[0], values[0], out);
            }
            Intrinsic::RecordSet | Intrinsic::RecordGet => {
                return self.record_access(intrinsic, arguments, values, out);
            }
            Intrinsic::RecordNew => "necrosis_rt_record_new",
            Intrinsic::Println | Intrinsic::Display => {
                text_runtime(intrinsic, self.scalar(arguments[0]))
            }
            Intrinsic::AssertEq => match self.scalar(arguments[0]) {
                Scalar::Str => "necrosis_rt_assert_eq_str",
                Scalar::Float => "necrosis_rt_assert_eq_float",
                _ => "necrosis_rt_assert_eq",
            },
            Intrinsic::VecNew | Intrinsic::StrVecNew | Intrinsic::TypedVecNew => {
                let result = self.function().temporaries[out.expect("verified vector output").0];
                // Untyped vectors hold integers.
                let tag = self.payload_tag(result.vector_element().unwrap_or(Scalar::Int));
                return self.runtime("necrosis_rt_vec_new", &[tag], Some(result));
            }
            Intrinsic::TypedVecGet | Intrinsic::TypedVecPop => {
                return self.typed_vector_access(intrinsic, arguments[0], values);
            }
            Intrinsic::TypedVecPush => "necrosis_rt_vec_push_bits",
            Intrinsic::TypedVecIndex => "necrosis_rt_vec_index_bits",
            Intrinsic::StrVecPush => "necrosis_rt_str_vec_push",
            Intrinsic::StrVecGet => "necrosis_rt_str_vec_get",
            Intrinsic::StrVecPop => "necrosis_rt_str_vec_pop",
            Intrinsic::StrVecIndex => "necrosis_rt_str_vec_index",
            Intrinsic::VecPush => "necrosis_rt_vec_push",
            Intrinsic::VecSet | Intrinsic::StrVecSet | Intrinsic::TypedVecSet => {
                vector_set(self.scalar(arguments[0]))
            }
            Intrinsic::VecGet => "necrosis_rt_vec_get",
            Intrinsic::VecPop => "necrosis_rt_vec_pop",
            Intrinsic::MapNew
            | Intrinsic::MapInsert
            | Intrinsic::MapGet
            | Intrinsic::MapLen
            | Intrinsic::SetNew
            | Intrinsic::SetInsert
            | Intrinsic::SetContains
            | Intrinsic::SetLen
            | Intrinsic::QueueNew
            | Intrinsic::QueuePush
            | Intrinsic::QueuePop
            | Intrinsic::QueuePeek
            | Intrinsic::QueueLen => {
                let receiver = arguments.first().map(|&argument| self.scalar(argument));
                return self.collection_intrinsic(intrinsic, receiver, values, out);
            }
            Intrinsic::OptionNone => "necrosis_rt_option_none",
            Intrinsic::OptionIsSome => "necrosis_rt_option_is_some",
            Intrinsic::OptionInt => "necrosis_rt_option_int",
            Intrinsic::Len | Intrinsic::StrVecLen | Intrinsic::TypedVecLen => "necrosis_rt_vec_len",
            Intrinsic::Index => "necrosis_rt_vec_index",
            Intrinsic::VecRead | Intrinsic::VecWrite => unchecked_access(intrinsic),
            Intrinsic::Eprintln => "necrosis_rt_eprint_str",
            Intrinsic::Print => "necrosis_rt_print",
            Intrinsic::StrConcat => "necrosis_rt_str_concat",
            Intrinsic::StrUppercase => "necrosis_rt_str_uppercase",
            Intrinsic::StrLen => "necrosis_rt_str_len",
            Intrinsic::StrTrim => "necrosis_rt_str_trim",
            Intrinsic::StrSlice => "necrosis_rt_str_slice",
            Intrinsic::StrByteAt => "necrosis_rt_str_byte_at",
            Intrinsic::StrFromBytes => return Err(no_code(intrinsic)),
            Intrinsic::StrParse => "necrosis_rt_str_parse",
            Intrinsic::StrSplit => "necrosis_rt_str_split",
            Intrinsic::FormatJoin => "necrosis_rt_format_join",
            Intrinsic::ResultOkStr => "necrosis_rt_result_ok_str",
            Intrinsic::ResultErr => "necrosis_rt_result_err",
            Intrinsic::ResultIsOk => "necrosis_rt_result_is_ok",
            Intrinsic::ResultInt => "necrosis_rt_result_int",
            Intrinsic::ResultStr => "necrosis_rt_result_str",
            Intrinsic::ResultError => "necrosis_rt_result_error",
            Intrinsic::ReadToString => "necrosis_rt_read_to_string",
            Intrinsic::ReadLine => "necrosis_rt_read_line",
            Intrinsic::ReadAll => "necrosis_rt_read_all",
            Intrinsic::Args => "necrosis_rt_args",
            Intrinsic::OwnStr => "necrosis_rt_own_str",
            Intrinsic::OwnBits => "necrosis_rt_own_bits",
            Intrinsic::OwnAggregate => match self.scalar(arguments[0]) {
                Scalar::Record => "necrosis_rt_own_record",
                Scalar::Option => "necrosis_rt_own_option",
                _ => "necrosis_rt_own_result",
            },
            Intrinsic::OwnVector | Intrinsic::OwnCollection => {
                let tissue = self.function().temporaries[out.expect("verified owner output").0]
                    .owned_value()
                    .expect("verified owned result");
                return self.allocate_collection(tissue, values);
            }
            Intrinsic::Write | Intrinsic::WriteBytes | Intrinsic::ReadBytes => file_rite(intrinsic),
        };
        let result = out.map(|id| self.function().temporaries[id.0]);
        self.runtime(name, values, result)
    }

    fn typed_vector_access(
        &mut self,
        intrinsic: Intrinsic,
        input: MirValue,
        values: &[Self::Value],
    ) -> Result<Vec<Self::Value>, CodegenError> {
        let Scalar::Vector(element) = self.scalar(input) else {
            unreachable!("verified typed vector input");
        };
        let tag = self.payload_tag(element.tissue());
        if intrinsic == Intrinsic::TypedVecGet {
            self.runtime(
                "necrosis_rt_vec_get_tagged",
                &[values[0], values[1], tag],
                Some(Scalar::Handle),
            )
        } else {
            self.runtime(
                "necrosis_rt_vec_pop_tagged",
                &[values[0], tag],
                Some(Scalar::Handle),
            )
        }
    }

    fn allocate_collection(
        &mut self,
        tissue: Scalar,
        values: &[Self::Value],
    ) -> Result<Vec<Self::Value>, CodegenError> {
        let (create, copy) = if tissue.vector_element().is_some() {
            ("necrosis_rt_new_owned_vector", "necrosis_rt_own_vector")
        } else if tissue.queue_tissue().is_some() {
            ("necrosis_rt_new_owned_queue", "necrosis_rt_own_queue")
        } else {
            ("necrosis_rt_new_owned_map", "necrosis_rt_own_map")
        };
        if !values.is_empty() {
            return self.runtime(copy, values, Some(Scalar::Handle));
        }
        let tags = match tissue.vector_element().or_else(|| tissue.queue_tissue()) {
            Some(element) => vec![self.payload_tag(element)],
            None => self.hash_tags(tissue).to_vec(),
        };
        self.runtime(create, &tags, Some(Scalar::Handle))
    }

    /// Key and value tags for a map. A set stores a placeholder integer.
    fn hash_tags(&mut self, tissue: Scalar) -> [Self::Value; 2] {
        let (key, value) = tissue
            .map_tissues()
            .or_else(|| tissue.set_tissue().map(|key| (key, Scalar::Int)))
            .expect("verified hash key tissue");
        [self.payload_tag(key), self.payload_tag(value)]
    }

    fn collection_intrinsic(
        &mut self,
        intrinsic: Intrinsic,
        receiver: Option<Scalar>,
        values: &[Self::Value],
        out: Option<TempId>,
    ) -> Result<Vec<Self::Value>, CodegenError> {
        let name = match intrinsic {
            Intrinsic::MapNew | Intrinsic::SetNew | Intrinsic::MapGet => {
                return self.hash_access(intrinsic, receiver, values, out)
            }
            Intrinsic::MapInsert => "necrosis_rt_map_insert",
            Intrinsic::MapLen | Intrinsic::SetLen => "necrosis_rt_map_len",
            Intrinsic::SetInsert => "necrosis_rt_set_insert",
            Intrinsic::SetContains => "necrosis_rt_set_contains",
            Intrinsic::QueueNew => {
                let result = self.function().temporaries[out.expect("verified queue output").0];
                let tag = self.payload_tag(result.queue_tissue().expect("verified queue"));
                return self.runtime("necrosis_rt_queue_new", &[tag], Some(result));
            }
            Intrinsic::QueuePush => "necrosis_rt_queue_push",
            Intrinsic::QueuePop | Intrinsic::QueuePeek => {
                let element = receiver
                    .expect("verified queue receiver")
                    .queue_tissue()
                    .expect("verified queue");
                let tag = self.payload_tag(element);
                let name = if intrinsic == Intrinsic::QueuePop {
                    "necrosis_rt_queue_pop_tagged"
                } else {
                    "necrosis_rt_queue_peek_tagged"
                };
                return self.runtime(name, &[values[0], tag], Some(Scalar::Handle));
            }
            Intrinsic::QueueLen => "necrosis_rt_queue_len",
            _ => unreachable!("verified collection intrinsic"),
        };
        let result = out.map(|id| self.function().temporaries[id.0]);
        self.runtime(name, values, result)
    }

    fn hash_access(
        &mut self,
        intrinsic: Intrinsic,
        receiver: Option<Scalar>,
        values: &[Self::Value],
        out: Option<TempId>,
    ) -> Result<Vec<Self::Value>, CodegenError> {
        if matches!(intrinsic, Intrinsic::MapNew | Intrinsic::SetNew) {
            let result =
                self.function().temporaries[out.expect("verified collection constructor").0];
            let tags = self.hash_tags(result);
            self.runtime("necrosis_rt_map_new", &tags, Some(Scalar::Handle))
        } else {
            let (_, value) = receiver
                .expect("verified map receiver")
                .map_tissues()
                .expect("verified map receiver");
            let tag = self.payload_tag(value);
            self.runtime(
                "necrosis_rt_map_get",
                &[values[0], values[1], tag],
                Some(Scalar::Handle),
            )
        }
    }

    fn record_access(
        &mut self,
        intrinsic: Intrinsic,
        arguments: &[MirValue],
        values: &[Self::Value],
        out: Option<TempId>,
    ) -> Result<Vec<Self::Value>, CodegenError> {
        let setting = intrinsic == Intrinsic::RecordSet;
        let field = if setting {
            self.scalar(arguments[2])
        } else {
            self.function().temporaries[out.expect("verified record projection has a result").0]
        };
        let tag = self.payload_tag(field);
        if setting {
            self.runtime(
                "necrosis_rt_record_set",
                &[values[0], values[1], tag, values[2]],
                None,
            )
        } else {
            self.runtime(
                "necrosis_rt_record_get",
                &[values[0], values[1], tag],
                Some(field),
            )
        }
    }

    fn variant_access(
        &mut self,
        intrinsic: Intrinsic,
        argument: MirValue,
        value: Self::Value,
        out: Option<TempId>,
    ) -> Result<Vec<Self::Value>, CodegenError> {
        let name = match intrinsic {
            Intrinsic::OptionSome => "necrosis_rt_option_wrap",
            Intrinsic::ResultOk => "necrosis_rt_result_wrap",
            Intrinsic::OptionPayload => "necrosis_rt_option_payload",
            Intrinsic::ResultPayload => "necrosis_rt_result_payload",
            _ => unreachable!("variant access intrinsic"),
        };
        let result = self.function().temporaries[out.expect("verified variant result").0];
        let wrapping = matches!(intrinsic, Intrinsic::OptionSome | Intrinsic::ResultOk);
        let tag = self.payload_tag(if wrapping {
            self.scalar(argument)
        } else {
            result
        });
        let arguments = if wrapping { [tag, value] } else { [value, tag] };
        self.runtime(name, &arguments, Some(result))
    }

    fn payload_tag(&mut self, tissue: Scalar) -> Self::Value {
        // Layout shared by the native record, Option, and Result runtimes.
        let tag = match tissue {
            Scalar::Int => 1,
            Scalar::Bool => 2,
            Scalar::Str => 3,
            Scalar::Record => 4,
            Scalar::Option => 5,
            Scalar::Result => 6,
            Scalar::MutIntRef => 7,
            Scalar::MutBoolRef => 8,
            Scalar::MutStrRef => 9,
            Scalar::MutRecordRef => 10,
            Scalar::Float => 11,
            Scalar::MutFloatRef => 12,
            Scalar::Char => 13,
            Scalar::MutCharRef => 14,
            Scalar::MutCollectionRef(_) | Scalar::MutOwnedRef(_) => 15,
            _ => unreachable!("verified native payload tissue"),
        };
        self.constant(tag)
    }

    fn scalar(&self, value: MirValue) -> Scalar {
        scalar(self.function(), value)
    }
}
