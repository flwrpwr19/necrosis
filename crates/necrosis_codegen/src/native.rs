use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    types, AbiParam, Block, InstBuilder, MemFlags, StackSlot, StackSlotData, StackSlotKind,
    TrapCode, Type, Value,
};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Switch, Variable};
use cranelift_module::{default_libcall_names, DataDescription, FuncId, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use necrosis_diags::FileId;
use necrosis_ir::{
    Binary, Callee, Function, InstructionKind, Intrinsic, LocalId, OwnerSlot, Program, Scalar,
    TempId, Terminator, Unary, Value as MirValue, VectorOperation,
};
use necrosis_resolve::SymbolId;

use crate::{CBinding, CLinkage, CodegenError, Options};

pub(crate) fn emit(
    program: &Program,
    entry: SymbolId,
    options: Options,
    bindings: &[CBinding<'_>],
    file: Option<FileId>,
) -> Result<Vec<u8>, CodegenError> {
    let mut flags = settings::builder();
    flags.set("is_pic", "true").map_err(backend)?;
    flags.set("opt_level", "speed").map_err(backend)?;
    flags.set("enable_probestack", "true").map_err(backend)?;
    flags
        .set("probestack_strategy", "inline")
        .map_err(backend)?;
    // Baseline ISA settings keep executables portable to the same architecture.
    let isa = cranelift_native::builder_with_options(false)
        .map_err(backend)?
        .finish(settings::Flags::new(flags))
        .map_err(backend)?;
    let mut module = ObjectModule::new(
        ObjectBuilder::new(isa, "necrosis", default_libcall_names()).map_err(backend)?,
    );
    let mut functions = BTreeMap::new();
    let defined = || {
        program.functions.iter().filter(|function| {
            if let Some(file) = file {
                function.span.file == file
            } else {
                true
            }
        })
    };
    let required: BTreeSet<_> = defined()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| {
            if let InstructionKind::Call {
                callee: Callee::Rite(target),
                ..
            } = instruction.kind
            {
                Some(target.0)
            } else {
                None
            }
        })
        .collect();
    for function in &program.functions {
        if file.is_some_and(|file| function.span.file != file)
            && !required.contains(&function.symbol.0)
        {
            continue;
        }
        let (name, linkage) = symbol(function, entry, bindings, file);
        let mut signature = module.make_signature();
        let pointer = module.target_config().pointer_type();
        signature.params.extend(
            function.locals[..function.parameters]
                .iter()
                .map(|ty| AbiParam::new(machine_type(*ty, pointer))),
        );
        signature.returns.extend(
            function
                .return_type
                .map(|ty| AbiParam::new(machine_type(ty, pointer))),
        );
        let id = module
            .declare_function(&name, linkage, &signature)
            .map_err(backend)?;
        functions.insert(function.symbol.0, (id, signature, linkage));
    }
    for function in defined() {
        let (id, signature, linkage) = &functions[&function.symbol.0];
        if *linkage == Linkage::Import {
            continue;
        }
        let mut ctx = module.make_context();
        ctx.func.signature = signature.clone();
        let mut builder_context = FunctionBuilderContext::new();
        let builder = FunctionBuilder::new(&mut ctx.func, &mut builder_context);
        Emitter::new(builder, &mut module, function, &functions, options).body()?;
        module.define_function(*id, &mut ctx).map_err(backend)?;
    }
    module.finish().emit().map_err(backend)
}

fn symbol(
    function: &Function,
    entry: SymbolId,
    bindings: &[CBinding<'_>],
    file: Option<FileId>,
) -> (String, Linkage) {
    let other_file = file.is_some_and(|file| file != function.span.file);
    if let Some(binding) = bindings
        .iter()
        .find(|binding| binding.rite == function.symbol)
    {
        let linkage = if other_file || binding.linkage == CLinkage::Import {
            Linkage::Import
        } else {
            Linkage::Export
        };
        return (binding.name.into(), linkage);
    }
    if function.symbol == entry {
        let linkage = if other_file {
            Linkage::Import
        } else {
            Linkage::Export
        };
        return ("necrosis_entry".into(), linkage);
    }
    let linkage = match file {
        Some(_) if other_file => Linkage::Import,
        Some(_) => Linkage::Hidden,
        None => Linkage::Local,
    };
    (format!("necrosis_rite_{}", function.symbol.0), linkage)
}

fn backend(error: impl Display) -> CodegenError {
    CodegenError::Backend(error.to_string())
}

fn machine_type(ty: Scalar, pointer: Type) -> Type {
    match ty {
        Scalar::Int | Scalar::Bool => types::I64,
        Scalar::MutIntRef
        | Scalar::MutBoolRef
        | Scalar::MutStrRef
        | Scalar::MutRecordRef
        | Scalar::Handle
        | Scalar::StrVec
        | Scalar::Vector(_)
        | Scalar::Record
        | Scalar::LocalRecord
        | Scalar::Str
        | Scalar::OwnedStr
        | Scalar::OwnedInt
        | Scalar::OwnedBool
        | Scalar::OwnedIntVec
        | Scalar::OwnedStrVec
        | Scalar::OwnedTypedVec(_)
        | Scalar::OwnedMap(_)
        | Scalar::OwnedSet(_)
        | Scalar::OwnedQueue(_)
        | Scalar::OwnedRecord
        | Scalar::OwnedOption
        | Scalar::OwnedResult
        | Scalar::Result
        | Scalar::Option
        | Scalar::Map
        | Scalar::TypedMap(..)
        | Scalar::Set
        | Scalar::TypedSet(_)
        | Scalar::Queue
        | Scalar::TypedQueue(_) => pointer,
    }
}

struct Emitter<'a, 'b> {
    builder: FunctionBuilder<'a>,
    module: &'b mut ObjectModule,
    function: &'b Function,
    functions: &'b BTreeMap<usize, (FuncId, cranelift_codegen::ir::Signature, Linkage)>,
    options: Options,
    blocks: Vec<Block>,
    addressed: BTreeMap<usize, StackSlot>,
}

impl<'a, 'b> Emitter<'a, 'b> {
    fn new(
        mut builder: FunctionBuilder<'a>,
        module: &'b mut ObjectModule,
        function: &'b Function,
        functions: &'b BTreeMap<usize, (FuncId, cranelift_codegen::ir::Signature, Linkage)>,
        options: Options,
    ) -> Self {
        let blocks = function
            .blocks
            .iter()
            .map(|_| builder.create_block())
            .collect();
        let mut addressed = BTreeMap::new();
        for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
            if let InstructionKind::BorrowLocal { local, .. } = instruction.kind {
                addressed.entry(local.0).or_insert_with(|| {
                    builder
                        .create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 8))
                });
            }
        }
        Self {
            builder,
            module,
            function,
            functions,
            options,
            blocks,
            addressed,
        }
    }

    fn body(mut self) -> Result<(), CodegenError> {
        let pointer = self.module.target_config().pointer_type();
        for (index, ty) in self
            .function
            .locals
            .iter()
            .chain(&self.function.temporaries)
            .enumerate()
        {
            self.builder.declare_var(
                Variable::from_u32(u32::try_from(index).map_err(backend)?),
                machine_type(*ty, pointer),
            );
        }
        self.builder
            .append_block_params_for_function_params(self.blocks[0]);
        self.builder.switch_to_block(self.blocks[0]);
        if !self.owner_slots().is_empty() {
            let empty = self.builder.ins().iconst(pointer, 0);
            for place in self.owner_slots() {
                self.builder.def_var(self.owner_var(place), empty);
            }
        }
        for index in 0..self.function.parameters {
            let value = self.builder.block_params(self.blocks[0])[index];
            self.store_local(LocalId(index), value);
        }
        for (index, block) in self.function.blocks.iter().enumerate() {
            if index != 0 {
                self.builder.switch_to_block(self.blocks[index]);
            }
            for instruction in &block.instructions {
                self.instruction(&instruction.kind)?;
            }
            match block.terminator {
                Terminator::Jump(target) => {
                    self.builder.ins().jump(self.blocks[target.0], &[]);
                }
                Terminator::Branch { condition, yes, no } => {
                    let condition = self.value(condition);
                    self.builder.ins().brif(
                        condition,
                        self.blocks[yes.0],
                        &[],
                        self.blocks[no.0],
                        &[],
                    );
                }
                Terminator::Return(Some(value)) => {
                    let value = self.take_value(value);
                    self.drop_owners()?;
                    self.builder.ins().return_(&[value]);
                }
                Terminator::Switch {
                    input,
                    ref cases,
                    otherwise,
                } => {
                    let input = self.value(input);
                    let mut switch = Switch::new();
                    for &(key, target) in cases {
                        let bits = u64::from_ne_bytes(key.to_ne_bytes());
                        switch.set_entry(u128::from(bits), self.blocks[target.0]);
                    }
                    switch.emit(&mut self.builder, input, self.blocks[otherwise.0]);
                }
                Terminator::Return(None) => {
                    self.drop_owners()?;
                    self.builder.ins().return_(&[]);
                }
                Terminator::Panic(message) => {
                    let message = self.value(message);
                    self.runtime("necrosis_rt_panic", &[message], None)?;
                    self.builder.ins().trap(TrapCode::UnreachableCodeReached);
                }
                Terminator::Extern => {
                    return Err(backend(format!(
                        "external C rite `{}` needs an import binding",
                        self.function.name
                    )));
                }
            }
        }
        self.builder.seal_all_blocks();
        self.builder.finalize();
        Ok(())
    }

    fn store_local(&mut self, local: LocalId, value: Value) {
        if let Some(&slot) = self.addressed.get(&local.0) {
            self.builder.ins().stack_store(value, slot, 0);
        } else {
            self.builder.def_var(var(local.0), value);
        }
    }

    fn owner_slots(&self) -> Vec<OwnerSlot> {
        self.function
            .locals
            .iter()
            .enumerate()
            .filter(|(_, ty)| ty.owned_value().is_some())
            .map(|(i, _)| OwnerSlot::Local(LocalId(i)))
            .chain(
                self.function
                    .temporaries
                    .iter()
                    .enumerate()
                    .filter(|(_, ty)| ty.owned_value().is_some())
                    .map(|(i, _)| OwnerSlot::Temp(TempId(i))),
            )
            .collect()
    }

    fn owner_var(&self, place: OwnerSlot) -> Variable {
        match place {
            OwnerSlot::Local(id) => var(id.0),
            OwnerSlot::Temp(id) => self.temp(id),
        }
    }

    fn take_owner(&mut self, place: OwnerSlot) -> Value {
        let variable = self.owner_var(place);
        let value = self.builder.use_var(variable);
        let pointer = self.module.target_config().pointer_type();
        let empty = self.builder.ins().iconst(pointer, 0);
        self.builder.def_var(variable, empty);
        value
    }

    fn take_value(&mut self, value: MirValue) -> Value {
        if let MirValue::Temp(id) = value {
            if self.function.temporaries[id.0].owned_value().is_some() {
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

    fn drop_owners(&mut self) -> Result<(), CodegenError> {
        for place in self.owner_slots().into_iter().rev() {
            self.drop_owner(place)?;
        }
        Ok(())
    }

    fn instruction(&mut self, instruction: &InstructionKind) -> Result<(), CodegenError> {
        let (out, value) = match instruction {
            InstructionKind::String { out, value } => (*out, self.string(value)?),
            InstructionKind::Load { out, local } => {
                let value = if let Some(&slot) = self.addressed.get(&local.0) {
                    let pointer = self.module.target_config().pointer_type();
                    let ty = machine_type(self.function.locals[local.0], pointer);
                    self.builder.ins().stack_load(ty, slot, 0)
                } else {
                    self.builder.use_var(var(local.0))
                };
                (*out, value)
            }
            InstructionKind::Store { local, value } => {
                let value = self.take_value(*value);
                if self.function.locals[local.0].owned_value().is_some() {
                    self.drop_owner(OwnerSlot::Local(*local))?;
                }
                self.store_local(*local, value);
                return Ok(());
            }
            InstructionKind::BorrowLocal { out, local } => {
                let pointer = self.module.target_config().pointer_type();
                let slot = self.addressed[&local.0];
                (*out, self.builder.ins().stack_addr(pointer, slot, 0))
            }
            InstructionKind::LoadRef { out, reference } => {
                let address = self.value(*reference);
                let pointer = self.module.target_config().pointer_type();
                let ty = machine_type(self.function.temporaries[out.0], pointer);
                let value = self.builder.ins().load(ty, MemFlags::new(), address, 0);
                (*out, value)
            }
            InstructionKind::StoreRef { reference, value } => {
                let address = self.value(*reference);
                let value = self.value(*value);
                self.builder.ins().store(MemFlags::new(), value, address, 0);
                return Ok(());
            }
            InstructionKind::TakeOwned { out, local } => {
                (*out, self.take_owner(OwnerSlot::Local(*local)))
            }
            InstructionKind::ReadOwned { out, place } => (*out, self.read_owner(*place)?),
            InstructionKind::DropOwned { place } => {
                self.drop_owner(*place)?;
                return Ok(());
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
                arg,
            } => {
                let Some(value) = self.owned_vector(*place, *op, *arg)? else {
                    return Ok(());
                };
                (out.expect("verified vector output"), value)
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
                    Callee::Rite(symbol) => self.call(self.functions[&symbol.0].0, &values),
                    Callee::Intrinsic(intrinsic) => {
                        self.intrinsic(*intrinsic, args, &values, *out)?
                    }
                };
                let Some(out) = out else {
                    return Ok(());
                };
                (*out, results[0])
            }
        };
        if self.function.temporaries[out.0].owned_value().is_some() {
            self.drop_owner(OwnerSlot::Temp(out))?;
        }
        self.builder.def_var(self.temp(out), value);
        Ok(())
    }

    fn unary(&mut self, op: Unary, input: MirValue) -> Result<Value, CodegenError> {
        let input = self.value(input);
        let value = match op {
            Unary::Neg if self.options.checked_arithmetic => {
                let zero = self.builder.ins().iconst(types::I64, 0);
                self.runtime("necrosis_rt_sub", &[zero, input], Some(types::I64))?[0]
            }
            Unary::Neg => self.builder.ins().ineg(input),
            Unary::Not => {
                let value = self.builder.ins().icmp_imm(IntCC::Equal, input, 0);
                self.builder.ins().uextend(types::I64, value)
            }
        };
        Ok(value)
    }

    fn binary_operand(
        &mut self,
        op: Binary,
        left: MirValue,
        right: MirValue,
    ) -> Result<Value, CodegenError> {
        let tissue = self.scalar(left);
        let left = self.value(left);
        let right = self.value(right);
        let value = if tissue == Scalar::Str {
            let equal = self.runtime("necrosis_rt_str_equal", &[left, right], Some(types::I64))?[0];
            if op == Binary::Ne {
                self.builder.ins().bxor_imm(equal, 1)
            } else {
                equal
            }
        } else {
            self.binary(op, left, right)?
        };
        Ok(value)
    }

    fn owner_payload_tissue(&self, place: OwnerSlot) -> Scalar {
        let tissue = match place {
            OwnerSlot::Local(id) => self.function.locals[id.0],
            OwnerSlot::Temp(id) => self.function.temporaries[id.0],
        };
        tissue.owned_value().expect("verified owner")
    }

    fn read_owner(&mut self, place: OwnerSlot) -> Result<Value, CodegenError> {
        let handle = self.builder.use_var(self.owner_var(place));
        let pointer = self.module.target_config().pointer_type();
        let tissue = self.owner_payload_tissue(place);
        let runtime = match tissue {
            Scalar::Int | Scalar::Bool => "necrosis_rt_read_owned_bits",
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
        Ok(self.runtime(runtime, &[handle], Some(machine_type(tissue, pointer)))?[0])
    }

    fn owned_collection(
        &mut self,
        place: OwnerSlot,
        op: Intrinsic,
        args: &[MirValue],
        out: Option<TempId>,
    ) -> Result<Vec<Value>, CodegenError> {
        let pointer = self.module.target_config().pointer_type();
        let owner = self.builder.use_var(self.owner_var(place));
        let payload = self.runtime("necrosis_rt_owner_payload", &[owner], Some(pointer))?[0];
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
        arg: Option<MirValue>,
    ) -> Result<Option<Value>, CodegenError> {
        let owner = self.builder.use_var(self.owner_var(place));
        let arg = arg.map(|arg| self.value(arg));
        if op == VectorOperation::Push {
            self.runtime(
                "necrosis_rt_owned_vector_push",
                &[owner, arg.unwrap()],
                None,
            )?;
            return Ok(None);
        }
        let pointer = self.module.target_config().pointer_type();
        let vector = self.runtime("necrosis_rt_owner_payload", &[owner], Some(pointer))?[0];
        let element = self
            .owner_payload_tissue(place)
            .vector_element()
            .expect("verified owner");
        let (name, args, result) = match op {
            VectorOperation::Len => ("necrosis_rt_vec_len", vec![vector], types::I64),
            VectorOperation::Index => (
                "necrosis_rt_vec_index_bits",
                vec![vector, arg.unwrap()],
                machine_type(element, pointer),
            ),
            VectorOperation::Get => (
                "necrosis_rt_vec_get_tagged",
                vec![vector, arg.unwrap(), self.payload_tag(element)],
                pointer,
            ),
            VectorOperation::Pop => (
                "necrosis_rt_vec_pop_tagged",
                vec![vector, self.payload_tag(element)],
                pointer,
            ),
            VectorOperation::Push => unreachable!(),
        };
        Ok(self.runtime(name, &args, Some(result))?.first().copied())
    }

    fn string(&mut self, value: &str) -> Result<Value, CodegenError> {
        let mut data = DataDescription::new();
        data.set_align(8);
        let length = u64::try_from(value.len()).map_err(backend)?;
        let mut bytes = length.to_ne_bytes().to_vec();
        bytes.extend_from_slice(value.as_bytes());
        bytes.push(0);
        data.define(bytes.into_boxed_slice());
        let symbol = self
            .module
            .declare_anonymous_data(false, false)
            .map_err(backend)?;
        self.module.define_data(symbol, &data).map_err(backend)?;
        let address = self.module.declare_data_in_func(symbol, self.builder.func);
        let pointer = self.module.target_config().pointer_type();
        Ok(self.builder.ins().global_value(pointer, address))
    }

    fn intrinsic(
        &mut self,
        intrinsic: Intrinsic,
        arguments: &[MirValue],
        values: &[Value],
        out: Option<TempId>,
    ) -> Result<Vec<Value>, CodegenError> {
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
            Intrinsic::Println => match self.scalar(arguments[0]) {
                Scalar::Int => "necrosis_rt_print_int",
                Scalar::Bool => "necrosis_rt_print_bool",
                Scalar::Str => "necrosis_rt_print_str",
                _ => unreachable!("MIR verified intrinsic types"),
            },
            Intrinsic::AssertEq => match self.scalar(arguments[0]) {
                Scalar::Str => "necrosis_rt_assert_eq_str",
                _ => "necrosis_rt_assert_eq",
            },
            Intrinsic::Display => match self.scalar(arguments[0]) {
                Scalar::Int => "necrosis_rt_display_int",
                Scalar::Bool => "necrosis_rt_display_bool",
                Scalar::Str => "necrosis_rt_display_str",
                _ => unreachable!("MIR verified intrinsic types"),
            },
            Intrinsic::VecNew | Intrinsic::StrVecNew | Intrinsic::TypedVecNew => {
                "necrosis_rt_vec_new"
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
            Intrinsic::Eprintln => "necrosis_rt_eprint_str",
            Intrinsic::StrConcat => "necrosis_rt_str_concat",
            Intrinsic::StrUppercase => "necrosis_rt_str_uppercase",
            Intrinsic::StrLen => "necrosis_rt_str_len",
            Intrinsic::StrTrim => "necrosis_rt_str_trim",
            Intrinsic::StrSlice => "necrosis_rt_str_slice",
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
            Intrinsic::OwnStr => "necrosis_rt_own_str",
            Intrinsic::OwnBits => "necrosis_rt_own_bits",
            Intrinsic::OwnAggregate => match self.scalar(arguments[0]) {
                Scalar::Record => "necrosis_rt_own_record",
                Scalar::Option => "necrosis_rt_own_option",
                _ => "necrosis_rt_own_result",
            },
            Intrinsic::OwnVector | Intrinsic::OwnCollection => {
                let tissue = self.function.temporaries[out.expect("verified owner output").0]
                    .owned_value()
                    .expect("verified owned result");
                return self.allocate_collection(tissue, values);
            }
            Intrinsic::Write => "necrosis_rt_write",
        };
        let pointer = self.module.target_config().pointer_type();
        let result = out.map(|id| machine_type(self.function.temporaries[id.0], pointer));
        self.runtime(name, values, result)
    }

    fn typed_vector_access(
        &mut self,
        intrinsic: Intrinsic,
        input: MirValue,
        values: &[Value],
    ) -> Result<Vec<Value>, CodegenError> {
        let Scalar::Vector(element) = self.scalar(input) else {
            unreachable!("verified typed vector input");
        };
        let tag = self.payload_tag(element.tissue());
        let pointer = self.module.target_config().pointer_type();
        if intrinsic == Intrinsic::TypedVecGet {
            self.runtime(
                "necrosis_rt_vec_get_tagged",
                &[values[0], values[1], tag],
                Some(pointer),
            )
        } else {
            self.runtime(
                "necrosis_rt_vec_pop_tagged",
                &[values[0], tag],
                Some(pointer),
            )
        }
    }

    fn allocate_collection(
        &mut self,
        tissue: Scalar,
        values: &[Value],
    ) -> Result<Vec<Value>, CodegenError> {
        let pointer = self.module.target_config().pointer_type();
        let name = if tissue.vector_element().is_some() {
            if values.is_empty() {
                "necrosis_rt_new_owned_vector"
            } else {
                "necrosis_rt_own_vector"
            }
        } else if tissue.queue_tissue().is_some() {
            if values.is_empty() {
                "necrosis_rt_new_owned_queue"
            } else {
                "necrosis_rt_own_queue"
            }
        } else if values.is_empty() {
            let key = tissue
                .map_tissues()
                .map(|(key, _)| key)
                .or_else(|| tissue.set_tissue())
                .expect("verified key");
            let tag = self.payload_tag(key);
            return self.runtime("necrosis_rt_new_owned_map", &[tag], Some(pointer));
        } else {
            "necrosis_rt_own_map"
        };
        self.runtime(name, values, Some(pointer))
    }

    fn collection_intrinsic(
        &mut self,
        intrinsic: Intrinsic,
        receiver: Option<Scalar>,
        values: &[Value],
        out: Option<TempId>,
    ) -> Result<Vec<Value>, CodegenError> {
        let name = match intrinsic {
            Intrinsic::MapNew | Intrinsic::SetNew | Intrinsic::MapGet => {
                return self.hash_access(intrinsic, receiver, values, out)
            }
            Intrinsic::MapInsert => "necrosis_rt_map_insert",
            Intrinsic::MapLen | Intrinsic::SetLen => "necrosis_rt_map_len",
            Intrinsic::SetInsert => "necrosis_rt_set_insert",
            Intrinsic::SetContains => "necrosis_rt_set_contains",
            Intrinsic::QueueNew => "necrosis_rt_queue_new",
            Intrinsic::QueuePush => "necrosis_rt_queue_push",
            Intrinsic::QueuePop | Intrinsic::QueuePeek => {
                let element = receiver
                    .expect("verified queue receiver")
                    .queue_tissue()
                    .expect("verified queue");
                let tag = self.payload_tag(element);
                let pointer = self.module.target_config().pointer_type();
                let name = if intrinsic == Intrinsic::QueuePop {
                    "necrosis_rt_queue_pop_tagged"
                } else {
                    "necrosis_rt_queue_peek_tagged"
                };
                return self.runtime(name, &[values[0], tag], Some(pointer));
            }
            Intrinsic::QueueLen => "necrosis_rt_queue_len",
            _ => unreachable!("verified collection intrinsic"),
        };
        let pointer = self.module.target_config().pointer_type();
        let result = out.map(|id| machine_type(self.function.temporaries[id.0], pointer));
        self.runtime(name, values, result)
    }

    fn hash_access(
        &mut self,
        intrinsic: Intrinsic,
        receiver: Option<Scalar>,
        values: &[Value],
        out: Option<TempId>,
    ) -> Result<Vec<Value>, CodegenError> {
        let pointer = self.module.target_config().pointer_type();
        if matches!(intrinsic, Intrinsic::MapNew | Intrinsic::SetNew) {
            let result = self.function.temporaries[out.expect("verified collection constructor").0];
            let key = result
                .map_tissues()
                .map(|(key, _)| key)
                .or_else(|| result.set_tissue())
                .expect("verified hash key tissue");
            let tag = self.payload_tag(key);
            self.runtime("necrosis_rt_map_new", &[tag], Some(pointer))
        } else {
            let (_, value) = receiver
                .expect("verified map receiver")
                .map_tissues()
                .expect("verified map receiver");
            let tag = self.payload_tag(value);
            self.runtime(
                "necrosis_rt_map_get",
                &[values[0], values[1], tag],
                Some(pointer),
            )
        }
    }

    fn record_access(
        &mut self,
        intrinsic: Intrinsic,
        arguments: &[MirValue],
        values: &[Value],
        out: Option<TempId>,
    ) -> Result<Vec<Value>, CodegenError> {
        let setting = intrinsic == Intrinsic::RecordSet;
        let field = if setting {
            self.scalar(arguments[2])
        } else {
            self.function.temporaries[out.expect("verified record projection has a result").0]
        };
        let tag = self.payload_tag(field);
        if setting {
            self.runtime(
                "necrosis_rt_record_set",
                &[values[0], values[1], tag, values[2]],
                None,
            )
        } else {
            let pointer = self.module.target_config().pointer_type();
            self.runtime(
                "necrosis_rt_record_get",
                &[values[0], values[1], tag],
                Some(machine_type(field, pointer)),
            )
        }
    }

    fn variant_access(
        &mut self,
        intrinsic: Intrinsic,
        argument: MirValue,
        value: Value,
        out: Option<TempId>,
    ) -> Result<Vec<Value>, CodegenError> {
        let name = match intrinsic {
            Intrinsic::OptionSome => "necrosis_rt_option_wrap",
            Intrinsic::ResultOk => "necrosis_rt_result_wrap",
            Intrinsic::OptionPayload => "necrosis_rt_option_payload",
            Intrinsic::ResultPayload => "necrosis_rt_result_payload",
            _ => unreachable!("variant access intrinsic"),
        };
        let result = self.function.temporaries[out.expect("verified variant result").0];
        let wrapping = matches!(intrinsic, Intrinsic::OptionSome | Intrinsic::ResultOk);
        let tag = self.payload_tag(if wrapping {
            self.scalar(argument)
        } else {
            result
        });
        let arguments = if wrapping { [tag, value] } else { [value, tag] };
        let pointer = self.module.target_config().pointer_type();
        self.runtime(name, &arguments, Some(machine_type(result, pointer)))
    }

    fn payload_tag(&mut self, tissue: Scalar) -> Value {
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
            _ => unreachable!("verified native payload tissue"),
        };
        self.builder.ins().iconst(types::I64, tag)
    }

    fn value(&mut self, value: MirValue) -> Value {
        match value {
            MirValue::Int(value) => self.builder.ins().iconst(types::I64, value),
            MirValue::Bool(value) => self.builder.ins().iconst(types::I64, i64::from(value)),
            MirValue::Temp(id) => self.builder.use_var(self.temp(id)),
        }
    }

    fn scalar(&self, value: MirValue) -> Scalar {
        match value {
            MirValue::Int(_) => Scalar::Int,
            MirValue::Bool(_) => Scalar::Bool,
            MirValue::Temp(id) => self.function.temporaries[id.0],
        }
    }

    fn temp(&self, id: TempId) -> Variable {
        var(self.function.locals.len() + id.0)
    }

    fn binary(&mut self, op: Binary, left: Value, right: Value) -> Result<Value, CodegenError> {
        let checked = match op {
            Binary::Add => Some("necrosis_rt_add"),
            Binary::Sub => Some("necrosis_rt_sub"),
            Binary::Mul => Some("necrosis_rt_mul"),
            _ => None,
        };
        if let Some(name) = checked.filter(|_| self.options.checked_arithmetic) {
            return Ok(self.runtime(name, &[left, right], Some(types::I64))?[0]);
        }
        let comparison = match op {
            Binary::Add => return Ok(self.builder.ins().iadd(left, right)),
            Binary::Sub => return Ok(self.builder.ins().isub(left, right)),
            Binary::Mul => return Ok(self.builder.ins().imul(left, right)),
            Binary::Div => {
                let name = if self.options.checked_arithmetic {
                    "necrosis_rt_div"
                } else {
                    "necrosis_rt_div_wrapping"
                };
                return Ok(self.runtime(name, &[left, right], Some(types::I64))?[0]);
            }
            Binary::Rem => {
                return Ok(self.runtime("necrosis_rt_rem", &[left, right], Some(types::I64))?[0])
            }
            Binary::Eq => IntCC::Equal,
            Binary::Ne => IntCC::NotEqual,
            Binary::Lt => IntCC::SignedLessThan,
            Binary::Le => IntCC::SignedLessThanOrEqual,
            Binary::Gt => IntCC::SignedGreaterThan,
            Binary::Ge => IntCC::SignedGreaterThanOrEqual,
        };
        let result = self.builder.ins().icmp(comparison, left, right);
        Ok(self.builder.ins().uextend(types::I64, result))
    }

    fn runtime(
        &mut self,
        name: &str,
        args: &[Value],
        result: Option<Type>,
    ) -> Result<Vec<Value>, CodegenError> {
        let mut signature = self.module.make_signature();
        signature.params.extend(
            args.iter()
                .map(|value| AbiParam::new(self.builder.func.dfg.value_type(*value))),
        );
        signature.returns.extend(result.map(AbiParam::new));
        let id = self
            .module
            .declare_function(name, Linkage::Import, &signature)
            .map_err(backend)?;
        Ok(self.call(id, args))
    }

    fn call(&mut self, id: FuncId, args: &[Value]) -> Vec<Value> {
        let target = self.module.declare_func_in_func(id, self.builder.func);
        let call = self.builder.ins().call(target, args);
        self.builder.inst_results(call).to_vec()
    }
}

fn var(index: usize) -> Variable {
    // The declaration pass bounds all indices before any use.
    Variable::from_u32(u32::try_from(index).expect("validated machine variable index"))
}
