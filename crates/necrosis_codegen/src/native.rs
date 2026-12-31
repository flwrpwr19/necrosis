use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};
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
    Binary, Callee, Function, InstructionKind, LocalId, OwnerSlot, Placement, Program, Scalar,
    Terminator,
};
use necrosis_resolve::SymbolId;

use crate::abi::{symbol, Machine, Visibility, HEADER_SIZE, IMMORTAL_COUNT, STRING_KIND};
use crate::counting::{Counting, Position};
use crate::{CBinding, CodegenError, Options};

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
    let target = options.target()?;
    let isa = if target.is_host() {
        cranelift_native::builder_with_options(false).map_err(backend)?
    } else {
        let triple = target.triple().parse().map_err(backend)?;
        cranelift_codegen::isa::lookup(triple).map_err(backend)?
    }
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
        let linkage = match linkage {
            Visibility::Local => Linkage::Local,
            Visibility::Hidden => Linkage::Hidden,
            Visibility::Import => Linkage::Import,
            Visibility::Export => Linkage::Export,
        };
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

fn backend(error: impl Display) -> CodegenError {
    CodegenError::Backend(error.to_string())
}

fn machine_type(ty: Scalar, pointer: Type) -> Type {
    match ty {
        Scalar::Int | Scalar::Float | Scalar::Char | Scalar::Bool => types::I64,
        Scalar::MutIntRef
        | Scalar::MutFloatRef
        | Scalar::MutCharRef
        | Scalar::MutBoolRef
        | Scalar::MutStrRef
        | Scalar::MutRecordRef
        | Scalar::MutCollectionRef(_)
        | Scalar::MutOwnedRef(_)
        | Scalar::Handle
        | Scalar::StrVec
        | Scalar::Vector(_)
        | Scalar::Record
        | Scalar::LocalRecord
        | Scalar::Str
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
        | Scalar::OwnedResult
        | Scalar::Result
        | Scalar::Option
        | Scalar::Map
        | Scalar::TypedMap(..)
        | Scalar::Set
        | Scalar::TypedSet(_)
        | Scalar::Queue
        | Scalar::TypedQueue(_)
        | Scalar::Collection => pointer,
    }
}

struct Emitter<'a, 'b> {
    builder: FunctionBuilder<'a>,
    module: &'b mut ObjectModule,
    function: &'b Function,
    counting: Counting,
    functions: &'b BTreeMap<usize, (FuncId, cranelift_codegen::ir::Signature, Linkage)>,
    options: Options,
    blocks: Vec<Block>,
    /// Variables kept in memory: cleanup slots and borrowed locals.
    memory: BTreeMap<usize, (StackSlot, i32)>,
    cleanup: Option<StackSlot>,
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
        Self {
            builder,
            module,
            function,
            counting: Counting::new(function, &Placement::objects(function)),
            functions,
            options,
            blocks,
            memory: BTreeMap::new(),
            cleanup: None,
        }
    }

    fn body(mut self) -> Result<(), CodegenError> {
        let cleanup = self.returns().then(|| self.builder.create_block());
        self.prologue()?;
        for (index, block) in self.function.blocks.iter().enumerate() {
            if index != 0 {
                self.builder.switch_to_block(self.blocks[index]);
            }
            for (position, instruction) in block.instructions.iter().enumerate() {
                let at = Position {
                    block: index,
                    index: position,
                };
                self.instruction(at, &instruction.kind)?;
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
                Terminator::Return(value) => {
                    if let Some(value) = value {
                        let value = self.take_result(value)?;
                        self.builder.def_var(self.result(), value);
                    }
                    let cleanup = cleanup.expect("a returning rite has a cleanup block");
                    self.builder.ins().jump(cleanup, &[]);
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
                Terminator::Panic(message) => {
                    let message = self.value(message);
                    Machine::runtime(&mut self, "necrosis_rt_panic", &[message], None)?;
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
        if let Some(cleanup) = cleanup {
            self.builder.switch_to_block(cleanup);
            self.clean_up()?;
            let result = self
                .function
                .return_type
                .map(|_| self.builder.use_var(self.result()));
            self.builder.ins().return_(result.as_slice());
        }
        self.builder.seal_all_blocks();
        self.builder.finalize();
        Ok(())
    }

    fn prologue(&mut self) -> Result<(), CodegenError> {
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
        if let Some(ty) = self.function.return_type {
            self.builder
                .declare_var(self.result(), machine_type(ty, pointer));
        }
        self.builder
            .append_block_params_for_function_params(self.blocks[0]);
        self.builder.switch_to_block(self.blocks[0]);
        self.place_in_memory()?;
        let slots = self.cleanup_slots();
        if !slots.is_empty() {
            let empty = self.builder.ins().iconst(pointer, 0);
            for place in slots {
                self.write_slot(place, empty);
            }
        }
        for index in 0..self.function.parameters {
            let value = self.builder.block_params(self.blocks[0])[index];
            self.write_slot(OwnerSlot::Local(LocalId(index)), value);
        }
        self.retain_parameters()?;
        Ok(())
    }

    /// Assign stack storage to the cleanup array and to each borrowed local.
    fn place_in_memory(&mut self) -> Result<(), CodegenError> {
        let slots = self.cleanup_slots();
        if !slots.is_empty() {
            let size = u32::try_from(slots.len() * 8).map_err(backend)?;
            let array = create_stack_slot(&mut self.builder, size);
            self.cleanup = Some(array);
            for (position, &place) in slots.iter().enumerate() {
                let offset = i32::try_from(position * 8).map_err(backend)?;
                self.memory.insert(self.slot_index(place), (array, offset));
            }
        }
        let function = self.function;
        for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
            if let InstructionKind::BorrowLocal { local, .. } = instruction.kind {
                if let Entry::Vacant(entry) = self.memory.entry(local.0) {
                    entry.insert((create_stack_slot(&mut self.builder, 8), 0));
                }
            }
        }
        Ok(())
    }

    fn slot_index(&self, place: OwnerSlot) -> usize {
        match place {
            OwnerSlot::Local(id) => id.0,
            OwnerSlot::Temp(id) => self.function.locals.len() + id.0,
            OwnerSlot::Through(_) => unreachable!("a referenced owner has no slot here"),
        }
    }

    /// Carries the return value into the shared cleanup block.
    fn result(&self) -> Variable {
        var(self.function.locals.len() + self.function.temporaries.len())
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

impl Machine for Emitter<'_, '_> {
    type Value = Value;

    fn function(&self) -> &Function {
        self.function
    }

    fn counting(&self) -> &Counting {
        &self.counting
    }

    fn checked_arithmetic(&self) -> bool {
        self.options.checked_arithmetic
    }

    fn constant(&mut self, value: i64) -> Value {
        self.builder.ins().iconst(types::I64, value)
    }

    fn read_slot(&mut self, place: OwnerSlot) -> Value {
        let index = self.slot_index(place);
        if let Some(&(slot, offset)) = self.memory.get(&index) {
            let pointer = self.module.target_config().pointer_type();
            let ty = machine_type(self.slot_tissue(place), pointer);
            return self.builder.ins().stack_load(ty, slot, offset);
        }
        self.builder.use_var(var(index))
    }

    fn write_slot(&mut self, place: OwnerSlot, value: Value) {
        let index = self.slot_index(place);
        if let Some(&(slot, offset)) = self.memory.get(&index) {
            self.builder.ins().stack_store(value, slot, offset);
        } else {
            self.builder.def_var(var(index), value);
        }
    }

    fn address_local(&mut self, local: LocalId) -> Value {
        let (slot, offset) = self.memory[&local.0];
        let pointer = self.module.target_config().pointer_type();
        self.builder.ins().stack_addr(pointer, slot, offset)
    }

    fn address_cleanup_slots(&mut self) -> Value {
        let pointer = self.module.target_config().pointer_type();
        let slots = self.cleanup.expect("the rite has cleanup slots");
        self.builder.ins().stack_addr(pointer, slots, 0)
    }

    fn load_ref(&mut self, address: Value, tissue: Scalar) -> Value {
        let ty = machine_type(tissue, self.module.target_config().pointer_type());
        self.builder.ins().load(ty, MemFlags::new(), address, 0)
    }

    fn store_ref(&mut self, address: Value, value: Value) {
        self.builder.ins().store(MemFlags::new(), value, address, 0);
    }

    fn call_rite(&mut self, symbol: SymbolId, args: &[Value]) -> Result<Vec<Value>, CodegenError> {
        Ok(self.call(self.functions[&symbol.0].0, args))
    }

    fn runtime(
        &mut self,
        name: &'static str,
        args: &[Value],
        result: Option<Scalar>,
    ) -> Result<Vec<Value>, CodegenError> {
        let pointer = self.module.target_config().pointer_type();
        Emitter::runtime(self, name, args, result.map(|ty| machine_type(ty, pointer)))
    }

    fn integer_binary(&mut self, op: Binary, left: Value, right: Value) -> Value {
        let comparison = match op {
            Binary::Add => return self.builder.ins().iadd(left, right),
            Binary::Sub => return self.builder.ins().isub(left, right),
            Binary::Mul => return self.builder.ins().imul(left, right),
            Binary::Div | Binary::Rem => unreachable!("division is checked by the runtime"),
            // Cranelift takes a shift count modulo the width.
            Binary::BitAnd => return self.builder.ins().band(left, right),
            Binary::BitOr => return self.builder.ins().bor(left, right),
            Binary::BitXor => return self.builder.ins().bxor(left, right),
            Binary::Shl => return self.builder.ins().ishl(left, right),
            Binary::Shr => return self.builder.ins().sshr(left, right),
            Binary::Eq => IntCC::Equal,
            Binary::Ne => IntCC::NotEqual,
            Binary::Lt => IntCC::SignedLessThan,
            Binary::Le => IntCC::SignedLessThanOrEqual,
            Binary::Gt => IntCC::SignedGreaterThan,
            Binary::Ge => IntCC::SignedGreaterThanOrEqual,
        };
        let result = self.builder.ins().icmp(comparison, left, right);
        self.builder.ins().uextend(types::I64, result)
    }

    fn string(&mut self, value: &str) -> Result<Value, CodegenError> {
        let mut data = DataDescription::new();
        data.set_align(8);
        let length = u64::try_from(value.len()).map_err(backend)?;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&IMMORTAL_COUNT.to_ne_bytes());
        bytes.extend_from_slice(&STRING_KIND.to_ne_bytes());
        bytes.resize(usize::from(HEADER_SIZE), 0);
        bytes.extend_from_slice(&length.to_ne_bytes());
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
        let header = self.builder.ins().global_value(pointer, address);
        Ok(self.builder.ins().iadd_imm(header, i64::from(HEADER_SIZE)))
    }
}

fn create_stack_slot(builder: &mut FunctionBuilder<'_>, size: u32) -> StackSlot {
    builder.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, size))
}

fn var(index: usize) -> Variable {
    // The declaration pass bounds all indices before any use.
    Variable::from_u32(u32::try_from(index).expect("validated machine variable index"))
}
